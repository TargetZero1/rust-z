use crate::components::hardware_meshes::HardwareModel;
use crate::components::hardware_stage::{HardwareHeroStage, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{
    self, SmartAccess, StorageDriveInfo, format_capacity_bytes, format_tb_from_gb, mask_serial,
    score_color, severity_class, severity_label,
};
use leptos::prelude::*;

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn build_smart_csv(drive: &StorageDriveInfo) -> String {
    let mut out = String::from("ID,Attribute,Value,Current,Worst,Threshold,Raw Hex,Status,Notes\n");
    for row in &drive.attributes {
        let cur = row.current.map(|v| v.to_string()).unwrap_or_default();
        let worst = row.worst.map(|v| v.to_string()).unwrap_or_default();
        let thresh = row.threshold.map(|v| v.to_string()).unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&row.id_hex),
            csv_escape(&row.name),
            csv_escape(&row.human_value),
            cur,
            worst,
            thresh,
            csv_escape(&row.raw_hex),
            csv_escape(severity_label(row.severity)),
            csv_escape(&row.assessment),
        ));
    }
    out
}

#[component]
pub fn StorageView(state: AppState) -> impl IntoView {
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

    let ssd_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.ssd_temp.is_empty() {
            list.push(TraceSeries {
                label: "SSD Temp".into(),
                unit: "°C".into(),
                color: "#e8652c".into(),
                values: h.ssd_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(85.0),
            });
        }
        list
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
                let live_drive_idx = snap
                    .drives
                    .iter()
                    .position(|d| {
                        d.drive_letters
                            .iter()
                            .any(|l| l.eq_ignore_ascii_case("C:"))
                    })
                    .unwrap_or(0);
                let is_live_drive = idx == live_drive_idx;
                let drive = snap.drives[idx].clone();
                let csv_payload = build_smart_csv(&drive);
                let has_attrs = !drive.attributes.is_empty();
                let health_score = drive.health_pct.unwrap_or(100);
                let wear_used_pct = 100u8.saturating_sub(health_score);
                let attr_count = drive.attributes.len();
                let drive_temp_fb = drive.temp_c;
                let serial_raw = drive.serial_number;

                let has_cwt = drive
                    .attributes
                    .iter()
                    .any(|r| r.current.is_some() || r.worst.is_some() || r.threshold.is_some());

                let spare_text = match (drive.available_spare_pct, drive.available_spare_threshold_pct) {
                    (Some(s), Some(thr)) => format!("{s}% spare (thresh {thr}%)"),
                    (Some(s), None) => format!("{s}% spare"),
                    (None, Some(thr)) => format!("thresh {thr}%"),
                    (None, None) => "—".into(),
                };

                let show_crit_bits = drive.critical_warning_bits != 0
                    || drive.interface.to_ascii_uppercase().contains("NVME");
                let crit_bits = drive.critical_warning_bits;
                let warn_temp_mins = drive.warning_temp_minutes;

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

                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            model=HardwareModel::Storage
                            activity=ssd_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{drive.model}</h2>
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
                                            {move || {
                                                let live_t = if is_live_drive {
                                                    state
                                                        .live_sample
                                                        .get()
                                                        .and_then(|l| l.primary_ssd_temp_c)
                                                        .or(drive_temp_fb)
                                                } else {
                                                    drive_temp_fb
                                                };
                                                live_t.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {if is_live_drive { "Temperature (Live)" } else { "Temperature" }}
                                        </span>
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

                    // Drive Specifications + Live Drive Thermal Oscilloscope
                    <div class="cols-2">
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
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{drive.transfer_mode_label}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Firmware"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{drive.firmware}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Serial Number"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {move || mask_serial(&serial_raw, state.mask_serials_ui.get())}
                                    </span>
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
                                            "{spare_text} · {}",
                                            match drive.trim_enabled {
                                                Some(true) => "TRIM Active",
                                                Some(false) => "TRIM Disabled",
                                                None => "TRIM Unknown",
                                            }
                                        )}
                                    </span>
                                </div>
                                {warn_temp_mins.map(|mins| view! {
                                    <div class="kv-row">
                                        <span class="kv-k">"Warning Temp Time"</span>
                                        <span class={if mins > 0 { "kv-v mono warn-text" } else { "kv-v mono ok-text" }}>
                                            <span class="kv-arrow">"→"</span>{format!("{mins} min")}
                                        </span>
                                    </div>
                                })}
                                {show_crit_bits.then(|| view! {
                                    <div class="kv-row">
                                        <span class="kv-k">"Critical Warning Bits"</span>
                                        <span class=if crit_bits != 0 { "kv-v mono err-text" } else { "kv-v mono ok-text" }>
                                            <span class="kv-arrow">"→"</span>
                                            {if crit_bits == 0 {
                                                "0x00 (Clear)".to_string()
                                            } else {
                                                format!("0x{crit_bits:02X} (Active Flag)")
                                            }}
                                        </span>
                                    </div>
                                })}
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Drive Thermal Telemetry"</h3>
                                <span class="mono faint" style="font-size: 11.5px;">"Primary NVMe / SSD"</span>
                            </div>
                            <OscilloscopeCanvas
                                traces=ssd_traces
                                theme=state.theme
                                height_px=185
                                show_legend=true
                                on_reset=Callback::new(move |_| state.reset_history())
                            />
                        </div>
                    </div>

                    // Always-Visible SMART Attributes Table + CSV Export
                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">{format!("SMART Attributes ({attr_count})")}</h3>
                            <div class="header-actions">
                                <button
                                    class="btn btn-sm"
                                    on:click=move |_| show_raw_hex.update(|v| *v = !*v)
                                >
                                    {move || if show_raw_hex.get() { "Hide raw hex" } else { "Show raw hex" }}
                                </button>
                                <button
                                    class="btn btn-sm btn-primary"
                                    disabled=!has_attrs
                                    on:click=move |_| {
                                        let csv = csv_payload.clone();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            if let Some(path) = tauri_api::pick_save_file("rustz-smart.csv", "CSV", "csv").await {
                                                match tauri_api::export_csv_log(path, csv).await {
                                                    Ok(saved) => state.push_toast(format!("SMART CSV saved to {saved}"), false),
                                                    Err(e) => state.push_toast(format!("SMART CSV export failed: {e}"), true),
                                                }
                                            }
                                        });
                                    }
                                >
                                    "Export SMART CSV"
                                </button>
                            </div>
                        </div>

                        {if drive.attributes.is_empty() {
                            view! { <div class="empty-state">"No SMART attributes returned."</div> }.into_any()
                        } else {
                            let rows = drive.attributes;
                            view! {
                                <div class="table-wrap">
                                    <table class="data-table">
                                        <thead>
                                            <tr>
                                                <th>"ID"</th>
                                                <th>"Attribute"</th>
                                                <th>"Value"</th>
                                                {has_cwt.then(|| view! {
                                                    <th class="num-col">"Current"</th>
                                                    <th class="num-col">"Worst"</th>
                                                    <th class="num-col">"Thresh"</th>
                                                })}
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
                                                let cur_s = row.current.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                                                let worst_s = row.worst.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                                                let thresh_s = row.threshold.map(|v| v.to_string()).unwrap_or_else(|| "—".into());
                                                view! {
                                                    <tr>
                                                        <td class="mono faint">{row.id_hex}</td>
                                                        <td>{row.name}</td>
                                                        <td class="mono">{row.human_value}</td>
                                                        {has_cwt.then(|| view! {
                                                            <td class="mono num-col">{cur_s}</td>
                                                            <td class="mono num-col muted">{worst_s}</td>
                                                            <td class="mono num-col faint">{thresh_s}</td>
                                                        })}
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
                    </div>
                }.into_any()
            }}
        </div>
    }
}
