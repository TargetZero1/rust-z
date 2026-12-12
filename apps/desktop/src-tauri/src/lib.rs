#![forbid(unsafe_code)]

use hw_bench::{estimate_disk_wear, run_cpu_benchmark, run_disk_benchmark};
use hw_card::{
    build_signed_passport, copy_png_to_clipboard, render_passport_pdf, render_passport_png,
    render_passport_svg, render_reddit_markdown,
};
use hw_decode::WindowsHardwareBackend;
use hw_doctor::evaluate_rig;
use hw_model::{
    CpuBenchResult, DiskBenchPreset, DiskBenchResult, DiskWearEstimate, DoctorReport,
    HardwareBackend, LiveTelemetrySample, PassportOptions, SystemSnapshot,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    Manager, State,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

struct AppState {
    backend: Arc<WindowsHardwareBackend>,
    disk_cancel: Arc<AtomicBool>,
    cpu_cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
struct PassportPreview {
    svg: String,
    sha256_hex: String,
    markdown: String,
}

#[tauri::command]
async fn cmd_get_snapshot(state: State<'_, AppState>) -> Result<SystemSnapshot, String> {
    let backend = Arc::clone(&state.backend);
    tauri::async_runtime::spawn_blocking(move || backend.snapshot())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_get_doctor_report(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    let backend = Arc::clone(&state.backend);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = backend.snapshot()?;
        Ok::<DoctorReport, hw_model::HwError>(evaluate_rig(&snap))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_sample_live(state: State<'_, AppState>) -> Result<LiveTelemetrySample, String> {
    let backend = Arc::clone(&state.backend);
    tauri::async_runtime::spawn_blocking(move || backend.sample_live())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_estimate_disk_wear(preset: DiskBenchPreset) -> DiskWearEstimate {
    estimate_disk_wear(preset)
}

#[tauri::command]
async fn cmd_run_disk_bench(
    state: State<'_, AppState>,
    target_path: String,
    preset: DiskBenchPreset,
) -> Result<DiskBenchResult, String> {
    state.disk_cancel.store(false, Ordering::SeqCst);
    let backend = Arc::clone(&state.backend);
    let cancel = Arc::clone(&state.disk_cancel);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = backend.snapshot().ok();
        let target = if target_path.trim().is_empty() {
            std::env::temp_dir()
        } else {
            PathBuf::from(target_path)
        };
        let drive_model = snap
            .as_ref()
            .and_then(|s| s.drives.first().map(|d| d.model.clone()))
            .unwrap_or_else(|| "Local Drive".into());
        run_disk_benchmark(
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
            |_, _| {},
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_cancel_disk_bench(state: State<'_, AppState>) {
    state.disk_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn cmd_run_cpu_bench(state: State<'_, AppState>) -> Result<CpuBenchResult, String> {
    state.cpu_cancel.store(false, Ordering::SeqCst);
    let cancel = Arc::clone(&state.cpu_cancel);
    tauri::async_runtime::spawn_blocking(move || run_cpu_benchmark(&cancel, |_, _| {}))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_render_passport_svg(
    state: State<'_, AppState>,
    options: PassportOptions,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
) -> Result<PassportPreview, String> {
    let backend = Arc::clone(&state.backend);
    tauri::async_runtime::spawn_blocking(move || {
        let snap = backend.snapshot()?;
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
    tauri::async_runtime::spawn_blocking(move || {
        let snap = backend.snapshot()?;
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
fn cmd_elevate_admin(app: tauri::AppHandle) -> Result<(), String> {
    hw_win32::privilege::relaunch_elevated().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

pub fn run() {
    let state = AppState {
        backend: Arc::new(WindowsHardwareBackend::new()),
        disk_cancel: Arc::new(AtomicBool::new(false)),
        cpu_cancel: Arc::new(AtomicBool::new(false)),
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
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open Rust-Z", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Rust-Z", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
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
                    "quit" => app.exit(0),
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
            cmd_run_disk_bench,
            cmd_cancel_disk_bench,
            cmd_run_cpu_bench,
            cmd_render_passport_svg,
            cmd_export_passport,
            cmd_elevate_admin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rust-Z desktop studio");
}
