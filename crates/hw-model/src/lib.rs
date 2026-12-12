#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HwError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Platform probe error: {0}")]
    Platform(String),

    #[error("Privilege required: {0}")]
    ElevationRequired(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Decode error: {0}")]
    Decode(String),

    #[error("Benchmark cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, HwError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormFactor {
    Desktop,
    Laptop,
    Workstation,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivilegeLevel {
    StandardUser,
    ElevatedAdmin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthSeverity {
    Optimal,
    Info,
    Caution,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreKind {
    Performance,
    Efficiency,
    LowPowerEfficiency,
    Standard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreTelemetry {
    pub index: u32,
    pub kind: CoreKind,
    pub clock_mhz: f32,
    pub usage_pct: f32,
    pub has_vcache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheLevelInfo {
    pub level: u8,
    pub kind: String, // "Data", "Instruction", "Unified"
    pub instance_count: u32,
    pub size_kb: u32,
    pub total_kb: u32,
    pub associativity: Option<u8>,
    pub line_size_bytes: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub vendor: String,
    pub brand: String,
    pub codename: String,
    pub architecture: String,
    pub socket: String,
    pub process_nm: String,
    pub tdp_watts: Option<u32>,
    pub family: u16,
    pub model: u16,
    pub stepping: u8,
    pub physical_cores: u32,
    pub logical_threads: u32,
    pub p_cores: u32,
    pub e_cores: u32,
    pub lp_e_cores: u32,
    pub has_vcache: bool,
    pub base_clock_mhz: f32,
    pub boost_clock_mhz: f32,
    pub live_clock_mhz: f32,
    pub usage_pct: f32,
    pub temp_c: Option<f32>,
    pub package_power_w: Option<f32>,
    pub microcode: Option<String>,
    pub isa_flags: Vec<String>,
    pub caches: Vec<CacheLevelInfo>,
    pub cores: Vec<CoreTelemetry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub model: String,
    pub version: String,
    pub system_manufacturer: String,
    pub system_product: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub uefi_boot: bool,
    pub secure_boot: Option<bool>,
    pub tpm_present: Option<bool>,
    pub mdm_enrolled: bool,
    pub mdm_provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySlotInfo {
    pub slot_index: u32,
    pub locator: String,
    pub bank_locator: String,
    pub populated: bool,
    pub size_mb: u64,
    pub mem_type: String, // "DDR5", "DDR4", "LPDDR5X", etc.
    pub form_factor: String,
    pub rated_mts: u32,
    pub configured_mts: u32,
    pub voltage_mv: Option<u16>,
    pub manufacturer: String,
    pub part_number: String,
    pub serial_number: String,
    pub ranks: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryTopology {
    pub total_mb: u64,
    pub used_mb: u64,
    pub mem_type: String,
    pub total_slots: u32,
    pub populated_slots: u32,
    pub active_channels: u32,
    pub channel_label: String, // "Dual Channel", "Single Channel", "Quad Channel"
    pub configured_mts: u32,
    pub rated_max_mts: u32,
    pub dram_freq_mhz: f32,
    pub xmp_expo_active: bool,
    pub slots: Vec<MemorySlotInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub index: u32,
    pub name: String,
    pub vendor: String, // "NVIDIA", "AMD", "Intel", "Unknown"
    pub vendor_id: u16,
    pub device_id: u16,
    pub subsys_id: u32,
    pub subvendor: String,
    pub revision: u8,
    pub codename: String,
    pub architecture: String,
    pub process_nm: String,
    pub shaders: Option<u32>,
    pub tmus: Option<u32>,
    pub rops: Option<u32>,
    pub expected_rops: Option<u32>,
    pub vram_total_mb: u64,
    pub vram_used_mb: Option<u64>,
    pub vram_type: String,
    pub bus_width_bits: Option<u32>,
    pub bandwidth_gbps: Option<f32>,
    pub pcie_max_gen: Option<u8>,
    pub pcie_max_width: Option<u8>,
    pub pcie_current_gen: Option<u8>,
    pub pcie_current_width: Option<u8>,
    pub rebar_enabled: Option<bool>,
    pub vbios_version: Option<String>,
    pub driver_version: String,
    pub driver_date: Option<String>,
    pub directx_level: String,
    pub temp_c: Option<f32>,
    pub hotspot_temp_c: Option<f32>,
    pub mem_temp_c: Option<f32>,
    pub core_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub power_draw_w: Option<f32>,
    pub power_limit_w: Option<f32>,
    pub fan_speed_pct: Option<u32>,
    pub fan_rpm: Option<u32>,
    pub load_pct: Option<f32>,
    pub perf_cap_reason: Option<String>,
    pub is_integrated: bool,
    pub fake_gpu_suspected: bool,
    pub fake_gpu_reason: Option<String>,
    pub apis: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartAccess {
    Full,
    BasicOnly,
    ElevationRequired,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAttributeRow {
    pub id_hex: String,
    pub name: String,
    pub human_value: String,
    pub raw_hex: String,
    pub current: Option<u8>,
    pub worst: Option<u8>,
    pub threshold: Option<u8>,
    pub severity: HealthSeverity,
    pub assessment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageDriveInfo {
    pub disk_index: u32,
    pub model: String,
    pub firmware: String,
    pub serial_number: String,
    pub interface: String,  // "NVMe", "SATA", "USB", "RAID"
    pub media_kind: String, // "SSD", "HDD"
    pub capacity_bytes: u64,
    pub drive_letters: Vec<String>,
    pub trim_enabled: Option<bool>,
    pub pcie_current_gen: Option<u8>,
    pub pcie_current_width: Option<u8>,
    pub pcie_max_gen: Option<u8>,
    pub pcie_max_width: Option<u8>,
    pub transfer_mode_label: String,
    pub smart_access: SmartAccess,
    pub health_pct: Option<u8>,
    pub health_status: HealthSeverity,
    pub temp_c: Option<f32>,
    pub critical_warning_bits: u8,
    pub available_spare_pct: Option<u8>,
    pub available_spare_threshold_pct: Option<u8>,
    pub total_reads_gb: Option<f64>,
    pub total_writes_gb: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub media_errors: Option<u64>,
    pub warning_temp_minutes: Option<u32>,
    pub attributes: Vec<SmartAttributeRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub present: bool,
    pub name: String,
    pub manufacturer: String,
    pub serial_number: String,
    pub chemistry: String,
    pub design_capacity_mwh: u32,
    pub full_charge_capacity_mwh: u32,
    pub current_capacity_mwh: u32,
    pub charge_pct: f32,
    pub health_pct: f32,
    pub wear_pct: f32,
    pub grade: String, // "A+", "A", "B", "C", "D", "F"
    pub cycle_count: Option<u32>,
    pub voltage_mv: Option<u32>,
    pub power_rate_w: Option<f32>, // positive charging, negative discharging
    pub charging: bool,
    pub on_ac: bool,
    pub estimated_minutes: Option<u32>,
    pub power_plan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub build: String,
    pub hostname: String,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub app_version: String,
    pub captured_at_utc: String,
    pub privilege: PrivilegeLevel,
    pub form_factor: FormFactor,
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub motherboard: MotherboardInfo,
    pub memory: MemoryTopology,
    pub gpus: Vec<GpuInfo>,
    pub drives: Vec<StorageDriveInfo>,
    pub battery: BatteryInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveTelemetrySample {
    pub timestamp_ms: u64,
    pub cpu_clock_mhz: f32,
    pub cpu_usage_pct: f32,
    pub cpu_temp_c: Option<f32>,
    pub core_clocks_mhz: Vec<f32>,
    pub core_usages_pct: Vec<f32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub gpu_temp_c: Option<f32>,
    pub gpu_hotspot_c: Option<f32>,
    pub gpu_clock_mhz: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_fan_pct: Option<u32>,
    pub gpu_load_pct: Option<f32>,
    pub gpu_vram_used_mb: Option<u64>,
    pub primary_ssd_temp_c: Option<f32>,
    pub battery_power_w: Option<f32>,
    pub battery_charge_pct: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorFinding {
    pub code: String,
    pub title: String,
    pub category: String, // "CPU", "Memory", "GPU", "Storage", "Battery", "Thermal", "Security"
    pub severity: HealthSeverity,
    pub detail: String,
    pub fix_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthScoreBreakdown {
    pub overall: u8,
    pub storage: u8,
    pub memory_pcie: u8,
    pub thermals: u8,
    pub battery: u8,
    pub security_firmware: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuyerVerdict {
    Buy,
    Negotiate,
    WalkAway,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub health: HealthScoreBreakdown,
    pub verdict: BuyerVerdict,
    pub verdict_summary: String,
    pub passed_checks: u32,
    pub total_checks: u32,
    pub findings: Vec<DoctorFinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiskBenchPreset {
    Quick,
    Standard,
    NvmePeak,
    RealWorld,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBenchRow {
    pub label: String,       // "SEQ1M Q8T1"
    pub description: String, // "Sequential Peak — Large File Transfers"
    pub block_kb: u32,
    pub queue_depth: u32,
    pub threads: u32,
    pub random: bool,
    pub read_mb_s: f64,
    pub write_mb_s: f64,
    pub read_iops: f64,
    pub write_iops: f64,
    pub read_avg_us: f64,
    pub write_avg_us: f64,
    pub read_p99_us: f64,
    pub write_p99_us: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskWearEstimate {
    pub preset: DiskBenchPreset,
    pub test_size_mib: u32,
    pub passes: u32,
    pub estimated_write_gb: f64,
    pub pct_of_600tbw: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBenchResult {
    pub target_path: String,
    pub drive_model: String,
    pub preset: DiskBenchPreset,
    pub test_size_mib: u32,
    pub passes: u32,
    pub start_temp_c: Option<f32>,
    pub peak_temp_c: Option<f32>,
    pub thermal_warning: bool,
    pub total_written_gb: f64,
    pub rows: Vec<DiskBenchRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuBenchReference {
    pub name: String,
    pub cores_label: String,
    pub single_core: u32,
    pub multi_core: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuBenchResult {
    pub cpu_name: String,
    pub threads_used: u32,
    pub single_core_score: u32,
    pub multi_core_score: u32,
    pub mp_ratio: f32,
    pub integer_st: u32,
    pub crypto_st: u32,
    pub fp_matrix_st: u32,
    pub cache_mem_st: u32,
    pub elapsed_secs: f32,
    pub peak_temp_c: Option<f32>,
    pub references: Vec<CpuBenchReference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassportTheme {
    Obsidian,
    Cyber,
    LabLight,
    Receipt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassportAspect {
    Landscape, // 1200x630
    Portrait,  // 1080x1350
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassportOptions {
    pub theme: PassportTheme,
    pub aspect: PassportAspect,
    pub hide_serials: bool,
    pub include_benchmarks: bool,
    pub custom_title: Option<String>,
}

impl Default for PassportOptions {
    fn default() -> Self {
        Self {
            theme: PassportTheme::Obsidian,
            aspect: PassportAspect::Landscape,
            hide_serials: true,
            include_benchmarks: true,
            custom_title: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassportPayload {
    pub schema_version: String,
    pub app_version: String,
    pub generated_at_utc: String,
    pub custom_title: Option<String>,
    pub snapshot: SystemSnapshot,
    pub doctor: DoctorReport,
    pub cpu_bench: Option<CpuBenchResult>,
    pub disk_bench: Option<DiskBenchResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedPassport {
    pub payload: PassportPayload,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassportVerifyResult {
    pub valid: bool,
    pub expected_sha256: String,
    pub computed_sha256: String,
    pub summary: String,
    pub payload: Option<PassportPayload>,
}

/// Safe, cross-platform hardware backend abstraction so `hw-doctor`, `hw-bench`, `hw-card`,
/// `apps/cli`, and tests can run deterministically on real Windows hardware OR mock snapshots.
pub trait HardwareBackend: Send + Sync {
    fn snapshot(&self) -> Result<SystemSnapshot>;
    fn sample_live(&self) -> Result<LiveTelemetrySample>;
}

/// Deterministic rich mock snapshot for unit tests, CI, and UI previewing.
pub fn mock_snapshot() -> SystemSnapshot {
    SystemSnapshot {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        captured_at_utc: "2026-12-13T00:00:00Z".to_string(),
        privilege: PrivilegeLevel::StandardUser,
        form_factor: FormFactor::Laptop,
        os: OsInfo {
            name: "Windows 11 Pro".into(),
            version: "24H2".into(),
            build: "26100".into(),
            hostname: "RUSTZ-LAB".into(),
            uptime_secs: 14_420,
        },
        cpu: CpuInfo {
            vendor: "AuthenticAMD".into(),
            brand: "AMD Ryzen 7 7800X3D 8-Core Processor".into(),
            codename: "Raphael".into(),
            architecture: "Zen 4".into(),
            socket: "AM5".into(),
            process_nm: "5 nm TSMC".into(),
            tdp_watts: Some(120),
            family: 25,
            model: 97,
            stepping: 2,
            physical_cores: 8,
            logical_threads: 16,
            p_cores: 8,
            e_cores: 0,
            lp_e_cores: 0,
            has_vcache: true,
            base_clock_mhz: 4200.0,
            boost_clock_mhz: 5050.0,
            live_clock_mhz: 4860.0,
            usage_pct: 14.5,
            temp_c: Some(46.0),
            package_power_w: Some(34.2),
            microcode: Some("0xA601206".into()),
            isa_flags: vec![
                "SSE4.2".into(),
                "AVX".into(),
                "AVX2".into(),
                "AVX-512".into(),
                "FMA3".into(),
                "AES-NI".into(),
                "SHA".into(),
                "BMI2".into(),
                "AMD-V".into(),
            ],
            caches: vec![
                CacheLevelInfo {
                    level: 1,
                    kind: "Data".into(),
                    instance_count: 8,
                    size_kb: 32,
                    total_kb: 256,
                    associativity: Some(8),
                    line_size_bytes: 64,
                },
                CacheLevelInfo {
                    level: 1,
                    kind: "Instruction".into(),
                    instance_count: 8,
                    size_kb: 32,
                    total_kb: 256,
                    associativity: Some(8),
                    line_size_bytes: 64,
                },
                CacheLevelInfo {
                    level: 2,
                    kind: "Unified".into(),
                    instance_count: 8,
                    size_kb: 1024,
                    total_kb: 8192,
                    associativity: Some(8),
                    line_size_bytes: 64,
                },
                CacheLevelInfo {
                    level: 3,
                    kind: "Unified".into(),
                    instance_count: 1,
                    size_kb: 98_304,
                    total_kb: 98_304,
                    associativity: Some(16),
                    line_size_bytes: 64,
                },
            ],
            cores: (0..8)
                .map(|i| CoreTelemetry {
                    index: i,
                    kind: CoreKind::Performance,
                    clock_mhz: 4720.0 + (i as f32 * 35.0),
                    usage_pct: 8.0 + (i as f32 * 3.0),
                    has_vcache: true,
                })
                .collect(),
        },
        motherboard: MotherboardInfo {
            manufacturer: "ASUSTeK COMPUTER INC.".into(),
            model: "ROG STRIX B650E-F GAMING WIFI".into(),
            version: "Rev 1.xx".into(),
            system_manufacturer: "ASUS".into(),
            system_product: "Custom Build".into(),
            bios_vendor: "American Megatrends Inc.".into(),
            bios_version: "2613".into(),
            bios_date: "04/12/2025".into(),
            uefi_boot: true,
            secure_boot: Some(true),
            tpm_present: Some(true),
            mdm_enrolled: false,
            mdm_provider: None,
        },
        memory: MemoryTopology {
            total_mb: 32_768,
            used_mb: 12_480,
            mem_type: "DDR5".into(),
            total_slots: 4,
            populated_slots: 2,
            active_channels: 2,
            channel_label: "Dual Channel".into(),
            configured_mts: 6000,
            rated_max_mts: 6000,
            dram_freq_mhz: 3000.0,
            xmp_expo_active: true,
            slots: vec![
                MemorySlotInfo {
                    slot_index: 0,
                    locator: "DIMM_A1".into(),
                    bank_locator: "P0 CHANNEL A".into(),
                    populated: false,
                    size_mb: 0,
                    mem_type: "DDR5".into(),
                    form_factor: "DIMM".into(),
                    rated_mts: 0,
                    configured_mts: 0,
                    voltage_mv: None,
                    manufacturer: String::new(),
                    part_number: String::new(),
                    serial_number: String::new(),
                    ranks: None,
                },
                MemorySlotInfo {
                    slot_index: 1,
                    locator: "DIMM_A2".into(),
                    bank_locator: "P0 CHANNEL A".into(),
                    populated: true,
                    size_mb: 16_384,
                    mem_type: "DDR5".into(),
                    form_factor: "DIMM".into(),
                    rated_mts: 6000,
                    configured_mts: 6000,
                    voltage_mv: Some(1350),
                    manufacturer: "SK Hynix".into(),
                    part_number: "F5-6000J3038F16G".into(),
                    serial_number: "00001234".into(),
                    ranks: Some(1),
                },
                MemorySlotInfo {
                    slot_index: 2,
                    locator: "DIMM_B1".into(),
                    bank_locator: "P0 CHANNEL B".into(),
                    populated: false,
                    size_mb: 0,
                    mem_type: "DDR5".into(),
                    form_factor: "DIMM".into(),
                    rated_mts: 0,
                    configured_mts: 0,
                    voltage_mv: None,
                    manufacturer: String::new(),
                    part_number: String::new(),
                    serial_number: String::new(),
                    ranks: None,
                },
                MemorySlotInfo {
                    slot_index: 3,
                    locator: "DIMM_B2".into(),
                    bank_locator: "P0 CHANNEL B".into(),
                    populated: true,
                    size_mb: 16_384,
                    mem_type: "DDR5".into(),
                    form_factor: "DIMM".into(),
                    rated_mts: 6000,
                    configured_mts: 6000,
                    voltage_mv: Some(1350),
                    manufacturer: "SK Hynix".into(),
                    part_number: "F5-6000J3038F16G".into(),
                    serial_number: "00001235".into(),
                    ranks: Some(1),
                },
            ],
        },
        gpus: vec![GpuInfo {
            index: 0,
            name: "NVIDIA GeForce RTX 4080 SUPER".into(),
            vendor: "NVIDIA".into(),
            vendor_id: 0x10DE,
            device_id: 0x2702,
            subsys_id: 0x1043_893B,
            subvendor: "ASUS".into(),
            revision: 0xA1,
            codename: "AD103".into(),
            architecture: "Ada Lovelace".into(),
            process_nm: "4 nm TSMC".into(),
            shaders: Some(10_240),
            tmus: Some(320),
            rops: Some(112),
            expected_rops: Some(112),
            vram_total_mb: 16_384,
            vram_used_mb: Some(2_840),
            vram_type: "GDDR6X".into(),
            bus_width_bits: Some(256),
            bandwidth_gbps: Some(736.3),
            pcie_max_gen: Some(4),
            pcie_max_width: Some(16),
            pcie_current_gen: Some(4),
            pcie_current_width: Some(16),
            rebar_enabled: Some(true),
            vbios_version: Some("95.03.45.00.80".into()),
            driver_version: "576.28".into(),
            driver_date: Some("2026-04-02".into()),
            directx_level: "DirectX 12 (12_2)".into(),
            temp_c: Some(41.0),
            hotspot_temp_c: Some(52.0),
            mem_temp_c: Some(48.0),
            core_clock_mhz: Some(2550),
            mem_clock_mhz: Some(1438),
            power_draw_w: Some(22.5),
            power_limit_w: Some(320.0),
            fan_speed_pct: Some(30),
            fan_rpm: Some(1100),
            load_pct: Some(6.0),
            perf_cap_reason: Some("Idle".into()),
            is_integrated: false,
            fake_gpu_suspected: false,
            fake_gpu_reason: None,
            apis: vec![
                "DirectX 12".into(),
                "Vulkan 1.3".into(),
                "CUDA".into(),
                "OpenCL".into(),
                "Ray Tracing".into(),
            ],
        }],
        drives: vec![StorageDriveInfo {
            disk_index: 0,
            model: "Samsung SSD 990 PRO 2TB".into(),
            firmware: "4B2QJXD7".into(),
            serial_number: "S73WNJ0W123456".into(),
            interface: "NVMe".into(),
            media_kind: "SSD".into(),
            capacity_bytes: 2_000_398_934_016,
            drive_letters: vec!["C:".into()],
            trim_enabled: Some(true),
            pcie_current_gen: Some(4),
            pcie_current_width: Some(4),
            pcie_max_gen: Some(4),
            pcie_max_width: Some(4),
            transfer_mode_label: "PCIe 4.0 x4 | Max 4.0 x4".into(),
            smart_access: SmartAccess::Full,
            health_pct: Some(98),
            health_status: HealthSeverity::Optimal,
            temp_c: Some(38.0),
            critical_warning_bits: 0,
            available_spare_pct: Some(100),
            available_spare_threshold_pct: Some(10),
            total_reads_gb: Some(14_250.0),
            total_writes_gb: Some(18_420.0),
            power_on_hours: Some(1_428),
            power_cycles: Some(312),
            unsafe_shutdowns: Some(4),
            media_errors: Some(0),
            warning_temp_minutes: Some(0),
            attributes: vec![
                SmartAttributeRow {
                    id_hex: "0x00".into(),
                    name: "Critical Warning".into(),
                    human_value: "None".into(),
                    raw_hex: "0x00".into(),
                    current: None,
                    worst: None,
                    threshold: None,
                    severity: HealthSeverity::Optimal,
                    assessment: "No critical controller or media warnings".into(),
                },
                SmartAttributeRow {
                    id_hex: "0x03".into(),
                    name: "Available Spare".into(),
                    human_value: "100%".into(),
                    raw_hex: "0x64".into(),
                    current: Some(100),
                    worst: None,
                    threshold: Some(10),
                    severity: HealthSeverity::Optimal,
                    assessment: "100% spare flash blocks intact".into(),
                },
                SmartAttributeRow {
                    id_hex: "0x05".into(),
                    name: "Percentage Used".into(),
                    human_value: "2% (98% Health)".into(),
                    raw_hex: "0x02".into(),
                    current: Some(98),
                    worst: None,
                    threshold: None,
                    severity: HealthSeverity::Optimal,
                    assessment: "Minimal flash wear remaining endurance high".into(),
                },
            ],
        }],
        battery: BatteryInfo {
            present: true,
            name: "L22M4PF0".into(),
            manufacturer: "SMP".into(),
            serial_number: "BAT-9921".into(),
            chemistry: "LiP".into(),
            design_capacity_mwh: 80_000,
            full_charge_capacity_mwh: 72_800,
            current_capacity_mwh: 64_100,
            charge_pct: 88.0,
            health_pct: 91.0,
            wear_pct: 9.0,
            grade: "A".into(),
            cycle_count: Some(94),
            voltage_mv: Some(15_620),
            power_rate_w: Some(-11.4),
            charging: false,
            on_ac: false,
            estimated_minutes: Some(337),
            power_plan: "Balanced".into(),
        },
    }
}

/// Sanitize a CPU brand string by stripping `(R)`, `(TM)`, standalone `CPU`, and `@ ...` frequency suffixes.
pub fn sanitize_cpu_brand(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let without_at = trimmed.split('@').next().unwrap_or(trimmed);
    let cleaned = without_at
        .replace("(R)", "")
        .replace("(r)", "")
        .replace("(TM)", "")
        .replace("(tm)", "");
    cleaned
        .split_whitespace()
        .filter(|tok| !tok.eq_ignore_ascii_case("cpu"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Mask sensitive identifiers (hostname, drive/RAM/battery serials) for safe public sharing.
pub fn redact_snapshot(mut snap: SystemSnapshot) -> SystemSnapshot {
    snap.os.hostname = "REDACTED".into();
    for slot in &mut snap.memory.slots {
        if !slot.serial_number.is_empty() {
            slot.serial_number = "••••••••".into();
        }
    }
    for drive in &mut snap.drives {
        if !drive.serial_number.is_empty() {
            drive.serial_number = "••••••••".into();
        }
    }
    if !snap.battery.serial_number.is_empty() {
        snap.battery.serial_number = "••••••••".into();
    }
    snap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_cpu_brand_strips_trademarks_cpu_token_and_at_suffix() {
        assert_eq!(
            sanitize_cpu_brand("13th Gen Intel(R) Core(TM) i7-13650HX"),
            "13th Gen Intel Core i7-13650HX"
        );
        assert_eq!(
            sanitize_cpu_brand("Intel(R) Core(TM) i7-10750H CPU @ 2.60GHz"),
            "Intel Core i7-10750H"
        );
        assert_eq!(
            sanitize_cpu_brand("AMD Ryzen 7 7800X3D 8-Core Processor"),
            "AMD Ryzen 7 7800X3D 8-Core Processor"
        );
    }
}
