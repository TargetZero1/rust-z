use crate::components::hardware_stage::{HardwareHeroStage, StageEffect, StudioArcGauge};
use crate::state::AppState;
use crate::tauri_api::{
    self, SmartAccess, format_capacity_bytes, format_tb_from_gb, mask_serial, score_color,
    severity_class, severity_label,
};
use leptos::prelude::*;

#[component]
pub fn StorageView(state: AppState) -> impl IntoView {
    let show_smart = RwSignal::new(false);
    let show_raw_hex = RwSignal::new(false);

    let ssd_activity = Signal::derive(move || {
        let t = state
            .live_sample
            .get()
            .and_then(|l| l.primary_ssd_temp_c)
            .or_else(|| {
                state
                    .snapshot
                    .get()
                    .and_then(|s| s.drives.first().and_then(|d| d.temp_c))
            })
            .unwrap_or(36.0);
        (t / 80.0).clamp(0.18, 1.0)
    });

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"Storage"</h1>
                <div class="header-actions">
                    <button
                        class="btn btn-sm"
                        on:click=move |_| state.mask_serials_ui.update(|m| *m = !*m)
                    >
                        {move || if state.mask_serials_ui.get() { "Show serials" } else { "Mask serials" }}
                    </button>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Querying storage drives…"</div> }.into_any();
                };
                if snap.drives.is_empty() {
                    return view! { <div class="panel empty-state">"No storage drives detected."</div> }.into_any();
                }

                let idx = state.selected_drive_idx.get().min(snap.drives.len() - 1);
                let drive = snap.drives[idx].clone();
                let masked = state.mask_serials_ui.get();
                let health_score = drive.health_pct.unwrap_or(100);
                let wear_used_pct = 100u8.saturating_sub(health_score);
                let attr_count = drive.attributes.len();

                view! {
                    {(snap.drives.len() > 1).then(|| view! {
                        <div class="tab-strip">
                            {snap.drives.iter().enumerate().map(|(i, d)| {
                                let active = i == idx;
                                let letters = if d.drive_letters.is_empty() {
                                    format!("Disk {}", d.disk_index)
                                } else {
                                    d.drive_letters.join(" ")
                                };
                                view! {
                                    <button
                                        class=if active { "tab-item active" } else { "tab-item" }
                                        on:click=move |_| state.selected_drive_idx.set(i)
                                    >
                                        <span class="tab-item-title">{d.model.clone()}</span>
                                        <span class="tab-item-meta mono">
                                            {format!(
                                                "{letters} · {} · {}",
                                                format_capacity_bytes(d.capacity_bytes),
                                                d.health_pct.map(|h| format!("{h}%")).unwrap_or_else(|| "N/A".into())
                                            )}
                                        </span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    })}

                    {(drive.smart_access == SmartAccess::ElevationRequired).then(|| view! {
                        <div class="notice notice-warn">
                            <span>"Administrator privileges are required to read raw SMART attributes on this drive."</span>
                            <button
                                class="btn btn-sm"
                                on:click=move |_| {
                                    wasm_bindgen_futures::spawn_local(async move {
                                        match tauri_api::elevate_admin().await {
                                            Ok(()) => state.push_toast("Relaunching as Administrator…", false),
                                            Err(e) => state.push_toast(format!("Elevation failed: {e}"), true),
                                        }
                                    });
                                }
                            >
                                "Run as Admin"
                            </button>
                        </div>
                    })}

                    // Concept B Open-Canvas 3D M.2 NVMe Hero + HUD
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            image_src="assets/hero-nvme.webp"
                            alt="3D M.2 NVMe Solid-State Drive"
                            effect=StageEffect::Storage
                            activity=ssd_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{drive.model.clone()}</h2>
                                <span class="hud-badge mono">{format!("{} · {}", drive.interface, format_capacity_bytes(drive.capacity_bytes))}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                <StudioArcGauge
                                    pct=health_score as f32
                                    value_text=drive.health_pct.map(|h| format!("{h}%")).unwrap_or_else(|| "—".into())
                                    subtitle=format!("{wear_used_pct}% wear")
                                    color=score_color(health_score)
                                    size=164
                                />

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">
                                            {drive.total_writes_gb.map(format_tb_from_gb).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {format!("Total Written · {} read", drive.total_reads_gb.map(format_tb_from_gb).unwrap_or_else(|| "—".into()))}
                                        </span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {drive.temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">"Temperature"</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {drive.power_on_hours.map(|h| format!("{h} hrs")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {format!("Power-On · {} media errors", drive.media_errors.unwrap_or(0))}
                                        </span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">"Drive Specifications"</h3>
                            <span class=format!("status-pill {}", severity_class(drive.health_status))>
                                <span class="status-dot"></span>
                                {severity_label(drive.health_status)}
                            </span>
                        </div>
                        <div class="kv-list">
                            <div class="kv-row">
                                <span class="kv-k">"Transfer Mode"</span>
                                <span class="kv-v mono"><span class="kv-arrow">"→"</span>{drive.transfer_mode_label.clone()}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Firmware"</span>
                                <span class="kv-v mono"><span class="kv-arrow">"→"</span>{drive.firmware.clone()}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Serial Number"</span>
                                <span class="kv-v mono"><span class="kv-arrow">"→"</span>{mask_serial(&drive.serial_number, masked)}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Power Cycles / Unsafe Shutdowns"</span>
                                <span class="kv-v mono">
                                    <span class="kv-arrow">"→"</span>
                                    {format!(
                                        "{} / {}",
                                        drive.power_cycles.map(|c| c.to_string()).unwrap_or_else(|| "—".into()),
                                        drive.unsafe_shutdowns.map(|u| u.to_string()).unwrap_or_else(|| "—".into())
                                    )}
                                </span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Spare Flash / TRIM"</span>
                                <span class="kv-v mono">
                                    <span class="kv-arrow">"→"</span>
                                    {format!(
                                        "{} · {}",
                                        drive.available_spare_pct.map(|s| format!("{s}% spare")).unwrap_or_else(|| "—".into()),
                                        match drive.trim_enabled {
                                            Some(true) => "TRIM Active",
                                            Some(false) => "TRIM Disabled",
                                            None => "TRIM Unknown",
                                        }
                                    )}
                                </span>
                            </div>
                        </div>
                    </div>

                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">{format!("SMART Attributes ({attr_count})")}</h3>
                            <div class="header-actions">
                                <Show when=move || show_smart.get()>
                                    <button
                                        class="btn btn-sm"
                                        on:click=move |_| show_raw_hex.update(|v| *v = !*v)
                                    >
                                        {move || if show_raw_hex.get() { "Hide hex" } else { "Show raw hex" }}
                                    </button>
                                </Show>
                                <button
                                    class="btn btn-sm"
                                    on:click=move |_| show_smart.update(|v| *v = !*v)
                                >
                                    {move || if show_smart.get() { "Hide table" } else { "Inspect SMART" }}
                                </button>
                            </div>
                        </div>

                        <Show when=move || show_smart.get()>
                            {if drive.attributes.is_empty() {
                                view! { <div class="empty-state">"No SMART attributes returned."</div> }.into_any()
                            } else {
                                let rows = drive.attributes.clone();
                                view! {
                                    <div class="table-wrap">
                                        <table class="data-table">
                                            <thead>
                                                <tr>
                                                    <th>"ID"</th>
                                                    <th>"Attribute"</th>
                                                    <th>"Value"</th>
                                                    <Show when=move || show_raw_hex.get()>
                                                        <th>"Raw Hex"</th>
                                                    </Show>
                                                    <th>"Status"</th>
                                                    <th>"Notes"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {rows.into_iter().map(|row| {
                                                    let sev_cls = severity_class(row.severity);
                                                    let sev_lbl = severity_label(row.severity);
                                                    view! {
                                                        <tr>
                                                            <td class="mono faint">{row.id_hex}</td>
                                                            <td>{row.name}</td>
                                                            <td class="mono">{row.human_value}</td>
                                                            <Show when=move || show_raw_hex.get()>
                                                                <td class="mono faint">{row.raw_hex.clone()}</td>
                                                            </Show>
                                                            <td>
                                                                <span class=format!("status-pill {sev_cls}")>
                                                                    <span class="status-dot"></span>
                                                                    {sev_lbl}
                                                                </span>
                                                            </td>
                                                            <td class="muted">{row.assessment}</td>
                                                        </tr>
                                                    }
                                                }).collect_view()}
                                            </tbody>
                                        </table>
                                    </div>
                                }.into_any()
                            }}
                        </Show>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
