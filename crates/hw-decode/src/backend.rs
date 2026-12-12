use crate::smart::{decode_nvme_smart_log, decode_sata_smart_raw};
use crate::smbios::{DecodedSmbios, decode_smbios};
use chrono::Utc;
use hw_db::{detect_fake_gpu, lookup_cpu_spec, lookup_gpu, pci_subvendor_name, pci_vendor_name};
use hw_model::{
    CoreKind, CoreTelemetry, CpuInfo, FormFactor, GpuInfo, HardwareBackend, HealthSeverity,
    LiveTelemetrySample, MemoryTopology, MotherboardInfo, OsInfo, PrivilegeLevel, Result,
    SmartAccess, StorageDriveInfo, SystemSnapshot,
};
use hw_win32::battery_ioctl::probe_battery;
use hw_win32::cpu_topo::{CpuCoreTopologyEntry, CpuTopologyProbe, probe_cpu_topology};
use hw_win32::gpu_probe::{NvmlSession, probe_gpus, query_wddm_temperature_c};
use hw_win32::pdh::{PdhSample, PdhSampler};
use hw_win32::privilege::is_elevated;
use hw_win32::smbios_raw::{read_raw_smbios, read_security_mdm_info};
use hw_win32::storage_ioctl::{probe_disk_temperature_c, probe_storage_drives};
use raw_cpuid::CpuId;
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// Persistent Windows hardware telemetry backend implementing `hw_model::HardwareBackend`.
///
/// Holds a primed `PdhSampler`, `sysinfo::System`, and optional `NvmlSession` so repeated
/// `sample_live()` calls execute in milliseconds with zero kernel drivers.
pub struct WindowsHardwareBackend {
    pdh: Mutex<Option<PdhSampler>>,
    sys: Mutex<System>,
    nvml: Mutex<Option<NvmlSession>>,
    cached_base_mhz: f32,
    cached_cores: Vec<CpuCoreTopologyEntry>,
    primary_disk_index: Option<u32>,
    primary_gpu_luid: Option<(u32, i32)>,
}

impl Default for WindowsHardwareBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsHardwareBackend {
    pub fn new() -> Self {
        let pdh = PdhSampler::new().ok();
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_memory(MemoryRefreshKind::everything())
                .with_cpu(CpuRefreshKind::everything()),
        )
        .unwrap_or_else(|_| System::new().expect("sysinfo init"));
        let nvml = NvmlSession::try_init();

        let topo = probe_cpu_topology().ok();
        let cached_base_mhz = topo
            .as_ref()
            .map(|t| t.nominal_base_mhz)
            .filter(|&m| m > 0.0)
            .unwrap_or(2400.0);
        let cached_cores = topo.map(|t| t.core_entries).unwrap_or_default();

        let drives = probe_storage_drives();
        let primary_disk_index = drives
            .iter()
            .find(|d| d.drive_letters.iter().any(|l| l.eq_ignore_ascii_case("C:")))
            .or_else(|| drives.first())
            .map(|d| d.disk_index);

        let gpus = probe_gpus(nvml.as_ref()).unwrap_or_default();
        let primary_gpu_luid = gpus
            .iter()
            .find(|g| !g.is_integrated)
            .or_else(|| gpus.first())
            .map(|g| (g.luid_low, g.luid_high));

        Self {
            pdh: Mutex::new(pdh),
            sys: Mutex::new(sys),
            nvml: Mutex::new(nvml),
            cached_base_mhz,
            cached_cores,
            primary_disk_index,
            primary_gpu_luid,
        }
    }

    fn sample_pdh(&self) -> PdhSample {
        if let Ok(mut guard) = self.pdh.lock()
            && let Some(sampler) = guard.as_mut()
        {
            return sampler.sample();
        }
        PdhSample::default()
    }
}

