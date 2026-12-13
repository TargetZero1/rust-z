use crate::components::hardware_stage::{HardwareHeroStage, StageEffect, StudioArcGauge};
use crate::state::AppState;
use crate::tauri_api::{CoreKind, format_ghz, format_kb_human};
use leptos::prelude::*;

#[component]
pub fn CpuBoardView(state: AppState) -> impl IntoView {
    let show_cores = RwSignal::new(false);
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

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"CPU & Board"</h1>
                <span class="page-breadcrumb mono">"Processor // Silicon & Platform"</span>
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
                let core_count = cpu.cores.len();

                let topo_short = if cpu.p_cores > 0 || cpu.e_cores > 0 {
                    format!("{}P + {}E · {}T", cpu.p_cores, cpu.e_cores, cpu.logical_threads)
                } else {
                    format!("{}C / {}T", cpu.physical_cores, cpu.logical_threads)
                };

                view! {
                    // Concept B Open-Canvas 3D Silicon Hero + HUD
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            image_src="assets/hero-cpu.webp"
                            alt="3D Exposed Silicon CPU Processor"
                            effect=StageEffect::Cpu
                            activity=cpu_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{cpu.brand.clone()}</h2>
                                <span class="hud-badge mono">{format!("{} · {}", cpu.architecture, cpu.process_nm)}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                <StudioArcGauge
                                    pct=live_use
                                    value_text=format!("{live_use:.0}%")
                                    subtitle="Load".into()
                                    color="var(--accent)"
                                    size=164
                                />

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">{format_ghz(live_clk)}</span>
                                        <span class="hud-stat-lbl">
                                            {format!("Clock · Base {} / Max {}", format_ghz(cpu.base_clock_mhz), format_ghz(cpu.boost_clock_mhz))}
                                        </span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">{topo_short}</span>
                                        <span class="hud-stat-lbl">{format!("Topology · {}", cpu.socket)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {live_temp
                                                .map(|t| format!("{t:.0}°C"))
                                                .or_else(|| cpu.package_power_w.map(|w| format!("{w:.1} W")))
                                                .or_else(|| cpu.tdp_watts.map(|w| format!("{w} W TDP")))
                                                .unwrap_or_else(|| "—".into())}
                                        </span>
                                        <span class="hud-stat-lbl">"Package"</span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Bottom 2 Frosted-Glass Panels
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Silicon & Cache"</h3>
                            </div>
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
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{cpu.microcode.clone().unwrap_or_else(|| "—".into())}</span>
                                </div>
                                {cpu.caches.into_iter().map(|c| {
                                    view! {
                                        <div class="kv-row">
                                            <span class="kv-k">{format!("L{} {} Cache", c.level, c.kind)}</span>
                                            <span class="kv-v mono">
                                                <span class="kv-arrow">"→"</span>
                                                {format!("{} ({} × {})", format_kb_human(c.total_kb), c.instance_count, format_kb_human(c.size_kb))}
                                            </span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Motherboard & Security"</h3>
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
                                    <span class="kv-k">"BIOS"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{} ({})", mb.bios_version, mb.bios_date)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Boot Mode"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{if mb.uefi_boot { "UEFI" } else { "Legacy BIOS" }}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Secure Boot / TPM 2.0"</span>
                                    <span class="kv-v ok-text">
                                        {format!(
                                            "{} / {}",
                                            match mb.secure_boot { Some(true) => "✓ SB", Some(false) => "SB Off", None => "—" },
                                            match mb.tpm_present { Some(true) => "✓ TPM", Some(false) => "No TPM", None => "—" },
                                        )}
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

                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">{format!("Per-Core Activity ({core_count}) & ISA ({})", cpu.isa_flags.len())}</h3>
                            <div class="header-actions">
                                <button class="btn btn-sm" on:click=move |_| show_cores.update(|v| *v = !*v)>
                                    {move || if show_cores.get() { "Hide cores" } else { "Inspect cores" }}
                                </button>
                                <button class="btn btn-sm" on:click=move |_| show_isa.update(|v| *v = !*v)>
                                    {move || if show_isa.get() { "Hide ISA" } else { "Inspect ISA" }}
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
                                        CoreKind::Performance => ("P", "bar-fill"),
                                        CoreKind::Efficiency => ("E", "bar-fill bar-fill-steel"),
                                        CoreKind::LowPowerEfficiency => ("LP", "bar-fill bar-fill-ok"),
                                        CoreKind::Standard => ("", "bar-fill"),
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
