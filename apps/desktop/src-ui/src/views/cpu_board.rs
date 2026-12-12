use crate::components::gauges::SegmentedLedBar;
use crate::state::AppState;
use crate::tauri_api::{CoreKind, format_ghz, format_kb_human, vendor_class};
use leptos::prelude::*;

#[component]
pub fn CpuBoardView(state: AppState) -> impl IntoView {
    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"CPU Silicon & Motherboard Platform"</h1>
                    <p class="view-subtitle">"CPUID microarchitecture telemetry, per-core P/E/3D-V-Cache matrix, cache hierarchy & SMBIOS firmware"</p>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="card empty-state">"Loading CPU & SMBIOS topology…"</div> }.into_any();
                };
                let live = state.live_sample.get();
                let cpu = snap.cpu;
                let mb = snap.motherboard;
                let v_cls = vendor_class(&cpu.vendor);

                let live_clk = live.as_ref().map(|l| l.cpu_clock_mhz).unwrap_or(cpu.live_clock_mhz);
                let live_use = live.as_ref().map(|l| l.cpu_usage_pct).unwrap_or(cpu.usage_pct);
                let live_temp = live.as_ref().and_then(|l| l.cpu_temp_c).or(cpu.temp_c);

                let max_cache_kb = cpu.caches.iter().map(|c| c.total_kb).max().unwrap_or(1).max(1);

                view! {
                    // Vendor Silicon Die Hero Banner
                    <div class=format!("card die-hero-card {v_cls}")>
                        <div class="die-hero-top">
                            <div class="die-identity">
                                <div class="die-badges">
                                    <span class="die-pill">
                                        {format!("{} · {} · {}", cpu.architecture, cpu.codename, cpu.process_nm)}
                                    </span>
                                    <span class="chip chip-subtle">{format!("Socket {}", cpu.socket)}</span>
                                    {cpu.has_vcache.then(|| view! {
                                        <span class="chip chip-vcache">"3D V-Cache"</span>
                                    })}
                                    {cpu.tdp_watts.map(|w| view! {
                                        <span class="chip chip-subtle">{format!("{w}W TDP")}</span>
                                    })}
                                </div>
                                <h2 class="die-brand">{cpu.brand.clone()}</h2>
                                <div class="die-meta-line metric-value">
                                    {format!(
                                        "Vendor {} · Family 0x{:X} · Model 0x{:X} · Stepping {} · Microcode {}",
                                        cpu.vendor,
                                        cpu.family,
                                        cpu.model,
                                        cpu.stepping,
                                        cpu.microcode.clone().unwrap_or_else(|| "—".into())
                                    )}
                                </div>
                            </div>
                            <div class="die-live-box">
                                <div class="die-stat">
                                    <span class="stat-label">"LIVE CLOCK"</span>
                                    <span class="stat-big metric-value cyan">{format_ghz(live_clk)}</span>
                                    <span class="stat-sub metric-value">
                                        {format!("Base {} · Boost {}", format_ghz(cpu.base_clock_mhz), format_ghz(cpu.boost_clock_mhz))}
                                    </span>
                                </div>
                                <div class="die-stat">
                                    <span class="stat-label">"UTILIZATION"</span>
                                    <span class="stat-big metric-value">{format!("{live_use:.1}%")}</span>
                                    <span class="stat-sub metric-value">
                                        {format!("{}C / {}T", cpu.physical_cores, cpu.logical_threads)}
                                    </span>
                                </div>
                                <div class="die-stat">
                                    <span class="stat-label">"PACKAGE"</span>
                                    <span class="stat-big metric-value orange">
                                        {live_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())}
                                    </span>
                                    <span class="stat-sub metric-value">
                                        {cpu.package_power_w.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "Power —".into())}
                                    </span>
                                </div>
                            </div>
                        </div>

                        {(cpu.p_cores > 0 || cpu.e_cores > 0 || cpu.lp_e_cores > 0).then(|| view! {
                            <div class="hybrid-strip">
                                <span class="chip core-badge-p">{format!("{} Performance (P)", cpu.p_cores)}</span>
                                {(cpu.e_cores > 0).then(|| view! {
                                    <span class="chip core-badge-e">{format!("{} Efficiency (E)", cpu.e_cores)}</span>
                                })}
                                {(cpu.lp_e_cores > 0).then(|| view! {
                                    <span class="chip core-badge-lpe">{format!("{} Low-Power (LP-E)", cpu.lp_e_cores)}</span>
                                })}
                            </div>
                        })}
                    </div>

                    // Live Per-Core Frequency & Load Matrix
                    <div class="card">
                        <div class="card-header-row">
                            <h2 class="card-title">"Live Per-Core Frequency & Load Matrix"</h2>
                            <span class="metric-value muted">{format!("{} cores active", cpu.cores.len())}</span>
                        </div>
                        <div class="core-matrix">
                            {cpu.cores.into_iter().enumerate().map(|(i, c)| {
                                let clk = live.as_ref()
                                    .and_then(|l| l.core_clocks_mhz.get(i).copied())
                                    .unwrap_or(c.clock_mhz);
                                let use_pct = live.as_ref()
                                    .and_then(|l| l.core_usages_pct.get(i).copied())
                                    .unwrap_or(c.usage_pct);
                                let (badge_cls, badge_txt) = match c.kind {
                                    CoreKind::Performance => ("core-badge core-badge-p", "P"),
                                    CoreKind::Efficiency => ("core-badge core-badge-e", "E"),
                                    CoreKind::LowPowerEfficiency => ("core-badge core-badge-lpe", "LP"),
                                    CoreKind::Standard => ("core-badge core-badge-std", "C"),
                                };
                                view! {
                                    <div class="core-tile">
                                        <div class="core-tile-head">
                                            <span class="metric-value core-idx">{format!("#{:02}", c.index)}</span>
                                            <div class="core-badges-right">
                                                <span class=badge_cls>{badge_txt}</span>
                                                {c.has_vcache.then(|| view! {
                                                    <span class="core-badge core-badge-3d">"3D"</span>
                                                })}
                                            </div>
                                        </div>
                                        <div class="core-tile-mid">
                                            <span class="metric-value core-clk">{format!("{clk:.0} MHz")}</span>
                                            <span class="metric-value core-pct">{format!("{use_pct:.0}%")}</span>
                                        </div>
                                        <SegmentedLedBar pct=use_pct segments=12/>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>

                    // Cache Hierarchy + Motherboard/BIOS Bento
                    <div class="bento-2">
                        <div class="card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Visual Cache Hierarchy"</h2>
                                <span class="muted small-label">"Proportional Capacity"</span>
                            </div>
                            <div class="cache-diagram">
                                {cpu.caches.into_iter().map(|c| {
                                    // Logarithmic proportionality so L1/L2 remain clearly legible alongside 96MB L3
                                    let log_pct = (((c.total_kb as f64).max(1.0).ln() / (max_cache_kb as f64).max(2.0).ln()) * 100.0)
                                        .clamp(16.0, 100.0);
                                    let level_cls = match c.level {
                                        1 => "cache-bar-l1",
                                        2 => "cache-bar-l2",
                                        _ => "cache-bar-l3",
                                    };
                                    let assoc = c.associativity.map(|a| format!("{a}-way")).unwrap_or_else(|| "—".into());
                                    view! {
                                        <div class="cache-row">
                                            <div class="cache-row-head">
                                                <span class="cache-level-tag">{format!("L{} {}", c.level, c.kind)}</span>
                                                <span class="metric-value">{format_kb_human(c.total_kb)}</span>
                                            </div>
                                            <div class="cache-track">
                                                <div class=format!("cache-bar {level_cls}") style=format!("width: {log_pct:.1}%;")>
                                                    <span class="cache-bar-label metric-value">
                                                        {format!("{} × {}", c.instance_count, format_kb_human(c.size_kb))}
                                                    </span>
                                                </div>
                                            </div>
                                            <div class="cache-row-foot muted">
                                                <span>{format!("Associativity: {assoc}")}</span>
                                                <span>{format!("Line: {} B", c.line_size_bytes)}</span>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>

                            <div class="isa-section">
                                <h3 class="sub-section-title">"Instruction Set Extensions (ISA)"</h3>
                                <div class="isa-matrix">
                                    {cpu.isa_flags.into_iter().map(|flag| {
                                        let hot = flag.contains("AVX") || flag.contains("AES") || flag.contains("SHA") || flag.contains("FMA");
                                        view! {
                                            <span class=if hot { "isa-pill isa-pill-hot" } else { "isa-pill" }>
                                                {flag}
                                            </span>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>

                        <div class="card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Motherboard, BIOS & Platform Security"</h2>
                                <span class=if mb.uefi_boot { "chip sev-optimal" } else { "chip sev-caution" }>
                                    {if mb.uefi_boot { "UEFI BOOT" } else { "LEGACY BIOS" }}
                                </span>
                            </div>

                            <div class="spec-grid">
                                <div class="spec-row">
                                    <span class="spec-k">"Board Manufacturer"</span>
                                    <span class="spec-v">{mb.manufacturer.clone()}</span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"Board Model"</span>
                                    <span class="spec-v">{mb.model.clone()}</span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"Revision"</span>
                                    <span class="spec-v metric-value">{mb.version.clone()}</span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"System OEM / Product"</span>
                                    <span class="spec-v">{format!("{} · {}", mb.system_manufacturer, mb.system_product)}</span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"BIOS Vendor"</span>
                                    <span class="spec-v">{mb.bios_vendor.clone()}</span>
                                </div>
                                <div class="spec-row">
                                    <span class="spec-k">"BIOS Version & Date"</span>
                                    <span class="spec-v metric-value">{format!("{} ({})", mb.bios_version, mb.bios_date)}</span>
                                </div>
                            </div>

                            <div class="security-badges-grid">
                                <div class="sec-tile">
                                    <span class="stat-label">"SECURE BOOT"</span>
                                    <span class=match mb.secure_boot {
                                        Some(true) => "chip sev-optimal",
                                        Some(false) => "chip sev-caution",
                                        None => "chip chip-subtle",
                                    }>
                                        {match mb.secure_boot {
                                            Some(true) => "Enabled",
                                            Some(false) => "Disabled",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="sec-tile">
                                    <span class="stat-label">"TPM 2.0"</span>
                                    <span class=match mb.tpm_present {
                                        Some(true) => "chip sev-optimal",
                                        Some(false) => "chip sev-caution",
                                        None => "chip chip-subtle",
                                    }>
                                        {match mb.tpm_present {
                                            Some(true) => "Present",
                                            Some(false) => "Missing",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="sec-tile">
                                    <span class="stat-label">"MDM / ENTERPRISE LOCK"</span>
                                    <span class=if mb.mdm_enrolled { "chip sev-critical" } else { "chip sev-optimal" }>
                                        {if mb.mdm_enrolled {
                                            mb.mdm_provider.clone().unwrap_or_else(|| "Enrolled".into())
                                        } else {
                                            "Clean (Unmanaged)".into()
                                        }}
                                    </span>
                                </div>
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
