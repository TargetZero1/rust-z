use crate::components::hardware_stage::{HardwareHeroStage, StageEffect, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{format_minutes_hm, mask_serial, score_color};
use leptos::prelude::*;

#[component]
pub fn BatteryPowerView(state: AppState) -> impl IntoView {
    let battery_activity = Signal::derive(move || {
        let pct = state
            .live_sample
            .get()
            .and_then(|l| l.battery_charge_pct)
            .or_else(|| state.snapshot.get().map(|s| s.battery.charge_pct))
            .unwrap_or(50.0);
        (pct / 100.0).clamp(0.18, 1.0)
    });

    let battery_watt_traces = Signal::derive(move || {
        let h = state.history.get();
        vec![TraceSeries {
            label: "Power Rate".into(),
            unit: "W".into(),
            color: "#e8652c".into(),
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
            color: "#e8652c".into(),
            values: h.gpu_power_w.iter().copied().collect(),
            fixed_min: Some(0.0),
            fixed_max: None,
        }]
    });

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"Battery & Power"</h1>
                <span class="page-breadcrumb mono">"Power // Cell Health & Telemetry"</span>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Reading power and battery state…"</div> }.into_any();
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
                                <span>"Windows Power Saver plan is active, limiting peak CPU boost clocks."</span>
                            </div>
                        })}

                        <div class="panel">
                            <h2 class="hud-model">"Mains AC Power"</h2>
                            <p class="muted" style="margin: 0;">"No internal battery pack detected (Desktop / Workstation)."</p>
                            <div class="metrics-strip">
                                <div class="metric-cell">
                                    <span class="micro-label">"Power Plan"</span>
                                    <span class="metric-big">{bat.power_plan.clone()}</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Est. CPU + GPU Draw"</span>
                                    <span class="metric-big mono">
                                        {if total_est_w > 0.1 { format!("{total_est_w:.1} W") } else { "—".into() }}
                                    </span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live GPU Power"</h3>
                            </div>
                            <OscilloscopeCanvas traces=desktop_power_traces theme=state.theme height_px=175 show_legend=true/>
                        </div>
                    }.into_any();
                }

                let live_w = live.as_ref().and_then(|l| l.battery_power_w).or(bat.power_rate_w);
                let live_charge = live.as_ref().and_then(|l| l.battery_charge_pct).unwrap_or(bat.charge_pct);
                let masked = state.mask_serials_ui.get();
                let status_txt = if bat.charging {
                    "Charging"
                } else if bat.on_ac {
                    "Plugged In"
                } else {
                    "On Battery"
                };

                view! {
                    {power_saver.then(|| view! {
                        <div class="notice notice-warn">
                            <span>"Windows Power Saver plan is active and may throttle CPU boost clocks."</span>
                        </div>
                    })}

                    // Concept B Open-Canvas 3D Sculpted Battery Pack Hero + HUD
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            image_src="assets/hero-battery.webp"
                            alt="3D Multi-Cell Battery Pack"
                            effect=StageEffect::Battery
                            activity=battery_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{format!("Grade {} · {:.1}% Capacity", bat.grade, bat.health_pct)}</h2>
                                <span class="hud-badge mono">{format!("{status_txt} · {}", bat.power_plan)}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                <StudioArcGauge
                                    pct=bat.health_pct
                                    value_text=format!("{:.0}%", bat.health_pct)
                                    subtitle=format!("Grade {}", bat.grade)
                                    color=score_color(bat.health_pct.round() as u8)
                                    size=164
                                />

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">{format!("{live_charge:.0}%")}</span>
                                        <span class="hud-stat-lbl">{format!("Charge · {} mWh", bat.current_capacity_mwh)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {bat.cycle_count.map(|c| format!("{c} cycles")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">{format!("Wear {:.1}%", bat.wear_pct)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {live_w.map(|w| format!("{w:+.1} W")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {bat.estimated_minutes.map(format_minutes_hm).unwrap_or_else(|| if bat.on_ac { "AC Connected".into() } else { "Power Rate".into() })}
                                        </span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Pack Specifications"</h3>
                            </div>
                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Manufacturer"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{bat.manufacturer.clone()}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Model"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{bat.name.clone()}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Chemistry"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{bat.chemistry.clone()}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Voltage"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {bat.voltage_mv.map(|v| format!("{:.2} V", v as f32 / 1000.0)).unwrap_or_else(|| "—".into())}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Full / Design Capacity"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {format!("{} / {} mWh", bat.full_charge_capacity_mwh, bat.design_capacity_mwh)}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Serial Number"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{mask_serial(&bat.serial_number, masked)}</span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live Power Rate"</h3>
                            </div>
                            <OscilloscopeCanvas traces=battery_watt_traces theme=state.theme height_px=175 show_legend=true/>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