impl HardwareBackend for WindowsHardwareBackend {
    fn snapshot(&self) -> Result<SystemSnapshot> {
        let privilege = if is_elevated() {
            PrivilegeLevel::ElevatedAdmin
        } else {
            PrivilegeLevel::StandardUser
        };

        let pdh_sample = self.sample_pdh();
        let smbios = read_raw_smbios()
            .ok()
            .and_then(|raw| decode_smbios(&raw).ok());
        let security = read_security_mdm_info();
        let topo = probe_cpu_topology().ok();

        let (os, ram_total_mb, ram_used_mb, sysinfo_cpu_usage) = {
            let mut sys = self.sys.lock().expect("sysinfo mutex");
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            let total_mb = sys.total_memory() / (1024 * 1024);
            let used_mb = sys.used_memory() / (1024 * 1024);
            let cpu_usage = sys.global_cpu_usage();
            let os = build_os_info();
            (os, total_mb, used_mb, cpu_usage)
        };

        let cpu = build_cpu_info(
            topo.as_ref(),
            smbios.as_ref(),
            &pdh_sample,
            sysinfo_cpu_usage,
        );

        let motherboard = build_motherboard_info(smbios.as_ref(), &security);
        let memory = build_memory_topology(smbios.as_ref(), ram_total_mb, ram_used_mb);

        let raw_gpus = {
            let nvml_guard = self.nvml.lock().expect("nvml mutex");
            probe_gpus(nvml_guard.as_ref()).unwrap_or_default()
        };
        let gpus = build_gpus(&raw_gpus, &pdh_sample);

        let raw_drives = probe_storage_drives();
        let drives = build_storage_drives(&raw_drives);

        let battery = probe_battery();

        let form_factor = if battery.present {
            FormFactor::Laptop
        } else if let Some(ff) = smbios.as_ref().and_then(|s| s.chassis_form_factor) {
            ff
        } else {
            FormFactor::Desktop
        };

        Ok(SystemSnapshot {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            captured_at_utc: Utc::now().to_rfc3339(),
            privilege,
            form_factor,
            os,
            cpu,
            motherboard,
            memory,
            gpus,
            drives,
            battery,
        })
    }

    fn sample_live(&self) -> Result<LiveTelemetrySample> {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let pdh = self.sample_pdh();

        let (ram_used_mb, ram_total_mb, fallback_cpu_usage) = {
            let mut sys = self.sys.lock().expect("sysinfo mutex");
            sys.refresh_memory();
            sys.refresh_cpu_usage();
            (
                sys.used_memory() / (1024 * 1024),
                sys.total_memory() / (1024 * 1024),
                sys.global_cpu_usage(),
            )
        };

        let base_mhz = self.cached_base_mhz;
        let cpu_clock_mhz = pdh
            .total_cpu_perf_pct
            .map(|pct| base_mhz * pct / 100.0)
            .unwrap_or(base_mhz);
        let cpu_usage_pct = pdh
            .total_cpu_util_pct
            .unwrap_or(fallback_cpu_usage)
            .clamp(0.0, 100.0);

        let (core_clocks_mhz, core_usages_pct) =
            aggregate_core_telemetry(&self.cached_cores, base_mhz, &pdh);

        let nvml_first = {
            let nvml_guard = self.nvml.lock().expect("nvml mutex");
            nvml_guard
                .as_ref()
                .and_then(|n| n.query_all().into_iter().next())
        };

        let wddm_temp = if nvml_first.as_ref().and_then(|n| n.temp_c).is_none() {
            self.primary_gpu_luid
                .and_then(|(lo, hi)| query_wddm_temperature_c(lo, hi))
        } else {
            None
        };

        let gpu_temp_c = nvml_first.as_ref().and_then(|n| n.temp_c).or(wddm_temp);
        let gpu_clock_mhz = nvml_first.as_ref().and_then(|n| n.core_clock_mhz);
        let gpu_power_w = nvml_first.as_ref().and_then(|n| n.power_draw_w);
        let gpu_fan_pct = nvml_first.as_ref().and_then(|n| n.fan_speed_pct);
        let gpu_load_pct = nvml_first
            .as_ref()
            .and_then(|n| n.load_pct)
            .or(pdh.gpu_util_pct);
        let gpu_vram_used_mb = nvml_first
            .as_ref()
            .and_then(|n| n.vram_used_mb)
            .or_else(|| {
                self.primary_gpu_luid
                    .and_then(|luid| pdh.gpu_vram_by_luid.get(&luid).copied())
                    .or(pdh.gpu_vram_used_bytes)
                    .map(|b| b / (1024 * 1024))
            });

        let primary_ssd_temp_c = self.primary_disk_index.and_then(probe_disk_temperature_c);

        let bat = probe_battery();
        let battery_power_w = if bat.present { bat.power_rate_w } else { None };
        let battery_charge_pct = if bat.present {
            Some(bat.charge_pct)
        } else {
            None
        };

        Ok(LiveTelemetrySample {
            timestamp_ms,
            cpu_clock_mhz,
            cpu_usage_pct,
            cpu_temp_c: None, // Zero kernel drivers: CPU MSR temp is intentionally omitted without WinRing0
            core_clocks_mhz,
            core_usages_pct,
            ram_used_mb,
            ram_total_mb,
            gpu_temp_c,
            gpu_hotspot_c: None,
            gpu_clock_mhz,
            gpu_power_w,
            gpu_fan_pct,
            gpu_load_pct,
            gpu_vram_used_mb,
            primary_ssd_temp_c,
            battery_power_w,
            battery_charge_pct,
        })
    }
}

