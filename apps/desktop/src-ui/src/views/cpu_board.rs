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
                    return view! { <div class="empty-state">"Loading CPU and motherboard details…"</div> }.into_any();
                };
                let live = state.live_sample.get();
                let cpu = snap.cpu;
                let mb = snap.motherboard;

                let live_clk = live.as_ref().map(|l| l.cpu_clock_mhz).unwrap_or(cpu.live_clock_mhz);
                let live_use = live.as_ref().map(|l| l.cpu_usage_pct).unwrap_or(cpu.usage_pct);
                let live_temp = live.as_ref().and_then(|l| l.cpu_temp_c).or(cpu.temp_c);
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
                    // Processor identity & live top-line numbers
                    <section class="section">
                        <div>
                            <h2 class="hero-model">{cpu.brand.clone()}</h2>
                            <p class="hero-subline">{topology_line}</p>
                        </div>

                        <div class="metrics-strip">
                            <div class="metric-item">
                                <span class="metric-label">"Clock"</span>
                                <span class="metric-big mono">{format_ghz(live_clk)}</span>
                                <span class="metric-sub mono">
                                    {format!("Base {} · Max {}", format_ghz(cpu.base_clock_mhz), format_ghz(cpu.boost_clock_mhz))}
                                </span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Utilization"</span>
                                <span class="metric-big mono">{format!("{live_use:.1}%")}</span>
                                <span class="metric-sub">{cpu.architecture.clone()}</span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Package"</span>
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
                    </section>

                    // Two-column flat spec tables: Processor & Motherboard
                    <section class="section">
                        <div class="cols-2">
                            <div>
                                <div class="section-head" style="margin-bottom: 10px;">
                                    <h3 class="section-title">"Processor"</h3>
                                </div>
                                <div class="kv-list">
                                    <div class="kv-row">
                                        <span class="kv-k">"Architecture"</span>
                                        <span class="kv-v">{format!("{} ({})", cpu.architecture, cpu.codename)}</span>
                                    </div>
                                    <div class="kv-row">
                                        <span class="kv-k">"Vendor"</span>
                                        <span class="kv-v">{cpu.vendor.clone()}</span>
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

                            <div>
                                <div class="section-head" style="margin-bottom: 10px;">
                                    <h3 class="section-title">"Motherboard & Security"</h3>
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
                    </section>

                    // Progressive disclosure: Per-core activity
                    <section class="section">
                        <div class="section-head">
                            <h3 class="section-title">{format!("Per-Core Activity ({core_count})")}</h3>
                            <button
                                class="btn-link"
                                on:click=move |_| show_cores.update(|v| *v = !*v)
                            >
                                {move || if show_cores.get() { "Hide cores" } else { "Show all cores" }}
                            </button>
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
                                    let kind_lbl = match c.kind {
                                        CoreKind::Performance => "P",
                                        CoreKind::Efficiency => "E",
                                        CoreKind::LowPowerEfficiency => "LP",
                                        CoreKind::Standard => "",
                                    };
                                    view! {
                                        <div class="core-line">
                                            <div class="core-line-head">
                                                <span class="mono">
                                                    {format!("Core {:02}", c.index)}
                                                    <span class="core-kind">{kind_lbl}</span>
                                                </span>
                                                <span class="mono muted">{format!("{clk:.0} MHz · {use_pct:.0}%")}</span>
                                            </div>
                                            <div class="bar-track">
                                                <div class="bar-fill bar-fill-accent" style=format!("width: {use_pct:.0}%;")></div>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </Show>
                    </section>

                    // Progressive disclosure: ISA flags
                    <section class="section">
                        <div class="section-head">
                            <h3 class="section-title">{format!("Instruction Set Extensions ({})", cpu.isa_flags.len())}</h3>
                            <button
                                class="btn-link"
                                on:click=move |_| show_isa.update(|v| *v = !*v)
                            >
                                {move || if show_isa.get() { "Hide extensions" } else { "Show extensions" }}
                            </button>
                        </div>

                        <Show when=move || show_isa.get()>
                            <div class="isa-inline">
                                {cpu.isa_flags.iter().map(|flag| view! {
                                    <span class="tag mono">{flag.clone()}</span>
                                }).collect_view()}
                            </div>
                        </Show>
                    </section>
                }.into_any()
            }}
        </div>
    }
}
