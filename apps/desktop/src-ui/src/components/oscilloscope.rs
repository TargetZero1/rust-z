use crate::state::UiTheme;
use leptos::prelude::*;
use std::collections::HashSet;
use wasm_bindgen::{JsCast, JsValue};

#[derive(Debug, Clone, PartialEq)]
pub struct TraceSeries {
    pub label: String,
    pub unit: String,
    pub color: String,
    pub values: Vec<f32>,
    pub fixed_min: Option<f32>,
    pub fixed_max: Option<f32>,
}

impl TraceSeries {
    pub fn stats(&self) -> (f32, f32, f32, f32) {
        if self.values.is_empty() {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let cur = *self.values.last().unwrap_or(&0.0);
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        let mut sum = 0.0f32;
        for &v in &self.values {
            if v < min {
                min = v;
            }
            if v > max {
                max = v;
            }
            sum += v;
        }
        let avg = sum / self.values.len() as f32;
        (cur, min, avg, max)
    }

    fn scale_bounds(&self) -> (f32, f32, f64) {
        let (_, dmin, _, dmax) = self.stats();
        let mut vmin = self.fixed_min.unwrap_or(dmin);
        let mut vmax = self.fixed_max.unwrap_or(dmax);
        if (vmax - vmin).abs() < 1.0 {
            vmin -= 2.0;
            vmax += 2.0;
        } else if self.fixed_max.is_none() {
            let margin = (vmax - vmin) * 0.12;
            vmax += margin;
            vmin = (vmin - margin * 0.5).max(if dmin >= 0.0 { 0.0 } else { vmin - margin });
        }
        let span = (vmax - vmin).max(0.001) as f64;
        (vmin, vmax, span)
    }
}

fn format_trace_value(val: f32, unit: &str, has_data: bool) -> String {
    if !has_data {
        "—".to_string()
    } else if unit == "MHz" || unit == "%" {
        format!("{val:.0}{unit}")
    } else {
        format!("{val:.1}{unit}")
    }
}

fn sample_index_for_ratio(len: usize, ratio: f64) -> usize {
    if len <= 1 {
        0
    } else {
        ((ratio.clamp(0.0, 1.0) * (len - 1) as f64).round() as usize).min(len - 1)
    }
}

fn render_traces_on_canvas(
    canvas: &web_sys::HtmlCanvasElement,
    traces: &[TraceSeries],
    theme: UiTheme,
    height_px: f64,
    show_grid: bool,
    fill_area: bool,
    hover_ratio: Option<f64>,
) {
    let dpr = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0)
        .clamp(1.0, 3.0);

    let rect = canvas.get_bounding_client_rect();
    let css_w = if rect.width() > 20.0 {
        rect.width()
    } else {
        420.0
    };
    let css_h = if rect.height() > 16.0 {
        rect.height()
    } else {
        height_px
    };

    let target_w = (css_w * dpr).round() as u32;
    let target_h = (css_h * dpr).round() as u32;
    if canvas.width() != target_w {
        canvas.set_width(target_w);
    }
    if canvas.height() != target_h {
        canvas.set_height(target_h);
    }

    let Ok(Some(ctx_val)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_val.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };

    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    ctx.clear_rect(0.0, 0.0, css_w, css_h);

    let pad_x = if show_grid { 8.0 } else { 2.0 };
    let pad_y = if show_grid { 10.0 } else { 4.0 };
    let plot_w = (css_w - pad_x * 2.0).max(10.0);
    let plot_h = (css_h - pad_y * 2.0).max(10.0);

    // Subtle instrument gridlines
    if show_grid {
        let grid_color = match theme {
            UiTheme::Obsidian => "rgba(255, 255, 255, 0.06)",
            UiTheme::Lab => "rgba(0, 0, 0, 0.06)",
        };
        ctx.set_stroke_style_str(grid_color);
        ctx.set_line_width(1.0);
        for i in 0..=4 {
            let y = pad_y + (plot_h * (i as f64) / 4.0);
            ctx.begin_path();
            ctx.move_to(pad_x, y.floor() + 0.5);
            ctx.line_to(pad_x + plot_w, y.floor() + 0.5);
            ctx.stroke();
        }
        for i in 0..=6 {
            let x = pad_x + (plot_w * (i as f64) / 6.0);
            ctx.begin_path();
            ctx.move_to(x.floor() + 0.5, pad_y);
            ctx.line_to(x.floor() + 0.5, pad_y + plot_h);
            ctx.stroke();
        }
    }

