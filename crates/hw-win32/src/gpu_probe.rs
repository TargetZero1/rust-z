use crate::handle::{
    DEVPKEY_PCI_DEVICE_CURRENT_LINK_SPEED, DEVPKEY_PCI_DEVICE_CURRENT_LINK_WIDTH,
    DEVPKEY_PCI_DEVICE_MAX_LINK_SPEED, DEVPKEY_PCI_DEVICE_MAX_LINK_WIDTH, OwnedDevInfo,
    from_wide_bytes, from_wide_multi_sz, from_wide_slice,
};
use hw_model::{HwError, Result};
use libloading::{Library, Symbol};
use nvml_wrapper::Nvml;
use nvml_wrapper::bitmasks::device::ThrottleReasons;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use std::ffi::{OsStr, c_void};
use std::mem::size_of;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_PRESENT, GUID_DEVCLASS_DISPLAY, SP_DEVINFO_DATA, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverVersion, DEVPKEY_Device_HardwareIds,
    DEVPROPTYPE,
};
use windows::Win32::Foundation::{DEVPROPKEY, FILETIME, LUID};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory1,
};
use windows::core::Interface;

#[derive(Debug, Clone)]
pub struct NvmlLiveTelemetry {
    pub pci_vendor_id: u16,
    pub pci_device_id: u16,
    pub temp_c: Option<f32>,
    pub fan_speed_pct: Option<u32>,
    pub power_draw_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    pub core_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub pcie_current_gen: Option<u8>,
    pub pcie_current_width: Option<u8>,
    pub pcie_max_gen: Option<u8>,
    pub pcie_max_width: Option<u8>,
    pub vbios_version: Option<String>,
    pub driver_version: Option<String>,
    pub load_pct: Option<f32>,
    pub vram_used_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub perf_cap_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GpuProbeRaw {
    pub index: u32,
    pub name: String,
    pub vendor_id: u16,
    pub device_id: u16,
    pub subsys_id: u32,
    pub revision: u8,
    pub dedicated_vram_mb: u64,
    pub vram_used_mb: Option<u64>,
    pub luid_low: u32,
    pub luid_high: i32,
    pub is_integrated: bool,
    pub pcie_current_gen: Option<u8>,
    pub pcie_current_width: Option<u8>,
    pub pcie_max_gen: Option<u8>,
    pub pcie_max_width: Option<u8>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub vbios_version: Option<String>,
    pub temp_c: Option<f32>,
    pub fan_speed_pct: Option<u32>,
    pub fan_rpm: Option<u32>,
    pub core_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub power_draw_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    pub load_pct: Option<f32>,
    pub perf_cap_reason: Option<String>,
}

/// Persistent NVML session for fast live telemetry polling without re-loading `nvml.dll`.
pub struct NvmlSession {
    nvml: Nvml,
}

impl NvmlSession {
    /// Attempt standard `Nvml::init()`, falling back to `C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll`.
    pub fn try_init() -> Option<Self> {
        if let Ok(nvml) = Nvml::init() {
            return Some(Self { nvml });
        }
        let fallback = OsStr::new(r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll");
        Nvml::builder()
            .lib_path(fallback)
            .init()
            .ok()
            .map(|nvml| Self { nvml })
    }

    pub fn query_all(&self) -> Vec<NvmlLiveTelemetry> {
        let count = self.nvml.device_count().unwrap_or(0);
        let driver_version = self.nvml.sys_driver_version().ok();
        let mut out = Vec::with_capacity(count as usize);

        for i in 0..count {
            let Ok(dev) = self.nvml.device_by_index(i) else {
                continue;
            };
            let (pci_vendor_id, pci_device_id) = dev
                .pci_info()
                .map(|p| {
                    let vid = (p.pci_device_id & 0xFFFF) as u16;
                    let did = ((p.pci_device_id >> 16) & 0xFFFF) as u16;
                    (vid, did)
                })
                .unwrap_or((0x10DE, 0));

            let temp_c = dev
                .temperature(TemperatureSensor::Gpu)
                .ok()
                .map(|t| t as f32);
            let fan_speed_pct = dev.fan_speed(0).ok();
            let power_draw_w = dev.power_usage().ok().map(|mw| mw as f32 / 1000.0);
            let power_limit_w = dev
                .power_management_limit()
                .ok()
                .map(|mw| mw as f32 / 1000.0);
            let core_clock_mhz = dev.clock_info(Clock::Graphics).ok();
            let mem_clock_mhz = dev.clock_info(Clock::Memory).ok();
            let pcie_current_gen = dev.current_pcie_link_gen().ok().map(|v| v as u8);
            let pcie_current_width = dev.current_pcie_link_width().ok().map(|v| v as u8);
            let pcie_max_gen = dev.max_pcie_link_gen().ok().map(|v| v as u8);
            let pcie_max_width = dev.max_pcie_link_width().ok().map(|v| v as u8);
            let vbios_version = dev.vbios_version().ok();
            let load_pct = dev.utilization_rates().ok().map(|u| u.gpu as f32);
            let (vram_used_mb, vram_total_mb) = dev
                .memory_info()
                .ok()
                .map(|m| (Some(m.used / (1024 * 1024)), Some(m.total / (1024 * 1024))))
                .unwrap_or((None, None));
            let perf_cap_reason = dev
                .current_throttle_reasons()
                .ok()
                .map(format_throttle_reasons);

            out.push(NvmlLiveTelemetry {
                pci_vendor_id,
                pci_device_id,
                temp_c,
                fan_speed_pct,
                power_draw_w,
                power_limit_w,
                core_clock_mhz,
                mem_clock_mhz,
                pcie_current_gen,
                pcie_current_width,
                pcie_max_gen,
                pcie_max_width,
                vbios_version,
                driver_version: driver_version.clone(),
                load_pct,
                vram_used_mb,
                vram_total_mb,
                perf_cap_reason,
            });
        }

        out
    }
}

fn format_throttle_reasons(reasons: ThrottleReasons) -> String {
    if reasons.is_empty() {
        return "None".into();
    }
    let mut labels = Vec::new();
    if reasons.contains(ThrottleReasons::GPU_IDLE) {
        labels.push("Idle");
    }
    if reasons.contains(ThrottleReasons::SW_POWER_CAP)
        || reasons.contains(ThrottleReasons::HW_POWER_BRAKE_SLOWDOWN)
    {
        labels.push("Power");
    }
    if reasons.contains(ThrottleReasons::SW_THERMAL_SLOWDOWN)
        || reasons.contains(ThrottleReasons::HW_THERMAL_SLOWDOWN)
    {
        labels.push("Thermal");
    }
    if reasons.contains(ThrottleReasons::APPLICATIONS_CLOCKS_SETTING) {
        labels.push("AppClocks");
    }
    if reasons.contains(ThrottleReasons::SYNC_BOOST) {
        labels.push("SyncBoost");
    }
    if reasons.contains(ThrottleReasons::DISPLAY_CLOCK_SETTING) {
        labels.push("Display");
    }
    if labels.is_empty() {
        "Active".into()
    } else {
        labels.join(" / ")
    }
}

/// Probe all physical GPUs via DXGI, SetupAPI (`GUID_DEVCLASS_DISPLAY`), WDDM (`gdi32.dll`), and NVML.
pub fn probe_gpus(nvml: Option<&NvmlSession>) -> Result<Vec<GpuProbeRaw>> {
    let factory: IDXGIFactory1 = unsafe {
        CreateDXGIFactory1()
            .map_err(|e| HwError::Platform(format!("CreateDXGIFactory1 failed: {e}")))?
    };

    let setup_devs = probe_display_setupapi();
    let nvml_devs = nvml.map(NvmlSession::query_all).unwrap_or_default();

    let mut gpus = Vec::new();
    let mut enum_idx = 0u32;
    let mut out_idx = 0u32;

    loop {
        let adapter = match unsafe { factory.EnumAdapters1(enum_idx) } {
            Ok(a) => a,
            Err(_) => break,
        };
        enum_idx += 1;

        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(_) => continue,
        };

        let vendor_id = desc.VendorId as u16;
        let device_id = desc.DeviceId as u16;
        let is_software = (desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32)) != 0;
        // Skip Microsoft Basic Render Driver (0x1414:0x008C) and software adapters.
        if is_software || (vendor_id == 0x1414 && device_id == 0x008C) {
            continue;
        }

