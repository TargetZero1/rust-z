use crate::tauri_api::{self, LiveTelemetrySample};
use leptos::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

fn temp_tone_class(temp_c: f32, warn_c: f32, hot_c: f32) -> &'static str {
    if temp_c >= hot_c {
        "tone-hot"
    } else if temp_c >= warn_c {
        "tone-warn"
    } else {
        "tone-ok"
    }
}

fn load_tone_class(pct: f32) -> &'static str {
    if pct >= 88.0 {
        "tone-hot"
    } else if pct >= 68.0 {
        "tone-warn"
    } else {
        "tone-ok"
    }
}

/// Frameless always-on-top floating single-row telemetry HUD strip.
#[allow(dead_code)]
#[component]
pub fn MiniHudApp() -> impl IntoView {
    let sample = RwSignal::new(None::<LiveTelemetrySample>);
    let in_flight = Rc::new(Cell::new(false));

    let poll_once = {
        let in_flight = in_flight.clone();
        move || {
            if in_flight.get() {
                return;
            }
            in_flight.set(true);
            let flag = in_flight.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(live) = tauri_api::sample_live().await {
                    sample.set(Some(live));
                }
                flag.set(false);
            });
        }
    };

    // Immediate first sample + 1000ms live polling timer (mirrors App polling pattern)
    let poll_init = poll_once.clone();
    Effect::new(move |_| {
        poll_init();
        let poll_tick = poll_once.clone();
        if let Ok(handle) = set_interval_with_handle(
            move || {
                poll_tick();
            },
            Duration::from_millis(1000),
        ) {
            on_cleanup(move || handle.clear());
        }
    });

    let on_close = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            let _ =
                tauri_api::tauri_invoke_unit("cmd_toggle_mini_hud", &serde_json::json!({})).await;
        });
    };

    view! {
        <div class="mini-hud-bar" data-tauri-drag-region="">
            <div class="mini-hud-brand" data-tauri-drag-region="">
                <span class="mini-hud-dot" data-tauri-drag-region=""></span>
                <span class="mini-hud-logo mono" data-tauri-drag-region="">"RZ"</span>
            </div>

            {move || {
                let s = sample.get();
                let (cpu_text, cpu_tone) = match &s {
                    Some(live) => {
                        let tone = live
                            .cpu_temp_c
                            .map(|t| temp_tone_class(t, 76.0, 88.0))
                            .unwrap_or_else(|| load_tone_class(live.cpu_usage_pct));
                        (
                            format!(
                                "{:.0}% · {:.2} GHz",
                                live.cpu_usage_pct,
                                live.cpu_clock_mhz / 1000.0
                            ),
                            tone,
                        )
                    }
                    None => ("—".to_string(), "tone-ok"),
                };

                let (gpu_text, gpu_tone) = match &s {
                    Some(live) => {
                        let tone = live
                            .gpu_temp_c
                            .map(|t| temp_tone_class(t, 72.0, 83.0))
                            .or_else(|| live.gpu_load_pct.map(load_tone_class))
                            .unwrap_or("tone-ok");
                        let text = match (live.gpu_temp_c, live.gpu_power_w, live.gpu_load_pct) {
                            (Some(t), Some(w), _) => format!("{t:.0}°C · {w:.0}W"),
                            (Some(t), None, Some(l)) => format!("{t:.0}°C · {l:.0}%"),
                            (Some(t), None, None) => format!("{t:.0}°C"),
                            (None, Some(w), Some(l)) => format!("{l:.0}% · {w:.0}W"),
                            (None, None, Some(l)) => format!("{l:.0}%"),
                            (None, Some(w), None) => format!("{w:.0}W"),
                            (None, None, None) => "Idle".to_string(),
                        };
                        (text, tone)
                    }
                    None => ("—".to_string(), "tone-ok"),
                };

                let (ram_text, ram_tone) = match &s {
                    Some(live) if live.ram_total_mb > 0 => {
                        let used_gb = live.ram_used_mb as f64 / 1024.0;
                        let total_gb = live.ram_total_mb as f64 / 1024.0;
                        let pct = (live.ram_used_mb as f32 / live.ram_total_mb as f32) * 100.0;
                        let tone = if pct >= 90.0 {
                            "tone-hot"
                        } else if pct >= 78.0 {
                            "tone-warn"
                        } else {
                            "tone-ok"
                        };
                        (format!("{used_gb:.1}/{total_gb:.0} GB"), tone)
                    }
                    _ => ("—".to_string(), "tone-ok"),
                };

                let ssd_pill = s.as_ref().and_then(|live| live.primary_ssd_temp_c).map(|t| {
                    let tone = temp_tone_class(t, 55.0, 68.0);
                    view! {
                        <div class=format!("mini-hud-pill pill-ssd {tone}") data-tauri-drag-region="">
                            <span class="mini-hud-key" data-tauri-drag-region="">"SSD"</span>
                            <span class="mini-hud-val mono" data-tauri-drag-region="">
                                {format!("{t:.0}°C")}
                            </span>
                        </div>
                    }
                });

                view! {
                    <div class=format!("mini-hud-pill pill-cpu {cpu_tone}") data-tauri-drag-region="">
                        <span class="mini-hud-key" data-tauri-drag-region="">"CPU"</span>
                        <span class="mini-hud-val mono" data-tauri-drag-region="">{cpu_text}</span>
                    </div>

                    <div class=format!("mini-hud-pill pill-gpu {gpu_tone}") data-tauri-drag-region="">
                        <span class="mini-hud-key" data-tauri-drag-region="">"GPU"</span>
                        <span class="mini-hud-val mono" data-tauri-drag-region="">{gpu_text}</span>
                    </div>

                    <div class=format!("mini-hud-pill pill-ram {ram_tone}") data-tauri-drag-region="">
                        <span class="mini-hud-key" data-tauri-drag-region="">"RAM"</span>
                        <span class="mini-hud-val mono" data-tauri-drag-region="">{ram_text}</span>
                    </div>

                    {ssd_pill}
                }
            }}

            <button
                class="mini-hud-close"
                title="Close Mini HUD"
                on:mousedown=|ev| ev.stop_propagation()
                on:click=on_close
            >
                "×"
            </button>
        </div>
    }
}