    let mut hover_markers: Vec<(f64, f64, String)> = Vec::new();
    let max_samples = traces.iter().map(|t| t.values.len()).max().unwrap_or(0);

    // Draw each trace normalized to its own scale (multi-sensor oscilloscope)
    for trace in traces {
        if trace.values.is_empty() {
            continue;
        }
        let (vmin, _vmax, span) = trace.scale_bounds();

        let n = trace.values.len();
        let step_x = if n <= 1 {
            plot_w
        } else {
            plot_w / (n - 1) as f64
        };

        // Optional translucent gradient fill under the primary curve
        if fill_area && n >= 2 {
            let grad = ctx.create_linear_gradient(0.0, pad_y, 0.0, pad_y + plot_h);
            let _ = grad.add_color_stop(0.0, &with_alpha(&trace.color, 0.24));
            let _ = grad.add_color_stop(1.0, &with_alpha(&trace.color, 0.0));

            ctx.begin_path();
            for (idx, &val) in trace.values.iter().enumerate() {
                let x = pad_x + idx as f64 * step_x;
                let norm = ((val - vmin) as f64 / span).clamp(0.0, 1.0);
                let y = pad_y + plot_h * (1.0 - norm);
                if idx == 0 {
                    ctx.move_to(x, y);
                } else {
                    ctx.line_to(x, y);
                }
            }
            let last_x = pad_x + (n - 1) as f64 * step_x;
            ctx.line_to(last_x, pad_y + plot_h);
            ctx.line_to(pad_x, pad_y + plot_h);
            ctx.close_path();
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.fill();
        }

        // Crisp anti-aliased trace line
        ctx.begin_path();
        ctx.set_stroke_style_str(&trace.color);
        ctx.set_line_width(if show_grid { 2.0 } else { 1.8 });
        ctx.set_line_join("round");
        ctx.set_line_cap("round");

        let mut last_pt = (pad_x, pad_y + plot_h * 0.5);
        for (idx, &val) in trace.values.iter().enumerate() {
            let x = if n == 1 {
                pad_x + plot_w
            } else {
                pad_x + idx as f64 * step_x
            };
            let norm = ((val - vmin) as f64 / span).clamp(0.0, 1.0);
            let y = pad_y + plot_h * (1.0 - norm);
            if idx == 0 {
                if n == 1 {
                    ctx.move_to(pad_x, y);
                    ctx.line_to(x, y);
                } else {
                    ctx.move_to(x, y);
                }
            } else {
                ctx.line_to(x, y);
            }
            last_pt = (x, y);
        }
        ctx.stroke();

        // Live beacon dot at rightmost point
        ctx.begin_path();
        let _ = ctx.arc(
            last_pt.0,
            last_pt.1,
            if show_grid { 3.0 } else { 2.4 },
            0.0,
            std::f64::consts::TAU,
        );
        ctx.set_fill_style_str(&trace.color);
        ctx.fill();

        // Record hover inspection coordinate for this trace
        if show_grid && let Some(ratio) = hover_ratio {
            let h_idx = sample_index_for_ratio(n, ratio);
            let val = trace.values[h_idx];
            let hx = if n == 1 {
                pad_x + plot_w
            } else {
                pad_x + h_idx as f64 * step_x
            };
            let norm = ((val - vmin) as f64 / span).clamp(0.0, 1.0);
            let hy = pad_y + plot_h * (1.0 - norm);
            hover_markers.push((hx, hy, trace.color.clone()));
        }
    }

    // Draw interactive vertical crosshair + glowing ring markers
    if show_grid
        && let Some(ratio) = hover_ratio
        && max_samples > 0
    {
        let cross_x = if max_samples <= 1 {
            pad_x + plot_w
        } else {
            let snap_idx = sample_index_for_ratio(max_samples, ratio);
            pad_x + snap_idx as f64 * (plot_w / (max_samples - 1) as f64)
        };

        ctx.save();
        let dash = js_sys::Array::of2(&JsValue::from_f64(3.0), &JsValue::from_f64(3.0));
        let _ = ctx.set_line_dash(&dash);
        let cross_color = match theme {
            UiTheme::Obsidian => "rgba(255, 255, 255, 0.34)",
            UiTheme::Lab => "rgba(18, 22, 32, 0.32)",
        };
        ctx.set_stroke_style_str(cross_color);
        ctx.set_line_width(1.0);
        ctx.begin_path();
        let snapped_x = cross_x.floor() + 0.5;
        ctx.move_to(snapped_x, pad_y);
        ctx.line_to(snapped_x, pad_y + plot_h);
        ctx.stroke();
        ctx.restore();

        let core_bg = match theme {
            UiTheme::Obsidian => "#0b0c10",
            UiTheme::Lab => "#f6f7fa",
        };

        for (hx, hy, color) in hover_markers {
            // Soft outer glow halo
            ctx.begin_path();
            let _ = ctx.arc(hx, hy, 8.0, 0.0, std::f64::consts::TAU);
            ctx.set_fill_style_str(&with_alpha(&color, 0.24));
            ctx.fill();

            // Crisp glowing ring
            ctx.begin_path();
            let _ = ctx.arc(hx, hy, 4.5, 0.0, std::f64::consts::TAU);
            ctx.set_fill_style_str(core_bg);
            ctx.fill();
            ctx.set_stroke_style_str(&color);
            ctx.set_line_width(2.0);
            ctx.stroke();

            // Center pinpoint dot
            ctx.begin_path();
            let _ = ctx.arc(hx, hy, 1.6, 0.0, std::f64::consts::TAU);
            ctx.set_fill_style_str(&color);
            ctx.fill();
        }
    }
}

