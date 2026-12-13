use crate::components::hardware_stage::{RigOverviewStage, StudioArcGauge};
use crate::components::oscilloscope::SparklineCanvas;
use crate::state::{AppState, NavTab};
use crate::tauri_api::{
    BuyerVerdict, HealthSeverity, format_ghz, format_mb_gb, format_uptime, severity_class,
    severity_label,
};
use leptos::prelude::*;
use std::collections::HashSet;

fn severity_rank(sev: HealthSeverity) -> u8 {
    match sev {
        HealthSeverity::Critical => 0,
        HealthSeverity::Caution => 1,
        HealthSeverity::Info => 2,
        HealthSeverity::Optimal => 3,
    }
}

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
                        <div class="health-head-left">
                            <h2 class="panel-title">"Health Score"</h2>
                            {move || state.doctor.get().map(|doc| {
                                let (lbl, cls) = match doc.verdict {
                                    BuyerVerdict::Buy => ("BUY", "verdict-badge verdict-buy"),
                                    BuyerVerdict::Negotiate => ("NEGOTIATE", "verdict-badge verdict-negotiate"),
                                    BuyerVerdict::WalkAway => ("WALK AWAY", "verdict-badge verdict-walk"),
                                };
                                view! { <span class=cls>{lbl}</span> }
                            })}
                        </div>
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

                        let verdict_summary = doc.verdict_summary;
                        let rows: [(&str, String, u8); 5] = [
                            ("Storage", storage_lbl, h.storage),
                            ("Memory", format!("{}%", h.memory_pcie), h.memory_pcie),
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
                                    size=152
                                />
                            </div>

                            {(!verdict_summary.trim().is_empty()).then(|| view! {
                                <div class="verdict-summary">{verdict_summary}</div>
                            })}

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

            // Always-Visible Rig Doctor Audit Summary Strip
            <div class="panel doctor-audit-strip">
                <div class="panel-head">
                    <div class="doctor-audit-head-left">
                        <h2 class="panel-title">"Rig Doctor Audit"</h2>
                        {move || state.doctor.get().map(|doc| {
                            let flagged = doc.findings.iter().filter(|f| f.severity != HealthSeverity::Optimal).count();
                            let cls = if flagged == 0 { "status-pill sev-optimal mono" } else { "status-pill sev-caution mono" };
                            view! {
                                <span class=cls>
                                    <span class="status-dot"></span>
                                    {format!("{}/{} checks passed", doc.passed_checks, doc.total_checks)}
                                </span>
                            }
                        })}
                    </div>
                    <div class="header-actions">
                        <button class="btn btn-sm" on:click=move |_| state.active_tab.set(NavTab::Sensors)>
                            "Sensors Matrix →"
                        </button>
                        <button class="btn btn-sm" on:click=move |_| state.active_tab.set(NavTab::Benchmarks)>
                            "Bench & Stress →"
                        </button>
                        <button class="btn btn-sm btn-primary" on:click=move |_| state.active_tab.set(NavTab::Passport)>
                            "Verify Passport →"
                        </button>
                    </div>
                </div>

                {move || {
                    let Some(doc) = state.doctor.get() else {
                        return view! { <div class="muted" style="font-size: 12.5px;">"Evaluating hardware diagnostics…"</div> }.into_any();
                    };

                    let mut findings = doc.findings;
                    findings.sort_by_key(|f| severity_rank(f.severity));

                    if findings.is_empty() {
                        return view! {
                            <div class="doctor-pill-strip">
                                <span class="doctor-check-pill sev-optimal">
                                    <span class="status-dot"></span>
                                    "All diagnostic checks optimal · Zero issues detected"
                                </span>
                            </div>
                        }.into_any();
                    }

                    let findings_for_drawer = findings.clone();
                    view! {
                        <div class="doctor-pill-strip">
                            {findings.into_iter().map(|f| {
                                let code_click = f.code.clone();
                                let code_active = f.code;
                                let sev_cls = severity_class(f.severity);
                                let title = f.title;
                                view! {
                                    <button
                                        class=move || {
                                            if expanded_codes.get().contains(&code_active) {
                                                format!("doctor-check-pill {sev_cls} active")
                                            } else {
                                                format!("doctor-check-pill {sev_cls}")
                                            }
                                        }
                                        title="Click to inspect details & fix hint"
                                        on:click=move |_| {
                                            expanded_codes.update(|set| {
                                                if !set.remove(&code_click) {
                                                    set.insert(code_click.clone());
                                                }
                                            });
                                        }
                                    >
                                        <span class="status-dot"></span>
                                        <span>{title}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>

                        {move || {
                            let open = expanded_codes.get();
                            let active_items: Vec<_> = findings_for_drawer
                                .iter()
                                .filter(|f| open.contains(&f.code))
                                .cloned()
                                .collect();
                            if active_items.is_empty() {
                                return None;
                            }
                            Some(view! {
                                <div class="finding-list doctor-finding-drawer">
                                    {active_items.into_iter().map(|f| {
                                        let code_close = f.code;
                                        let sev_cls = severity_class(f.severity);
                                        let sev_lbl = severity_label(f.severity);
                                        let has_fix = !f.fix_hint.trim().is_empty();
                                        view! {
                                            <div class="finding-row">
                                                <button
                                                    class="finding-btn"
                                                    on:click=move |_| {
                                                        expanded_codes.update(|set| {
                                                            set.remove(&code_close);
                                                        });
                                                    }
                                                >
                                                    <div class="finding-left">
                                                        <span class=format!("status-pill {sev_cls}")>
                                                            <span class="status-dot"></span>
                                                            {sev_lbl}
                                                        </span>
                                                        <span class="finding-title">{f.title}</span>
                                                        <span class="tag mono">{f.category}</span>
                                                    </div>
                                                    <span class="faint">"−"</span>
                                                </button>
                                                <div class="finding-body">
                                                    <div>{f.detail}</div>
                                                    {has_fix.then(|| view! {
                                                        <div class="finding-fix">{f.fix_hint}</div>
                                                    })}
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            })
                        }}
                    }.into_any()
                }}
            </div>
        </div>
    }
}
