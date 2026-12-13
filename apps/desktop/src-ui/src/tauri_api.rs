use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

// ---------------------------------------------------------------------------
// Tauri 2 IPC Bridge (Zero-JS / #![forbid(unsafe_code)])
// ---------------------------------------------------------------------------

fn js_err_to_string(err: JsValue) -> String {
    if let Some(s) = err.as_string() {
        return s;
    }
    if let Ok(msg) = js_sys::Reflect::get(&err, &JsValue::from_str("message"))
        && let Some(s) = msg.as_string()
    {
        return s;
    }
    format!("{err:?}")
}

fn resolve_invoke_fn() -> Result<(JsValue, js_sys::Function), String> {
    let window = web_sys::window().ok_or_else(|| "No browser window available".to_string())?;
    let win_val: JsValue = window.into();

    // 1. Tauri 2 public global bridge: window.__TAURI__.core.invoke
    if let Ok(tauri) = js_sys::Reflect::get(&win_val, &JsValue::from_str("__TAURI__"))
        && !tauri.is_undefined()
        && !tauri.is_null()
        && let Ok(core) = js_sys::Reflect::get(&tauri, &JsValue::from_str("core"))
        && !core.is_undefined()
        && !core.is_null()
        && let Ok(func) = js_sys::Reflect::get(&core, &JsValue::from_str("invoke"))
        && let Ok(f) = func.dyn_into::<js_sys::Function>()
    {
        return Ok((core, f));
    }

    // 2. Tauri 2 internal bridge: window.__TAURI_INTERNALS__.invoke
    if let Ok(internals) = js_sys::Reflect::get(&win_val, &JsValue::from_str("__TAURI_INTERNALS__"))
        && !internals.is_undefined()
        && !internals.is_null()
        && let Ok(func) = js_sys::Reflect::get(&internals, &JsValue::from_str("invoke"))
        && let Ok(f) = func.dyn_into::<js_sys::Function>()
    {
        return Ok((internals, f));
    }

    Err("Tauri 2 IPC bridge unavailable (running outside desktop host)".to_string())
}

pub async fn tauri_invoke<T: DeserializeOwned, A: Serialize>(
    cmd: &str,
    args: &A,
) -> Result<T, String> {
    let (this_obj, func) = resolve_invoke_fn()?;
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let js_args = args.serialize(&serializer).map_err(|e| e.to_string())?;
    let promise_val = func
        .call2(&this_obj, &JsValue::from_str(cmd), &js_args)
        .map_err(js_err_to_string)?;
    let promise = js_sys::Promise::from(promise_val);
    let resolved = JsFuture::from(promise).await.map_err(js_err_to_string)?;
    serde_wasm_bindgen::from_value(resolved).map_err(|e| format!("Decode error for {cmd}: {e}"))
}

