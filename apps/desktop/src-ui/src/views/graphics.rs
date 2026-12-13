use crate::components::hardware_stage::{HardwareHeroStage, StageEffect, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::format_mb_gb;
use leptos::prelude::*;

#[component]
pub fn GraphicsView(state: AppState) -> impl IntoView {
    let render_test_active = RwSignal::new(false);

    let gpu_activity = Signal::derive(move || {
        let live = state.live_sample.get();
        let snap = state.snapshot.get();
        let temp = live
            .as_ref()
            .and_then(|l| l.gpu_temp_c)
            .or_else(|| {
                snap.as_ref()
                    .and_then(|s| s.gpus.first().and_then(|g| g.temp_c))
            })
            .unwrap_or(40.0);
        let load = live
            .as_ref()
            .and_then(|l| l.gpu_load_pct)
            .or_else(|| {
                snap.as_ref()
                    .and_then(|s| s.gpus.first().and_then(|g| g.load_pct))
            })
            .unwrap_or(15.0);
        ((temp / 95.0).max(load / 100.0)).clamp(0.15, 1.0)
    });

    let gpu_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.gpu_temp.is_empty() {
            list.push(TraceSeries {
                label: "Temp".into(),
                unit: "°C".into(),
                color: "#e8652c".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_clock_mhz.is_empty() {
            list.push(TraceSeries {
                label: "Clock".into(),
                unit: "MHz".into(),
                color: "#6fa8dc".into(),
                values: h.gpu_clock_mhz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "Power".into(),
                unit: "W".into(),
                color: "#9aa3b2".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        list
    });

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"Graphics"</h1>
                <span class="page-breadcrumb mono">"Graphics // GPU Deep-Dive"</span>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Detecting graphics adapters…"</div> }.into_any();
                };
                if snap.gpus.is_empty() {
                    return view! { <div class="panel empty-state">"No graphics adapters detected."</div> }.into_any();
                }

                let idx = state.selected_gpu_idx.get().min(snap.gpus.len() - 1);
                let gpu = snap.gpus[idx].clone();
                let live = state.live_sample.get();

                let live_temp = if idx == 0 { live.as_ref().and_then(|l| l.gpu_temp_c).or(gpu.temp_c) } else { gpu.temp_c };
                let live_clk = if idx == 0 { live.as_ref().and_then(|l| l.gpu_clock_mhz).or(gpu.core_clock_mhz) } else { gpu.core_clock_mhz };
                let live_pow = if idx == 0 { live.as_ref().and_then(|l| l.gpu_power_w).or(gpu.power_draw_w) } else { gpu.power_draw_w };
                let live_vram = if idx == 0 { live.as_ref().and_then(|l| l.gpu_vram_used_mb).or(gpu.vram_used_mb) } else { gpu.vram_used_mb };

                let temp_pct = live_temp.map(|t| t.clamp(0.0, 100.0)).unwrap_or(35.0);

                let rop_mismatch = match (gpu.rops, gpu.expected_rops) {
                    (Some(actual), Some(expected)) if actual < expected => Some((actual, expected)),
                    _ => None,
                };

                let pcie_cur = match (gpu.pcie_current_gen, gpu.pcie_current_width) {
                    (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
                    _ => "—".to_string(),
                };

                view! {
                    {(snap.gpus.len() > 1).then(|| view! {
                        <div class="tab-strip">
                            {snap.gpus.iter().enumerate().map(|(i, g)| {
                                let active = i == idx;
                                view! {
                                    <button
                                        class=if active { "tab-item active" } else { "tab-item" }
                                        on:click=move |_| state.selected_gpu_idx.set(i)
                                    >
                                        <span class="tab-item-title">{g.name.clone()}</span>
                                        <span class="tab-item-meta">
                                            {format!(
                                                "{} {}{}",
                                                format_mb_gb(g.vram_total_mb),
                                                g.vram_type,
                                                if g.is_integrated { " · Integrated" } else { "" }
                                            )}
                                        </span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    })}

                    {rop_mismatch.map(|(actual, expected)| view! {
                        <div class="notice notice-err">
                            <span>{format!("Missing ROPs detected: {actual} reported vs {expected} expected.")}</span>
                        </div>
                    })}

                    {gpu.fake_gpu_suspected.then(|| view! {
                        <div class="notice notice-err">
                            <span>{gpu.fake_gpu_reason.clone().unwrap_or_else(|| "PCI device ID does not match reported GPU name.".into())}</span>
                        </div>
                    })}

                    // Concept B Open-Canvas 3D Hero + HUD
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            image_src="assets/hero-gpu.webp"
                            alt="3D Graphics Card Render"
                            effect=StageEffect::Gpu
                            activity=gpu_activity
                            boost=Signal::derive(move || render_test_active.get())
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{gpu.name.clone()}</h2>
                                <span class="hud-badge mono">{format!("{} · ACTIVE", gpu.codename)}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                <StudioArcGauge
                                    pct=temp_pct
                                    value_text=live_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
                                    subtitle="Core".into()
                                    color="var(--accent)"
                                    size=164
                                />

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">
                                            {live_clk.map(|c| format!("{c} MHz")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">"Clock"</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {live_pow.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">"Power"</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {match live_vram {
                                                Some(u) => format!("{} / {}", format_mb_gb(u), format_mb_gb(gpu.vram_total_mb)),
                                                None => format_mb_gb(gpu.vram_total_mb),
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">"VRAM"</span>
                                    </div>
                                </div>
                            </div>

                            <div>
                                <button
                                    class=move || if render_test_active.get() { "btn btn-danger" } else { "btn btn-primary" }
                                    on:click=move |_| render_test_active.update(|v| *v = !*v)
                                >
                                    {move || if render_test_active.get() { "■ Stop Render Test" } else { "▶ Wake PCIe / Render Test" }}
                                </button>
                            </div>
                        </div>
                    </div>

                    // Bottom 2 Frosted-Glass Panels (Concept B)
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Specifications"</h3>
                            </div>
                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Architecture"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{gpu.architecture.clone()}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Shaders / ROPs"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {format!(
                                            "{} / {}",
                                            gpu.shaders.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.rops.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Interface"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{pcie_cur}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"ReBAR"</span>
                                    <span class=if gpu.rebar_enabled == Some(true) { "kv-v ok-text" } else { "kv-v" }>
                                        {match gpu.rebar_enabled {
                                            Some(true) => "✓ Enabled",
                                            Some(false) => "Disabled",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Driver Version"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{gpu.driver_version.clone()}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Bus & Bandwidth"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {format!(
                                            "{} · {}",
                                            gpu.bus_width_bits.map(|b| format!("{b}-bit")).unwrap_or_else(|| "—".into()),
                                            gpu.bandwidth_gbps.map(|bw| format!("{bw:.0} GB/s")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live Telemetry"</h3>
                                <span class="faint mono" style="font-size: 11.5px;">"Temp · Clock · Power"</span>
                            </div>
                            <OscilloscopeCanvas traces=gpu_traces theme=state.theme height_px=175 show_legend=true/>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