fn build_os_info() -> OsInfo {
    let long_name = System::long_os_version().unwrap_or_else(|_| "Windows".into());
    let version = System::os_version().unwrap_or_else(|_| "11".into());
    let kernel = System::kernel_version().unwrap_or_default();
    let hostname = System::host_name().unwrap_or_else(|_| "WINDOWS-PC".into());
    let uptime_secs = System::uptime().unwrap_or(0);

    OsInfo {
        name: long_name,
        version,
        build: kernel,
        hostname,
        uptime_secs,
    }
}

fn build_cpu_info(
    topo: Option<&CpuTopologyProbe>,
    smbios: Option<&DecodedSmbios>,
    pdh: &PdhSample,
    fallback_usage: f32,
) -> CpuInfo {
    let cpuid = CpuId::new();
    let vendor = cpuid
        .get_vendor_info()
        .map(|v| v.as_str().to_string())
        .unwrap_or_else(|| "Unknown".into());
    let raw_brand = cpuid
        .get_processor_brand_string()
        .map(|b| b.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| topo.and_then(|t| t.registry_name.clone()))
        .or_else(hw_win32::cpu_topo::read_registry_cpu_name)
        .unwrap_or_else(|| "Unknown CPU".into());
    let brand = hw_model::sanitize_cpu_brand(&raw_brand);

    let (family, model, stepping) = cpuid
        .get_feature_info()
        .map(|f| {
            (
                u16::from(f.family_id()),
                u16::from(f.model_id()),
                f.stepping_id(),
            )
        })
        .unwrap_or((0, 0, 0));

    let isa_flags = collect_isa_flags(&cpuid, &vendor);
    let spec = lookup_cpu_spec(&vendor, &brand, family, model);

    let socket = smbios
        .and_then(|s| s.cpu_socket.clone())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("unknown"))
        .unwrap_or_else(|| spec.socket.to_string());

    let physical_cores = topo.map(|t| t.physical_cores).unwrap_or(1);
    let logical_threads = topo.map(|t| t.logical_threads).unwrap_or(1);
    let p_cores = topo.map(|t| t.p_cores).unwrap_or(physical_cores);
    let e_cores = topo.map(|t| t.e_cores).unwrap_or(0);
    let lp_e_cores = topo.map(|t| t.lp_e_cores).unwrap_or(0);
    let caches = topo.map(|t| t.caches.clone()).unwrap_or_default();
    let microcode = topo.and_then(|t| t.microcode.clone());

    let cpuid_freq = cpuid.get_processor_frequency_info();
    let cpuid_base_mhz = cpuid_freq
        .as_ref()
        .map(|f| f.processor_base_frequency() as f32)
        .filter(|&m| m > 0.0 && m <= 6_500.0);
    let cpuid_max_mhz = cpuid_freq
        .as_ref()
        .map(|f| f.processor_max_frequency() as f32)
        .filter(|&m| m > 0.0 && m <= 6_500.0);

    let reg_base_mhz = topo
        .and_then(|t| t.registry_mhz)
        .or_else(hw_win32::cpu_topo::read_registry_cpu_mhz)
        .filter(|&m| m > 0 && m <= 6_500)
        .map(|m| m as f32);

    let base_clock_mhz = cpuid_base_mhz
        .or(reg_base_mhz)
        .or_else(|| {
            topo.map(|t| t.nominal_base_mhz)
                .filter(|&m| m > 0.0 && m <= 6_500.0)
        })
        .or_else(|| {
            smbios
                .and_then(|s| s.cpu_current_mhz)
                .filter(|&m| m > 0 && m <= 6_500)
                .map(|v| v as f32)
        })
        .unwrap_or(2400.0);

    let live_clock_mhz = pdh
        .total_cpu_perf_pct
        .map(|pct| base_clock_mhz * pct / 100.0)
        .filter(|&m| m > 0.0 && m <= 7_000.0)
        .unwrap_or(base_clock_mhz);

    // Many OEM BIOSes (Lenovo InsydeH2O / ASUS / Dell) populate SMBIOS Type 4 MaxSpeed with
    // dummy values like 8300-8500 MHz. Prefer CPUID Leaf 0x16 and reject anything > 6500 MHz.
    let smbios_max_mhz = smbios
        .and_then(|s| s.cpu_max_mhz)
        .filter(|&m| m > 0 && m <= 6_500)
        .map(|v| v as f32);

    let boost_clock_mhz = cpuid_max_mhz
        .or(smbios_max_mhz)
        .unwrap_or(base_clock_mhz)
        .max(live_clock_mhz)
        .max(base_clock_mhz);

    let usage_pct = pdh
        .total_cpu_util_pct
        .unwrap_or(fallback_usage)
        .clamp(0.0, 100.0);

    let has_vcache = brand.to_ascii_uppercase().contains("X3D")
        || caches
            .iter()
            .any(|c| c.level == 3 && c.size_kb >= 65_536 && vendor.contains("AMD"));

    let cores = build_core_telemetry_list(topo, base_clock_mhz, pdh, has_vcache);

    CpuInfo {
        vendor,
        brand,
        codename: spec.codename.to_string(),
        architecture: spec.architecture.to_string(),
        socket,
        process_nm: spec.process_nm.to_string(),
        tdp_watts: Some(spec.default_tdp),
        family,
        model,
        stepping,
        physical_cores,
        logical_threads,
        p_cores,
        e_cores,
        lp_e_cores,
        has_vcache,
        base_clock_mhz,
        boost_clock_mhz,
        live_clock_mhz,
        usage_pct,
        temp_c: None,
        package_power_w: None,
        microcode,
        isa_flags,
        caches,
        cores,
    }
}

