use crate::state::NavTab;
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

type RafSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageEffect {
    Cpu,
    Gpu,
    Memory,
    Storage,
    Battery,
}

/// Real-time 60fps animated 3D Hardware Hero Stage (Concept B):
/// Floats a photorealistic dark-studio 3D WebP render seamlessly on #0B0C10,
/// layered with live rotating precision reticle rings and flowing thermal/airflow
/// energy streams driven by real hardware telemetry.
#[component]
pub fn HardwareHeroStage(
    image_src: &'static str,
    alt: &'static str,
    effect: StageEffect,
    /// Dynamic 0.0..=1.0 intensity signal (e.g. CPU load, GPU temp/load, RAM %, SSD wear, battery flow)
    activity: Signal<f32>,
    /// Optional boost toggle (e.g. GPU Render Test active)
    #[prop(optional)]
    boost: Option<Signal<bool>>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    Effect::new(move |_| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Ok(Some(ctx_val)) = canvas.get_context("2d") else {
            return;
        };
        let Ok(ctx) = ctx_val.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
            return;
        };

        let alive = Arc::new(AtomicBool::new(true));
        let alive_drop = alive.clone();
        on_cleanup(move || {
            alive_drop.store(false, Ordering::Relaxed);
        });

        let slot: RafSlot = Rc::new(RefCell::new(None));
        let slot_clone = slot.clone();
        let phase_acc = Rc::new(RefCell::new(0.0f64));
        let last_ts = Rc::new(RefCell::new(0.0f64));

        let alive_loop = alive.clone();
        *slot.borrow_mut() = Some(Closure::new(move |ts: f64| {
            if !alive_loop.load(Ordering::Relaxed) {
                *slot_clone.borrow_mut() = None;
                return;
            }

            let prev = *last_ts.borrow();
            let dt = if prev == 0.0 {
                0.016
            } else {
                ((ts - prev) / 1000.0).clamp(0.004, 0.05)
            };
            *last_ts.borrow_mut() = ts;

            let act = activity.get_untracked().clamp(0.08, 1.0) as f64;
            let is_boost = boost.map(|b| b.get_untracked()).unwrap_or(false);
            let speed_mult = if is_boost { 2.8 } else { 0.65 + act * 1.45 };
            *phase_acc.borrow_mut() += dt * speed_mult;
            let t = *phase_acc.borrow();

            let dpr = web_sys::window()
                .map(|w| w.device_pixel_ratio())
                .unwrap_or(1.0)
                .clamp(1.0, 2.0);
            let rect = canvas.get_bounding_client_rect();
            let cw = if rect.width() > 40.0 {
                rect.width()
            } else {
                520.0
            };
            let ch = if rect.height() > 40.0 {
                rect.height()
            } else {
                292.0
            };
            let tw = (cw * dpr).round() as u32;
            let th = (ch * dpr).round() as u32;
            if canvas.width() != tw {
                canvas.set_width(tw);
            }
            if canvas.height() != th {
                canvas.set_height(th);
            }

            let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
            ctx.clear_rect(0.0, 0.0, cw, ch);

            let cx = cw * 0.5;
            let cy = ch * 0.5;
            let r_outer = ch.min(cw) * 0.45;

            // 1. Subtle machined concentric reticle ring + rotating precision ticks (Concept B signature)
            ctx.save();
            ctx.begin_path();
            ctx.set_stroke_style_str("rgba(255, 255, 255, 0.07)");
            ctx.set_line_width(1.0);
            let _ = ctx.arc(cx, cy, r_outer, 0.0, std::f64::consts::TAU);
            ctx.stroke();

            ctx.begin_path();
            ctx.set_stroke_style_str("rgba(255, 255, 255, 0.045)");
            let _ = ctx.arc(cx, cy, r_outer * 0.78, 0.0, std::f64::consts::TAU);
            ctx.stroke();

            // 4 precision compass notches rotating slowly
            let rot = t * 0.14;
            ctx.set_stroke_style_str("rgba(232, 101, 44, 0.34)");
            ctx.set_line_width(1.2);
            for k in 0..4 {
                let a = rot + (k as f64) * std::f64::consts::FRAC_PI_2;
                ctx.begin_path();
                ctx.move_to(
                    cx + a.cos() * (r_outer - 6.0),
                    cy + a.sin() * (r_outer - 6.0),
                );
                ctx.line_to(
                    cx + a.cos() * (r_outer + 7.0),
                    cy + a.sin() * (r_outer + 7.0),
                );
                ctx.stroke();
            }

            // Fine tick arc segment on upper-left and lower-right
            ctx.set_stroke_style_str("rgba(255, 255, 255, 0.12)");
            ctx.set_line_width(1.0);
            for i in 0..24 {
                let a = -2.45 + (i as f64) * 0.055;
                let r1 = r_outer + 2.0;
                let r2 = r_outer + if i % 6 == 0 { 8.0 } else { 4.5 };
                ctx.begin_path();
                ctx.move_to(cx + a.cos() * r1, cy + a.sin() * r1);
                ctx.line_to(cx + a.cos() * r2, cy + a.sin() * r2);
                ctx.stroke();
            }
            ctx.restore();

            // 2. Ambient thermal/energy halo breathing with live hardware activity
            let pulse = 0.5 + 0.5 * (t * 2.1).sin();
            let glow_alpha = (0.09 + act * 0.14 + pulse * 0.04).min(0.32);
            if let Ok(grad) =
                ctx.create_radial_gradient(cx, cy, r_outer * 0.1, cx, cy, r_outer * 1.15)
            {
                let _ = grad.add_color_stop(0.0, &format!("rgba(232, 101, 44, {glow_alpha:.3})"));
                let _ = grad.add_color_stop(
                    0.55,
                    &format!("rgba(111, 168, 220, {:.3})", glow_alpha * 0.25),
                );
                let _ = grad.add_color_stop(1.0, "rgba(11, 12, 16, 0.0)");
                ctx.set_fill_style_canvas_gradient(&grad);
                ctx.fill_rect(0.0, 0.0, cw, ch);
            }

            // 3. Component-specific 60fps flowing telemetry ribbons / particles
            match effect {
                StageEffect::Gpu => {
                    // Sweeping aerodynamic copper-amber thermal airflow streams around GPU
                    for stream in 0..5 {
                        let s = stream as f64;
                        let y_off = (s - 2.0) * (ch * 0.11);
                        let alpha = 0.14 + act * 0.26 + (if is_boost { 0.16 } else { 0.0 });
                        let grad = ctx.create_linear_gradient(cw * 0.06, 0.0, cw * 0.94, 0.0);
                        let _ = grad.add_color_stop(0.0, "rgba(232, 101, 44, 0.0)");
                        let _ =
                            grad.add_color_stop(0.28, &format!("rgba(232, 101, 44, {alpha:.2})"));
                        let _ = grad.add_color_stop(
                            0.72,
                            &format!("rgba(255, 164, 96, {:.2})", alpha * 0.85),
                        );
                        let _ = grad.add_color_stop(1.0, "rgba(232, 101, 44, 0.0)");

                        ctx.begin_path();
                        ctx.set_stroke_style_canvas_gradient(&grad);
                        ctx.set_line_width(if is_boost { 1.9 } else { 1.35 });
                        for step in 0..=40 {
                            let u = step as f64 / 40.0;
                            let x = cw * (0.06 + u * 0.88);
                            let wave = (u * 5.2 - t * 2.4 + s * 0.9).sin() * (8.0 + act * 9.0);
                            let arch = ((u - 0.5) * std::f64::consts::PI).cos() * y_off * 0.45;
                            let y = cy + y_off + wave + arch;
                            if step == 0 {
                                ctx.move_to(x, y);
                            } else {
                                ctx.line_to(x, y);
                            }
                        }
                        ctx.stroke();
                    }

                    // Dual spinning fan highlight rings aligned to the 3D GPU render's two fans
                    let fan_centers = [
                        (cw * 0.33, ch * 0.44, ch * 0.155),
                        (cw * 0.66, ch * 0.56, ch * 0.165),
                    ];
                    for (fx, fy, fr) in fan_centers {
                        ctx.save();
                        ctx.begin_path();
                        ctx.set_stroke_style_str(&format!(
                            "rgba(232, 101, 44, {:.2})",
                            0.16 + act * 0.25
                        ));
                        ctx.set_line_width(1.4);
                        let a0 = t * (if is_boost { 9.5 } else { 3.2 });
                        let _ = ctx.arc(fx, fy, fr, a0, a0 + 1.35);
                        ctx.stroke();
                        ctx.begin_path();
                        let _ = ctx.arc(
                            fx,
                            fy,
                            fr,
                            a0 + std::f64::consts::PI,
                            a0 + std::f64::consts::PI + 1.35,
                        );
                        ctx.stroke();
                        ctx.restore();
                    }
                }
                StageEffect::Cpu => {
                    // Expanding silicon clock pulse rings radiating from the exposed center die
                    for ring in 0..3 {
                        let p = (t * 0.55 + ring as f64 * 0.333).fract();
                        let rad = r_outer * (0.18 + p * 0.85);
                        let alpha = (1.0 - p) * (0.18 + act * 0.24);
                        ctx.begin_path();
                        ctx.set_stroke_style_str(&format!("rgba(232, 101, 44, {alpha:.3})"));
                        ctx.set_line_width(1.4);
                        let _ = ctx.arc(cx, cy, rad, 0.0, std::f64::consts::TAU);
                        ctx.stroke();
                    }

                    // Orbiting precision data packets along outer bus ring
                    for pkt in 0..6 {
                        let a = t * 0.9 + (pkt as f64) * (std::f64::consts::TAU / 6.0);
                        let px = cx + a.cos() * (r_outer * 0.78);
                        let py = cy + a.sin() * (r_outer * 0.78);
                        ctx.begin_path();
                        let _ = ctx.arc(px, py, 2.2, 0.0, std::f64::consts::TAU);
                        ctx.set_fill_style_str(if pkt % 2 == 0 {
                            "rgba(232, 101, 44, 0.85)"
                        } else {
                            "rgba(122, 162, 196, 0.75)"
                        });
                        ctx.fill();
                    }
                }
                StageEffect::Memory | StageEffect::Storage | StageEffect::Battery => {
                    // Diagonal precision bandwidth / I/O / charge flow ribbons
                    let color_main = match effect {
                        StageEffect::Memory => "122, 162, 196",
                        StageEffect::Battery => "62, 196, 124",
                        _ => "232, 101, 44",
                    };
                    for i in 0..4 {
                        let offset = (i as f64 - 1.5) * 26.0;
                        let p = (t * 0.6 + i as f64 * 0.25).fract();
                        let x0 = cw * 0.12 + p * cw * 0.76;
                        let y0 = cy + offset + (p * std::f64::consts::PI * 2.0).sin() * 6.0;
                        ctx.begin_path();
                        let _ = ctx.arc(x0, y0, 2.5, 0.0, std::f64::consts::TAU);
                        ctx.set_fill_style_str(&format!(
                            "rgba({color_main}, {:.2})",
                            0.45 + act * 0.4
                        ));
                        ctx.fill();

                        // Soft trailing tail
                        ctx.begin_path();
                        ctx.set_stroke_style_str(&format!(
                            "rgba({color_main}, {:.2})",
                            0.18 + act * 0.22
                        ));
                        ctx.set_line_width(1.3);
                        ctx.move_to(x0, y0);
                        ctx.line_to((x0 - 44.0).max(cw * 0.08), y0 + 8.0);
                        ctx.stroke();
                    }
                }
            }

            if let Some(win) = web_sys::window()
                && let Some(cb) = slot_clone.borrow().as_ref()
            {
                let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }));

        if let Some(win) = web_sys::window()
            && let Some(cb) = slot.borrow().as_ref()
        {
            let _ = win.request_animation_frame(cb.as_ref().unchecked_ref());
        }
    });

    view! {
        <div class="hero-stage-viewport">
            <img src=image_src alt=alt class="hero-stage-img" draggable="false"/>
            <canvas node_ref=canvas_ref class="hero-stage-canvas" aria-hidden="true"></canvas>
        </div>
    }
}