        let name = from_wide_slice(&desc.Description);
        let dedicated_vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
        let luid = desc.AdapterLuid;

        let mut vram_used_mb = None;
        if let Ok(adapter3) = adapter.cast::<IDXGIAdapter3>() {
            let mut mem_info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            if unsafe {
                adapter3
                    .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem_info)
                    .is_ok()
            } && mem_info.CurrentUsage > 0
            {
                vram_used_mb = Some(mem_info.CurrentUsage / (1024 * 1024));
            }
        }

        let setup_match = setup_devs
            .iter()
            .find(|s| s.vendor_id == vendor_id && s.device_id == device_id);

        let wddm = query_wddm_perf_data(luid);
        let nvml_match = if vendor_id == 0x10DE {
            nvml_devs
                .iter()
                .find(|n| n.pci_device_id == device_id)
                .or_else(|| nvml_devs.first())
        } else {
            None
        };

        let is_integrated = guess_is_integrated(vendor_id, &name, dedicated_vram_mb);

        let mut raw = GpuProbeRaw {
            index: out_idx,
            name,
            vendor_id,
            device_id,
            subsys_id: desc.SubSysId,
            revision: desc.Revision as u8,
            dedicated_vram_mb,
            vram_used_mb,
            luid_low: luid.LowPart,
            luid_high: luid.HighPart,
            is_integrated,
            pcie_current_gen: setup_match.and_then(|s| s.pcie_current_gen),
            pcie_current_width: setup_match.and_then(|s| s.pcie_current_width),
            pcie_max_gen: setup_match.and_then(|s| s.pcie_max_gen),
            pcie_max_width: setup_match.and_then(|s| s.pcie_max_width),
            driver_version: setup_match.and_then(|s| s.driver_version.clone()),
            driver_date: setup_match.and_then(|s| s.driver_date.clone()),
            vbios_version: None,
            temp_c: wddm.as_ref().and_then(|w| w.temp_c),
            fan_speed_pct: None,
            fan_rpm: wddm.as_ref().and_then(|w| w.fan_rpm),
            core_clock_mhz: None,
            mem_clock_mhz: None,
            power_draw_w: None,
            power_limit_w: None,
            load_pct: None,
            perf_cap_reason: None,
        };