fn collect_isa_flags(cpuid: &CpuId<raw_cpuid::CpuIdReaderNative>, vendor: &str) -> Vec<String> {
    let mut flags = Vec::new();
    if let Some(fi) = cpuid.get_feature_info() {
        if fi.has_sse42() {
            flags.push("SSE4.2".into());
        }
        if fi.has_avx() {
            flags.push("AVX".into());
        }
        if fi.has_fma() {
            flags.push("FMA3".into());
        }
        if fi.has_aesni() {
            flags.push("AES-NI".into());
        }
        if fi.has_vmx() {
            flags.push("VT-x".into());
        }
    }
    if let Some(ext) = cpuid.get_extended_feature_info() {
        if ext.has_avx2() {
            flags.push("AVX2".into());
        }
        if ext.has_avx512f() {
            flags.push("AVX-512".into());
        }
        if ext.has_sha() {
            flags.push("SHA".into());
        }
        if ext.has_bmi2() {
            flags.push("BMI2".into());
        }
    }
    if let Some(ext_proc) = cpuid.get_extended_processor_and_feature_identifiers()
        && ext_proc.has_svm()
        && vendor.contains("AMD")
    {
        flags.push("AMD-V".into());
    }
    flags
}

fn build_core_telemetry_list(
    topo: Option<&CpuTopologyProbe>,
    base_mhz: f32,
    pdh: &PdhSample,
    has_vcache: bool,
) -> Vec<CoreTelemetry> {
    let Some(topo) = topo else {
        return Vec::new();
    };
    let classes: Vec<u8> = topo
        .core_entries
        .iter()
        .map(|c| c.efficiency_class)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let (clocks, usages) = aggregate_core_telemetry(&topo.core_entries, base_mhz, pdh);

    topo.core_entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let kind = if classes.len() <= 1 {
                CoreKind::Standard
            } else if classes.len() == 2 {
                if entry.efficiency_class == classes[1] {
                    CoreKind::Performance
                } else {
                    CoreKind::Efficiency
                }
            } else if entry.efficiency_class == *classes.last().unwrap_or(&0) {
                CoreKind::Performance
            } else if entry.efficiency_class == classes[0] {
                CoreKind::LowPowerEfficiency
            } else {
                CoreKind::Efficiency
            };

            CoreTelemetry {
                index: entry.physical_index,
                kind,
                clock_mhz: clocks.get(i).copied().unwrap_or(base_mhz),
                usage_pct: usages.get(i).copied().unwrap_or(0.0),
                has_vcache,
            }
        })
        .collect()
}