/// Interactive 3D Isometric Motherboard Centerpiece for Overview (Concept A):
/// Renders `assets/rig-overview.webp` seamlessly on #0B0C10 with live pulsing
/// component hotspots and crisp leader-line callouts that jump straight into each view.
#[component]
pub fn RigOverviewStage(
    cpu_callout: Signal<String>,
    gpu_callout: Signal<String>,
    ram_callout: Signal<String>,
    nvme_callout: Signal<String>,
    on_select_tab: Callback<NavTab>,
) -> impl IntoView {
    let hovered = RwSignal::new(Option::<NavTab>::None);

    let line_cls = move |tab: NavTab| {
        if hovered.get() == Some(tab) {
            "callout-line active"
        } else {
            "callout-line"
        }
    };
    let dot_cls = move |tab: NavTab| {
        if hovered.get() == Some(tab) {
            "callout-anchor active"
        } else {
            "callout-anchor"
        }
    };

    view! {
        <div class="rig-stage">
            <img
                src="assets/rig-overview.webp"
                alt="3D Isometric Hardware Assembly"
                class="rig-stage-img"
                draggable="false"
            />

            // Subtle pulsing copper glow directly over the CPU cooler block on the 3D rig
            <div class="rig-cpu-pulse" aria-hidden="true"></div>

            // Calibrated SVG leader lines & anchor dots mapped to exact 3D component coordinates
            <svg viewBox="0 0 1000 562" class="rig-overlay-svg" aria-hidden="true">
                // GPU (left-front dual-fan card at 355, 245) -> top-left tag
                <polyline points="355,245 270,138 195,138" class=move || line_cls(NavTab::Graphics)/>
                <circle cx="355" cy="245" r="4.5" class=move || dot_cls(NavTab::Graphics)/>

                // CPU (center-top copper cooler block at 540, 205) -> top-right tag
                <polyline points="540,205 605,94 670,94" class=move || line_cls(NavTab::CpuBoard)/>
                <circle cx="540" cy="205" r="4.5" class=move || dot_cls(NavTab::CpuBoard)/>

                // DDR5 RAM (right-mid sticks at 632, 275) -> mid-right tag
                <polyline points="632,275 705,215 755,215" class=move || line_cls(NavTab::Memory)/>
                <circle cx="632" cy="275" r="4.5" class=move || dot_cls(NavTab::Memory)/>

                // M.2 NVMe (lower-right ribbed SSD at 648, 340) -> bottom-right tag
                <polyline points="648,340 708,432 752,432" class=move || line_cls(NavTab::Storage)/>
                <circle cx="648" cy="340" r="4.5" class=move || dot_cls(NavTab::Storage)/>
            </svg>

            // Interactive Floating HUD Callout Chips
            <button
                class="rig-callout callout-gpu mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Graphics))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Graphics)
            >
                <span class="callout-pip"></span>
                <span>{move || gpu_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-cpu mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::CpuBoard))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::CpuBoard)
            >
                <span class="callout-pip"></span>
                <span>{move || cpu_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-ram mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Memory))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Memory)
            >
                <span class="callout-pip"></span>
                <span>{move || ram_callout.get()}</span>
            </button>

            <button
                class="rig-callout callout-nvme mono"
                on:mouseenter=move |_| hovered.set(Some(NavTab::Storage))
                on:mouseleave=move |_| hovered.set(None)
                on:click=move |_| on_select_tab.run(NavTab::Storage)
            >
                <span class="callout-pip"></span>
                <span>{move || nvme_callout.get()}</span>
            </button>
        </div>
    }
}