        if let Some(nv) = nvml_match {
            if nv.temp_c.is_some() {
                raw.temp_c = nv.temp_c;
            }
            raw.fan_speed_pct = nv.fan_speed_pct;
            raw.power_draw_w = nv.power_draw_w;
            raw.power_limit_w = nv.power_limit_w;
            raw.core_clock_mhz = nv.core_clock_mhz;
            raw.mem_clock_mhz = nv.mem_clock_mhz;
            if nv.pcie_current_gen.is_some() {
                raw.pcie_current_gen = nv.pcie_current_gen;
            }
            if nv.pcie_current_width.is_some() {
                raw.pcie_current_width = nv.pcie_current_width;
            }
            if nv.pcie_max_gen.is_some() {
                raw.pcie_max_gen = nv.pcie_max_gen;
            }
            if nv.pcie_max_width.is_some() {
                raw.pcie_max_width = nv.pcie_max_width;
            }
            raw.vbios_version = nv.vbios_version.clone();
            if nv.driver_version.is_some() {
                raw.driver_version = nv.driver_version.clone();
            }
            raw.load_pct = nv.load_pct;
            if nv.vram_used_mb.is_some() {
                raw.vram_used_mb = nv.vram_used_mb;
            }
            if let Some(total) = nv.vram_total_mb
                && total > raw.dedicated_vram_mb
            {
                raw.dedicated_vram_mb = total;
            }
            raw.perf_cap_reason = nv.perf_cap_reason.clone();
        }

        gpus.push(raw);
        out_idx += 1;
    }

    Ok(gpus)
}

fn guess_is_integrated(vendor_id: u16, name: &str, dedicated_vram_mb: u64) -> bool {
    let lower = name.to_ascii_lowercase();
    match vendor_id {
        0x8086 => {
            // Intel discrete Arc (A3xx/A5xx/A7xx/B5xx) have >= 4 GB dedicated VRAM
            !(lower.contains("arc") && dedicated_vram_mb >= 3500)
        }
        0x1002 => {
            dedicated_vram_mb <= 2048
                && (lower.contains("radeon(tm) graphics")
                    || lower.contains("radeon graphics")
                    || lower.contains("780m")
                    || lower.contains("890m")
                    || lower.contains("680m")
                    || lower.contains("vega"))
        }
        0x10DE => false,
        _ => dedicated_vram_mb <= 1024,
    }
}

/// Public helper to query WDDM temperature (°C) for a given DXGI adapter LUID via `gdi32.dll`.
pub fn query_wddm_temperature_c(luid_low: u32, luid_high: i32) -> Option<f32> {
    query_wddm_perf_data(LUID {
        LowPart: luid_low,
        HighPart: luid_high,
    })
    .and_then(|w| w.temp_c)
}

#[derive(Debug, Clone, Copy)]
struct WddmPerfResult {
    temp_c: Option<f32>,
    fan_rpm: Option<u32>,
}