fn with_alpha(hex: &str, alpha: f32) -> String {
    let clean = hex.trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return format!("rgba({r}, {g}, {b}, {alpha:.2})");
    }
    format!("rgba(34, 211, 238, {alpha:.2})")
}

/// Multi-trace precision instrument oscilloscope backed by HTML5 `<canvas>` with interactive
/// hover crosshair inspection, clickable trace isolation, and live CUR/MIN/AVG/MAX legend.
#[component]
pub fn OscilloscopeCanvas(
    traces: Signal<Vec<TraceSeries>>,
    theme: RwSignal<UiTheme>,
    #[prop(default = 190)] height_px: u32,
    #[prop(default = true)] show_legend: bool,
    #[prop(optional)] on_reset: Option<Callback<()>>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let hover_ratio = RwSignal::new(None::<f64>);
    let hidden_labels = RwSignal::new(HashSet::<String>::new());

    Effect::new(move |_| {
        let data = traces.get();
        let current_theme = theme.get();
        let hover = hover_ratio.get();
        let hidden = hidden_labels.get();
        if let Some(canvas) = canvas_ref.get() {
            let visible: Vec<TraceSeries> = data
                .into_iter()
                .filter(|t| !hidden.contains(&t.label))
                .collect();
            let fill = visible.len() <= 2;
            render_traces_on_canvas(
                &canvas,
                &visible,
                current_theme,
                height_px as f64,
                true,
                fill,
                hover,
            );
        }
    });

    let on_pointer_move = move |ev: web_sys::PointerEvent| {
        if let Some(canvas) = canvas_ref.get() {
            let rect = canvas.get_bounding_client_rect();
            let pad_x = 8.0;
            let plot_w = (rect.width() - pad_x * 2.0).max(1.0);
            let rel_x = ev.client_x() as f64 - rect.left() - pad_x;
            hover_ratio.set(Some((rel_x / plot_w).clamp(0.0, 1.0)));
        }
    };

    let on_pointer_leave = move |_ev: web_sys::PointerEvent| {
        hover_ratio.set(None);
    };

    let on_dblclick = move |_| {
        if let Some(cb) = on_reset {
            cb.run(());
        }
    };

    view! {
        <div class="scope-wrap">
            <div
                class="scope-canvas-box"
                style=format!("height: {height_px}px; position: relative;")
                on:pointermove=on_pointer_move
                on:pointerleave=on_pointer_leave
                on:dblclick=on_dblclick
            >
                <canvas node_ref=canvas_ref class="scope-canvas"></canvas>
                {move || {
                    let ratio = hover_ratio.get()?;
                    let hidden = hidden_labels.get();
                    let visible: Vec<TraceSeries> = traces
                        .get()
                        .into_iter()
                        .filter(|t| !hidden.contains(&t.label) && !t.values.is_empty())
                        .collect();
                    let max_n = visible.iter().map(|t| t.values.len()).max().unwrap_or(0);
                    if max_n == 0 {
                        return None;
                    }
                    let snap_idx = sample_index_for_ratio(max_n, ratio);
                    let age_secs = (max_n - 1).saturating_sub(snap_idx);
                    let age_label = if age_secs >= 60 {
                        format!("-{}m {:02}s", age_secs / 60, age_secs % 60)
                    } else {
                        format!("-{age_secs}s")
                    };
                    let pos_style = if ratio > 0.55 {
                        "left: 10px; right: auto;"
                    } else {
                        "right: 10px; left: auto;"
                    };
                    let entries = visible
                        .into_iter()
                        .map(|t| {
                            let idx = sample_index_for_ratio(t.values.len(), ratio);
                            let val = t.values[idx];
                            let formatted = format_trace_value(val, &t.unit, true);
                            view! {
                                <span class="scope-tooltip-item">
                                    <span class="legend-dot" style=format!("background: {};", t.color)></span>
                                    <span class="scope-tooltip-lbl">{t.label}</span>
                                    <span class="scope-tooltip-val">{formatted}</span>
                                </span>
                            }
                        })
                        .collect_view();

                    Some(view! {
                        <div class="scope-tooltip mono" style=pos_style>
                            <span class="scope-tooltip-age">{age_label}</span>
                            {entries}
                        </div>
                    })
                }}
                {move || {
                    let all = traces.get();
                    if all.is_empty() || all.iter().all(|t| t.values.is_empty()) {
                        return Some(view! {
                            <div class="scope-empty-msg mono">"Sampling live telemetry…"</div>
                        });
                    }
                    let hidden = hidden_labels.get();
                    if all.iter().all(|t| hidden.contains(&t.label)) {
                        return Some(view! {
                            <div class="scope-empty-msg mono">"All traces muted — click a sensor below to show"</div>
                        });
                    }
                    None
                }}
            </div>
            <Show when=move || show_legend>
                <div class="scope-legend-table">
                    <div class="scope-legend-head">
                        <span style="display: inline-flex; align-items: center; gap: 8px;">
                            "SENSOR"
                            {move || on_reset.map(|cb| view! {
                                <button
                                    class="btn-link scope-reset-btn"
                                    title="Reset history & min/max peaks"
                                    on:click=move |_| cb.run(())
                                >
                                    "Reset"
                                </button>
                            })}
                        </span>
                        <span class="num-col">"CUR"</span>
                        <span class="num-col">"MIN"</span>
                        <span class="num-col">"AVG"</span>
                        <span class="num-col">"MAX"</span>
                    </div>
                    {move || {
                        let hidden = hidden_labels.get();
                        traces.get().into_iter().map(|t| {
                            let (cur, min, avg, max) = t.stats();
                            let has_data = !t.values.is_empty();
                            let is_hidden = hidden.contains(&t.label);
                            let label_for_click = t.label.clone();
                            let row_class = if is_hidden {
                                "scope-legend-row muted"
                            } else {
                                "scope-legend-row"
                            };
                            let dot_style = if is_hidden {
                                format!("background: {}; opacity: 0.3;", t.color)
                            } else {
                                format!("background: {};", t.color)
                            };
                            view! {
                                <div
                                    class=row_class
                                    style="cursor: pointer;"
                                    title="Click to toggle trace visibility"
                                    on:click=move |_| {
                                        hidden_labels.update(|set| {
                                            if !set.remove(&label_for_click) {
                                                set.insert(label_for_click.clone());
                                            }
                                        });
                                    }
                                >
                                    <span class="scope-legend-name">
                                        <span class="legend-dot" style=dot_style></span>
                                        {t.label}
                                    </span>
                                    <span class="metric-value num-col">{format_trace_value(cur, &t.unit, has_data)}</span>
                                    <span class="metric-value num-col muted">{format_trace_value(min, &t.unit, has_data)}</span>
                                    <span class="metric-value num-col muted">{format_trace_value(avg, &t.unit, has_data)}</span>
                                    <span class="metric-value num-col">{format_trace_value(max, &t.unit, has_data)}</span>
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>
            </Show>
        </div>
    }
}

/// Compact single-trace `<canvas>` sparkline for dashboard telemetry cards.
#[component]
pub fn SparklineCanvas(
    values: Signal<Vec<f32>>,
    color: &'static str,
    theme: RwSignal<UiTheme>,
    #[prop(default = 36)] height_px: u32,
    #[prop(optional)] fixed_min: Option<f32>,
    #[prop(optional)] fixed_max: Option<f32>,
) -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    Effect::new(move |_| {
        let vals = values.get();
        let current_theme = theme.get();
        if let Some(canvas) = canvas_ref.get() {
            let series = vec![TraceSeries {
                label: String::new(),
                unit: String::new(),
                color: color.to_string(),
                values: vals,
                fixed_min,
                fixed_max,
            }];
            render_traces_on_canvas(
                &canvas,
                &series,
                current_theme,
                height_px as f64,
                false,
                true,
                None,
            );
        }
    });

    view! {
        <div class="sparkline-box" style=format!("height: {height_px}px;")>
            <canvas node_ref=canvas_ref class="scope-canvas"></canvas>
        </div>
    }
}
