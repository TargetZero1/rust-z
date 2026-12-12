use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{format_mb_gb, vendor_class};
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

type RafClosureSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

/// Built-in lightweight animated `<canvas>` render stress widget to wake PCIe ASPM link power state.
#[component]
fn GpuRenderTestCanvas(running: RwSignal<bool>) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let fps_readout = RwSignal::new(0.0f64);

    Effect::new(move |_| {
        if !running.get() {
            fps_readout.set(0.0);
            return;
        }
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Ok(Some(ctx_val)) = canvas.get_context("2d") else {
            return;
        };
        let Ok(ctx) = ctx_val.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
            return;
        };

        let active = Arc::new(AtomicBool::new(true));
        let active_cleanup = active.clone();
        on_cleanup(move || {
            active_cleanup.store(false, Ordering::Relaxed);
        });

        let cb_slot: RafClosureSlot = Rc::new(RefCell::new(None));
        let cb_slot_clone = cb_slot.clone();
        let last_ts = Rc::new(RefCell::new(0.0f64));
        let frame_count = Rc::new(RefCell::new(0u32));

        let active_loop = active.clone();
        *cb_slot.borrow_mut() = Some(Closure::new(move |ts: f64| {
            if !active_loop.load(Ordering::Relaxed) || !running.get_untracked() {
                *cb_slot_clone.borrow_mut() = None;
                return;
            }

            let w = 360.0f64;
            let h = 156.0f64;
            if canvas.width() != w as u32 {
                canvas.set_width(w as u32);
                canvas.set_height(h as u32);
            }

            // Animated procedural geometric plasma & rotating vector rings (keeps GPU compositor active)
            ctx.set_fill_style_str("#090B0E");
            ctx.fill_rect(0.0, 0.0, w, h);

            let t = ts * 0.0022;
            let cx = w * 0.5;
            let cy = h * 0.5;
            for ring in 0..24 {
                let r_f = ring as f64;
                let radius = 14.0 + r_f * 5.2 + (t * 2.0 + r_f * 0.45).sin() * 6.0;
                let hue = ((t * 48.0 + r_f * 11.0) % 360.0).abs();
                let color = format!("hsla({hue:.0}, 86%, 56%, 0.45)");
                ctx.begin_path();
                ctx.set_stroke_style_str(&color);
                ctx.set_line_width(1.6);
                let _ = ctx.arc(
                    cx + (t * 1.1 + r_f * 0.25).cos() * 28.0,
                    cy + (t * 1.4 + r_f * 0.22).sin() * 14.0,
                    radius.max(2.0),
                    t + r_f * 0.15,
                    t + r_f * 0.15 + std::f64::consts::PI * 1.45,
                );
                ctx.stroke();
            }

            // Wireframe star burst rays
            ctx.begin_path();
            ctx.set_stroke_style_str("rgba(34, 211, 238, 0.35)");
            ctx.set_line_width(1.0);
            for k in 0..32 {
                let ang = t * 0.9 + (k as f64) * (std::f64::consts::TAU / 32.0);
                let len = 46.0 + ((t * 3.0 + k as f64).sin() * 22.0);
                ctx.move_to(cx, cy);
                ctx.line_to(cx + ang.cos() * len * 1.6, cy + ang.sin() * len);
            }
            ctx.stroke();

            // Update FPS readout every ~0.5s
            *frame_count.borrow_mut() += 1;
            let prev = *last_ts.borrow();
            if prev == 0.0 {
                *last_ts.borrow_mut() = ts;
            } else if ts - prev >= 500.0 {
                let fps = (*frame_count.borrow() as f64) * 1000.0 / (ts - prev);
                fps_readout.set(fps);
                *frame_count.borrow_mut() = 0;
                *last_ts.borrow_mut() = ts;
            }

            if let Some(win) = web_sys::window()
                && let Some(cb) = cb_slot_clone.borrow().as_ref()
            {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }));

        if let Some(win) = web_sys::window()
            && let Some(cb) = cb_slot.borrow().as_ref()
        {
            let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
        }
    });

    view! {
        <div class="render-test-box">
            <canvas node_ref=canvas_ref class="render-test-canvas" width="360" height="156"></canvas>
            <div class="render-test-overlay metric-value">
                {move || format!("ASPM WAKE LOAD · {:.0} FPS", fps_readout.get())}
            </div>
        </div>
    }
}