/// Concept A & B Glowing Copper Machined Dial Gauge (circular radial ticks + warm copper sweep).
#[component]
pub fn StudioArcGauge(
    pct: f32,
    value_text: String,
    #[prop(default = "")] unit: &'static str,
    subtitle: String,
    #[prop(default = "var(--accent)")] color: &'static str,
    #[prop(default = 160)] size: u32,
) -> impl IntoView {
    let clamped = pct.clamp(0.0, 100.0) as f64;
    let cx = 100.0f64;
    let cy = 100.0f64;
    let r = 74.0f64;
    let circ = 2.0 * std::f64::consts::PI * r;
    // 300-degree open sweep from top-clockwise (matching Concept A & B glowing rings)
    let sweep_frac = 0.84;
    let track_len = circ * sweep_frac;
    let active_len = track_len * (clamped / 100.0);

    let polar = |radius: f64, deg: f64| -> (f64, f64) {
        let rad = deg.to_radians();
        (cx + radius * rad.cos(), cy + radius * rad.sin())
    };

    let ticks: Vec<(f64, f64, f64, f64)> = (0..48)
        .map(|i| {
            let deg = -90.0 + (i as f64) * (360.0 / 48.0);
            let (x1, y1) = polar(84.0, deg);
            let (x2, y2) = polar(89.5, deg);
            (x1, y1, x2, y2)
        })
        .collect();

    view! {
        <div class="studio-dial-wrap" style=format!("width: {size}px; height: {size}px;")>
            <svg viewBox="0 0 200 200" class="studio-dial-svg" aria-hidden="true">
                // Fine radial perimeter instrument ticks
                <g stroke="var(--tick-off)" stroke-width="1.1" stroke-linecap="round">
                    {ticks.into_iter().map(|(x1, y1, x2, y2)| view! {
                        <line x1=format!("{x1:.1}") y1=format!("{y1:.1}") x2=format!("{x2:.1}") y2=format!("{y2:.1}")/>
                    }).collect_view()}
                </g>

                // Recessed circular track
                <circle
                    cx="100" cy="100" r="74"
                    fill="none"
                    stroke="var(--ring-track)"
                    stroke-width="9"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{track_len:.2} {circ:.2}")
                    transform="rotate(-90 100 100)"
                />

                // Glowing active arc
                <circle
                    cx="100" cy="100" r="74"
                    fill="none"
                    stroke=color
                    stroke-width="9"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{active_len:.2} {circ:.2}")
                    transform="rotate(-90 100 100)"
                    class="studio-dial-arc"
                />
            </svg>
            <div class="studio-dial-center">
                <div class="studio-dial-val-row">
                    <span class="studio-dial-val mono">{value_text}</span>
                    {(!unit.is_empty()).then(|| view! {
                        <span class="studio-dial-unit mono">{unit}</span>
                    })}
                </div>
                <span class="studio-dial-sub">{subtitle}</span>
            </div>
        </div>
    }
}
