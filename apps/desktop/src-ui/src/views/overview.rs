use crate::components::hardware_stage::{RigOverviewStage, StudioArcGauge};
use crate::components::oscilloscope::SparklineCanvas;
use crate::state::{AppState, NavTab};
use crate::tauri_api::{
    BuyerVerdict, HealthSeverity, format_ghz, format_mb_gb, format_uptime, severity_class,
    severity_label,
};
use leptos::prelude::*;
use std::collections::HashSet;

#[component]
pub fn OverviewView(state: AppState) -> impl IntoView {
    let expanded_codes = RwSignal::new(HashSet::<String>::new());

    let cpu_load_series = Signal::derive(move || {
        state
            .history
            .get()
            .cpu_load
            .iter()
            .copied()
            .collect::<Vec<_>>()
    });
    let gpu_temp_series = Signal::derive(move || {
        state
            .history
            .get()
            .gpu_temp
            .iter()
            .copied()
            .collect::<Vec<_>>()
    });
    let ram_pct_series = Signal::derive(move || {
        state
            .history
            .get()
            .ram_pct
            .iter()
            .copied()
            .collect::<Vec<_>>()
    });

    // Live floating callout strings anchored to the 3D isometric rig
    let cpu_callout = Signal::derive(move || {
        let Some(snap) = state.snapshot.get() else {
            return "CPU · Probing…".into();
        };
        let clk = state
            .live_sample
            .get()
            .map(|l| l.cpu_clock_mhz)
            .unwrap_or(snap.cpu.live_clock_mhz);
        // Short clean CPU model for floating callout
        let short = snap
            .cpu
            .brand
            .replace("13th Gen ", "")
            .replace("14th Gen ", "")
            .replace("12th Gen ", "")
            .replace("Intel Core ", "")
            .replace("AMD Ryzen ", "Ryzen ");
        format!("{short} · {}", format_ghz(clk))
    });

    let gpu_callout = Signal::derive(move || {
        let live = state.live_sample.get();
        let snap = state.snapshot.get();
        let temp = live.as_ref().and_then(|l| l.gpu_temp_c).or_else(|| {
            snap.as_ref()
                .and_then(|s| s.gpus.first().and_then(|g| g.temp_c))
        });
        let pow = live.as_ref().and_then(|l| l.gpu_power_w).or_else(|| {
            snap.as_ref()
                .and_then(|s| s.gpus.first().and_then(|g| g.power_draw_w))
        });
        match (temp, pow) {
            (Some(t), Some(w)) => format!("GPU · {t:.0}°C · {w:.0}W"),
            (Some(t), None) => format!("GPU · {t:.0}°C"),
            _ => snap
                .and_then(|s| s.gpus.first().map(|g| format!("GPU · {}", g.vram_type)))
                .unwrap_or_else(|| "GPU · Active".into()),
        }
    });

    let ram_callout = Signal::derive(move || {
        let Some(snap) = state.snapshot.get() else {
            return "RAM · —".into();
        };
        format!(
            "{} {} · {} MT/s",
            format_mb_gb(snap.memory.total_mb),
            snap.memory.mem_type,
            snap.memory.configured_mts
        )
    });

    let nvme_callout = Signal::derive(move || {
        let Some(snap) = state.snapshot.get() else {
            return "NVMe · —".into();
        };
        if let Some(d) = snap.drives.first() {
            match d.health_pct {
                Some(h) => format!("NVMe · {h}% Health"),
                None => format!("{} · {}", d.interface, d.media_kind),
            }
        } else {
            "Storage · —".into()
        }
    });

    let rig_activity = Signal::derive(move || {
        let u = state
            .live_sample
            .get()
            .map(|l| l.cpu_usage_pct)
            .or_else(|| state.snapshot.get().map(|s| s.cpu.usage_pct))
            .unwrap_or(18.0);
        (u / 100.0).clamp(0.18, 1.0)
    });

    view! {
        <div class="page">
            <div class="overview-grid">
                <RigOverviewStage
                    cpu_callout=cpu_callout
                    gpu_callout=gpu_callout
                    ram_callout=ram_callout
                    nvme_callout=nvme_callout
                    activity=rig_activity
                    on_select_tab=Callback::new(move |tab| state.active_tab.set(tab))
                />

                // Right Health Score Frosted Column (Concept A)
                <div class="panel health-rail-card">
                    <div class="panel-head">
                        <h2 class="panel-title">"Health Score"</h2>
                        <button
                            class="btn-link"
                            on:click=move |_| state.active_tab.set(NavTab::Passport)
                        >
                            "Passport →"
                        </button>
                    </div>

                    {move || {
                        let Some(doc) = state.doctor.get() else {
                            return view! { <div class="empty-state">"Running diagnostics…"</div> }.into_any();
                        };
                        let snap = state.snapshot.get();
                        let h = doc.health;
                        let verdict_txt = match doc.verdict {
                            BuyerVerdict::Buy => "Healthy".to_string(),
                            BuyerVerdict::Negotiate => "Attention".to_string(),
                            BuyerVerdict::WalkAway => "Issues Found".to_string(),
                        };

                        let ram_pct = snap.as_ref().map(|s| {
                            ((s.memory.used_mb as f32 / s.memory.total_mb.max(1) as f32) * 100.0).round() as u8
                        }).unwrap_or(h.memory_pcie);
                        let storage_lbl = snap.as_ref()
                            .and_then(|s| s.drives.first().and_then(|d| d.health_pct))
                            .map(|v| format!("{v}%"))
                            .unwrap_or_else(|| format!("{}%", h.storage));
                        let therm_lbl = state.live_sample.get().and_then(|l| l.gpu_temp_c)
                            .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)))
                            .or_else(|| snap.as_ref().and_then(|s| s.drives.first().and_then(|d| d.temp_c)))
                            .map(|t| format!("{t:.0}°C"))
                            .unwrap_or_else(|| format!("{}%", h.thermals));
                        let bat_lbl = snap.as_ref().map(|s| {
                            if s.battery.present {
                                format!("{:.0}%{}", s.battery.charge_pct, if s.battery.on_ac { ", plugged in" } else { "" })
                            } else {
                                "AC Power".into()
                            }
                        }).unwrap_or_else(|| "—".into());
                        let sec_lbl = if h.security_firmware >= 90 { "Verified, secure" } else { "Review firmware" };

                        let rows: [(&str, String, u8); 5] = [
                            ("Storage", storage_lbl, h.storage),
                            ("Memory", format!("{ram_pct}%"), ram_pct),
                            ("Thermals", therm_lbl, h.thermals),
                            ("Battery", bat_lbl, h.battery),
                            ("Security", sec_lbl.into(), h.security_firmware),
                        ];

                        view! {
                            <div class="health-dial-center">
                                <StudioArcGauge
                                    pct=h.overall as f32
                                    value_text=h.overall.to_string()
                                    unit="/ 100"
                                    subtitle=verdict_txt
                                    color="var(--accent)"
                                    size=156
                                />
                            </div>

                            <div class="pillars-stack">
                                {rows.into_iter().map(|(label, val_txt, pct)| view! {
                                    <div class="pillar-row">
                                        <div class="pillar-meta">
                                            <span class="muted">{label}</span>
                                            <span class="mono">{val_txt}</span>
                                        </div>
                                        <div class="bar-track">
                                            <div class="bar-fill" style=format!("width: {}%;", pct.clamp(4, 100))></div>
                                        </div>
                                    </div>
                                }).collect_view()}
                            </div>

                            <div class="health-foot mono">
                                <span>{format!("CHECKS PASSED: {}/{}", doc.passed_checks, doc.total_checks)}</span>
                                <span>
                                    {snap.map(|s| format!("UPTIME: {}", format_uptime(s.os.uptime_secs))).unwrap_or_default()}
                                </span>
                            </div>
                        }.into_any()
                    }}
                </div>
            </div>

            // Bottom 3 Minimal Live Waveform Cards (Concept A)
            <div class="wave-strip-3">
                <button class="wave-card" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                    <div class="wave-card-top">
                        <span class="wave-card-label">"CPU Load"</span>
                        <span class="wave-card-stat mono">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let use_pct = live.as_ref().map(|l| l.cpu_usage_pct)
                                    .or_else(|| snap.as_ref().map(|s| s.cpu.usage_pct))
                                    .unwrap_or(0.0);
                                let clk = live.as_ref().map(|l| l.cpu_clock_mhz)
                                    .or_else(|| snap.as_ref().map(|s| s.cpu.live_clock_mhz))
                                    .unwrap_or(0.0);
                                format!("{use_pct:.0}% · {}", format_ghz(clk))
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=cpu_load_series color="#e8652c" theme=state.theme height_px=40 fixed_min=0.0 fixed_max=100.0/>
                </button>

                <button class="wave-card" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                    <div class="wave-card-top">
                        <span class="wave-card-label">"GPU Temp"</span>
                        <span class="wave-card-stat mono">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let t = live.as_ref().and_then(|l| l.gpu_temp_c)
                                    .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)));
                                let w = live.as_ref().and_then(|l| l.gpu_power_w)
                                    .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.power_draw_w)));
                                match (t, w) {
                                    (Some(tc), Some(pw)) => format!("{tc:.0}°C · {pw:.0} W"),
                                    (Some(tc), None) => format!("{tc:.0}°C"),
                                    _ => "—".into(),
                                }
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=gpu_temp_series color="#e8652c" theme=state.theme height_px=40 fixed_min=20.0 fixed_max=95.0/>
                </button>

                <button class="wave-card" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                    <div class="wave-card-top">
                        <span class="wave-card-label">"Memory"</span>
                        <span class="wave-card-stat mono">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let (used, total) = live.as_ref().map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| snap.as_ref().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                    .unwrap_or((0, 0));
                                let mts = snap.as_ref().map(|s| s.memory.configured_mts).unwrap_or(0);
                                format!("{} / {} · {} MT/s", format_mb_gb(used), format_mb_gb(total), mts)
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=ram_pct_series color="#e8652c" theme=state.theme height_px=40 fixed_min=0.0 fixed_max=100.0/>
                </button>
            </div>

            // Only show Rig Doctor alerts panel below when notable findings exist
            {move || {
                let doc = state.doctor.get()?;
                let notable: Vec<_> = doc.findings.into_iter().filter(|f| f.severity != HealthSeverity::Optimal).collect();
                if notable.is_empty() {
                    return None;
                }
                Some(view! {
                    <div class="panel">
                        <div class="panel-head">
                            <h2 class="panel-title">"Rig Doctor Findings"</h2>
                            <span class="mono faint" style="font-size: 11.5px;">{format!("{} items", notable.len())}</span>
                        </div>
                        <div class="finding-list">
                            {notable.into_iter().map(|f| {
                                let code_click = f.code.clone();
                                let code_open = f.code.clone();
                                let code_check = f.code.clone();
                                let sev_cls = severity_class(f.severity);
                                let sev_lbl = severity_label(f.severity);
                                let detail = f.detail.clone();
                                let fix = f.fix_hint.clone();
                                let has_fix = !fix.trim().is_empty();
                                view! {
                                    <div class="finding-row">
                                        <button
                                            class="finding-btn"
                                            on:click=move |_| {
                                                expanded_codes.update(|set| {
                                                    if !set.remove(&code_click) {
                                                        set.insert(code_click.clone());
                                                    }
                                                });
                                            }
                                        >
                                            <div class="finding-left">
                                                <span class=format!("status-pill {sev_cls}")>
                                                    <span class="status-dot"></span>
                                                    {sev_lbl}
                                                </span>
                                                <span class="finding-title">{f.title.clone()}</span>
                                            </div>
                                            <span class="faint">
                                                {move || if expanded_codes.get().contains(&code_open) { "−" } else { "+" }}
                                            </span>
                                        </button>
                                        <Show when=move || expanded_codes.get().contains(&code_check)>
                                            <div class="finding-body">
                                                <div>{detail.clone()}</div>
                                                {has_fix.then(|| view! {
                                                    <div class="finding-fix">{fix.clone()}</div>
                                                })}
                                            </div>
                                        </Show>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                })
            }}
        </div>
    }
}
