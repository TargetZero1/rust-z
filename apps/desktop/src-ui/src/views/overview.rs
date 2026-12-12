use crate::components::gauges::HealthRing;
use crate::components::oscilloscope::SparklineCanvas;
use crate::state::{AppState, NavTab};
use crate::tauri_api::{
    self, BuyerVerdict, HealthSeverity, format_ghz, format_mb_gb, format_uptime, score_color,
    severity_class, severity_label, vendor_class,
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
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"PC Health & Telemetry Overview"</h1>
                    <p class="view-subtitle">
                        {move || {
                            state.snapshot.get().map(|s| {
                                format!(
                                    "{} · {} {} (Build {}) · Uptime {}",
                                    s.os.hostname,
                                    s.os.name,
                                    s.os.version,
                                    s.os.build,
                                    format_uptime(s.os.uptime_secs)
                                )
                            }).unwrap_or_else(|| "Probing local hardware sensors…".to_string())
                        }}
                    </p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-primary"
                        on:click=move |_| state.active_tab.set(NavTab::Passport)
                    >
                        "Open Passport Studio →"
                    </button>
                </div>
            </div>

            // Hero Rig Summary Bento (4 clickable hardware cards)
            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! {
                        <div class="bento-4">
                            <div class="card skeleton-card"></div>
                            <div class="card skeleton-card"></div>
                            <div class="card skeleton-card"></div>
                            <div class="card skeleton-card"></div>
                        </div>
                    }.into_any();
                };
                let live = state.live_sample.get();
                let cpu_clk = live.as_ref().map(|l| l.cpu_clock_mhz).unwrap_or(snap.cpu.live_clock_mhz);
                let cpu_use = live.as_ref().map(|l| l.cpu_usage_pct).unwrap_or(snap.cpu.usage_pct);
                let cpu_tmp = live.as_ref().and_then(|l| l.cpu_temp_c).or(snap.cpu.temp_c);

                let ram_used = live.as_ref().map(|l| l.ram_used_mb).unwrap_or(snap.memory.used_mb);
                let ram_total = live.as_ref().map(|l| l.ram_total_mb).unwrap_or(snap.memory.total_mb);

                let primary_gpu = snap.gpus.first().cloned();
                let gpu_vendor_cls = primary_gpu.as_ref().map(|g| vendor_class(&g.vendor)).unwrap_or("vendor-neutral");
                let gpu_name = primary_gpu.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "No GPU detected".into());
                let gpu_sub = primary_gpu.as_ref().map(|g| {
                    format!("{} {} · {}", format_mb_gb(g.vram_total_mb), g.vram_type, g.architecture)
                }).unwrap_or_else(|| "Integrated / Unknown".into());
                let gpu_temp = live.as_ref().and_then(|l| l.gpu_temp_c).or_else(|| primary_gpu.as_ref().and_then(|g| g.temp_c));
                let gpu_w = live.as_ref().and_then(|l| l.gpu_power_w).or_else(|| primary_gpu.as_ref().and_then(|g| g.power_draw_w));

                let cpu_vendor_cls = vendor_class(&snap.cpu.vendor);
                let mem_xmp = snap.memory.xmp_expo_active;
                let mem_speed = format!("{} MT/s · {}", snap.memory.configured_mts, snap.memory.channel_label);
                let board_name = format!("{} {}", snap.motherboard.manufacturer, snap.motherboard.model);
                let bios_meta = format!("BIOS {} · {}", snap.motherboard.bios_version, if snap.motherboard.uefi_boot { "UEFI" } else { "Legacy" });

                view! {
                    <div class="bento-4">
                        <div
                            class=format!("card hero-card clickable {cpu_vendor_cls}")
                            on:click=move |_| state.active_tab.set(NavTab::CpuBoard)
                        >
                            <div class="card-kicker">
                                <span>"PROCESSOR"</span>
                                <span class="chip chip-subtle">{snap.cpu.architecture.clone()}</span>
                            </div>
                            <div class="hero-card-title">{snap.cpu.brand.clone()}</div>
                            <div class="hero-card-sub">
                                {format!("{}C / {}T · {} · {}", snap.cpu.physical_cores, snap.cpu.logical_threads, snap.cpu.socket, snap.cpu.process_nm)}
                            </div>
                            <div class="hero-card-metrics">
                                <span class="metric-value cyan">{format_ghz(cpu_clk)}</span>
                                <span class="metric-value">{format!("{cpu_use:.0}%")}</span>
                                <span class="metric-value muted">
                                    {cpu_tmp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                </span>
                            </div>
                        </div>

                        <div
                            class=format!("card hero-card clickable {gpu_vendor_cls}")
                            on:click=move |_| state.active_tab.set(NavTab::Graphics)
                        >
                            <div class="card-kicker">
                                <span>"GRAPHICS"</span>
                                {primary_gpu.as_ref().map(|g| view! {
                                    <span class="chip chip-subtle">{g.codename.clone()}</span>
                                })}
                            </div>
                            <div class="hero-card-title">{gpu_name}</div>
                            <div class="hero-card-sub">{gpu_sub}</div>
                            <div class="hero-card-metrics">
                                <span class="metric-value cyan">
                                    {gpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                </span>
                                <span class="metric-value orange">
                                    {gpu_w.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into())}
                                </span>
                                <span class="metric-value muted">
                                    {primary_gpu.as_ref().map(|g| format!("Drv {}", g.driver_version)).unwrap_or_default()}
                                </span>
                            </div>
                        </div>

                        <div
                            class="card hero-card clickable vendor-neutral"
                            on:click=move |_| state.active_tab.set(NavTab::Memory)
                        >
                            <div class="card-kicker">
                                <span>"MEMORY"</span>
                                <span class=if mem_xmp { "chip sev-optimal" } else { "chip sev-caution" }>
                                    {if mem_xmp { "XMP/EXPO" } else { "JEDEC" }}
                                </span>
                            </div>
                            <div class="hero-card-title">
                                {format!("{} {}", format_mb_gb(ram_total), snap.memory.mem_type)}
                            </div>
                            <div class="hero-card-sub">{mem_speed}</div>
                            <div class="hero-card-metrics">
                                <span class="metric-value cyan">{format_mb_gb(ram_used)}</span>
                                <span class="metric-value muted">{format!("used of {}", format_mb_gb(ram_total))}</span>
                                <span class="metric-value">
                                    {format!("{}/{} slots", snap.memory.populated_slots, snap.memory.total_slots)}
                                </span>
                            </div>
                        </div>

                        <div
                            class="card hero-card clickable vendor-neutral"
                            on:click=move |_| state.active_tab.set(NavTab::CpuBoard)
                        >
                            <div class="card-kicker">
                                <span>"PLATFORM & OS"</span>
                                <span class="chip chip-subtle">{format!("{:?}", snap.form_factor)}</span>
                            </div>
                            <div class="hero-card-title">{board_name}</div>
                            <div class="hero-card-sub">{bios_meta}</div>
                            <div class="hero-card-metrics">
                                <span class=if snap.motherboard.secure_boot == Some(true) { "chip sev-optimal" } else { "chip sev-caution" }>
                                    {if snap.motherboard.secure_boot == Some(true) { "Secure Boot" } else { "SB Off" }}
                                </span>
                                <span class=if snap.motherboard.tpm_present == Some(true) { "chip sev-optimal" } else { "chip sev-caution" }>
                                    {if snap.motherboard.tpm_present == Some(true) { "TPM 2.0" } else { "No TPM" }}
                                </span>
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}

            // Health Score Ring + 5-Pillar Breakdown & Rig Doctor Smart Alerts
            <div class="bento-doctor">
                <div class="card health-card">
                    <div class="card-header-row">
                        <h2 class="card-title">"Overall Rig Health"</h2>
                        {move || state.doctor.get().map(|doc| {
                            let (cls, txt) = match doc.verdict {
                                BuyerVerdict::Buy => ("verdict-pill verdict-buy", "VERDICT: BUY / CLEAN"),
                                BuyerVerdict::Negotiate => ("verdict-pill verdict-negotiate", "VERDICT: NEGOTIATE"),
                                BuyerVerdict::WalkAway => ("verdict-pill verdict-walk", "VERDICT: WALK AWAY"),
                            };
                            view! { <span class=cls>{txt}</span> }
                        })}
                    </div>

                    {move || {
                        let Some(doc) = state.doctor.get() else {
                            return view! { <div class="empty-state">"Running Rig Doctor diagnostics…"</div> }.into_any();
                        };
                        let h = doc.health;
                        let pillars = [
                            ("Storage & SMART", h.storage),
                            ("Memory & PCIe", h.memory_pcie),
                            ("Thermals", h.thermals),
                            ("Battery & Power", h.battery),
                            ("Security & Firmware", h.security_firmware),
                        ];
                        view! {
                            <div class="health-layout">
                                <div class="health-ring-col">
                                    <HealthRing score=h.overall size=152 subtitle="RIG SCORE"/>
                                    <div class="checks-summary metric-value">
                                        {format!("{}/{} checks passed", doc.passed_checks, doc.total_checks)}
                                    </div>
                                </div>
                                <div class="pillars-col">
                                    {pillars.into_iter().map(|(name, val)| {
                                        let color = score_color(val);
                                        view! {
                                            <div class="pillar-row">
                                                <div class="pillar-meta">
                                                    <span>{name}</span>
                                                    <span class="metric-value" style=format!("color: {color};")>{format!("{val}/100")}</span>
                                                </div>
                                                <div class="progress-track">
                                                    <div class="progress-fill" style=format!("width: {val}%; background: {color};")></div>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                    <p class="verdict-summary">{doc.verdict_summary}</p>
                                </div>
                            </div>
                        }.into_any()
                    }}
                </div>

                <div class="card doctor-card">
                    <div class="card-header-row">
                        <h2 class="card-title">"Rig Doctor Smart Alerts"</h2>
                        {move || state.doctor.get().map(|d| {
                            let issues = d.findings.iter().filter(|f| f.severity != HealthSeverity::Optimal).count();
                            view! {
                                <span class=if issues == 0 { "chip sev-optimal" } else { "chip sev-caution" }>
                                    {if issues == 0 { "All Clear".to_string() } else { format!("{issues} findings") }}
                                </span>
                            }
                        })}
                    </div>

                    <div class="findings-list">
                        {move || {
                            let Some(doc) = state.doctor.get() else {
                                return view! { <div class="empty-state">"Analyzing hardware topology…"</div> }.into_any();
                            };
                            if doc.findings.is_empty() {
                                return view! {
                                    <div class="finding-item sev-optimal">
                                        <div class="finding-head">
                                            <span class="chip sev-optimal">"OPTIMAL"</span>
                                            <span class="finding-title">"No hardware misconfigurations or wear faults detected."</span>
                                        </div>
                                    </div>
                                }.into_any();
                            }
                            doc.findings.into_iter().map(|f| {
                                let code_for_click = f.code.clone();
                                let code_for_open = f.code.clone();
                                let sev_cls = severity_class(f.severity);
                                let sev_lbl = severity_label(f.severity);
                                let has_fix = !f.fix_hint.trim().is_empty();
                                view! {
                                    <div class=format!("finding-item {sev_cls}")>
                                        <button
                                            class="finding-toggle"
                                            on:click=move |_| {
                                                expanded_codes.update(|set| {
                                                    if !set.remove(&code_for_click) {
                                                        set.insert(code_for_click.clone());
                                                    }
                                                });
                                            }
                                        >
                                            <div class="finding-head">
                                                <span class=format!("chip {sev_cls}")>{sev_lbl}</span>
                                                <span class="finding-cat">{f.category.clone()}</span>
                                                <span class="finding-title">{f.title.clone()}</span>
                                            </div>
                                            <span class="finding-chevron">
                                                {move || if expanded_codes.get().contains(&code_for_open) { "▾" } else { "▸" }}
                                            </span>
                                        </button>
                                        <p class="finding-detail">{f.detail.clone()}</p>
                                        {
                                            let code_check = f.code.clone();
                                            let fix = f.fix_hint.clone();
                                            view! {
                                                <Show when=move || has_fix && expanded_codes.get().contains(&code_check)>
                                                    <div class="finding-fix">
                                                        <strong>"Fix Hint: "</strong>
                                                        <span>{fix.clone()}</span>
                                                    </div>
                                                </Show>
                                            }
                                        }
                                    </div>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                </div>
            </div>

            // 4 Live Sparkline Telemetry Cards
            <div class="bento-4">
                <div class="card spark-card clickable" on:click=move |_| state.active_tab.set(NavTab::CpuBoard)>
                    <div class="spark-head">
                        <span class="card-kicker-text">"CPU LOAD"</span>
                        <span class="metric-value cyan">
                            {move || {
                                let v = state.live_sample.get().map(|l| l.cpu_usage_pct)
                                    .or_else(|| state.snapshot.get().map(|s| s.cpu.usage_pct))
                                    .unwrap_or(0.0);
                                format!("{v:.1}%")
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=cpu_load_series color="#22D3EE" theme=state.theme fixed_min=0.0 fixed_max=100.0/>
                    <div class="spark-foot">
                        <span>"Live Clock"</span>
                        <span class="metric-value">
                            {move || {
                                let c = state.live_sample.get().map(|l| l.cpu_clock_mhz)
                                    .or_else(|| state.snapshot.get().map(|s| s.cpu.live_clock_mhz))
                                    .unwrap_or(0.0);
                                format_ghz(c)
                            }}
                        </span>
                    </div>
                </div>

                <div class="card spark-card clickable" on:click=move |_| state.active_tab.set(NavTab::Graphics)>
                    <div class="spark-head">
                        <span class="card-kicker-text">"GPU TEMP"</span>
                        <span class="metric-value orange">
                            {move || {
                                state.live_sample.get().and_then(|l| l.gpu_temp_c)
                                    .or_else(|| state.snapshot.get().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)))
                                    .map(|t| format!("{t:.0}°C"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=gpu_temp_series color="#FF6B2C" theme=state.theme fixed_min=20.0 fixed_max=95.0/>
                    <div class="spark-foot">
                        <span>"Board Power"</span>
                        <span class="metric-value">
                            {move || {
                                state.live_sample.get().and_then(|l| l.gpu_power_w)
                                    .or_else(|| state.snapshot.get().and_then(|s| s.gpus.first().and_then(|g| g.power_draw_w)))
                                    .map(|w| format!("{w:.1} W"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </span>
                    </div>
                </div>

                <div class="card spark-card clickable" on:click=move |_| state.active_tab.set(NavTab::Memory)>
                    <div class="spark-head">
                        <span class="card-kicker-text">"MEMORY USAGE"</span>
                        <span class="metric-value emerald">
                            {move || {
                                let (used, total) = state.live_sample.get()
                                    .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| state.snapshot.get().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                    .unwrap_or((0, 1));
                                let pct = (used as f32 / total.max(1) as f32) * 100.0;
                                format!("{pct:.0}%")
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=ram_pct_series color="#10B981" theme=state.theme fixed_min=0.0 fixed_max=100.0/>
                    <div class="spark-foot">
                        <span>"Allocated"</span>
                        <span class="metric-value">
                            {move || {
                                let (used, total) = state.live_sample.get()
                                    .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| state.snapshot.get().map(|s| (s.memory.used_mb, s.memory.total_mb)))
                                    .unwrap_or((0, 0));
                                format!("{} / {}", tauri_api::format_mb_gb(used), tauri_api::format_mb_gb(total))
                            }}
                        </span>
                    </div>
                </div>

                <div class="card spark-card clickable" on:click=move |_| state.active_tab.set(NavTab::Storage)>
                    <div class="spark-head">
                        <span class="card-kicker-text">"PRIMARY SSD TEMP"</span>
                        <span class="metric-value amber">
                            {move || {
                                state.live_sample.get().and_then(|l| l.primary_ssd_temp_c)
                                    .or_else(|| state.snapshot.get().and_then(|s| s.drives.first().and_then(|d| d.temp_c)))
                                    .map(|t| format!("{t:.0}°C"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </span>
                    </div>
                    <SparklineCanvas values=ssd_temp_series color="#F59E0B" theme=state.theme fixed_min=20.0 fixed_max=80.0/>
                    <div class="spark-foot">
                        <span>"Health"</span>
                        <span class="metric-value">
                            {move || {
                                state.snapshot.get()
                                    .and_then(|s| s.drives.first().and_then(|d| d.health_pct))
                                    .map(|h| format!("{h}%"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </span>
                    </div>
                </div>
            </div>
        </div>
    }
}