#[repr(C)]
struct D3dkmtOpenAdapterFromLuid {
    adapter_luid: LUID,
    adapter_handle: u32,
}

#[repr(C)]
struct D3dkmtQueryAdapterInfo {
    adapter_handle: u32,
    info_type: u32,
    private_driver_data: *mut c_void,
    private_driver_data_size: u32,
}

#[repr(C)]
struct D3dkmtCloseAdapter {
    adapter_handle: u32,
}

#[repr(C)]
#[derive(Default)]
struct D3dkmtAdapterPerfData {
    physical_adapter_index: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan_rpm: u32,
    power: u32,
    temperature: u32, // deci-Celsius
    power_state_override: u8,
}

type FnOpenAdapterFromLuid = unsafe extern "system" fn(*mut D3dkmtOpenAdapterFromLuid) -> i32;
type FnQueryAdapterInfo = unsafe extern "system" fn(*const D3dkmtQueryAdapterInfo) -> i32;
type FnCloseAdapter = unsafe extern "system" fn(*const D3dkmtCloseAdapter) -> i32;

struct D3dkmtAdapterGuard<'a> {
    handle: u32,
    close_fn: &'a Symbol<'a, FnCloseAdapter>,
}

impl Drop for D3dkmtAdapterGuard<'_> {
    fn drop(&mut self) {
        if self.handle != 0 {
            let close = D3dkmtCloseAdapter {
                adapter_handle: self.handle,
            };
            unsafe {
                let _ = (self.close_fn)(&close);
            }
        }
    }
}

fn query_wddm_perf_data(luid: LUID) -> Option<WddmPerfResult> {
    const KMTQAITYPE_ADAPTERPERFDATA: u32 = 62;
    unsafe {
        let lib = Library::new("gdi32.dll").ok()?;
        let open_fn: Symbol<'_, FnOpenAdapterFromLuid> =
            lib.get(b"D3DKMTOpenAdapterFromLuid\0").ok()?;
        let query_fn: Symbol<'_, FnQueryAdapterInfo> = lib.get(b"D3DKMTQueryAdapterInfo\0").ok()?;
        let close_fn: Symbol<'_, FnCloseAdapter> = lib.get(b"D3DKMTCloseAdapter\0").ok()?;

        let mut open_args = D3dkmtOpenAdapterFromLuid {
            adapter_luid: luid,
            adapter_handle: 0,
        };
        if open_fn(&mut open_args) != 0 || open_args.adapter_handle == 0 {
            return None;
        }
        let _guard = D3dkmtAdapterGuard {
            handle: open_args.adapter_handle,
            close_fn: &close_fn,
        };

        let mut perf = D3dkmtAdapterPerfData::default();
        let query_args = D3dkmtQueryAdapterInfo {
            adapter_handle: open_args.adapter_handle,
            info_type: KMTQAITYPE_ADAPTERPERFDATA,
            private_driver_data: (&mut perf as *mut D3dkmtAdapterPerfData).cast::<c_void>(),
            private_driver_data_size: size_of::<D3dkmtAdapterPerfData>() as u32,
        };

        if query_fn(&query_args) != 0 {
            return None;
        }

        let temp_c = if perf.temperature > 0 && perf.temperature < 1500 {
            Some(perf.temperature as f32 / 10.0)
        } else {
            None
        };
        let fan_rpm = if perf.fan_rpm > 0 && perf.fan_rpm < 20_000 {
            Some(perf.fan_rpm)
        } else {
            None
        };

        Some(WddmPerfResult { temp_c, fan_rpm })
    }
}

#[derive(Debug, Clone)]
struct DisplaySetupInfo {
    vendor_id: u16,
    device_id: u16,
    pcie_current_gen: Option<u8>,
    pcie_current_width: Option<u8>,
    pcie_max_gen: Option<u8>,
    pcie_max_width: Option<u8>,
    driver_version: Option<String>,
    driver_date: Option<String>,
}