#[component]
pub fn GraphicsView(state: AppState) -> impl IntoView {
    let render_test_active = RwSignal::new(false);

    let gpu_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.gpu_temp.is_empty() {
            list.push(TraceSeries {
                label: "Core Temp".into(),
                unit: "°C".into(),
                color: "#22D3EE".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_hotspot.is_empty() {
            list.push(TraceSeries {
                label: "Hot Spot".into(),
                unit: "°C".into(),
                color: "#FF6B2C".into(),
                values: h.gpu_hotspot.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(110.0),
            });
        }
        if !h.gpu_clock_mhz.is_empty() {
            list.push(TraceSeries {
                label: "GPU Clock".into(),
                unit: "MHz".into(),
                color: "#10B981".into(),
                values: h.gpu_clock_mhz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "Board Power".into(),
                unit: "W".into(),
                color: "#F59E0B".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_fan_pct.is_empty() {
            list.push(TraceSeries {
                label: "Fan Speed".into(),
                unit: "%".into(),
                color: "#A78BFA".into(),
                values: h.gpu_fan_pct.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_vram_gb.is_empty() {
            list.push(TraceSeries {
                label: "VRAM Used".into(),
                unit: "GB".into(),
                color: "#F472B6".into(),
                values: h.gpu_vram_gb.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        list
    });

    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"Graphics (GPU) Telemetry & Bus Inspector"</h1>
                    <p class="view-subtitle">"Silicon ROP/TMU verification, PCIe link negotiation, Resizable BAR & live multi-trace oscilloscope"</p>
                </div>
                <div class="header-actions">
                    <button
                        class=move || if render_test_active.get() { "btn btn-orange" } else { "btn btn-ghost" }
                        on:click=move |_| render_test_active.update(|v| *v = !*v)
                    >
                        {move || if render_test_active.get() { "■ Stop GPU Render Test" } else { "▶ GPU Render Test (Wake PCIe)" }}
                    </button>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="card empty-state">"Detecting graphics adapters…"</div> }.into_any();
                };
                if snap.gpus.is_empty() {
                    return view! { <div class="card empty-state">"No graphics adapters reported by backend."</div> }.into_any();
                }

                let idx = state.selected_gpu_idx.get().min(snap.gpus.len() - 1);
                let gpu = snap.gpus[idx].clone();
                let v_cls = vendor_class(&gpu.vendor);
                let live = state.live_sample.get();

                let live_temp = if idx == 0 { live.as_ref().and_then(|l| l.gpu_temp_c).or(gpu.temp_c) } else { gpu.temp_c };
                let live_hot = if idx == 0 { live.as_ref().and_then(|l| l.gpu_hotspot_c).or(gpu.hotspot_temp_c) } else { gpu.hotspot_temp_c };
                let live_clk = if idx == 0 { live.as_ref().and_then(|l| l.gpu_clock_mhz).or(gpu.core_clock_mhz) } else { gpu.core_clock_mhz };
                let live_pow = if idx == 0 { live.as_ref().and_then(|l| l.gpu_power_w).or(gpu.power_draw_w) } else { gpu.power_draw_w };
                let live_fan = if idx == 0 { live.as_ref().and_then(|l| l.gpu_fan_pct).or(gpu.fan_speed_pct) } else { gpu.fan_speed_pct };
                let live_load = if idx == 0 { live.as_ref().and_then(|l| l.gpu_load_pct).or(gpu.load_pct) } else { gpu.load_pct };
                let live_vram = if idx == 0 { live.as_ref().and_then(|l| l.gpu_vram_used_mb).or(gpu.vram_used_mb) } else { gpu.vram_used_mb };

                let rop_mismatch = match (gpu.rops, gpu.expected_rops) {
                    (Some(actual), Some(expected)) if actual < expected => Some((actual, expected)),
                    _ => None,
                };

                let pcie_cur = match (gpu.pcie_current_gen, gpu.pcie_current_width) {
                    (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
                    _ => "PCIe —".to_string(),
                };
                let pcie_max = match (gpu.pcie_max_gen, gpu.pcie_max_width) {
                    (Some(g), Some(w)) => format!("Max {g}.0 x{w}"),
                    _ => "Max —".to_string(),
                };
                let pcie_degraded = matches!(
                    (gpu.pcie_current_width, gpu.pcie_max_width),
                    (Some(cw), Some(mw)) if cw < mw
                );

                view! {
                    // Multi-GPU Switcher
                    {(snap.gpus.len() > 1).then(|| view! {
                        <div class="switcher-bar">
                            {snap.gpus.iter().enumerate().map(|(i, g)| {
                                let active = i == idx;
                                view! {
                                    <button
                                        class=if active { "switcher-pill active" } else { "switcher-pill" }
                                        on:click=move |_| state.selected_gpu_idx.set(i)
                                    >
                                        <span class="metric-value">{format!("GPU {i}")}</span>
                                        <span>{g.name.clone()}</span>
                                        {g.is_integrated.then(|| view! { <span class="chip chip-subtle">"iGPU"</span> })}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    })}

                    // Missing-ROP or Fake GPU Critical Alerts
                    {rop_mismatch.map(|(actual, expected)| view! {
                        <div class="alert-banner alert-critical">
                            <strong>"CRITICAL · MISSING ROPs DETECTED: "</strong>
                            <span>{format!("This silicon reports {actual} ROPs instead of the expected {expected} ROPs (known RTX 50-series / silicon binning defect). Verify warranty RMA eligibility.")}</span>
                        </div>
                    })}

                    {gpu.fake_gpu_suspected.then(|| view! {
                        <div class="alert-banner alert-critical">
                            <strong>"COUNTERFEIT / FLASHED GPU WARNING: "</strong>
                            <span>{gpu.fake_gpu_reason.clone().unwrap_or_else(|| "PCI device ID & hardware capabilities do not match reported marketing name.".into())}</span>
                        </div>
                    })}

                    // Vendor-accented Hero Card
                    <div class=format!("card die-hero-card {v_cls}")>
                        <div class="die-hero-top">
                            <div class="die-identity">
                                <div class="die-badges">
                                    <span class="die-pill">
                                        {format!("{} · {} · {}", gpu.architecture, gpu.codename, gpu.process_nm)}
                                    </span>
                                    <span class=if pcie_degraded { "chip sev-caution" } else { "chip sev-optimal" }>
                                        {format!("{pcie_cur} @ {pcie_max}")}
                                    </span>
                                    <span class=match gpu.rebar_enabled {
                                        Some(true) => "chip sev-optimal",
                                        Some(false) => "chip sev-caution",
                                        None => "chip chip-subtle",
                                    }>
                                        {match gpu.rebar_enabled {
                                            Some(true) => "ReBAR Enabled",
                                            Some(false) => "ReBAR Disabled",
                                            None => "ReBAR Unknown",
                                        }}
                                    </span>
                                    {gpu.is_integrated.then(|| view! { <span class="chip chip-subtle">"Integrated"</span> })}
                                </div>
                                <h2 class="die-brand">{gpu.name.clone()}</h2>
                                <div class="die-meta-line metric-value">
                                    {format!(
                                        "Subvendor {} · PCI {:04X}:{:04X} (Rev {:02X}) · VBIOS {} · Driver {}",
                                        gpu.subvendor,
                                        gpu.vendor_id,
                                        gpu.device_id,
                                        gpu.revision,
                                        gpu.vbios_version.clone().unwrap_or_else(|| "—".into()),
                                        gpu.driver_version
                                    )}
                                </div>
                            </div>

                            <div class="die-live-box">
                                <div class="die-stat">
                                    <span class="stat-label">"CORE / HOTSPOT"</span>
                                    <span class="stat-big metric-value cyan">
                                        {live_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="stat-sub metric-value">
                                        {live_hot.map(|h| format!("Hotspot {h:.0}°C")).unwrap_or_else(|| "Hotspot —".into())}
                                    </span>
                                </div>
                                <div class="die-stat">
                                    <span class="stat-label">"CLOCK / LOAD"</span>
                                    <span class="stat-big metric-value">
                                        {live_clk.map(|c| format!("{c} MHz")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="stat-sub metric-value">
                                        {live_load.map(|l| format!("Load {l:.0}%")).unwrap_or_else(|| "Load —".into())}
                                    </span>
                                </div>
                                <div class="die-stat">
                                    <span class="stat-label">"POWER / FAN"</span>
                                    <span class="stat-big metric-value orange">
                                        {live_pow.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="stat-sub metric-value">
                                        {format!(
                                            "Fan {} · Limit {}",
                                            live_fan.map(|f| format!("{f}%")).unwrap_or_else(|| "—".into()),
                                            gpu.power_limit_w.map(|l| format!("{l:.0}W")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                            </div>
                        </div>

                        <Show when=move || render_test_active.get()>
                            <div class="render-test-drawer">
                                <GpuRenderTestCanvas running=render_test_active/>
                                <div class="render-test-caption">
                                    <strong>"PCIe Link Wake / Render Load Active"</strong>
                                    <p class="muted">"Continuous 2D hardware-accelerated canvas loop forces PCIe link out of low-power Gen1/Gen2 ASPM sleep so you can verify full x16 negotiation."</p>
                                </div>
                            </div>
                        </Show>
                    </div>

                    // Specs Grid + Live Multi-Trace Sensor Oscilloscope
                    <div class="bento-gpu">
                        <div class="card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Silicon & Memory Specifications"</h2>
                                <span class="muted small-label">{gpu.directx_level.clone()}</span>
                            </div>

                            <div class="spec-grid">
                                <div class="spec-row">
                                    <span class="spec-k">"Shaders / TMUs / ROPs"</span>
                                    <span class="spec-v metric-value">
                                        {format!(
                                            "{} / {} / {}{}",
                                            gpu.shaders.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.tmus.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.rops.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.expected_rops.map(|e| format!(" (Exp {e})")).unwrap_or_default()
                                        )}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"VRAM Capacity & Type"</span>
                                    <span class="spec-v metric-value cyan">
                                        {format!("{} {}", format_mb_gb(gpu.vram_total_mb), gpu.vram_type)}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"VRAM Used"</span>
                                    <span class="spec-v metric-value">
                                        {live_vram.map(|v| format!("{} / {}", format_mb_gb(v), format_mb_gb(gpu.vram_total_mb))).unwrap_or_else(|| "—".into())}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"Memory Bus & Bandwidth"</span>
                                    <span class="spec-v metric-value">
                                        {format!(
                                            "{} · {}",
                                            gpu.bus_width_bits.map(|b| format!("{b}-bit")).unwrap_or_else(|| "—".into()),
                                            gpu.bandwidth_gbps.map(|bw| format!("{bw:.1} GB/s")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"Memory Clock / Temp"</span>
                                    <span class="spec-v metric-value">
                                        {format!(
                                            "{} · {}",
                                            gpu.mem_clock_mhz.map(|c| format!("{c} MHz")).unwrap_or_else(|| "—".into()),
                                            gpu.mem_temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"Driver Version & Date"</span>
                                    <span class="spec-v metric-value">
                                        {format!("{} ({})", gpu.driver_version, gpu.driver_date.clone().unwrap_or_else(|| "—".into()))}
                                    </span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"PerfCap Reason"</span>
                                    <span class="spec-v">{gpu.perf_cap_reason.clone().unwrap_or_else(|| "None / Idle".into())}</span>
                                </div>
                            </div>

                            <div class="isa-section">
                                <h3 class="sub-section-title">"Supported Graphics & Compute APIs"</h3>
                                <div class="isa-matrix">
                                    {gpu.apis.into_iter().map(|api| view! {
                                        <span class="isa-pill isa-pill-hot">{api}</span>
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>

                        <div class="card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Live Multi-Trace Sensor Oscilloscope"</h2>
                                <span class="chip chip-subtle">"60fps Canvas2D"</span>
                            </div>
                            <OscilloscopeCanvas traces=gpu_traces theme=state.theme height_px=210 show_legend=true/>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
