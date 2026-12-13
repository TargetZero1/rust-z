use crate::components::hardware_visuals::{CpuDieSchematic, MachinedArcGauge};
use crate::state::AppState;
use crate::tauri_api::{CoreKind, format_ghz, format_kb_human};
use leptos::prelude::*;

#[component]
pub fn CpuBoardView(state: AppState) -> impl IntoView {
    let show_cores = RwSignal::new(false);
    let show_isa = RwSignal::new(false);

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"CPU & Board"</h1>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Loading CPU and motherboard details…"</div> }.into_any();
                };
                let live = state.live_sample.get();
                let cpu = snap.cpu;
                let mb = snap.motherboard;

                let live_clk = live.as_ref().map(|l| l.cpu_clock_mhz).unwrap_or(cpu.live_clock_mhz);
                let live_use = live.as_ref().map(|l| l.cpu_usage_pct).unwrap_or(cpu.usage_pct);
                let live_temp = live.as_ref().and_then(|l| l.cpu_temp_c).or(cpu.temp_c);
                let live_core_usages = live.as_ref().map(|l| l.core_usages_pct.clone()).unwrap_or_default();
                let core_count = cpu.cores.len();

                let topology_line = if cpu.p_cores > 0 || cpu.e_cores > 0 {
                    format!(
                        "{} cores ({}P + {}E) · {} threads · {} · {}",
                        cpu.physical_cores, cpu.p_cores, cpu.e_cores, cpu.logical_threads, cpu.socket, cpu.process_nm
                    )
                } else {
                    format!(
                        "{} cores · {} threads · {} · {}",
                        cpu.physical_cores, cpu.logical_threads, cpu.socket, cpu.process_nm
                    )
                };

                view! {
                    // Hero Panel: Live Silicon Die Floorplan + Machined Load Gauge & Readouts
                    <div class="panel">
                        <div class="hero-split">
                            <CpuDieSchematic
                                vendor=cpu.vendor.clone()
                                architecture=cpu.architecture.clone()
                                socket=cpu.socket.clone()
                                cores=cpu.cores.clone()
                                live_usages=live_core_usages
                            />

                            <div class="hero-right-col">
                                <div>
                                    <span class="micro-label">{format!("{} · {}", cpu.architecture, cpu.codename)}</span>
                                    <h2 class="hero-model" style="margin-top: 4px;">{cpu.brand.clone()}</h2>
                                    <p class="hero-subline">{topology_line}</p>
                                </div>

                                <div class="gauge-and-stats">
                                    <MachinedArcGauge
                                        pct=live_use
                                        value_text=format!("{live_use:.0}")
                                        unit="%"
                                        label="CPU LOAD"
                                        color="var(--accent)"
                                        size=142
                                    />
                                    <div class="metrics-strip" style="flex: 1;">
                                        <div class="metric-cell">
                                            <span class="micro-label">"Live Clock"</span>
                                            <span class="metric-big mono">{format_ghz(live_clk)}</span>
                                            <span class="metric-sub mono">
                                                {format!("Base {} · Max {}", format_ghz(cpu.base_clock_mhz), format_ghz(cpu.boost_clock_mhz))}
                                            </span>
                                        </div>
                                        <div class="metric-cell">
                                            <span class="micro-label">"Package"</span>
                                            <span class="metric-big mono">
                                                {live_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                            </span>
                                            <span class="metric-sub mono">
                                                {cpu.package_power_w.map(|w| format!("{w:.1} W")).unwrap_or_else(|| {
                                                    cpu.tdp_watts.map(|w| format!("{w} W TDP")).unwrap_or_else(|| "—".into())
                                                })}
                                            </span>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Two-column machined spec panels
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"01"</span>
                                    "Silicon & Cache"
                                </h3>
                            </div>
                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Architecture"</span>
                                    <span class="kv-v">{format!("{} ({})", cpu.architecture, cpu.codename)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Family / Model / Stepping"</span>
                                    <span class="kv-v mono">{format!("0x{:X} / 0x{:X} / {}", cpu.family, cpu.model, cpu.stepping)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Microcode"</span>
                                    <span class="kv-v mono">{cpu.microcode.clone().unwrap_or_else(|| "—".into())}</span>
                                </div>
                                {cpu.caches.into_iter().map(|c| {
                                    view! {
                                        <div class="kv-row">
                                            <span class="kv-k">{format!("L{} {} Cache", c.level, c.kind)}</span>
                                            <span class="kv-v mono">
                                                {format!("{} ({} × {})", format_kb_human(c.total_kb), c.instance_count, format_kb_human(c.size_kb))}
                                            </span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"02"</span>
                                    "Motherboard & Firmware"
                                </h3>
                            </div>
                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Board"</span>
                                    <span class="kv-v">{format!("{} {}", mb.manufacturer, mb.model)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"System"</span>
                                    <span class="kv-v">{format!("{} {}", mb.system_manufacturer, mb.system_product)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"BIOS"</span>
                                    <span class="kv-v mono">{format!("{} ({})", mb.bios_version, mb.bios_date)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Boot Mode"</span>
                                    <span class="kv-v">{if mb.uefi_boot { "UEFI" } else { "Legacy BIOS" }}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Secure Boot"</span>
                                    <span class="kv-v">
                                        {match mb.secure_boot {
                                            Some(true) => "Enabled",
                                            Some(false) => "Disabled",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"TPM 2.0"</span>
                                    <span class="kv-v">
                                        {match mb.tpm_present {
                                            Some(true) => "Present",
                                            Some(false) => "Not detected",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Device Management"</span>
                                    <span class=if mb.mdm_enrolled { "kv-v err-text" } else { "kv-v" }>
                                        {if mb.mdm_enrolled {
                                            mb.mdm_provider.clone().unwrap_or_else(|| "MDM Enrolled".into())
                                        } else {
                                            "Unmanaged".into()
                                        }}
                                    </span>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Expandable Per-Core Table & ISA Extensions
                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">
                                <span class="panel-index mono">"03"</span>
                                {format!("Per-Core Telemetry ({core_count}) & ISA ({})", cpu.isa_flags.len())}
                            </h3>
                            <div class="header-actions">
                                <button class="btn btn-sm" on:click=move |_| show_cores.update(|v| *v = !*v)>
                                    {move || if show_cores.get() { "Hide core list" } else { "Show core list" }}
                                </button>
                                <button class="btn btn-sm" on:click=move |_| show_isa.update(|v| *v = !*v)>
                                    {move || if show_isa.get() { "Hide ISA flags" } else { "Show ISA flags" }}
                                </button>
                            </div>
                        </div>

                        <Show when=move || show_cores.get()>
                            <div class="core-bars-grid">
                                {cpu.cores.iter().enumerate().map(|(i, c)| {
                                    let clk = live.as_ref()
                                        .and_then(|l| l.core_clocks_mhz.get(i).copied())
                                        .unwrap_or(c.clock_mhz);
                                    let use_pct = live.as_ref()
                                        .and_then(|l| l.core_usages_pct.get(i).copied())
                                        .unwrap_or(c.usage_pct)
                                        .clamp(0.0, 100.0);
                                    let (kind_lbl, fill_cls) = match c.kind {
                                        CoreKind::Performance => ("P", "bar-fill bar-fill-accent"),
                                        CoreKind::Efficiency => ("E", "bar-fill"),
                                        CoreKind::LowPowerEfficiency => ("LP", "bar-fill bar-fill-ok"),
                                        CoreKind::Standard => ("", "bar-fill bar-fill-accent"),
                                    };
                                    view! {
                                        <div class="core-line">
                                            <div class="core-line-head">
                                                <span class="mono">
                                                    {format!("#{:02}", c.index)}
                                                    <span class="core-kind">{kind_lbl}</span>
                                                </span>
                                                <span class="mono muted">{format!("{clk:.0} MHz · {use_pct:.0}%")}</span>
                                            </div>
                                            <div class="bar-track">
                                                <div class=fill_cls style=format!("width: {use_pct:.0}%;")></div>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </Show>

                        <Show when=move || show_isa.get()>
                            <div class="isa-inline">
                                {cpu.isa_flags.iter().map(|flag| view! {
                                    <span class="tag mono">{flag.clone()}</span>
                                }).collect_view()}
                            </div>
                        </Show>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