fn probe_display_setupapi() -> Vec<DisplaySetupInfo> {
    let mut out = Vec::new();
    unsafe {
        let Ok(hdev_raw) =
            SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), None, None, DIGCF_PRESENT)
        else {
            return out;
        };
        let Some(hdev) = OwnedDevInfo::new(hdev_raw) else {
            return out;
        };

        let mut idx = 0u32;
        loop {
            let mut dev_info = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(hdev.as_raw(), idx, &mut dev_info).is_err() {
                break;
            }
            idx += 1;

            let hw_ids = read_dev_prop_bytes(hdev.as_raw(), &dev_info, &DEVPKEY_Device_HardwareIds)
                .map(|b| from_wide_multi_sz(&b))
                .unwrap_or_default();

            let Some((vendor_id, device_id)) = hw_ids.iter().find_map(|id| parse_pci_ven_dev(id))
            else {
                continue;
            };

            let pcie_current_gen = read_dev_prop_u32(
                hdev.as_raw(),
                &dev_info,
                &DEVPKEY_PCI_DEVICE_CURRENT_LINK_SPEED,
            )
            .filter(|&v| v > 0 && v <= 8)
            .map(|v| v as u8);
            let pcie_current_width = read_dev_prop_u32(
                hdev.as_raw(),
                &dev_info,
                &DEVPKEY_PCI_DEVICE_CURRENT_LINK_WIDTH,
            )
            .filter(|&v| v > 0 && v <= 32)
            .map(|v| v as u8);
            let pcie_max_gen =
                read_dev_prop_u32(hdev.as_raw(), &dev_info, &DEVPKEY_PCI_DEVICE_MAX_LINK_SPEED)
                    .filter(|&v| v > 0 && v <= 8)
                    .map(|v| v as u8);
            let pcie_max_width =
                read_dev_prop_u32(hdev.as_raw(), &dev_info, &DEVPKEY_PCI_DEVICE_MAX_LINK_WIDTH)
                    .filter(|&v| v > 0 && v <= 32)
                    .map(|v| v as u8);

            let driver_version =
                read_dev_prop_bytes(hdev.as_raw(), &dev_info, &DEVPKEY_Device_DriverVersion)
                    .map(|b| from_wide_bytes(&b))
                    .filter(|s| !s.is_empty());

            let driver_date =
                read_dev_prop_bytes(hdev.as_raw(), &dev_info, &DEVPKEY_Device_DriverDate)
                    .and_then(|b| format_filetime_ymd(&b));

            out.push(DisplaySetupInfo {
                vendor_id,
                device_id,
                pcie_current_gen,
                pcie_current_width,
                pcie_max_gen,
                pcie_max_width,
                driver_version,
                driver_date,
            });
        }
    }
    out
}

fn read_dev_prop_bytes(
    hdev: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    dev_info: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<Vec<u8>> {
    unsafe {
        let mut prop_type = DEVPROPTYPE::default();
        let mut req_size: u32 = 0;
        let _ = SetupDiGetDevicePropertyW(
            hdev,
            dev_info,
            key,
            &mut prop_type,
            None,
            Some(&mut req_size),
            0,
        );
        if req_size == 0 {
            return None;
        }
        let mut buf = vec![0u8; req_size as usize];
        if SetupDiGetDevicePropertyW(
            hdev,
            dev_info,
            key,
            &mut prop_type,
            Some(&mut buf),
            Some(&mut req_size),
            0,
        )
        .is_ok()
        {
            buf.truncate(req_size as usize);
            Some(buf)
        } else {
            None
        }
    }
}

fn read_dev_prop_u32(
    hdev: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    dev_info: &SP_DEVINFO_DATA,
    key: &DEVPROPKEY,
) -> Option<u32> {
    let bytes = read_dev_prop_bytes(hdev, dev_info, key)?;
    if bytes.len() >= 4 {
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    } else {
        None
    }
}

fn parse_pci_ven_dev(hw_id: &str) -> Option<(u16, u16)> {
    let upper = hw_id.to_ascii_uppercase();
    let ven_pos = upper.find("VEN_")?;
    let dev_pos = upper.find("DEV_")?;
    let ven_hex = upper.get(ven_pos + 4..ven_pos + 8)?;
    let dev_hex = upper.get(dev_pos + 4..dev_pos + 8)?;
    let ven = u16::from_str_radix(ven_hex, 16).ok()?;
    let dev = u16::from_str_radix(dev_hex, 16).ok()?;
    Some((ven, dev))
}

fn format_filetime_ymd(bytes: &[u8]) -> Option<String> {
    if bytes.len() < size_of::<FILETIME>() {
        return None;
    }
    let low = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let high = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let ticks = ((high as u64) << 32) | (low as u64);
    if ticks == 0 {
        return None;
    }
    // Windows FILETIME: 100-ns intervals since 1601-01-01; Unix epoch is 11644473600 seconds later.
    const SECS_1601_TO_1970: u64 = 11_644_473_600;
    let unix_secs = (ticks / 10_000_000).checked_sub(SECS_1601_TO_1970)?;
    let days = (unix_secs / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01 -> (Y, M, D)).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}
