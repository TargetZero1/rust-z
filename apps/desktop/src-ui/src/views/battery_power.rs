use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{format_minutes_hm, mask_serial};
use leptos::prelude::*;

#[component]
pub fn BatteryPowerView(state: AppState) -> impl IntoView {
    let battery_watt_traces = Signal::derive(move || {
        let h = state.history.get();
        vec![TraceSeries {
            label: "Battery Power Rate".into(),
            unit: "W".into(),
            color: "#22D3EE".into(),
            values: h.battery_power_w.iter().copied().collect(),
            fixed_min: None,
            fixed_max: None,
        }]
    });

    let desktop_power_traces = Signal::derive(move || {
        let h = state.history.get();
        vec![TraceSeries {
            label: "GPU Board Draw".into(),
            unit: "W".into(),
            color: "#FF6B2C".into(),
            values: h.gpu_power_w.iter().copied().collect(),
            fixed_min: Some(0.0),
            fixed_max: None,
        }]
    });

    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"Battery Health & Power Telemetry"</h1>
                    <p class="view-subtitle">"Cell wear capacity decay, cycle count, live charge/discharge wattage & Windows power profile"</p>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="card empty-state">"Reading ACPI power & battery state…"</div> }.into_any();
                };
                let bat = snap.battery;
                let live = state.live_sample.get();
                let power_saver = bat.power_plan.to_ascii_lowercase().contains("power saver");

                if !bat.present {
                    // Desktop AC Power View
                    let cpu_w = snap.cpu.package_power_w.unwrap_or(0.0);
                    let gpu_w = live.as_ref().and_then(|l| l.gpu_power_w)
                        .or_else(|| snap.gpus.first().and_then(|g| g.power_draw_w))
                        .unwrap_or(0.0);
                    let total_est_w = cpu_w + gpu_w;

                    return view! {
                        <div class="view-stack">
                            {power_saver.then(|| view! {
                                <div class="alert-banner alert-caution">
                                    <strong>"POWER SAVER PLAN ACTIVE: "</strong>
                                    <span>"Windows is currently set to 'Power Saver', which throttles CPU boost clocks and PCIe wake latency. Switch to Balanced or High Performance."</span>
                                </div>
                            })}

                            <div class="card desktop-power-hero">
                                <div class="desktop-power-left">
                                    <span class="chip sev-optimal">"DESKTOP AC POWER"</span>
                                    <h2 class="die-brand">"Mains AC Power Supply Detected"</h2>
                                    <p class="muted">"No internal battery pack reported (Desktop / Workstation form factor). Live telemetry tracks estimated CPU + GPU package draw."</p>
                                </div>
                                <div class="die-live-box">
                                    <div class="die-stat">
                                        <span class="stat-label">"ACTIVE POWER PLAN"</span>
                                        <span class=if power_saver { "stat-big amber" } else { "stat-big emerald" }>
                                            {bat.power_plan.clone()}
                                        </span>
                                    </div>
                                    <div class="die-stat">
                                        <span class="stat-label">"EST. CPU + GPU DRAW"</span>
                                        <span class="stat-big metric-value orange">
                                            {if total_est_w > 0.1 { format!("{total_est_w:.1} W") } else { "—".into() }}
                                        </span>
                                        <span class="stat-sub metric-value">
                                            {format!(
                                                "CPU {} · GPU {}",
                                                snap.cpu.package_power_w.map(|w| format!("{w:.1}W")).unwrap_or_else(|| "—".into()),
                                                if gpu_w > 0.0 { format!("{gpu_w:.1}W") } else { "—".into() }
                                            )}
                                        </span>
                                    </div>
                                </div>
                            </div>

                            <div class="card">
                                <div class="card-header-row">
                                    <h2 class="card-title">"Live GPU Board Power Curve"</h2>
                                    <span class="chip chip-subtle">"Canvas2D Trace"</span>
                                </div>
                                <OscilloscopeCanvas traces=desktop_power_traces theme=state.theme height_px=190 show_legend=true/>
                            </div>
                        </div>
                    }.into_any();
                }

                // Laptop Battery Mode
                let live_w = live.as_ref().and_then(|l| l.battery_power_w).or(bat.power_rate_w);
                let live_charge = live.as_ref().and_then(|l| l.battery_charge_pct).unwrap_or(bat.charge_pct);
                let grade_cls = match bat.grade.as_str() {
                    "A+" | "A" => "grade-badge grade-good",
                    "B" | "C" => "grade-badge grade-warn",
                    _ => "grade-badge grade-bad",
                };
                let full_ratio = if bat.design_capacity_mwh > 0 {
                    (bat.full_charge_capacity_mwh as f32 / bat.design_capacity_mwh as f32 * 100.0).clamp(0.0, 100.0)
                } else {
                    bat.health_pct
                };
                let masked = state.mask_serials_ui.get();

                view! {
                    <div class="view-stack">
                        {power_saver.then(|| view! {
                            <div class="alert-banner alert-caution">
                                <strong>"POWER SAVER PLAN ACTIVE: "</strong>
                                <span>"Windows Power Saver reduces CPU peak clocks to extend battery life."</span>
                            </div>
                        })}

                        <div class="bento-battery">
                            <div class="card battery-hero-card">
                                <div class="battery-grade-row">
                                    <div class=grade_cls>
                                        <span class="grade-letter">{bat.grade.clone()}</span>
                                        <span class="grade-sub">"GRADE"</span>
                                    </div>
                                    <div class="battery-hero-info">
                                        <div class="die-badges">
                                            <span class=if bat.charging { "chip sev-optimal" } else if bat.on_ac { "chip chip-subtle" } else { "chip sev-info" }>
                                                {if bat.charging { "CHARGING" } else if bat.on_ac { "ON AC POWER" } else { "DISCHARGING" }}
                                            </span>
                                            <span class="chip chip-subtle">{bat.chemistry.clone()}</span>
                                            <span class=if power_saver { "chip sev-caution" } else { "chip chip-subtle" }>
                                                {bat.power_plan.clone()}
                                            </span>
                                        </div>
                                        <h2 class="die-brand">{format!("{} · {}", bat.manufacturer, bat.name)}</h2>
                                        <p class="muted metric-value">
                                            {format!(
                                                "Health {:.1}% (Wear {:.1}%) · Serial {}",
                                                bat.health_pct,
                                                bat.wear_pct,
                                                mask_serial(&bat.serial_number, masked)
                                            )}
                                        </p>
                                    </div>
                                </div>

                                // Design vs Full Charge mWh Visual Decay Bar
                                <div class="decay-section">
                                    <div class="pillar-meta">
                                        <span>"Design vs Full Charge Capacity (mWh Decay)"</span>
                                        <span class="metric-value cyan">
                                            {format!("{} / {} mWh ({full_ratio:.1}%)", bat.full_charge_capacity_mwh, bat.design_capacity_mwh)}
                                        </span>
                                    </div>
                                    <div class="decay-bar-outer">
                                        <div class="decay-bar-full" style=format!("width: {full_ratio:.1}%;")>
                                            <span class="decay-label metric-value">{format!("Usable {:.1}%", full_ratio)}</span>
                                        </div>
                                        <div class="decay-bar-lost" style=format!("width: {:.1}%;", (100.0 - full_ratio).max(0.0))></div>
                                    </div>

                                    <div class="pillar-meta" style="margin-top: 12px;">
                                        <span>"Current State of Charge"</span>
                                        <span class="metric-value emerald">
                                            {format!("{live_charge:.0}% ({} mWh)", bat.current_capacity_mwh)}
                                        </span>
                                    </div>
                                    <div class="progress-track progress-thick">
                                        <div class="progress-fill" style=format!("width: {live_charge:.0}%; background: var(--emerald);")></div>
                                    </div>
                                </div>

                                <div class="vitals-grid-4">
                                    <div class="vital-tile">
                                        <span class="stat-label">"CYCLE COUNT"</span>
                                        <span class="metric-value vital-val">
                                            {bat.cycle_count.map(|c| c.to_string()).unwrap_or_else(|| "—".into())}
                                        </span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"POWER RATE"</span>
                                        <span class="metric-value orange vital-val">
                                            {live_w.map(|w| format!("{w:+.1} W")).unwrap_or_else(|| "—".into())}
                                        </span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"PACK VOLTAGE"</span>
                                        <span class="metric-value vital-val">
                                            {bat.voltage_mv.map(|v| format!("{:.2} V", v as f32 / 1000.0)).unwrap_or_else(|| "—".into())}
                                        </span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"EST. RUNTIME"</span>
                                        <span class="metric-value cyan vital-val">
                                            {bat.estimated_minutes.map(format_minutes_hm).unwrap_or_else(|| if bat.on_ac { "AC".into() } else { "—".into() })}
                                        </span>
                                    </div>
                                </div>
                            </div>

                            <div class="card">
                                <div class="card-header-row">
                                    <h2 class="card-title">"Live Charge / Discharge Wattage Curve"</h2>
                                    <span class="chip chip-subtle">"+W Charge / −W Drain"</span>
                                </div>
                                <OscilloscopeCanvas traces=battery_watt_traces theme=state.theme height_px=220 show_legend=true/>
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
