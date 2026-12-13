use crate::components::hardware_meshes::HardwareModel;
use crate::components::hardware_stage::{HardwareHeroStage, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::{CoreKind, format_ghz, format_kb_human};
use leptos::prelude::*;

fn heat_classes(use_pct: f32) -> (&'static str, &'static str) {
    if use_pct > 80.0 {
        ("core-tile heat-hot", "bar-fill bar-fill-err")
    } else if use_pct >= 50.0 {
        ("core-tile heat-warn", "bar-fill bar-fill-warn")
    } else {
        ("core-tile heat-ok", "bar-fill bar-fill-ok")
    }
}

fn cache_bar_class(level: u8) -> &'static str {
    match level {
        1 => "bar-fill bar-fill-accent",
        2 => "bar-fill bar-fill-steel",
        _ => "bar-fill bar-fill-ok",
    }
}

#[component]
pub fn CpuBoardView(state: AppState) -> impl IntoView {
    let show_isa = RwSignal::new(false);

    let cpu_activity = Signal::derive(move || {
        let u = state
            .live_sample
            .get()
            .map(|l| l.cpu_usage_pct)
            .or_else(|| state.snapshot.get().map(|s| s.cpu.usage_pct))
            .unwrap_or(15.0);
        (u / 100.0).clamp(0.12, 1.0)
    });

    let cpu_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.cpu_load.is_empty() {
            list.push(TraceSeries {
                label: "CPU Load".into(),
                unit: "%".into(),
                color: "#e8652c".into(),
                values: h.cpu_load.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.cpu_clock_ghz.is_empty() {
            list.push(TraceSeries {
                label: "Core Clock".into(),
                unit: " GHz".into(),
                color: "#6fa8dc".into(),
                values: h.cpu_clock_ghz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        list
    });

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"CPU & Board"</h1>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Loading CPU and motherboard details…"</div> }.into_any();
                };
                let cpu = snap.cpu;
                let mb = snap.motherboard;

                let base_clk = cpu.base_clock_mhz;
                let boost_clk = cpu.boost_clock_mhz;
                let fallback_clk = cpu.live_clock_mhz;
                let fallback_use = cpu.usage_pct;
                let fallback_temp = cpu.temp_c;
                let pkg_power = cpu.package_power_w;
                let tdp_watts = cpu.tdp_watts;
                let core_count = cpu.cores.len();
                let cores_snapshot = cpu.cores;
                let isa_flags = cpu.isa_flags;
                let isa_count = isa_flags.len();

                let topo_short = if cpu.p_cores > 0 || cpu.e_cores > 0 || cpu.lp_e_cores > 0 {
                    if cpu.lp_e_cores > 0 {
                        format!(
                            "{}P + {}E + {}LP · {}T",
                            cpu.p_cores, cpu.e_cores, cpu.lp_e_cores, cpu.logical_threads
                        )
                    } else {
                        format!("{}P + {}E · {}T", cpu.p_cores, cpu.e_cores, cpu.logical_threads)
                    }
                } else {
                    format!("{}C / {}T", cpu.physical_cores, cpu.logical_threads)
                };

                let max_cache_kb = cpu.caches.iter().map(|c| c.total_kb).max().unwrap_or(1).max(1);
                let max_cache_ln = (max_cache_kb as f32).ln().max(1.0);

                view! {
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            model=HardwareModel::Cpu
                            activity=cpu_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{cpu.brand}</h2>
                                <div class="hud-badges">
                                    {cpu.has_vcache.then(|| view! {
                                        <span class="hud-badge hud-badge-vcache mono">"3D V-Cache"</span>
                                    })}
                                    <span class="hud-badge mono">{format!("{} · {}", cpu.architecture, cpu.process_nm)}</span>
                                </div>
                            </div>

                            <div class="hud-dial-and-numbers">
                                {move || {
                                    let live_use = state
                                        .live_sample
                                        .get()
                                        .map(|l| l.cpu_usage_pct)
                                        .unwrap_or(fallback_use);
                                    view! {
                                        <StudioArcGauge
                                            pct=live_use
                                            value_text=format!("{live_use:.0}%")
                                            subtitle="Load".into()
                                            color="var(--accent)"
                                            size=164
                                        />
                                    }
                                }}

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">
                                            {move || {
                                                let clk = state
                                                    .live_sample
                                                    .get()
                                                    .map(|l| l.cpu_clock_mhz)
                                                    .unwrap_or(fallback_clk);
                                                format_ghz(clk)
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {format!("Clock · Base {} / Max {}", format_ghz(base_clk), format_ghz(boost_clk))}
                                        </span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">{topo_short}</span>
                                        <span class="hud-stat-lbl">{format!("Topology · {}", cpu.socket)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {move || {
                                                let live_temp = state
                                                    .live_sample
                                                    .get()
                                                    .and_then(|l| l.cpu_temp_c)
                                                    .or(fallback_temp);
                                                live_temp
                                                    .map(|t| format!("{t:.0}°C"))
                                                    .or_else(|| pkg_power.map(|w| format!("{w:.1} W")))
                                                    .or_else(|| tdp_watts.map(|w| format!("{w} W TDP")))
                                                    .unwrap_or_else(|| "—".into())
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {match (tdp_watts, pkg_power) {
                                                (Some(tdp), Some(pwr)) => format!("Package · {pwr:.1}W / {tdp}W TDP"),
                                                (Some(tdp), None) => format!("Package · {tdp}W TDP"),
                                                _ => "Package".into(),
                                            }}
                                        </span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Always-Visible Per-Core Silicon Heatmap Matrix
                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">{format!("Per-Core Silicon Heatmap ({core_count} Logical Cores)")}</h3>
                            <div class="heatmap-legend mono">
                                <span class="heatmap-key"><span class="status-dot dot-ok"></span>"<50%"</span>
                                <span class="heatmap-key"><span class="status-dot dot-warn"></span>"50–80%"</span>
                                <span class="heatmap-key"><span class="status-dot dot-hot"></span>">80%"</span>
                            </div>
                        </div>

                        {if cores_snapshot.is_empty() {
                            view! { <div class="empty-state">"Per-core telemetry unavailable."</div> }.into_any()
                        } else {
                            view! {
                                <div class="core-heatmap-grid">
                                    {cores_snapshot.into_iter().enumerate().map(|(i, c)| {
                                        let core_idx = c.index;
                                        let base_core_clk = c.clock_mhz;
                                        let base_core_use = c.usage_pct;
                                        let has_vcache = c.has_vcache;
                                        let (kind_lbl, kind_cls) = match c.kind {
                                            CoreKind::Performance => ("P", "core-kind-tag kind-p"),
                                            CoreKind::Efficiency => ("E", "core-kind-tag kind-e"),
                                            CoreKind::LowPowerEfficiency => ("LP", "core-kind-tag kind-lp"),
                                            CoreKind::Standard => ("", ""),
                                        };
                                        move || {
                                            let live = state.live_sample.get();
                                            let clk = live
                                                .as_ref()
                                                .and_then(|l| l.core_clocks_mhz.get(i).copied())
                                                .unwrap_or(base_core_clk);
                                            let use_pct = live
                                                .as_ref()
                                                .and_then(|l| l.core_usages_pct.get(i).copied())
                                                .unwrap_or(base_core_use)
                                                .clamp(0.0, 100.0);
                                            let (tile_cls, fill_cls) = heat_classes(use_pct);
                                            view! {
                                                <div class=tile_cls>
                                                    <div class="core-tile-head mono">
                                                        <span class="core-tile-id">
                                                            {format!("C{core_idx}")}
                                                            {(!kind_lbl.is_empty()).then(|| view! {
                                                                <span class=kind_cls>{kind_lbl}</span>
                                                            })}
                                                            {has_vcache.then(|| view! {
                                                                <span class="core-kind-tag kind-vcache" title="3D V-Cache CCD">"3D"</span>
                                                            })}
                                                        </span>
                                                        <span class="core-tile-pct">{format!("{use_pct:.0}%")}</span>
                                                    </div>
                                                    <div class="core-tile-clk mono muted">{format!("{clk:.0} MHz")}</div>
                                                    <div class="bar-track">
                                                        <div class=fill_cls style=format!("width: {use_pct:.0}%;")></div>
                                                    </div>
                                                </div>
                                            }
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    </div>

                    // Live CPU Oscilloscope (Load % + Core Clock GHz)
                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">"Live CPU Telemetry"</h3>
                            <span class="mono faint" style="font-size: 11.5px;">"Hover to inspect · Click legend to isolate"</span>
                        </div>
                        <OscilloscopeCanvas
                            traces=cpu_traces
                            theme=state.theme
                            height_px=175
                            show_legend=true
                            on_reset=Callback::new(move |_| state.reset_history())
                        />
                    </div>

                    // Cache Hierarchy Strip + Motherboard & Security Badges
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Cache Hierarchy & Silicon"</h3>
                                <button class="btn btn-sm" on:click=move |_| show_isa.update(|v| *v = !*v)>
                                    {move || if show_isa.get() {
                                        format!("Hide ISA ({isa_count})")
                                    } else {
                                        format!("ISA Flags ({isa_count})")
                                    }}
                                </button>
                            </div>

                            {(!cpu.caches.is_empty()).then(|| view! {
                                <div class="cache-strip">
                                    {cpu.caches.into_iter().map(|c| {
                                        let ratio = ((c.total_kb.max(1) as f32).ln() / max_cache_ln).clamp(0.18, 1.0);
                                        let width_pct = (ratio * 100.0).round() as u32;
                                        let assoc_txt = match c.associativity {
                                            Some(way) if way > 0 => format!("{way}-way · {}B line", c.line_size_bytes),
                                            _ => format!("{}B line", c.line_size_bytes),
                                        };
                                        let bar_cls = cache_bar_class(c.level);
                                        view! {
                                            <div class="cache-tier">
                                                <div class="cache-tier-head">
                                                    <span class="cache-tier-name mono">{format!("L{} {}", c.level, c.kind)}</span>
                                                    <span class="cache-tier-val mono">
                                                        {format!("{} ", format_kb_human(c.total_kb))}
                                                        <span class="faint">{format!("({} × {})", c.instance_count, format_kb_human(c.size_kb))}</span>
                                                    </span>
                                                </div>
                                                <div class="bar-track bar-track-md">
                                                    <div class=bar_cls style=format!("width: {width_pct}%;")></div>
                                                </div>
                                                <div class="cache-tier-meta mono faint">{assoc_txt}</div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            })}

                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Architecture"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{format!("{} ({})", cpu.architecture, cpu.codename)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Family / Model / Stepping"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("0x{:X} / 0x{:X} / {}", cpu.family, cpu.model, cpu.stepping)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Microcode"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{cpu.microcode.unwrap_or_else(|| "—".into())}</span>
                                </div>
                            </div>

                            <Show when=move || show_isa.get()>
                                <div class="isa-inline">
                                    {isa_flags.iter().map(|flag| view! {
                                        <span class="tag mono">{flag.clone()}</span>
                                    }).collect_view()}
                                </div>
                            </Show>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Motherboard & Security"</h3>
                            </div>

                            <div class="sec-badge-row">
                                <span class=if mb.uefi_boot { "sec-badge sec-ok" } else { "sec-badge sec-warn" }>
                                    <span class="status-dot"></span>
                                    {if mb.uefi_boot { "UEFI" } else { "Legacy BIOS" }}
                                </span>
                                <span class=match mb.secure_boot {
                                    Some(true) => "sec-badge sec-ok",
                                    Some(false) => "sec-badge sec-warn",
                                    None => "sec-badge sec-muted",
                                }>
                                    <span class="status-dot"></span>
                                    {match mb.secure_boot {
                                        Some(true) => "Secure Boot",
                                        Some(false) => "SB Off",
                                        None => "SB Unknown",
                                    }}
                                </span>
                                <span class=match mb.tpm_present {
                                    Some(true) => "sec-badge sec-ok",
                                    Some(false) => "sec-badge sec-warn",
                                    None => "sec-badge sec-muted",
                                }>
                                    <span class="status-dot"></span>
                                    {match mb.tpm_present {
                                        Some(true) => "TPM 2.0",
                                        Some(false) => "No TPM",
                                        None => "TPM Unknown",
                                    }}
                                </span>
                                <span class=if mb.mdm_enrolled { "sec-badge sec-err" } else { "sec-badge sec-ok" }>
                                    <span class="status-dot"></span>
                                    {if mb.mdm_enrolled {
                                        mb.mdm_provider.unwrap_or_else(|| "MDM Enrolled".into())
                                    } else {
                                        "Unmanaged".into()
                                    }}
                                </span>
                            </div>

                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Board"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{format!("{} {}", mb.manufacturer, mb.model)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"System"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{format!("{} {}", mb.system_manufacturer, mb.system_product)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"BIOS Vendor"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{mb.bios_vendor}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"BIOS Version"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{} ({})", mb.bios_version, mb.bios_date)}</span>
                                </div>
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
