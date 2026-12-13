#![forbid(unsafe_code)]

use hw_bench::{
    MemoryBenchResult, StressController, StressMode, StressStatus, estimate_disk_wear,
    run_cpu_benchmark, run_disk_benchmark, run_memory_benchmark,
};
use hw_card::{
    build_signed_passport, copy_png_to_clipboard, render_passport_pdf, render_passport_png,
    render_passport_svg, render_reddit_markdown, verify_passport_json, verify_passport_png,
};
use hw_decode::WindowsHardwareBackend;
use hw_doctor::evaluate_rig;
use hw_model::{
    CpuBenchResult, DiskBenchPreset, DiskBenchResult, DiskWearEstimate, DoctorReport,
    HardwareBackend, LiveTelemetrySample, PassportOptions, PassportVerifyResult, SystemSnapshot,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{
    Manager, State, Theme, WebviewUrl, WebviewWindowBuilder,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

const MAIN_TRAY_ID: &str = "main-tray";
const MINI_HUD_LABEL: &str = "mini-hud";
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, Clone, Serialize)]
pub struct BenchProgress {
    pub running: bool,
    pub kind: String,
    pub pct: f32,
    pub stage: String,
}

impl Default for BenchProgress {
    fn default() -> Self {
        Self {
            running: false,
            kind: String::new(),
            pct: 0.0,
            stage: String::new(),
        }
    }
}

struct AppState {
    backend: Arc<WindowsHardwareBackend>,
    last_snapshot: Arc<Mutex<Option<SystemSnapshot>>>,
    disk_cancel: Arc<AtomicBool>,
    cpu_cancel: Arc<AtomicBool>,
    mem_cancel: Arc<AtomicBool>,
    bench_progress: Arc<Mutex<BenchProgress>>,
    stress: Arc<StressController>,
}

fn cached_or_probe_snapshot(
    backend: &WindowsHardwareBackend,
    cache: &Mutex<Option<SystemSnapshot>>,
) -> Result<SystemSnapshot, hw_model::HwError> {
    if let Some(snap) = cache.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Ok(snap);
    }
    let fresh = backend.snapshot()?;
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(fresh.clone());
    Ok(fresh)
}

#[derive(Debug, Clone, Serialize)]
struct PassportPreview {
    svg: String,
    sha256_hex: String,
    markdown: String,
}

fn update_bench_progress(
    progress: &Mutex<BenchProgress>,
    running: bool,
    kind: &str,
    pct: f32,
    stage: &str,
) {
    let mut guard = progress.lock().unwrap_or_else(|e| e.into_inner());
    guard.running = running;
    guard.kind = kind.to_string();
    guard.pct = pct.clamp(0.0, 1.0);
    guard.stage = stage.to_string();
}

fn format_tray_tooltip(sample: &LiveTelemetrySample) -> String {
    let mut parts = Vec::with_capacity(4);
    parts.push(format!("CPU {:.0}%", sample.cpu_usage_pct));
    if let Some(gpu_t) = sample.gpu_temp_c {
        parts.push(format!("GPU {:.0}°C", gpu_t));
    } else if let Some(cpu_t) = sample.cpu_temp_c {
        parts.push(format!("CPU {:.0}°C", cpu_t));
    }
    if sample.ram_total_mb > 0 {
        let ram_pct = (sample.ram_used_mb as f64 / sample.ram_total_mb as f64) * 100.0;
        parts.push(format!("RAM {:.0}%", ram_pct));
    }
    format!("Rust-Z · {}", parts.join(" · "))
}

fn toggle_mini_hud_window(app: &tauri::AppHandle) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window(MINI_HUD_LABEL) {
        win.close().map_err(|e| e.to_string())?;
        return Ok(false);
    }

    WebviewWindowBuilder::new(
        app,
        MINI_HUD_LABEL,
        WebviewUrl::App("index.html?mode=hud".into()),
    )
    .title("Rust-Z Mini HUD")
    .inner_size(640.0, 44.0)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .theme(Some(Theme::Dark))
    .build()
    .map_err(|e| e.to_string())?;

    Ok(true)
}

