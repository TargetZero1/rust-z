use crate::components::hardware_visuals::{GpuCardSchematic, MachinedArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::format_mb_gb;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

type RafClosureSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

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

            let w = 280.0f64;
            let h = 120.0f64;
            if canvas.width() != w as u32 {
                canvas.set_width(w as u32);
                canvas.set_height(h as u32);
            }

            ctx.set_fill_style_str("#0a0b0e");
            ctx.fill_rect(0.0, 0.0, w, h);

            let t = ts * 0.002;
            let cx = w * 0.5;
            let cy = h * 0.5;
            for ring in 0..18 {
                let r_f = ring as f64;
                let radius = 12.0 + r_f * 4.5 + (t * 2.0 + r_f * 0.4).sin() * 4.5;
                let alpha = 0.16 + (ring as f64 / 36.0);
                ctx.begin_path();
                ctx.set_stroke_style_str(&format!("rgba(232, 101, 44, {alpha:.2})"));
                ctx.set_line_width(1.3);
                let _ = ctx.arc(
                    cx + (t + r_f * 0.2).cos() * 18.0,
                    cy + (t * 1.2 + r_f * 0.2).sin() * 10.0,
                    radius.max(2.0),
                    t + r_f * 0.14,
                    t + r_f * 0.14 + std::f64::consts::PI * 1.35,
                );
                ctx.stroke();
            }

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
            <canvas node_ref=canvas_ref class="render-test-canvas" width="280" height="120"></canvas>
            <div class="render-test-overlay mono">
                {move || format!("{:.0} FPS", fps_readout.get())}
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
                color: "#7aa2c4".into(),
                values: h.gpu_clock_mhz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "Power".into(),
                unit: "W".into(),
                color: "#3ec47c".into(),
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
                <div>
                    <h1 class="page-title">"Graphics"</h1>
                </div>
                <div class="header-actions">
                    <button
                        class=move || if render_test_active.get() { "btn btn-primary btn-sm" } else { "btn btn-sm" }
                        on:click=move |_| render_test_active.update(|v| *v = !*v)
                    >
                        {move || if render_test_active.get() { "Stop render test" } else { "Wake PCIe (Render test)" }}
                    </button>
                </div>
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
                let live_hot = if idx == 0 { live.as_ref().and_then(|l| l.gpu_hotspot_c).or(gpu.hotspot_temp_c) } else { gpu.hotspot_temp_c };
                let live_clk = if idx == 0 { live.as_ref().and_then(|l| l.gpu_clock_mhz).or(gpu.core_clock_mhz) } else { gpu.core_clock_mhz };
                let live_pow = if idx == 0 { live.as_ref().and_then(|l| l.gpu_power_w).or(gpu.power_draw_w) } else { gpu.power_draw_w };
                let live_fan = if idx == 0 { live.as_ref().and_then(|l| l.gpu_fan_pct).or(gpu.fan_speed_pct) } else { gpu.fan_speed_pct };
                let live_load = if idx == 0 { live.as_ref().and_then(|l| l.gpu_load_pct).or(gpu.load_pct) } else { gpu.load_pct };
                let live_vram = if idx == 0 { live.as_ref().and_then(|l| l.gpu_vram_used_mb).or(gpu.vram_used_mb) } else { gpu.vram_used_mb };

                let temp_pct = live_temp.map(|t| ((t / 100.0) * 100.0).clamp(0.0, 100.0)).unwrap_or(0.0);
                let temp_col = match live_temp {
                    Some(t) if t >= 85.0 => "var(--err)",
                    Some(t) if t >= 72.0 => "var(--warn)",
                    _ => "var(--accent)",
                };

                let rop_mismatch = match (gpu.rops, gpu.expected_rops) {
                    (Some(actual), Some(expected)) if actual < expected => Some((actual, expected)),
                    _ => None,
                };

                let pcie_cur = match (gpu.pcie_current_gen, gpu.pcie_current_width) {
                    (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
                    _ => "—".to_string(),
                };
                let pcie_max = match (gpu.pcie_max_gen, gpu.pcie_max_width) {
                    (Some(g), Some(w)) => format!("max {g}.0 x{w}"),
                    _ => String::new(),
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
                            <span>{format!("Missing ROPs detected: {actual} reported vs {expected} expected. Check RMA eligibility.")}</span>
                        </div>
                    })}

                    {gpu.fake_gpu_suspected.then(|| view! {
                        <div class="notice notice-err">
                            <span>{gpu.fake_gpu_reason.clone().unwrap_or_else(|| "PCI device ID does not match reported GPU name.".into())}</span>
                        </div>
                    })}

                    // Hero Panel: Dual-Fan GPU Shroud Schematic + Machined Temp Dial & Readouts
                    <div class="panel">
                        <div class="hero-split">
                            <GpuCardSchematic
                                name=gpu.name.clone()
                                architecture=gpu.architecture.clone()
                                temp_c=live_temp
                                fan_pct=live_fan
                                spinning_fast=render_test_active.get()
                            />

                            <div class="hero-right-col">
                                <div>
                                    <span class="micro-label">{format!("{} · {} · {}", gpu.architecture, gpu.codename, gpu.process_nm)}</span>
                                    <h2 class="hero-model" style="margin-top: 4px;">{gpu.name.clone()}</h2>
                                    <p class="hero-subline mono">
                                        {format!("{} {} · Driver {}", format_mb_gb(gpu.vram_total_mb), gpu.vram_type, gpu.driver_version)}
                                    </p>
                                </div>

                                <div class="gauge-and-stats">
                                    <MachinedArcGauge
                                        pct=temp_pct
                                        value_text=live_temp.map(|t| format!("{t:.0}")).unwrap_or_else(|| "—".into())
                                        unit="°C"
                                        label="CORE TEMP"
                                        color=temp_col
                                        size=142
                                    />
                                    <div class="metrics-strip" style="flex: 1;">
                                        <div class="metric-cell">
                                            <span class="micro-label">"Clock / Load"</span>
                                            <span class="metric-big mono">
                                                {live_clk.map(|c| format!("{c} MHz")).unwrap_or_else(|| "—".into())}
                                            </span>
                                            <span class="metric-sub mono">
                                                {live_load.map(|l| format!("Load {l:.0}%")).unwrap_or_else(|| "Load —".into())}
                                            </span>
                                        </div>
                                        <div class="metric-cell">
                                            <span class="micro-label">"Power / Hotspot"</span>
                                            <span class="metric-big mono">
                                                {live_pow.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into())}
                                            </span>
                                            <span class="metric-sub mono">
                                                {live_hot.map(|h| format!("Hotspot {h:.0}°C")).unwrap_or_else(|| {
                                                    live_vram.map(|v| format!("{} VRAM", format_mb_gb(v))).unwrap_or_else(|| "—".into())
                                                })}
                                            </span>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>

                        <Show when=move || render_test_active.get()>
                            <div class="render-test-drawer">
                                <GpuRenderTestCanvas running=render_test_active/>
                                <div class="muted" style="font-size: 12.5px; max-width: 420px;">
                                    "Hardware-accelerated render load active to wake PCIe out of idle ASPM sleep and verify full lane width."
                                </div>
                            </div>
                        </Show>
                    </div>

                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"01"</span>
                                    "Silicon & Bus"
                                </h3>
                            </div>
                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Shaders / TMUs / ROPs"</span>
                                    <span class="kv-v mono">
                                        {format!(
                                            "{} / {} / {}",
                                            gpu.shaders.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.tmus.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                            gpu.rops.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                        )}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Memory"</span>
                                    <span class="kv-v mono">{format!("{} {}", format_mb_gb(gpu.vram_total_mb), gpu.vram_type)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Bus & Bandwidth"</span>
                                    <span class="kv-v mono">
                                        {format!(
                                            "{} · {}",
                                            gpu.bus_width_bits.map(|b| format!("{b}-bit")).unwrap_or_else(|| "—".into()),
                                            gpu.bandwidth_gbps.map(|bw| format!("{bw:.0} GB/s")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"PCIe Link"</span>
                                    <span class="kv-v mono">
                                        {if pcie_max.is_empty() { pcie_cur } else { format!("{pcie_cur} ({pcie_max})") }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Resizable BAR"</span>
                                    <span class="kv-v">
                                        {match gpu.rebar_enabled {
                                            Some(true) => "Enabled",
                                            Some(false) => "Disabled",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Subvendor / PCI ID"</span>
                                    <span class="kv-v mono">{format!("{} · {:04X}:{:04X}", gpu.subvendor, gpu.vendor_id, gpu.device_id)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"VBIOS / DirectX"</span>
                                    <span class="kv-v mono">{format!("{} · {}", gpu.vbios_version.clone().unwrap_or_else(|| "—".into()), gpu.directx_level)}</span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"02"</span>
                                    "Live Oscilloscope"
                                </h3>
                            </div>
                            <OscilloscopeCanvas traces=gpu_traces theme=state.theme height_px=185 show_legend=true/>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
