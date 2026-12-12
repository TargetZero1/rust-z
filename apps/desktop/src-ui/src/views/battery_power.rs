use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{format_minutes_hm, mask_serial};
use leptos::prelude::*;

#[component]
pub fn BatteryPowerView(state: AppState) -> impl IntoView {
    let battery_watt_traces = Signal::derive(move || {
        let h = state.history.get();
        vec![TraceSeries {
            label: "Power Rate".into(),
            unit: "W".into(),
            color: "#d97745".into(),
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
            color: "#d97745".into(),
            values: h.gpu_power_w.iter().copied().collect(),
            fixed_min: Some(0.0),
            fixed_max: None,
        }]
    });

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Battery & Power"</h1>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="empty-state">"Reading power and battery state…"</div> }.into_any();
                };
                let bat = snap.battery;
                let live = state.live_sample.get();
                let power_saver = bat.power_plan.to_ascii_lowercase().contains("power saver");

                if !bat.present {
                    let cpu_w = snap.cpu.package_power_w.unwrap_or(0.0);
                    let gpu_w = live.as_ref().and_then(|l| l.gpu_power_w)
                        .or_else(|| snap.gpus.first().and_then(|g| g.power_draw_w))
                        .unwrap_or(0.0);
                    let total_est_w = cpu_w + gpu_w;

                    return view! {
                        {power_saver.then(|| view! {
                            <div class="notice notice-warn">
                                <span>"Windows Power Saver plan is active, which limits peak CPU boost clocks."</span>
                            </div>
                        })}

                        <section class="section">
                            <div>
                                <h2 class="hero-model">"AC Power"</h2>
                                <p class="hero-subline">"No internal battery detected."</p>
                            </div>
                            <div class="metrics-strip">
                                <div class="metric-item">
                                    <span class="metric-label">"Power Plan"</span>
                                    <span class="metric-big">{bat.power_plan.clone()}</span>
                                </div>
                                <div class="metric-item">
                                    <span class="metric-label">"Est. CPU + GPU Draw"</span>
                                    <span class="metric-big mono">
                                        {if total_est_w > 0.1 { format!("{total_est_w:.1} W") } else { "—".into() }}
                                    </span>
                                </div>
                            </div>
                        </section>

                        <section class="section">
                            <div class="section-head">
                                <h3 class="section-title">"Live GPU Power"</h3>
                            </div>
                            <OscilloscopeCanvas traces=desktop_power_traces theme=state.theme height_px=170 show_legend=true/>
                        </section>
                    }.into_any();
                }

                let live_w = live.as_ref().and_then(|l| l.battery_power_w).or(bat.power_rate_w);
                let live_charge = live.as_ref().and_then(|l| l.battery_charge_pct).unwrap_or(bat.charge_pct);
                let full_ratio = if bat.design_capacity_mwh > 0 {
                    (bat.full_charge_capacity_mwh as f32 / bat.design_capacity_mwh as f32 * 100.0).clamp(0.0, 100.0)
                } else {
                    bat.health_pct
                };
                let masked = state.mask_serials_ui.get();
                let status_txt = if bat.charging {
                    "Charging"
                } else if bat.on_ac {
                    "On AC Power"
                } else {
                    "On Battery"
                };

                view! {
                    {power_saver.then(|| view! {
                        <div class="notice notice-warn">
                            <span>"Windows Power Saver plan is active and may throttle CPU boost clocks."</span>
                        </div>
                    })}

                    <section class="section">
                        <div class="section-head">
                            <div>
                                <h2 class="hero-model">{format!("{:.1}% Capacity · Grade {}", bat.health_pct, bat.grade)}</h2>
                                <p class="hero-subline">
                                    {format!("{} {} · {} · {}", bat.manufacturer, bat.name, status_txt, bat.power_plan)}
                                </p>
                            </div>
                        </div>

                        <div class="metrics-strip">
                            <div class="metric-item">
                                <span class="metric-label">"Charge"</span>
                                <span class="metric-big mono">{format!("{live_charge:.0}%")}</span>
                                <span class="metric-sub mono">{format!("{} mWh", bat.current_capacity_mwh)}</span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Cycle Count"</span>
                                <span class="metric-big mono">
                                    {bat.cycle_count.map(|c| c.to_string()).unwrap_or_else(|| "—".into())}
                                </span>
                                <span class="metric-sub">{format!("{:.1}% wear", bat.wear_pct)}</span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Power Rate"</span>
                                <span class="metric-big mono">
                                    {live_w.map(|w| format!("{w:+.1} W")).unwrap_or_else(|| "—".into())}
                                </span>
                                <span class="metric-sub mono">
                                    {bat.voltage_mv.map(|v| format!("{:.2} V", v as f32 / 1000.0)).unwrap_or_else(|| "—".into())}
                                </span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Remaining"</span>
                                <span class="metric-big mono">
                                    {bat.estimated_minutes.map(format_minutes_hm).unwrap_or_else(|| if bat.on_ac { "AC".into() } else { "—".into() })}
                                </span>
                                <span class="metric-sub">{bat.chemistry.clone()}</span>
                            </div>
                        </div>

                        <div style="display: flex; flex-direction: column; gap: 8px; margin-top: 6px;">
                            <div class="section-head" style="font-size: 12.5px;">
                                <span class="muted">"Full Charge vs Design Capacity"</span>
                                <span class="mono">{format!("{} / {} mWh ({full_ratio:.1}%)", bat.full_charge_capacity_mwh, bat.design_capacity_mwh)}</span>
                            </div>
                            <div class="decay-bar">
                                <div class="decay-usable" style=format!("width: {full_ratio:.1}%;")></div>
                                <div class="decay-lost" style=format!("width: {:.1}%;", (100.0 - full_ratio).max(0.0))></div>
                            </div>
                        </div>
                    </section>

                    <section class="section">
                        <div class="section-head">
                            <h3 class="section-title">"Pack Details"</h3>
                        </div>
                        <div class="kv-list">
                            <div class="kv-row">
                                <span class="kv-k">"Manufacturer"</span>
                                <span class="kv-v">{bat.manufacturer.clone()}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Model"</span>
                                <span class="kv-v mono">{bat.name.clone()}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Chemistry"</span>
                                <span class="kv-v">{bat.chemistry.clone()}</span>
                            </div>
                            <div class="kv-row">
                                <span class="kv-k">"Serial Number"</span>
                                <span class="kv-v mono">{mask_serial(&bat.serial_number, masked)}</span>
                            </div>
                        </div>
                    </section>

                    <section class="section">
                        <div class="section-head">
                            <h3 class="section-title">"Live Power Rate"</h3>
                        </div>
                        <OscilloscopeCanvas traces=battery_watt_traces theme=state.theme height_px=170 show_legend=true/>
                    </section>
                }.into_any()
            }}
        </div>
    }
}