fn aggregate_core_telemetry(
    cores: &[CpuCoreTopologyEntry],
    base_mhz: f32,
    pdh: &PdhSample,
) -> (Vec<f32>, Vec<f32>) {
    let perf_map: HashMap<u32, f32> = pdh.per_logical_perf_pct.iter().copied().collect();
    let util_map: HashMap<u32, f32> = pdh.per_logical_util_pct.iter().copied().collect();

    let mut clocks = Vec::with_capacity(cores.len());
    let mut usages = Vec::with_capacity(cores.len());

    for core in cores {
        let max_perf = core
            .logical_indices
            .iter()
            .filter_map(|idx| perf_map.get(idx).copied())
            .reduce(f32::max);
        let clock = max_perf
            .map(|pct| base_mhz * pct / 100.0)
            .or_else(|| pdh.total_cpu_perf_pct.map(|pct| base_mhz * pct / 100.0))
            .unwrap_or(base_mhz);

        let util_vals: Vec<f32> = core
            .logical_indices
            .iter()
            .filter_map(|idx| util_map.get(idx).copied())
            .collect();
        let usage = if util_vals.is_empty() {
            0.0
        } else {
            util_vals.iter().sum::<f32>() / (util_vals.len() as f32)
        };

        clocks.push(clock);
        usages.push(usage.clamp(0.0, 100.0));
    }

    (clocks, usages)
}

