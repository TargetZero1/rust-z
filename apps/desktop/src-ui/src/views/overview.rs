use crate::components::hardware_visuals::MachinedArcGauge;
use crate::components::oscilloscope::SparklineCanvas;
use crate::state::{AppState, NavTab};
use crate::tauri_api::{
    self, BuyerVerdict, HealthSeverity, format_ghz, format_mb_gb, format_uptime, score_color,
    severity_class, severity_label,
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
    let ssd_temp_series = Signal::derive(move || {
        state
            .history
            .get()
            .ssd_temp
            .iter()
            .copied()
            .collect::<Vec<_>>()
    });

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Overview"</h1>
                    <p class="page-meta mono">
                        {move || {
                            state.snapshot.get().map(|s| {
                                format!(
                                    "{} · {} {} · UP {}",
                                    s.os.hostname,
                                    s.os.name,
                                    s.os.version,
                                    format_uptime(s.os.uptime_secs)
                                )
                            }).unwrap_or_else(|| "Probing hardware…".to_string())
                        }}
                    </p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-primary"
                        on:click=move |_| state.active_tab.set(NavTab::Passport)
                    >
                        "Create PC Passport"
                    </button>
                </div>
            </div>

            // Hero Console: Left Machined Health Dial + Pillars | Right 2x2 Live Instrument Cluster
            <div class="overview-hero">
                <div class="panel">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"01"</span>
                            "System Health"
                        </h2>
                        {move || state.doctor.get().map(|doc| {
                            let (cls, txt) = match doc.verdict {
                                BuyerVerdict::Buy => ("status-pill sev-optimal", "Healthy"),
                                BuyerVerdict::Negotiate => ("status-pill sev-caution", "Attention"),
                                BuyerVerdict::WalkAway => ("status-pill sev-critical", "Faults Found"),
                            };
                            view! {
                                <span class=cls>
                                    <span class="status-dot"></span>
                                    {txt}
                                </span>
                            }
                        })}
                    </div>

                    {move || {
                        let Some(doc) = state.doctor.get() else {
                            return view! { <div class="empty-state">"Running hardware diagnostics…"</div> }.into_any();
                        };
                        let h = doc.health;
                        let dial_col = score_color(h.overall);
                        let pillars = [
                            ("Storage", h.storage),
                            ("Memory & PCIe", h.memory_pcie),
                            ("Thermals", h.thermals),
                            ("Battery", h.battery),
                            ("Security", h.security_firmware),
                        ];

                        view! {
                            <div class="health-console-body">
                                <MachinedArcGauge
                                    pct=h.overall as f32
                                    value_text=h.overall.to_string()
                                    unit="/ 100"
                                    label="RIG SCORE"
                                    color=dial_col
                                    size=164
                                />
                                <div class="pillars-stack">
                                    {pillars.into_iter().map(|(label, val)| {
                                        let bar_cls = if val >= 85 {
                                            "bar-fill bar-fill-ok"
                                        } else if val >= 65 {
                                            "bar-fill bar-fill-warn"
                                        } else {
                                            "bar-fill bar-fill-err"
                                        };
                                        view! {
                                            <div class="pillar-row">
                                                <div class="pillar-meta">
                                                    <span class="muted">{label}</span>
                                                    <span class="mono">{val}</span>
                                                </div>
                                                <div class="bar-track">
                                                    <div class=bar_cls style=format!("width: {val}%;")></div>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                    <div class="faint mono" style="font-size: 11px; margin-top: 2px;">
                                        {format!("{}/{} checks passed", doc.passed_checks, doc.total_checks)}
                                    </div>
                                </div>
                            </div>
                        }.into_any()
                    }}
                </div>

                // Right 2x2 Tactile Live Instrument Cluster
                <div class="instrument-grid-4">
                    <button class="instrument-tile" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                        <div class="tile-top">
                            <span class="micro-label">"CPU"</span>
                            <span class="mono muted" style="font-size: 11.5px;">
                                {move || {
                                    let clk = state.live_sample.get().map(|l| l.cpu_clock_mhz)
                                        .or_else(|| state.snapshot.get().map(|s| s.cpu.live_clock_mhz))
                                        .unwrap_or(0.0);
                                    format_ghz(clk)
                                }}
                            </span>
                        </div>
                        <div class="tile-big mono">
                            {move || {
                                let v = state.live_sample.get().map(|l| l.cpu_usage_pct)
                                    .or_else(|| state.snapshot.get().map(|s| s.cpu.usage_pct))
                                    .unwrap_or(0.0);
                                format!("{v:.0}%")
                            }}
                        </div>
                        <SparklineCanvas values=cpu_load_series color="#e8652c" theme=state.theme height_px=34 fixed_min=0.0 fixed_max=100.0/>
                        <div class="tile-model">
                            {move || state.snapshot.get().map(|s| s.cpu.brand).unwrap_or_else(|| "—".into())}
                        </div>
                    </button>

                    <button class="instrument-tile" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                        <div class="tile-top">
                            <span class="micro-label">"GPU"</span>
                            <span class="mono muted" style="font-size: 11.5px;">
                                {move || {
                                    state.live_sample.get().and_then(|l| l.gpu_power_w)
                                        .or_else(|| state.snapshot.get().and_then(|s| s.gpus.first().and_then(|g| g.power_draw_w)))
                                        .map(|w| format!("{w:.0} W"))
                                        .unwrap_or_else(|| "—".into())
                                }}
                            </span>
                        </div>
                        <div class="tile-big mono">
                            {move || {
                                state.live_sample.get().and_then(|l| l.gpu_temp_c)
                                    .or_else(|| state.snapshot.get().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)))
                                    .map(|t| format!("{t:.0}°C"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </div>
                        <SparklineCanvas values=gpu_temp_series color="#7aa2c4" theme=state.theme height_px=34 fixed_min=20.0 fixed_max=95.0/>
                        <div class="tile-model">
                            {move || state.snapshot.get().and_then(|s| s.gpus.first().map(|g| g.name.clone())).unwrap_or_else(|| "—".into())}
                        </div>
                    </button>

                    <button class="instrument-tile" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                        <div class="tile-top">
                            <span class="micro-label">"MEMORY"</span>
                            <span class="mono muted" style="font-size: 11.5px;">
                                {move || {
                                    state.snapshot.get()
                                        .map(|s| format!("{} MT/s", s.memory.configured_mts))
                                        .unwrap_or_else(|| "—".into())
                                }}
                            </span>
                        </div>
                        <div class="tile-big mono">
                            {move || {
                                let (used, total) = state.live_sample.get()
                                    .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| state.snapshot.get().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                    .unwrap_or((0, 1));
                                format!("{:.0}%", (used as f32 / total.max(1) as f32) * 100.0)
                            }}
                        </div>
                        <SparklineCanvas values=ram_pct_series color="#7aa2c4" theme=state.theme height_px=34 fixed_min=0.0 fixed_max=100.0/>
                        <div class="tile-model mono">
                            {move || {
                                let (used, total) = state.live_sample.get()
                                    .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| state.snapshot.get().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                    .unwrap_or((0, 0));
                                format!("{} / {}", format_mb_gb(used), format_mb_gb(total))
                            }}
                        </div>
                    </button>

                    <button class="instrument-tile" on:click=move |_| state.active_tab.set(NavTab::Storage)>
                        <div class="tile-top">
                            <span class="micro-label">"STORAGE"</span>
                            <span class="mono muted" style="font-size: 11.5px;">
                                {move || {
                                    state.snapshot.get()
                                        .and_then(|s| s.drives.first().and_then(|d| d.health_pct))
                                        .map(|h| format!("{h}% health"))
                                        .unwrap_or_else(|| "—".into())
                                }}
                            </span>
                        </div>
                        <div class="tile-big mono">
                            {move || {
                                state.live_sample.get().and_then(|l| l.primary_ssd_temp_c)
                                    .or_else(|| state.snapshot.get().and_then(|s| s.drives.first().and_then(|d| d.temp_c)))
                                    .map(|t| format!("{t:.0}°C"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </div>
                        <SparklineCanvas values=ssd_temp_series color="#e8652c" theme=state.theme height_px=34 fixed_min=20.0 fixed_max=80.0/>
                        <div class="tile-model">
                            {move || state.snapshot.get().and_then(|s| s.drives.first().map(|d| d.model.clone())).unwrap_or_else(|| "—".into())}
                        </div>
                    </button>
                </div>
            </div>

            // Bottom Row: Left Hardware Directory | Right Rig Doctor Diagnostics
            <div class="cols-2">
                <div class="panel">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"02"</span>
                            "Hardware Summary"
                        </h2>
                    </div>

                    {move || {
                        let Some(snap) = state.snapshot.get() else {
                            return view! { <div class="empty-state">"Detecting hardware…"</div> }.into_any();
                        };
                        let primary_gpu = snap.gpus.first().cloned();
                        let primary_drive = snap.drives.first().cloned();
                        let board_name = format!("{} {}", snap.motherboard.manufacturer, snap.motherboard.model);

                        view! {
                            <div class="item-list">
                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                                    <div class="item-row-left">
                                        <span class="micro-label">"Processor"</span>
                                        <span class="item-row-title">{snap.cpu.brand.clone()}</span>
                                        <span class="item-row-sub">{format!("{}C / {}T · {}", snap.cpu.physical_cores, snap.cpu.logical_threads, snap.cpu.socket)}</span>
                                    </div>
                                    <span class="item-chevron">"›"</span>
                                </button>

                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                                    <div class="item-row-left">
                                        <span class="micro-label">"Graphics"</span>
                                        <span class="item-row-title">{primary_gpu.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "—".into())}</span>
                                        <span class="item-row-sub">
                                            {primary_gpu.as_ref().map(|g| format!("{} {} · Drv {}", format_mb_gb(g.vram_total_mb), g.vram_type, g.driver_version)).unwrap_or_default()}
                                        </span>
                                    </div>
                                    <span class="item-chevron">"›"</span>
                                </button>

                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                                    <div class="item-row-left">
                                        <span class="micro-label">"Memory"</span>
                                        <span class="item-row-title">{format!("{} {}", format_mb_gb(snap.memory.total_mb), snap.memory.mem_type)}</span>
                                        <span class="item-row-sub">{format!("{} MT/s · {} · {}/{} slots", snap.memory.configured_mts, snap.memory.channel_label, snap.memory.populated_slots, snap.memory.total_slots)}</span>
                                    </div>
                                    <span class="item-chevron">"›"</span>
                                </button>

                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Storage)>
                                    <div class="item-row-left">
                                        <span class="micro-label">"Storage"</span>
                                        <span class="item-row-title">{primary_drive.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "—".into())}</span>
                                        <span class="item-row-sub">
                                            {primary_drive.as_ref().map(|d| format!("{} · {}", tauri_api::format_capacity_bytes(d.capacity_bytes), d.interface)).unwrap_or_default()}
                                        </span>
                                    </div>
                                    <span class="item-chevron">"›"</span>
                                </button>

                                {snap.battery.present.then(|| view! {
                                    <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::BatteryPower)>
                                        <div class="item-row-left">
                                            <span class="micro-label">"Battery"</span>
                                            <span class="item-row-title">{format!("{:.1}% capacity · Grade {}", snap.battery.health_pct, snap.battery.grade)}</span>
                                            <span class="item-row-sub">
                                                {format!("{} · {:.0}% charged", snap.battery.cycle_count.map(|c| format!("{c} cycles")).unwrap_or_else(|| "—".into()), snap.battery.charge_pct)}
                                            </span>
                                        </div>
                                        <span class="item-chevron">"›"</span>
                                    </button>
                                })}

                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                                    <div class="item-row-left">
                                        <span class="micro-label">"Platform"</span>
                                        <span class="item-row-title">{board_name}</span>
                                        <span class="item-row-sub">{format!("BIOS {} · {}", snap.motherboard.bios_version, if snap.motherboard.uefi_boot { "UEFI" } else { "Legacy" })}</span>
                                    </div>
                                    <span class="item-chevron">"›"</span>
                                </button>
                            </div>
                        }.into_any()
                    }}
                </div>

                <div class="panel">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"03"</span>
                            "Rig Doctor"
                        </h2>
                        {move || state.doctor.get().map(|d| {
                            let issues = d.findings.iter().filter(|f| f.severity != HealthSeverity::Optimal).count();
                            view! {
                                <span class="mono faint" style="font-size: 11.5px;">
                                    {if issues == 0 { "All clear".to_string() } else { format!("{issues} items") }}
                                </span>
                            }
                        })}
                    </div>

                    {move || {
                        let Some(doc) = state.doctor.get() else {
                            return view! { <div class="empty-state">"Analyzing hardware…"</div> }.into_any();
                        };
                        let notable: Vec<_> = doc.findings.into_iter().filter(|f| f.severity != HealthSeverity::Optimal).collect();
                        if notable.is_empty() {
                            return view! {
                                <div class="empty-state" style="text-align: left; padding: 12px 2px;">
                                    <div style="display: flex; align-items: center; gap: 10px; color: var(--ink); font-weight: 550;">
                                        <span class="status-led led-ok"></span>
                                        "No hardware faults or configuration issues detected."
                                    </div>
                                    <p class="muted" style="margin: 8px 0 0 17px; font-size: 12.5px;">
                                        {doc.verdict_summary}
                                    </p>
                                </div>
                            }.into_any();
                        }

                        view! {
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
                        }.into_any()
                    }}
                </div>
            </div>
        </div>
    }
}