#[tauri::command]
async fn cmd_get_snapshot(state: State<'_, AppState>) -> Result<SystemSnapshot, String> {
    let backend = Arc::clone(&state.backend);
    let cache = Arc::clone(&state.last_snapshot);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = backend.snapshot()?;
        *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(snap.clone());
        Ok::<SystemSnapshot, hw_model::HwError>(snap)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_get_doctor_report(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    let backend = Arc::clone(&state.backend);
    let cache = Arc::clone(&state.last_snapshot);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = cached_or_probe_snapshot(&backend, &cache)?;
        Ok::<DoctorReport, hw_model::HwError>(evaluate_rig(&snap))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_sample_live(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<LiveTelemetrySample, String> {
    let backend = Arc::clone(&state.backend);
    let sample = tauri::async_runtime::spawn_blocking(move || backend.sample_live())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    if let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) {
        let _ = tray.set_tooltip(Some(format_tray_tooltip(&sample)));
    }

    Ok(sample)
}

#[tauri::command]
fn cmd_estimate_disk_wear(preset: DiskBenchPreset) -> DiskWearEstimate {
    estimate_disk_wear(preset)
}

#[tauri::command]
fn cmd_get_bench_progress(state: State<'_, AppState>) -> BenchProgress {
    state
        .bench_progress
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
async fn cmd_run_disk_bench(
    state: State<'_, AppState>,
    target_path: String,
    preset: DiskBenchPreset,
) -> Result<DiskBenchResult, String> {
    state.disk_cancel.store(false, Ordering::SeqCst);
    update_bench_progress(
        &state.bench_progress,
        true,
        "disk",
        0.01,
        "Initializing storage benchmark...",
    );

    let backend = Arc::clone(&state.backend);
    let cache = Arc::clone(&state.last_snapshot);
    let cancel = Arc::clone(&state.disk_cancel);
    let progress = Arc::clone(&state.bench_progress);

    let result = tauri::async_runtime::spawn_blocking(move || {
        let snap = cached_or_probe_snapshot(&backend, &cache).ok();
        let target = if target_path.trim().is_empty() {
            std::env::temp_dir()
        } else {
            PathBuf::from(target_path)
        };
        let drive_model = snap
            .as_ref()
            .and_then(|s| s.drives.first().map(|d| d.model.clone()))
            .unwrap_or_else(|| "Local Drive".into());
        let progress_cb = Arc::clone(&progress);
        let res = run_disk_benchmark(
            &target,
            drive_model,
            preset,
            || {
                backend
                    .sample_live()
                    .ok()
                    .and_then(|s| s.primary_ssd_temp_c)
            },
            &cancel,
            |pct, stage| {
                update_bench_progress(&progress_cb, true, "disk", pct, stage);
            },
        );
        match &res {
            Ok(_) => {
                update_bench_progress(&progress, false, "disk", 1.0, "Storage benchmark complete")
            }
            Err(e) => update_bench_progress(&progress, false, "disk", 0.0, &format!("Stopped: {e}")),
        }
        res
    })
    .await
    .map_err(|e| {
        update_bench_progress(
            &state.bench_progress,
            false,
            "disk",
            0.0,
            "Storage benchmark aborted",
        );
        e.to_string()
    })?;

    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_cancel_disk_bench(state: State<'_, AppState>) {
    state.disk_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn cmd_run_cpu_bench(state: State<'_, AppState>) -> Result<CpuBenchResult, String> {
    state.cpu_cancel.store(false, Ordering::SeqCst);
    update_bench_progress(
        &state.bench_progress,
        true,
        "cpu",
        0.01,
        "Initializing CPU benchmark...",
    );

    let cancel = Arc::clone(&state.cpu_cancel);
    let progress = Arc::clone(&state.bench_progress);

    let result = tauri::async_runtime::spawn_blocking(move || {
        let progress_cb = Arc::clone(&progress);
        let res = run_cpu_benchmark(&cancel, |pct, stage| {
            update_bench_progress(&progress_cb, true, "cpu", pct, stage);
        });
        match &res {
            Ok(_) => update_bench_progress(&progress, false, "cpu", 1.0, "CPU benchmark complete"),
            Err(e) => update_bench_progress(&progress, false, "cpu", 0.0, &format!("Stopped: {e}")),
        }
        res
    })
    .await
    .map_err(|e| {
        update_bench_progress(
            &state.bench_progress,
            false,
            "cpu",
            0.0,
            "CPU benchmark aborted",
        );
        e.to_string()
    })?;

    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_cancel_cpu_bench(state: State<'_, AppState>) {
    state.cpu_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn cmd_run_mem_bench(
    state: State<'_, AppState>,
    block_mb: Option<usize>,
) -> Result<MemoryBenchResult, String> {
    state.mem_cancel.store(false, Ordering::SeqCst);
    let size_mb = block_mb.unwrap_or(256);
    update_bench_progress(
        &state.bench_progress,
        true,
        "memory",
        0.01,
        "Initializing memory benchmark...",
    );

    let cancel = Arc::clone(&state.mem_cancel);
    let progress = Arc::clone(&state.bench_progress);

    let result = tauri::async_runtime::spawn_blocking(move || {
        let progress_cb = Arc::clone(&progress);
        let res = run_memory_benchmark(size_mb, &cancel, |pct, stage| {
            update_bench_progress(&progress_cb, true, "memory", pct, stage);
        });
        match &res {
            Ok(_) => {
                update_bench_progress(&progress, false, "memory", 1.0, "Memory benchmark complete")
            }
            Err(e) => {
                update_bench_progress(&progress, false, "memory", 0.0, &format!("Stopped: {e}"))
            }
        }
        res
    })
    .await
    .map_err(|e| {
        update_bench_progress(
            &state.bench_progress,
            false,
            "memory",
            0.0,
            "Memory benchmark aborted",
        );
        e.to_string()
    })?;

    result.map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_cancel_mem_bench(state: State<'_, AppState>) {
    state.mem_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn cmd_start_stress(
    state: State<'_, AppState>,
    mode: String,
    ram_mb: Option<usize>,
) -> Result<StressStatus, String> {
    let parsed_mode = StressMode::parse(&mode).map_err(|e| e.to_string())?;
    let ram = ram_mb.unwrap_or(512);
    let stress = Arc::clone(&state.stress);

    tauri::async_runtime::spawn_blocking(move || stress.start(parsed_mode, ram))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_stop_stress(state: State<'_, AppState>) -> Result<StressStatus, String> {
    let stress = Arc::clone(&state.stress);
    tauri::async_runtime::spawn_blocking(move || stress.stop())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_get_stress_status(state: State<'_, AppState>) -> StressStatus {
    state.stress.status()
}

#[tauri::command]
async fn cmd_render_passport_svg(
    state: State<'_, AppState>,
    options: PassportOptions,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
) -> Result<PassportPreview, String> {
    let backend = Arc::clone(&state.backend);
    let cache = Arc::clone(&state.last_snapshot);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = cached_or_probe_snapshot(&backend, &cache)?;
        let doctor = evaluate_rig(&snap);
        let signed = build_signed_passport(&snap, &doctor, cpu_bench, disk_bench, &options);
        let svg = render_passport_svg(&signed, &options);
        let markdown = render_reddit_markdown(&signed);
        Ok::<PassportPreview, hw_model::HwError>(PassportPreview {
            svg,
            sha256_hex: signed.sha256_hex,
            markdown,
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_export_passport(
    state: State<'_, AppState>,
    options: PassportOptions,
    format: String,
    output_path: Option<String>,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
) -> Result<String, String> {
    let backend = Arc::clone(&state.backend);
    let cache = Arc::clone(&state.last_snapshot);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = cached_or_probe_snapshot(&backend, &cache)?;
        let doctor = evaluate_rig(&snap);
        let signed = build_signed_passport(&snap, &doctor, cpu_bench, disk_bench, &options);

        match format.as_str() {
            "clipboard_png" => {
                let png = render_passport_png(&signed, &options)?;
                copy_png_to_clipboard(&png)?;
                Ok::<String, hw_model::HwError>(format!(
                    "Copied 2x Verified PC Passport PNG to clipboard (SHA-256: {})",
                    &signed.sha256_hex[..16]
                ))
            }
            "markdown" => Ok(render_reddit_markdown(&signed)),
            "svg" => {
                let out = output_path.ok_or_else(|| {
                    hw_model::HwError::InvalidInput("Missing output path for SVG export".into())
                })?;
                std::fs::write(&out, render_passport_svg(&signed, &options))?;
                Ok(format!("Saved SVG passport to {out}"))
            }
            "pdf" => {
                let out = output_path.ok_or_else(|| {
                    hw_model::HwError::InvalidInput("Missing output path for PDF export".into())
                })?;
                let pdf = render_passport_pdf(&signed, &options)?;
                std::fs::write(&out, pdf)?;
                Ok(format!("Saved PDF passport report to {out}"))
            }
            "json" => {
                let out = output_path.ok_or_else(|| {
                    hw_model::HwError::InvalidInput("Missing output path for JSON export".into())
                })?;
                let json = serde_json::to_string_pretty(&signed)
                    .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                std::fs::write(&out, json)?;
                Ok(format!("Saved signed JSON passport to {out}"))
            }
            _ => {
                let out = output_path.ok_or_else(|| {
                    hw_model::HwError::InvalidInput("Missing output path for PNG export".into())
                })?;
                let png = render_passport_png(&signed, &options)?;
                std::fs::write(&out, png)?;
                Ok(format!(
                    "Saved 2x Verified PNG passport to {out} (SHA-256: {})",
                    &signed.sha256_hex[..16]
                ))
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_verify_passport_file(path: String) -> Result<PassportVerifyResult, String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Missing passport file path".to_string());
    }

    tauri::async_runtime::spawn_blocking(move || {
        let file_path = Path::new(&trimmed);
        let bytes = std::fs::read(file_path)
            .map_err(|e| format!("Failed to read passport file '{trimmed}': {e}"))?;

        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());

        if ext.as_deref() == Some("png") || bytes.starts_with(&PNG_MAGIC) {
            return Ok(verify_passport_png(&bytes));
        }

        if ext.as_deref() == Some("json")
            || bytes
                .iter()
                .find(|b| !b.is_ascii_whitespace())
                .is_some_and(|&b| b == b'{')
        {
            let text = String::from_utf8(bytes)
                .map_err(|e| format!("Passport JSON file is not valid UTF-8: {e}"))?;
            return Ok(verify_passport_json(&text));
        }

        Err(
            "Unsupported passport file format. Please choose a Rust-Z Passport .png or .json file."
                .to_string(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_export_csv_log(output_path: String, csv_content: String) -> Result<String, String> {
    let trimmed = output_path.trim().to_string();
    if trimmed.is_empty() {
        return Err("Missing output path for CSV export".to_string());
    }

    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&trimmed, csv_content)
            .map_err(|e| format!("Failed to write CSV log to '{trimmed}': {e}"))?;
        Ok(format!("Saved telemetry CSV log to {trimmed}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cmd_toggle_mini_hud(app: tauri::AppHandle) -> Result<bool, String> {
    toggle_mini_hud_window(&app)
}

#[tauri::command]
fn cmd_is_mini_hud_open(app: tauri::AppHandle) -> bool {
    app.get_webview_window(MINI_HUD_LABEL).is_some()
}

#[tauri::command]
fn cmd_set_window_theme(app: tauri::AppHandle, dark: bool) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let theme = if dark { Theme::Dark } else { Theme::Light };
        win.set_theme(Some(theme)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn cmd_elevate_admin(app: tauri::AppHandle) -> Result<(), String> {
    hw_win32::privilege::relaunch_elevated().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

pub fn run() {
    let state = AppState {
        backend: Arc::new(WindowsHardwareBackend::new()),
        last_snapshot: Arc::new(Mutex::new(None)),
        disk_cancel: Arc::new(AtomicBool::new(false)),
        cpu_cancel: Arc::new(AtomicBool::new(false)),
        mem_cancel: Arc::new(AtomicBool::new(false)),
        bench_progress: Arc::new(Mutex::new(BenchProgress::default())),
        stress: Arc::new(StressController::new()),
    };

    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                let app = window.app_handle();
                let _ = app.state::<AppState>().stress.stop();
                if let Some(hud) = app.get_webview_window(MINI_HUD_LABEL) {
                    let _ = hud.close();
                }
            }
        })
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open Rust-Z", true, None::<&str>)?;
            let hud_item =
                MenuItem::with_id(app, "mini_hud", "Toggle Mini HUD", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Rust-Z", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &hud_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id(MAIN_TRAY_ID)
                .menu(&menu)
                .tooltip("Rust-Z — Pure-Rust PC Hardware Studio")
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "mini_hud" => {
                        let _ = toggle_mini_hud_window(app);
                    }
                    "quit" => {
                        let _ = app.state::<AppState>().stress.stop();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                        && let Some(win) = tray.app_handle().get_webview_window("main")
                    {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd_get_snapshot,
            cmd_get_doctor_report,
            cmd_sample_live,
            cmd_estimate_disk_wear,
            cmd_get_bench_progress,
            cmd_run_disk_bench,
            cmd_cancel_disk_bench,
            cmd_run_cpu_bench,
            cmd_cancel_cpu_bench,
            cmd_run_mem_bench,
            cmd_cancel_mem_bench,
            cmd_start_stress,
            cmd_stop_stress,
            cmd_get_stress_status,
            cmd_render_passport_svg,
            cmd_export_passport,
            cmd_verify_passport_file,
            cmd_export_csv_log,
            cmd_toggle_mini_hud,
            cmd_is_mini_hud_open,
            cmd_set_window_theme,
            cmd_elevate_admin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rust-Z desktop studio");
}