fn build_motherboard_info(
    smbios: Option<&DecodedSmbios>,
    sec: &hw_win32::smbios_raw::SecurityMdmInfo,
) -> MotherboardInfo {
    MotherboardInfo {
        manufacturer: smbios
            .map(|s| s.board_manufacturer.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown".into()),
        model: smbios
            .map(|s| s.board_model.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown".into()),
        version: smbios.map(|s| s.board_version.clone()).unwrap_or_default(),
        system_manufacturer: smbios
            .map(|s| s.system_manufacturer.clone())
            .unwrap_or_default(),
        system_product: smbios.map(|s| s.system_product.clone()).unwrap_or_default(),
        bios_vendor: smbios
            .map(|s| s.bios_vendor.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown".into()),
        bios_version: smbios
            .map(|s| s.bios_version.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown".into()),
        bios_date: smbios.map(|s| s.bios_date.clone()).unwrap_or_default(),
        uefi_boot: sec.uefi_boot,
        secure_boot: sec.secure_boot,
        tpm_present: sec.tpm_present,
        mdm_enrolled: sec.mdm_enrolled,
        mdm_provider: sec.mdm_provider.clone(),
    }
}

fn build_memory_topology(
    smbios: Option<&DecodedSmbios>,
    ram_total_mb: u64,
    ram_used_mb: u64,
) -> MemoryTopology {
    if let Some(s) = smbios {
        MemoryTopology {
            total_mb: if s.memory_total_mb > 0 {
                s.memory_total_mb
            } else {
                ram_total_mb
            },
            used_mb: ram_used_mb,
            mem_type: s.memory_type.clone(),
            total_slots: s.memory_total_slots,
            populated_slots: s.memory_populated_slots,
            active_channels: s.active_channels,
            channel_label: s.channel_label.clone(),
            configured_mts: s.configured_mts,
            rated_max_mts: s.rated_max_mts,
            dram_freq_mhz: s.dram_freq_mhz,
            xmp_expo_active: s.xmp_expo_active,
            slots: s.slots.clone(),
        }
    } else {
        MemoryTopology {
            total_mb: ram_total_mb,
            used_mb: ram_used_mb,
            mem_type: "Unknown".into(),
            total_slots: 0,
            populated_slots: 0,
            active_channels: 0,
            channel_label: "Unknown".into(),
            configured_mts: 0,
            rated_max_mts: 0,
            dram_freq_mhz: 0.0,
            xmp_expo_active: false,
            slots: Vec::new(),
        }
    }
}

fn build_gpus(raw_gpus: &[hw_win32::gpu_probe::GpuProbeRaw], pdh: &PdhSample) -> Vec<GpuInfo> {
    raw_gpus
        .iter()
        .map(|g| {
            let vendor = pci_vendor_name(g.vendor_id).to_string();
            let subvendor = pci_subvendor_name(g.subsys_id).to_string();
            let spec = lookup_gpu(g.vendor_id, g.device_id);
            let fake_gpu_reason = detect_fake_gpu(&g.name, g.vendor_id, g.device_id);
            let fake_gpu_suspected = fake_gpu_reason.is_some();

            let vram_used_mb = g.vram_used_mb.or_else(|| {
                pdh.gpu_vram_by_luid
                    .get(&(g.luid_low, g.luid_high))
                    .map(|b| b / (1024 * 1024))
            });

            let mut apis = vec!["DirectX 12".to_string(), "Vulkan 1.3".to_string()];
            if g.vendor_id == 0x10DE {
                apis.push("CUDA".into());
            }
            apis.push("OpenCL".into());
            let name_upper = g.name.to_ascii_uppercase();
            if name_upper.contains("RTX")
                || name_upper.contains("ARC")
                || name_upper.contains("RX 6")
                || name_upper.contains("RX 7")
                || name_upper.contains("RX 9")
            {
                apis.push("Ray Tracing".into());
            }

            GpuInfo {
                index: g.index,
                name: g.name.clone(),
                vendor,
                vendor_id: g.vendor_id,
                device_id: g.device_id,
                subsys_id: g.subsys_id,
                subvendor,
                revision: g.revision,
                codename: spec
                    .map(|s| s.codename.to_string())
                    .unwrap_or_else(|| "Unknown".into()),
                architecture: spec
                    .map(|s| s.architecture.to_string())
                    .unwrap_or_else(|| "Unknown".into()),
                process_nm: spec
                    .map(|s| s.process_nm.to_string())
                    .unwrap_or_else(|| "Unknown".into()),
                shaders: spec.map(|s| s.shaders),
                tmus: spec.map(|s| s.tmus),
                rops: spec.map(|s| s.rops),
                expected_rops: spec.map(|s| s.rops),
                vram_total_mb: g.dedicated_vram_mb,
                vram_used_mb,
                vram_type: spec.map(|s| s.vram_type.to_string()).unwrap_or_else(|| {
                    if g.is_integrated {
                        "Shared System RAM".into()
                    } else {
                        "GDDR6".into()
                    }
                }),
                bus_width_bits: spec.map(|s| s.bus_width_bits),
                bandwidth_gbps: spec.map(|s| s.bandwidth_gbps),
                pcie_max_gen: g.pcie_max_gen,
                pcie_max_width: g.pcie_max_width,
                pcie_current_gen: g.pcie_current_gen,
                pcie_current_width: g.pcie_current_width,
                rebar_enabled: None,
                vbios_version: g.vbios_version.clone(),
                driver_version: g.driver_version.clone().unwrap_or_else(|| "Unknown".into()),
                driver_date: g.driver_date.clone(),
                directx_level: "DirectX 12".into(),
                temp_c: g.temp_c,
                hotspot_temp_c: None,
                mem_temp_c: None,
                core_clock_mhz: g.core_clock_mhz,
                mem_clock_mhz: g.mem_clock_mhz,
                power_draw_w: g.power_draw_w,
                power_limit_w: g.power_limit_w,
                fan_speed_pct: g.fan_speed_pct,
                fan_rpm: g.fan_rpm,
                load_pct: g.load_pct.or(pdh.gpu_util_pct),
                perf_cap_reason: g.perf_cap_reason.clone(),
                is_integrated: g.is_integrated,
                fake_gpu_suspected,
                fake_gpu_reason,
                apis,
            }
        })
        .collect()
}

fn build_storage_drives(
    raw_drives: &[hw_win32::storage_ioctl::RawDiskProbe],
) -> Vec<StorageDriveInfo> {
    raw_drives
        .iter()
        .map(|d| {
            let media_kind = match d.is_ssd {
                Some(true) => "SSD",
                Some(false) => "HDD",
                None => {
                    if d.bus_type == "NVMe" {
                        "SSD"
                    } else {
                        "Unknown"
                    }
                }
            }
            .to_string();

            let transfer_mode_label = format_transfer_mode(
                &d.bus_type,
                d.pcie_current_gen,
                d.pcie_current_width,
                d.pcie_max_gen,
                d.pcie_max_width,
            );

            let decoded = if let Some(ref nvme_raw) = d.nvme_smart_raw {
                Some(decode_nvme_smart_log(nvme_raw))
            } else {
                d.sata_smart_raw.as_ref().map(decode_sata_smart_raw)
            };

            let (
                health_pct,
                mut health_status,
                temp_c,
                critical_warning_bits,
                available_spare_pct,
                available_spare_threshold_pct,
                total_reads_gb,
                total_writes_gb,
                power_on_hours,
                power_cycles,
                unsafe_shutdowns,
                media_errors,
                warning_temp_minutes,
                attributes,
            ) = if let Some(dec) = decoded {
                (
                    dec.health_pct,
                    dec.health_status,
                    dec.temp_c.or(d.basic_temp_c),
                    dec.critical_warning_bits,
                    dec.available_spare_pct,
                    dec.available_spare_threshold_pct,
                    dec.total_reads_gb,
                    dec.total_writes_gb,
                    dec.power_on_hours,
                    dec.power_cycles,
                    dec.unsafe_shutdowns,
                    dec.media_errors,
                    dec.warning_temp_minutes,
                    dec.attributes,
                )
            } else {
                let status = if d.sata_predict_failure == Some(true) {
                    HealthSeverity::Critical
                } else {
                    HealthSeverity::Info
                };
                (
                    None,
                    status,
                    d.basic_temp_c,
                    0,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Vec::new(),
                )
            };

            if d.sata_predict_failure == Some(true) {
                health_status = HealthSeverity::Critical;
            }

            let smart_access = if d.smart_access == SmartAccess::Full {
                SmartAccess::Full
            } else if d.smart_access == SmartAccess::ElevationRequired {
                SmartAccess::ElevationRequired
            } else if temp_c.is_some() {
                SmartAccess::BasicOnly
            } else {
                d.smart_access
            };

            StorageDriveInfo {
                disk_index: d.disk_index,
                model: d.model.clone(),
                firmware: d.firmware.clone(),
                serial_number: d.serial_number.clone(),
                interface: d.bus_type.clone(),
                media_kind,
                capacity_bytes: d.capacity_bytes,
                drive_letters: d.drive_letters.clone(),
                trim_enabled: d.trim_enabled,
                pcie_current_gen: d.pcie_current_gen,
                pcie_current_width: d.pcie_current_width,
                pcie_max_gen: d.pcie_max_gen,
                pcie_max_width: d.pcie_max_width,
                transfer_mode_label,
                smart_access,
                health_pct,
                health_status,
                temp_c,
                critical_warning_bits,
                available_spare_pct,
                available_spare_threshold_pct,
                total_reads_gb,
                total_writes_gb,
                power_on_hours,
                power_cycles,
                unsafe_shutdowns,
                media_errors,
                warning_temp_minutes,
                attributes,
            }
        })
        .collect()
}

fn format_transfer_mode(
    bus: &str,
    cur_gen: Option<u8>,
    cur_w: Option<u8>,
    max_gen: Option<u8>,
    max_w: Option<u8>,
) -> String {
    match (cur_gen, cur_w, max_gen, max_w) {
        (Some(cg), Some(cw), Some(mg), Some(mw)) => {
            format!("PCIe {cg}.0 x{cw} | Max {mg}.0 x{mw}")
        }
        (Some(cg), Some(cw), _, _) => format!("PCIe {cg}.0 x{cw}"),
        _ => match bus {
            "NVMe" => "NVMe PCIe".into(),
            "SATA" => "SATA 6Gb/s".into(),
            "USB" => "USB Storage".into(),
            other => other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn live_windows_backend_snapshot_and_sample() {
        let backend = WindowsHardwareBackend::new();
        let snap = backend
            .snapshot()
            .expect("snapshot succeeds on real Windows PC");
        let live = backend.sample_live().expect("sample_live succeeds");

        println!("=== REAL HARDWARE PROBE ===");
        println!("Privilege: {:?}", snap.privilege);
        println!("FormFactor: {:?}", snap.form_factor);
        println!(
            "OS: {} ({} / {})",
            snap.os.name, snap.os.version, snap.os.build
        );
        println!(
            "CPU: {} | {} ({}) | {}C/{}T (P:{}, E:{}, LP-E:{}) | Base {:.0} MHz | Live {:.0} MHz | Microcode: {:?}",
            snap.cpu.brand,
            snap.cpu.codename,
            snap.cpu.architecture,
            snap.cpu.physical_cores,
            snap.cpu.logical_threads,
            snap.cpu.p_cores,
            snap.cpu.e_cores,
            snap.cpu.lp_e_cores,
            snap.cpu.base_clock_mhz,
            snap.cpu.live_clock_mhz,
            snap.cpu.microcode
        );
        for c in &snap.cpu.caches {
            println!(
                "  Cache L{} {}: {}x {} KB (total {} KB)",
                c.level, c.kind, c.instance_count, c.size_kb, c.total_kb
            );
        }
        println!(
            "Board: {} {} | BIOS {} {} ({}) | UEFI={} SecureBoot={:?} TPM={:?} MDM={} ({:?})",
            snap.motherboard.manufacturer,
            snap.motherboard.model,
            snap.motherboard.bios_vendor,
            snap.motherboard.bios_version,
            snap.motherboard.bios_date,
            snap.motherboard.uefi_boot,
            snap.motherboard.secure_boot,
            snap.motherboard.tpm_present,
            snap.motherboard.mdm_enrolled,
            snap.motherboard.mdm_provider
        );
        println!(
            "Memory: {} MB ({} / {} slots) {} | {} | {} MT/s (max {}) | XMP/EXPO={}",
            snap.memory.total_mb,
            snap.memory.populated_slots,
            snap.memory.total_slots,
            snap.memory.mem_type,
            snap.memory.channel_label,
            snap.memory.configured_mts,
            snap.memory.rated_max_mts,
            snap.memory.xmp_expo_active
        );
        for g in &snap.gpus {
            println!(
                "GPU #{}: {} ({:04X}:{:04X}) | {} MB VRAM | PCIe {:?}x{:?} (max {:?}x{:?}) | Temp {:?}°C | Driver {} ({:?})",
                g.index,
                g.name,
                g.vendor_id,
                g.device_id,
                g.vram_total_mb,
                g.pcie_current_gen,
                g.pcie_current_width,
                g.pcie_max_gen,
                g.pcie_max_width,
                g.temp_c,
                g.driver_version,
                g.driver_date
            );
        }
        for d in &snap.drives {
            println!(
                "Disk #{}: {} | {} {} | {:.1} GB | {:?} | {} | SMART={:?} Health={:?}% Temp={:?}°C POH={:?} Writes={:?}GB",
                d.disk_index,
                d.model,
                d.interface,
                d.media_kind,
                d.capacity_bytes as f64 / 1e9,
                d.drive_letters,
                d.transfer_mode_label,
                d.smart_access,
                d.health_pct,
                d.temp_c,
                d.power_on_hours,
                d.total_writes_gb
            );
        }
        println!(
            "Battery: present={} {} ({}) | Design={} Full={} mWh | Health={:.1}% ({}) | Charge={:.1}% | Rate={:?}W | Plan={}",
            snap.battery.present,
            snap.battery.name,
            snap.battery.manufacturer,
            snap.battery.design_capacity_mwh,
            snap.battery.full_charge_capacity_mwh,
            snap.battery.health_pct,
            snap.battery.grade,
            snap.battery.charge_pct,
            snap.battery.power_rate_w,
            snap.battery.power_plan
        );
        println!(
            "Live sample: cpu={:.0} MHz ({:.1}%), ram={}/{} MB, gpu_temp={:?}, ssd_temp={:?}",
            live.cpu_clock_mhz,
            live.cpu_usage_pct,
            live.ram_used_mb,
            live.ram_total_mb,
            live.gpu_temp_c,
            live.primary_ssd_temp_c
        );

        assert!(snap.cpu.physical_cores >= 1);
        assert!(snap.cpu.logical_threads >= snap.cpu.physical_cores);
        assert!(snap.memory.total_mb > 0);
        assert!(!snap.drives.is_empty());
        assert!(live.ram_total_mb > 0);
    }

    #[test]
    fn unbuffered_iocp_smoke_test() {
        let cancel = AtomicBool::new(false);
        let temp_dir = std::env::temp_dir();
        let file = hw_win32::async_io::UnbufferedBenchFile::create_preallocated(
            &temp_dir,
            8 * 1024 * 1024, // 8 MiB
            &cancel,
        )
        .expect("create preallocated unbuffered bench file");
        assert_eq!(file.file_size_bytes(), 8 * 1024 * 1024);

        let phases = [
            ("SEQ256K Q8T1 Read", 256 * 1024, 8, 1, false, false),
            ("SEQ256K Q4T2 Write", 256 * 1024, 4, 2, false, true),
            ("RND4K Q8T4 Read", 4096, 8, 4, true, false),
            ("RND4K Q1T1 Write", 4096, 1, 1, true, true),
        ];
        for (label, block_bytes, queue_depth, threads, random, is_write) in phases {
            let cfg = hw_win32::async_io::DiskPhaseConfig {
                block_bytes,
                queue_depth,
                threads,
                random,
                is_write,
                duration_secs: 0.15,
            };
            let stats = file
                .run_phase(&cfg, &cancel)
                .unwrap_or_else(|e| panic!("phase {label} failed: {e}"));
            println!(
                "IOCP {label}: {:.1} MB/s ({} ops, avg {:.1} us, p99 {:.1} us)",
                (stats.total_bytes as f64 / (1024.0 * 1024.0)) / stats.elapsed_secs,
                stats.total_ops,
                stats.avg_latency_us,
                stats.p99_latency_us
            );
            assert!(stats.total_ops > 0, "phase {label} ran 0 ops");
            assert!(stats.total_bytes >= block_bytes as u64);
        }
    }
}