pub async fn tauri_invoke_unit<A: Serialize>(cmd: &str, args: &A) -> Result<(), String> {
    let (this_obj, func) = resolve_invoke_fn()?;
    let serializer = serde_wasm_bindgen::Serializer::json_compatible();
    let js_args = args.serialize(&serializer).map_err(|e| e.to_string())?;
    let promise_val = func
        .call2(&this_obj, &JsValue::from_str(cmd), &js_args)
        .map_err(js_err_to_string)?;
    let promise = js_sys::Promise::from(promise_val);
    JsFuture::from(promise).await.map_err(js_err_to_string)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Mirrored Hardware Data Models (1:1 with crates/hw-model/src/lib.rs)
// ---------------------------------------------------------------------------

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoreTelemetry {
    pub index: u32,
    pub kind: CoreKind,
    pub clock_mhz: f32,
    pub usage_pct: f32,
    pub has_vcache: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheLevelInfo {
    pub level: u8,
    pub kind: String,
    pub instance_count: u32,
    pub size_kb: u32,
    pub total_kb: u32,
    pub associativity: Option<u8>,
    pub line_size_bytes: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySlotInfo {
    pub slot_index: u32,
    pub locator: String,
    pub bank_locator: String,
    pub populated: bool,
    pub size_mb: u64,
    pub mem_type: String,
    pub form_factor: String,
    pub rated_mts: u32,
    pub configured_mts: u32,
    pub voltage_mv: Option<u16>,
    pub manufacturer: String,
    pub part_number: String,
    pub serial_number: String,
    pub ranks: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryTopology {
    pub total_mb: u64,
    pub used_mb: u64,
    pub mem_type: String,
    pub total_slots: u32,
    pub populated_slots: u32,
    pub active_channels: u32,
    pub channel_label: String,
    pub configured_mts: u32,
    pub rated_max_mts: u32,
    pub dram_freq_mhz: f32,
    pub xmp_expo_active: bool,
    pub slots: Vec<MemorySlotInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub index: u32,
    pub name: String,
    pub vendor: String,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageDriveInfo {
    pub disk_index: u32,
    pub model: String,
    pub firmware: String,
    pub serial_number: String,
    pub interface: String,
    pub media_kind: String,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    pub grade: String,
    pub cycle_count: Option<u32>,
    pub voltage_mv: Option<u32>,
    pub power_rate_w: Option<f32>,
    pub charging: bool,
    pub on_ac: bool,
    pub estimated_minutes: Option<u32>,
    pub power_plan: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub build: String,
    pub hostname: String,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoctorFinding {
    pub code: String,
    pub title: String,
    pub category: String,
    pub severity: HealthSeverity,
    pub detail: String,
    pub fix_hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

impl DiskBenchPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick => "Quick 256MiB",
            Self::Standard => "Standard 1GiB",
            Self::NvmePeak => "NVMe Peak",
            Self::RealWorld => "Real World",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Quick => "Low wear · fast check",
            Self::Standard => "Balanced 1 GiB · 3 passes",
            Self::NvmePeak => "Max queue depth · Gen4/5",
            Self::RealWorld => "QD1 app & game loads",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskBenchRow {
    pub label: String,
    pub description: String,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiskWearEstimate {
    pub preset: DiskBenchPreset,
    pub test_size_mib: u32,
    pub passes: u32,
    pub estimated_write_gb: f64,
    pub pct_of_600tbw: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuBenchReference {
    pub name: String,
    pub cores_label: String,
    pub single_core: u32,
    pub multi_core: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

impl PassportTheme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian",
            Self::Cyber => "Cyber",
            Self::LabLight => "Lab Light",
            Self::Receipt => "Marketplace Receipt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassportAspect {
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassportPreview {
    pub svg: String,
    pub sha256_hex: String,
    pub markdown: String,
}

// ---------------------------------------------------------------------------
// Rust-Z Tauri Backend Commands
// ---------------------------------------------------------------------------

pub async fn get_snapshot() -> Result<SystemSnapshot, String> {
    tauri_invoke("cmd_get_snapshot", &serde_json::json!({})).await
}

pub async fn get_doctor_report() -> Result<DoctorReport, String> {
    tauri_invoke("cmd_get_doctor_report", &serde_json::json!({})).await
}

pub async fn sample_live() -> Result<LiveTelemetrySample, String> {
    tauri_invoke("cmd_sample_live", &serde_json::json!({})).await
}

pub async fn estimate_disk_wear(preset: DiskBenchPreset) -> Result<DiskWearEstimate, String> {
    tauri_invoke(
        "cmd_estimate_disk_wear",
        &serde_json::json!({ "preset": preset }),
    )
    .await
}

pub async fn run_disk_bench(
    target_path: String,
    preset: DiskBenchPreset,
) -> Result<DiskBenchResult, String> {
    tauri_invoke(
        "cmd_run_disk_bench",
        &serde_json::json!({
            "targetPath": target_path,
            "preset": preset,
        }),
    )
    .await
}

pub async fn cancel_disk_bench() -> Result<(), String> {
    tauri_invoke_unit("cmd_cancel_disk_bench", &serde_json::json!({})).await
}

pub async fn run_cpu_bench() -> Result<CpuBenchResult, String> {
    tauri_invoke("cmd_run_cpu_bench", &serde_json::json!({})).await
}

pub async fn render_passport_svg(
    options: PassportOptions,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
) -> Result<PassportPreview, String> {
    tauri_invoke(
        "cmd_render_passport_svg",
        &serde_json::json!({
            "options": options,
            "cpuBench": cpu_bench,
            "diskBench": disk_bench,
        }),
    )
    .await
}

pub async fn export_passport(
    options: PassportOptions,
    format: String,
    output_path: Option<String>,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
) -> Result<String, String> {
    tauri_invoke(
        "cmd_export_passport",
        &serde_json::json!({
            "options": options,
            "format": format,
            "outputPath": output_path,
            "cpuBench": cpu_bench,
            "diskBench": disk_bench,
        }),
    )
    .await
}

pub async fn elevate_admin() -> Result<(), String> {
    tauri_invoke_unit("cmd_elevate_admin", &serde_json::json!({})).await
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BenchProgress {
    pub running: bool,
    pub kind: String,
    pub pct: f32,
    pub stage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryBenchResult {
    pub block_mb: usize,
    pub threads_used: usize,
    pub read_gb_s: f64,
    pub write_gb_s: f64,
    pub copy_gb_s: f64,
    pub latency_ns: f64,
    pub integrity_errors: u64,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StressStatus {
    pub running: bool,
    pub mode: String,
    pub elapsed_secs: f64,
    pub iterations: u64,
    pub errors: u64,
    pub threads: usize,
    pub ram_checked_mb: usize,
    pub status_text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassportVerifyPayload {
    pub schema_version: String,
    pub app_version: String,
    pub generated_at_utc: String,
    pub custom_title: Option<String>,
    pub snapshot: SystemSnapshot,
    pub doctor: DoctorReport,
    pub cpu_bench: Option<CpuBenchResult>,
    pub disk_bench: Option<DiskBenchResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassportVerifyResult {
    pub valid: bool,
    pub expected_sha256: String,
    pub computed_sha256: String,
    pub summary: String,
    pub payload: Option<PassportVerifyPayload>,
}

pub async fn get_bench_progress() -> Result<BenchProgress, String> {
    tauri_invoke("cmd_get_bench_progress", &serde_json::json!({})).await
}

pub async fn cancel_cpu_bench() -> Result<(), String> {
    tauri_invoke_unit("cmd_cancel_cpu_bench", &serde_json::json!({})).await
}

pub async fn run_mem_bench(block_mb: Option<usize>) -> Result<MemoryBenchResult, String> {
    tauri_invoke(
        "cmd_run_mem_bench",
        &serde_json::json!({ "blockMb": block_mb }),
    )
    .await
}

pub async fn cancel_mem_bench() -> Result<(), String> {
    tauri_invoke_unit("cmd_cancel_mem_bench", &serde_json::json!({})).await
}

pub async fn start_stress(mode: &str, ram_mb: Option<usize>) -> Result<StressStatus, String> {
    tauri_invoke(
        "cmd_start_stress",
        &serde_json::json!({ "mode": mode, "ramMb": ram_mb }),
    )
    .await
}

pub async fn stop_stress() -> Result<StressStatus, String> {
    tauri_invoke("cmd_stop_stress", &serde_json::json!({})).await
}

pub async fn get_stress_status() -> Result<StressStatus, String> {
    tauri_invoke("cmd_get_stress_status", &serde_json::json!({})).await
}

pub async fn verify_passport_file(path: String) -> Result<PassportVerifyResult, String> {
    tauri_invoke(
        "cmd_verify_passport_file",
        &serde_json::json!({ "path": path }),
    )
    .await
}

pub async fn export_csv_log(output_path: String, csv_content: String) -> Result<String, String> {
    tauri_invoke(
        "cmd_export_csv_log",
        &serde_json::json!({ "outputPath": output_path, "csvContent": csv_content }),
    )
    .await
}

pub async fn toggle_mini_hud() -> Result<bool, String> {
    tauri_invoke("cmd_toggle_mini_hud", &serde_json::json!({})).await
}

pub async fn is_mini_hud_open() -> Result<bool, String> {
    tauri_invoke("cmd_is_mini_hud_open", &serde_json::json!({})).await
}

pub async fn set_window_theme(dark: bool) -> Result<(), String> {
    tauri_invoke_unit("cmd_set_window_theme", &serde_json::json!({ "dark": dark })).await
}

pub async fn pick_open_file(filter_name: &str, exts: &[&str]) -> Option<String> {
    let args = serde_json::json!({
        "options": {
            "multiple": false,
            "directory": false,
            "filters": [{ "name": filter_name, "extensions": exts }]
        }
    });
    let val: serde_json::Value = tauri_invoke("plugin:dialog|open", &args).await.ok()?;
    val.as_str().map(ToString::to_string)
}

// ---------------------------------------------------------------------------
// Native Tauri 2 Dialog Helpers
// ---------------------------------------------------------------------------

pub async fn pick_save_file(default_name: &str, filter_name: &str, ext: &str) -> Option<String> {
    let args = serde_json::json!({
        "options": {
            "defaultPath": default_name,
            "filters": [{ "name": filter_name, "extensions": [ext] }]
        }
    });
    let val: serde_json::Value = tauri_invoke("plugin:dialog|save", &args).await.ok()?;
    val.as_str().map(ToString::to_string)
}

pub async fn pick_folder() -> Option<String> {
    let args = serde_json::json!({
        "options": {
            "multiple": false,
            "directory": true
        }
    });
    let val: serde_json::Value = tauri_invoke("plugin:dialog|open", &args).await.ok()?;
    val.as_str().map(ToString::to_string)
}

// ---------------------------------------------------------------------------
// Browser Storage, Theme & Clipboard Helpers
// ---------------------------------------------------------------------------

pub fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(key)
        .ok()?
}

pub fn storage_set(key: &str, value: &str) {
    if let Some(Some(storage)) = web_sys::window().and_then(|w| w.local_storage().ok()) {
        let _ = storage.set_item(key, value);
    }
}

pub fn set_document_theme(theme: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = el.set_attribute("data-theme", theme);
    }
}

pub async fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or_else(|| "Window unavailable".to_string())?;
    let clipboard = window.navigator().clipboard();
    let promise = clipboard.write_text(text);
    JsFuture::from(promise).await.map_err(js_err_to_string)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Display Formatting Helpers
// ---------------------------------------------------------------------------

pub fn format_capacity_bytes(bytes: u64) -> String {
    let tb = bytes as f64 / 1_000_000_000_000.0;
    if tb >= 1.0 {
        format!("{tb:.2} TB")
    } else {
        let gb = bytes as f64 / 1_000_000_000.0;
        format!("{gb:.0} GB")
    }
}

pub fn format_mb_gb(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0)
}

pub fn format_ghz(mhz: f32) -> String {
    if mhz >= 1000.0 {
        format!("{:.2} GHz", mhz / 1000.0)
    } else {
        format!("{mhz:.0} MHz")
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

pub fn format_minutes_hm(mins: u32) -> String {
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

pub fn format_kb_human(kb: u32) -> String {
    if kb >= 1024 {
        let mb = kb as f64 / 1024.0;
        if (mb - mb.round()).abs() < 0.01 {
            format!("{:.0} MB", mb)
        } else {
            format!("{mb:.1} MB")
        }
    } else {
        format!("{kb} KB")
    }
}

pub fn format_tb_from_gb(gb: f64) -> String {
    if gb >= 1000.0 {
        format!("{:.2} TB", gb / 1000.0)
    } else {
        format!("{gb:.1} GB")
    }
}

pub fn format_iops(iops: f64) -> String {
    if iops >= 1_000_000.0 {
        format!("{:.2}M", iops / 1_000_000.0)
    } else if iops >= 1_000.0 {
        format!("{:.1}k", iops / 1_000.0)
    } else {
        format!("{iops:.0}")
    }
}

pub fn mask_serial(serial: &str, masked: bool) -> String {
    if serial.trim().is_empty() {
        return "—".to_string();
    }
    if !masked {
        return serial.to_string();
    }
    let chars: Vec<char> = serial.chars().collect();
    if chars.len() <= 4 {
        "••••••••".to_string()
    } else {
        let tail: String = chars[chars.len() - 4..].iter().collect();
        format!("••••••{tail}")
    }
}

pub fn severity_class(sev: HealthSeverity) -> &'static str {
    match sev {
        HealthSeverity::Optimal => "sev-optimal",
        HealthSeverity::Info => "sev-info",
        HealthSeverity::Caution => "sev-caution",
        HealthSeverity::Critical => "sev-critical",
    }
}

pub fn severity_label(sev: HealthSeverity) -> &'static str {
    match sev {
        HealthSeverity::Optimal => "Healthy",
        HealthSeverity::Info => "Note",
        HealthSeverity::Caution => "Caution",
        HealthSeverity::Critical => "Critical",
    }
}

pub fn score_color(score: u8) -> &'static str {
    if score >= 85 {
        "var(--ok)"
    } else if score >= 65 {
        "var(--warn)"
    } else {
        "var(--err)"
    }
}

pub fn disk_bench_to_markdown(res: &DiskBenchResult) -> String {
    let mut md = format!(
        "### Rust-Z Storage Benchmark — {}\n- **Target:** `{}` · **Preset:** `{}` ({} MiB × {} passes)\n- **Data Written:** {:.2} GB",
        res.drive_model,
        res.target_path,
        res.preset.label(),
        res.test_size_mib,
        res.passes,
        res.total_written_gb,
    );
    if let Some(peak) = res.peak_temp_c {
        md.push_str(&format!(" · **Peak Temp:** {:.0}°C", peak));
    }
    md.push_str("\n\n| Test | Read (MB/s) | Write (MB/s) | Read IOPS | Write IOPS | R Avg / p99 (µs) | W Avg / p99 (µs) |\n|---|---:|---:|---:|---:|---:|---:|\n");
    for r in &res.rows {
        md.push_str(&format!(
            "| **{}** | {:.1} | {:.1} | {} | {} | {:.0} / {:.0} | {:.0} / {:.0} |\n",
            r.label,
            r.read_mb_s,
            r.write_mb_s,
            format_iops(r.read_iops),
            format_iops(r.write_iops),
            r.read_avg_us,
            r.read_p99_us,
            r.write_avg_us,
            r.write_p99_us
        ));
    }
    md
}
