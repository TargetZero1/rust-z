use crate::components::gauges::HealthRing;
use crate::state::AppState;
use crate::tauri_api::{
    self, SmartAccess, format_capacity_bytes, format_tb_from_gb, mask_serial, severity_class,
    severity_label,
};
use leptos::prelude::*;

#[component]
pub fn StorageView(state: AppState) -> impl IntoView {
    let show_raw_hex = RwSignal::new(false);

    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"Storage Drives & SMART Endurance"</h1>
                    <p class="view-subtitle">"NVMe / SATA SMART attribute decoder, flash wear endurance & thermal vitals"</p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-ghost"
                        on:click=move |_| state.mask_serials_ui.update(|m| *m = !*m)
                    >
                        {move || if state.mask_serials_ui.get() { "Show Serials" } else { "Mask Serials" }}
                    </button>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="card empty-state">"Querying physical storage controllers…"</div> }.into_any();
                };
                if snap.drives.is_empty() {
                    return view! { <div class="card empty-state">"No storage drives detected."</div> }.into_any();
                }

                let idx = state.selected_drive_idx.get().min(snap.drives.len() - 1);
                let drive = snap.drives[idx].clone();
                let masked = state.mask_serials_ui.get();
                let health_score = drive.health_pct.unwrap_or(100);
                let wear_used_pct = 100u8.saturating_sub(health_score);
                let media_err_cls = if drive.media_errors.unwrap_or(0) > 0 {
                    "metric-value crimson vital-val"
                } else {
                    "metric-value emerald vital-val"
                };

                view! {
                    // Horizontal Drive Selector Cards
                    <div class="drive-strip">
                        {snap.drives.iter().enumerate().map(|(i, d)| {
                            let is_sel = i == idx;
                            let letters = if d.drive_letters.is_empty() {
                                format!("Disk {}", d.disk_index)
                            } else {
                                d.drive_letters.join(" ")
                            };
                            let sev_cls = severity_class(d.health_status);
                            view! {
                                <button
                                    class=if is_sel { "drive-card active" } else { "drive-card" }
                                    on:click=move |_| state.selected_drive_idx.set(i)
                                >
                                    <div class="drive-card-top">
                                        <span class="chip chip-subtle">{format!("{} · {}", d.interface, d.media_kind)}</span>
                                        <span class=format!("chip {sev_cls}")>
                                            {d.health_pct.map(|h| format!("{h}%")).unwrap_or_else(|| "N/A".into())}
                                        </span>
                                    </div>
                                    <div class="drive-card-model">{d.model.clone()}</div>
                                    <div class="drive-card-foot metric-value">
                                        <span>{letters}</span>
                                        <span>{format_capacity_bytes(d.capacity_bytes)}</span>
                                        <span class="orange">
                                            {d.temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                        </span>
                                    </div>
                                </button>
                            }
                        }).collect_view()}
                    </div>

                    // Elevation Required Notice (if standard user and drive needs admin IOCTL)
                    {(drive.smart_access == SmartAccess::ElevationRequired).then(|| view! {
                        <div class="alert-banner alert-caution">
                            <div>
                                <strong>"Administrator Elevation Required for Full SMART Attributes: "</strong>
                                <span>"Windows blocks raw NVMe/ATA SMART IOCTLs under Standard User. Elevate Rust-Z to unlock full endurance & temperature telemetry."</span>
                            </div>
                            <button
                                class="btn btn-primary btn-sm"
                                on:click=move |_| {
                                    wasm_bindgen_futures::spawn_local(async move {
                                        match tauri_api::elevate_admin().await {
                                            Ok(()) => state.push_toast("Elevation requested — relaunching as Administrator.", false),
                                            Err(e) => state.push_toast(format!("Elevation failed: {e}"), true),
                                        }
                                    });
                                }
                            >
                                "Elevate Admin"
                            </button>
                        </div>
                    })}

                    // Radial Health Gauge + TBW Wear + Lifetime Vitals
                    <div class="bento-storage">
                        <div class="card storage-health-card">
                            <div class="card-header-row">
                                <h2 class="card-title">{drive.model.clone()}</h2>
                                <span class=format!("chip {}", severity_class(drive.health_status))>
                                    {severity_label(drive.health_status)}
                                </span>
                            </div>

                            <div class="storage-health-layout">
                                <HealthRing score=health_score size=144 subtitle="ENDURANCE"/>
                                <div class="storage-vitals-col">
                                    <div class="wear-bar-block">
                                        <div class="pillar-meta">
                                            <span>"Flash Wear Used (TBW)"</span>
                                            <span class="metric-value">
                                                {format!(
                                                    "{wear_used_pct}% used · {}",
                                                    drive.total_writes_gb.map(format_tb_from_gb).unwrap_or_else(|| "—".into())
                                                )}
                                            </span>
                                        </div>
                                        <div class="progress-track progress-thick">
                                            <div
                                                class="progress-fill"
                                                style=format!(
                                                    "width: {}%; background: {};",
                                                    wear_used_pct.max(2),
                                                    if wear_used_pct >= 80 { "var(--crimson)" } else if wear_used_pct >= 50 { "var(--amber)" } else { "var(--cyan)" }
                                                )
                                            ></div>
                                        </div>
                                    </div>

                                    <div class="vitals-grid-6">
                                        <div class="vital-tile">
                                            <span class="stat-label">"TEMPERATURE"</span>
                                            <span class="metric-value orange vital-val">
                                                {drive.temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                        <div class="vital-tile">
                                            <span class="stat-label">"POWER-ON HOURS"</span>
                                            <span class="metric-value vital-val">
                                                {drive.power_on_hours.map(|h| format!("{h} h")).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                        <div class="vital-tile">
                                            <span class="stat-label">"POWER CYCLES"</span>
                                            <span class="metric-value vital-val">
                                                {drive.power_cycles.map(|c| c.to_string()).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                        <div class="vital-tile">
                                            <span class="stat-label">"UNSAFE SHUTDOWNS"</span>
                                            <span class="metric-value vital-val">
                                                {drive.unsafe_shutdowns.map(|u| u.to_string()).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                        <div class="vital-tile">
                                            <span class="stat-label">"MEDIA ERRORS"</span>
                                            <span class=media_err_cls>
                                                {drive.media_errors.map(|e| e.to_string()).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                        <div class="vital-tile">
                                            <span class="stat-label">"TOTAL READS"</span>
                                            <span class="metric-value vital-val">
                                                {drive.total_reads_gb.map(format_tb_from_gb).unwrap_or_else(|| "—".into())}
                                            </span>
                                        </div>
                                    </div>
                                </div>
                            </div>

                            <div class="drive-meta-footer">
                                <span><strong>"Transfer Mode: "</strong><span class="metric-value cyan">{drive.transfer_mode_label.clone()}</span></span>
                                <span><strong>"Firmware: "</strong><span class="metric-value">{drive.firmware.clone()}</span></span>
                                <span><strong>"Serial: "</strong><span class="metric-value">{mask_serial(&drive.serial_number, masked)}</span></span>
                                <span>
                                    <strong>"TRIM: "</strong>
                                    <span class=if drive.trim_enabled == Some(true) { "emerald" } else { "muted" }>
                                        {match drive.trim_enabled { Some(true) => "Active", Some(false) => "Disabled", None => "Unknown" }}
                                    </span>
                                </span>
                                {drive.available_spare_pct.map(|sp| view! {
                                    <span><strong>"Spare Flash: "</strong><span class="metric-value">{format!("{sp}%")}</span></span>
                                })}
                            </div>
                        </div>
                    </div>

                    // Human-Readable SMART Diagnostics Table
                    <div class="card">
                        <div class="card-header-row">
                            <h2 class="card-title">"Human-Readable SMART Diagnostics"</h2>
                            <button
                                class=move || if show_raw_hex.get() { "btn btn-sm btn-primary" } else { "btn btn-sm btn-ghost" }
                                on:click=move |_| show_raw_hex.update(|v| *v = !*v)
                            >
                                {move || if show_raw_hex.get() { "Hide Raw Hex" } else { "Show Raw Hex" }}
                            </button>
                        </div>

                        {if drive.attributes.is_empty() {
                            view! {
                                <div class="empty-state">"No SMART attributes returned for this drive interface."</div>
                            }.into_any()
                        } else {
                            let rows = drive.attributes;
                            view! {
                                <div class="table-wrap">
                                    <table class="data-table">
                                        <thead>
                                            <tr>
                                                <th>"ID"</th>
                                                <th>"Attribute"</th>
                                                <th>"Decoded Value"</th>
                                                <Show when=move || show_raw_hex.get()>
                                                    <th>"Raw Hex"</th>
                                                    <th>"Cur / Wst / Thr"</th>
                                                </Show>
                                                <th>"Status"</th>
                                                <th>"Plain-English Assessment"</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {rows.into_iter().map(|row| {
                                                let sev_cls = severity_class(row.severity);
                                                let sev_lbl = severity_label(row.severity);
                                                let cwt = format!(
                                                    "{} / {} / {}",
                                                    row.current.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                                    row.worst.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                                    row.threshold.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                                );
                                                view! {
                                                    <tr>
                                                        <td class="metric-value muted">{row.id_hex}</td>
                                                        <td class="strong-cell">{row.name}</td>
                                                        <td class="metric-value cyan">{row.human_value}</td>
                                                        <Show when=move || show_raw_hex.get()>
                                                            <td class="metric-value muted">{row.raw_hex.clone()}</td>
                                                            <td class="metric-value muted">{cwt.clone()}</td>
                                                        </Show>
                                                        <td><span class=format!("chip {sev_cls}")>{sev_lbl}</span></td>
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
