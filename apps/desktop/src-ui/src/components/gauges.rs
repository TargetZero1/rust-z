use crate::tauri_api::score_color;
use leptos::prelude::*;

/// Precision SVG Radial Health Ring (0–100) with smooth dash transition.
#[component]
pub fn HealthRing(
    score: u8,
    #[prop(default = 148)] size: u32,
    #[prop(default = "HEALTH")] subtitle: &'static str,
) -> impl IntoView {
    let radius = 56.0f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let clamped = score.min(100) as f64;
    let offset = circumference * (1.0 - clamped / 100.0);
    let color = score_color(score);

    view! {
        <div class="health-ring-wrap" style=format!("width: {size}px; height: {size}px;")>
            <svg viewBox="0 0 140 140" class="health-ring-svg">
                <circle
                    cx="70" cy="70" r="56"
                    fill="none"
                    stroke="var(--ring-track)"
                    stroke-width="10"
                />
                <circle
                    cx="70" cy="70" r="56"
                    fill="none"
                    stroke=color
                    stroke-width="10"
                    stroke-linecap="round"
                    stroke-dasharray=format!("{circumference:.2}")
                    stroke-dashoffset=format!("{offset:.2}")
                    transform="rotate(-90 70 70)"
                    class="health-ring-arc"
                />
            </svg>
            <div class="health-ring-center">
                <span class="health-ring-score metric-value" style=format!("color: {color};")>
                    {score}
                </span>
                <span class="health-ring-label">{subtitle}</span>
            </div>
        </div>
    }
}

/// Segmented LED bar (16 discrete instrument segments) for live load / utilization / wear.
#[component]
pub fn SegmentedLedBar(
    pct: f32,
    #[prop(default = 16)] segments: usize,
    #[prop(default = "var(--cyan)")] active_color: &'static str,
) -> impl IntoView {
    let clamped = pct.clamp(0.0, 100.0);
    let lit = ((clamped / 100.0) * segments as f32).round() as usize;

    view! {
        <div class="led-bar" aria-label=format!("{clamped:.0}%")>
            {(0..segments).map(|i| {
                let on = i < lit;
                let seg_color = if !on {
                    "var(--led-off)"
                } else if i as f32 / segments as f32 >= 0.85 {
                    "var(--crimson)"
                } else if i as f32 / segments as f32 >= 0.68 {
                    "var(--amber)"
                } else {
                    active_color
                };
                view! {
                    <span class="led-seg" style=format!("background: {seg_color};")></span>
                }
            }).collect_view()}
        </div>
    }
}
