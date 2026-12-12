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
    let show_activity = RwSignal::new(false);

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
                    <p class="page-meta">
                        {move || {
                            state.snapshot.get().map(|s| {
                                format!(
                                    "{} · {} {} · Uptime {}",
                                    s.os.hostname,
                                    s.os.name,
                                    s.os.version,
                                    format_uptime(s.os.uptime_secs)
                                )
                            }).unwrap_or_else(|| "Reading system hardware…".to_string())
                        }}
                    </p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-primary"
                        on:click=move |_| state.active_tab.set(NavTab::Passport)
                    >
                        "Create Passport"
                    </button>
                </div>
            </div>

            // Health & Diagnostics Summary (flat, calm, zero neon)
            <section class="section">
                {move || {
                    let Some(doc) = state.doctor.get() else {
                        return view! { <div class="empty-state">"Running hardware diagnostics…"</div> }.into_any();
                    };
                    let h = doc.health;
                    let score_col = score_color(h.overall);
                    let (verdict_cls, verdict_txt) = match doc.verdict {
                        BuyerVerdict::Buy => ("status-pill sev-optimal", "Healthy"),
                        BuyerVerdict::Negotiate => ("status-pill sev-caution", "Attention Needed"),
                        BuyerVerdict::WalkAway => ("status-pill sev-critical", "Issues Detected"),
                    };
                    let pillars = [
                        ("Storage", h.storage),
                        ("Memory", h.memory_pcie),
                        ("Thermals", h.thermals),
                        ("Battery", h.battery),
                        ("Security", h.security_firmware),
                    ];
                    let notable_count = doc.findings.iter().filter(|f| f.severity != HealthSeverity::Optimal).count();

                    view! {
                        <div class="health-summary">
                            <div class="health-score-block">
                                <div>
                                    <span class="health-number mono" style=format!("color: {score_col};")>{h.overall}</span>
                                    <span class="health-denom mono">"/100"</span>
                                </div>
                                <div class="health-meta-col">
                                    <span class=verdict_cls>
                                        <span class="status-dot"></span>
                                        {verdict_txt}
                                    </span>
                                    <span class="muted" style="font-size: 12px;">
                                        {format!("{}/{} checks passed", doc.passed_checks, doc.total_checks)}
                                    </span>
                                </div>
                            </div>

                            <div class="health-pillars-inline">
                                {pillars.into_iter().map(|(label, val)| {
                                    let bar_cls = if val >= 85 {
                                        "bar-fill bar-fill-ok"
                                    } else if val >= 65 {
                                        "bar-fill bar-fill-warn"
                                    } else {
                                        "bar-fill bar-fill-err"
                                    };
                                    view! {
                                        <div class="pillar-mini">
                                            <div class="pillar-mini-top">
                                                <span class="muted">{label}</span>
                                                <span class="mono">{val}</span>
                                            </div>
                                            <div class="bar-track">
                                                <div class=bar_cls style=format!("width: {val}%;")></div>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        {(notable_count > 0).then(|| view! {
                            <div class="finding-list" style="margin-top: 8px;">
                                {doc.findings.into_iter().filter(|f| f.severity != HealthSeverity::Optimal).map(|f| {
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
                                                    <span class="finding-cat">{f.category.clone()}</span>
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
                        })}
                    }.into_any()
                }}
            </section>

            // System Hardware Summary (clean flat clickable rows — like macOS System Info)
            <section class="section">
                <div class="section-head">
                    <h2 class="section-title">"Hardware"</h2>
                </div>

                {move || {
                    let Some(snap) = state.snapshot.get() else {
                        return view! { <div class="empty-state">"Detecting hardware…"</div> }.into_any();
                    };
                    let live = state.live_sample.get();
                    let cpu_clk = live.as_ref().map(|l| l.cpu_clock_mhz).unwrap_or(snap.cpu.live_clock_mhz);
                    let cpu_use = live.as_ref().map(|l| l.cpu_usage_pct).unwrap_or(snap.cpu.usage_pct);

                    let ram_used = live.as_ref().map(|l| l.ram_used_mb).unwrap_or(snap.memory.used_mb);
                    let ram_total = live.as_ref().map(|l| l.ram_total_mb).unwrap_or(snap.memory.total_mb);

                    let primary_gpu = snap.gpus.first().cloned();
                    let gpu_name = primary_gpu.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "None detected".into());
                    let gpu_sub = primary_gpu.as_ref().map(|g| {
                        format!("{} {}", format_mb_gb(g.vram_total_mb), g.vram_type)
                    }).unwrap_or_default();
                    let gpu_temp = live.as_ref().and_then(|l| l.gpu_temp_c)
                        .or_else(|| primary_gpu.as_ref().and_then(|g| g.temp_c));

                    let primary_drive = snap.drives.first().cloned();
                    let drive_name = primary_drive.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| "None detected".into());
                    let drive_sub = primary_drive.as_ref().map(|d| {
                        format!("{} · {}", tauri_api::format_capacity_bytes(d.capacity_bytes), d.interface)
                    }).unwrap_or_default();
                    let drive_health = primary_drive.as_ref().and_then(|d| d.health_pct);

                    let board_name = format!("{} {}", snap.motherboard.manufacturer, snap.motherboard.model);
                    let bios_meta = format!("BIOS {}", snap.motherboard.bios_version);

                    view! {
                        <div class="item-list">
                            <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                                <div class="item-row-left">
                                    <span class="item-row-kicker">"Processor"</span>
                                    <span class="item-row-title">{snap.cpu.brand.clone()}</span>
                                    <span class="item-row-sub">
                                        {format!("{} cores / {} threads · {}", snap.cpu.physical_cores, snap.cpu.logical_threads, snap.cpu.socket)}
                                    </span>
                                </div>
                                <div class="item-row-right">
                                    <span class="item-row-stat mono">{format!("{} · {cpu_use:.0}%", format_ghz(cpu_clk))}</span>
                                    <span class="item-chevron">"›"</span>
                                </div>
                            </button>

                            <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                                <div class="item-row-left">
                                    <span class="item-row-kicker">"Graphics"</span>
                                    <span class="item-row-title">{gpu_name}</span>
                                    <span class="item-row-sub">{gpu_sub}</span>
                                </div>
                                <div class="item-row-right">
                                    <span class="item-row-stat mono">
                                        {gpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="item-chevron">"›"</span>
                                </div>
                            </button>

                            <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                                <div class="item-row-left">
                                    <span class="item-row-kicker">"Memory"</span>
                                    <span class="item-row-title">{format!("{} {}", format_mb_gb(ram_total), snap.memory.mem_type)}</span>
                                    <span class="item-row-sub">
                                        {format!("{} MT/s · {} · {}/{} slots", snap.memory.configured_mts, snap.memory.channel_label, snap.memory.populated_slots, snap.memory.total_slots)}
                                    </span>
                                </div>
                                <div class="item-row-right">
                                    <span class="item-row-stat mono">{format!("{} used", format_mb_gb(ram_used))}</span>
                                    <span class="item-chevron">"›"</span>
                                </div>
                            </button>

                            <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::Storage)>
                                <div class="item-row-left">
                                    <span class="item-row-kicker">"Primary Storage"</span>
                                    <span class="item-row-title">{drive_name}</span>
                                    <span class="item-row-sub">{drive_sub}</span>
                                </div>
                                <div class="item-row-right">
                                    <span class="item-row-stat mono">
                                        {drive_health.map(|h| format!("{h}% health")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="item-chevron">"›"</span>
                                </div>
                            </button>

                            {snap.battery.present.then(|| view! {
                                <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::BatteryPower)>
                                    <div class="item-row-left">
                                        <span class="item-row-kicker">"Battery"</span>
                                        <span class="item-row-title">{format!("{:.1}% capacity · Grade {}", snap.battery.health_pct, snap.battery.grade)}</span>
                                        <span class="item-row-sub">
                                            {format!(
                                                "{} · {}",
                                                snap.battery.cycle_count.map(|c| format!("{c} cycles")).unwrap_or_else(|| "Cycles —".into()),
                                                snap.battery.power_plan
                                            )}
                                        </span>
                                    </div>
                                    <div class="item-row-right">
                                        <span class="item-row-stat mono">{format!("{:.0}%", snap.battery.charge_pct)}</span>
                                        <span class="item-chevron">"›"</span>
                                    </div>
                                </button>
                            })}

                            <button class="item-row" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                                <div class="item-row-left">
                                    <span class="item-row-kicker">"Motherboard"</span>
                                    <span class="item-row-title">{board_name}</span>
                                    <span class="item-row-sub">{bios_meta}</span>
                                </div>
                                <div class="item-row-right">
                                    <span class="item-row-stat muted">
                                        {if snap.motherboard.uefi_boot { "UEFI" } else { "Legacy" }}
                                    </span>
                                    <span class="item-chevron">"›"</span>
                                </div>
                            </button>
                        </div>
                    }.into_any()
                }}
            </section>

            // Expandable Live Graphs (kept tucked away by default so Overview stays serene)
            <section class="section">
                <div class="section-head">
                    <h2 class="section-title">"Live Activity"</h2>
                    <button
                        class="btn-link"
                        on:click=move |_| show_activity.update(|v| *v = !*v)
                    >
                        {move || if show_activity.get() { "Hide graphs" } else { "Show graphs" }}
                    </button>
                </div>

                <Show when=move || show_activity.get()>
                    <div class="spark-grid">
                        <div class="spark-cell" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                            <div class="spark-top">
                                <span class="spark-label">"CPU Load"</span>
                                <span class="spark-val mono">
                                    {move || {
                                        let v = state.live_sample.get().map(|l| l.cpu_usage_pct)
                                            .or_else(|| state.snapshot.get().map(|s| s.cpu.usage_pct))
                                            .unwrap_or(0.0);
                                        format!("{v:.0}%")
                                    }}
                                </span>
                            </div>
                            <SparklineCanvas values=cpu_load_series color="#d97745" theme=state.theme fixed_min=0.0 fixed_max=100.0/>
                        </div>

                        <div class="spark-cell" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                            <div class="spark-top">
                                <span class="spark-label">"GPU Temp"</span>
                                <span class="spark-val mono">
                                    {move || {
                                        state.live_sample.get().and_then(|l| l.gpu_temp_c)
                                            .or_else(|| state.snapshot.get().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)))
                                            .map(|t| format!("{t:.0}°C"))
                                            .unwrap_or_else(|| "—".into())
                                    }}
                                </span>
                            </div>
                            <SparklineCanvas values=gpu_temp_series color="#9a9aa3" theme=state.theme fixed_min=20.0 fixed_max=95.0/>
                        </div>

                        <div class="spark-cell" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                            <div class="spark-top">
                                <span class="spark-label">"Memory"</span>
                                <span class="spark-val mono">
                                    {move || {
                                        let (used, total) = state.live_sample.get()
                                            .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                            .or_else(|| state.snapshot.get().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                            .unwrap_or((0, 1));
                                        format!("{:.0}%", (used as f32 / total.max(1) as f32) * 100.0)
                                    }}
                                </span>
                            </div>
                            <SparklineCanvas values=ram_pct_series color="#9a9aa3" theme=state.theme fixed_min=0.0 fixed_max=100.0/>
                        </div>

                        <div class="spark-cell" on:click=move |_| state.active_tab.set(NavTab::Storage)>
                            <div class="spark-top">
                                <span class="spark-label">"SSD Temp"</span>
                                <span class="spark-val mono">
                                    {move || {
                                        state.live_sample.get().and_then(|l| l.primary_ssd_temp_c)
                                            .or_else(|| state.snapshot.get().and_then(|s| s.drives.first().and_then(|d| d.temp_c)))
                                            .map(|t| format!("{t:.0}°C"))
                                            .unwrap_or_else(|| "—".into())
                                    }}
                                </span>
                            </div>
                            <SparklineCanvas values=ssd_temp_series color="#9a9aa3" theme=state.theme fixed_min=20.0 fixed_max=80.0/>
                        </div>
                    </div>
                </Show>
            </section>
        </div>
    }
}
