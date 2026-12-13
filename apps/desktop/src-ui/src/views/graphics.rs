use crate::components::gpu_burn::GpuStressCanvas;
use crate::components::hardware_meshes::HardwareModel;
use crate::components::hardware_stage::{HardwareHeroStage, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::AppState;
use crate::tauri_api::format_mb_gb;
use leptos::prelude::*;

fn perfcap_class(reason: &str) -> &'static str {
    let low = reason.to_ascii_lowercase();
    if low.contains("therm") || low.contains("temp") {
        "perfcap-pill perfcap-hot mono"
    } else if low.contains("pwr") || low.contains("power") {
        "perfcap-pill perfcap-warn mono"
    } else if low.contains("idle") || low.contains("util") || low.contains("none") {
        "perfcap-pill perfcap-idle mono"
    } else {
        "perfcap-pill perfcap-info mono"
    }
}

fn format_pcie_pair(pcie_gen: Option<u8>, width: Option<u8>) -> Option<String> {
    match (pcie_gen, width) {
        (Some(g), Some(w)) => Some(format!("Gen{g} x{w}")),
        (Some(g), None) => Some(format!("Gen{g}")),
        _ => None,
    }
}

#[component]
pub fn GraphicsView(state: AppState) -> impl IntoView {
    let burn_active = RwSignal::new(false);
    let burn_intensity = RwSignal::new(1u32);
    let burn_fps = RwSignal::new(0.0f32);

    let gpu_activity = Signal::derive(move || {
        let live = state.live_sample.get();
        let snap = state.snapshot.get();
        let temp = live
            .as_ref()
            .and_then(|l| l.gpu_temp_c)
            .or_else(|| {
                snap.as_ref()
                    .and_then(|s| s.gpus.first().and_then(|g| g.temp_c))
            })
            .unwrap_or(40.0);
        let load = live
            .as_ref()
            .and_then(|l| l.gpu_load_pct)
            .or_else(|| {
                snap.as_ref()
                    .and_then(|s| s.gpus.first().and_then(|g| g.load_pct))
            })
            .unwrap_or(15.0);
        ((temp / 95.0).max(load / 100.0)).clamp(0.15, 1.0)
    });

    let gpu_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.gpu_temp.is_empty() {
            list.push(TraceSeries {
                label: "Temp".into(),
                unit: "°C".into(),
                color: "#e8652c".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_clock_mhz.is_empty() {
            list.push(TraceSeries {
                label: "Clock".into(),
                unit: "MHz".into(),
                color: "#6fa8dc".into(),
                values: h.gpu_clock_mhz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "Power".into(),
                unit: "W".into(),
                color: "#e0a22e".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_load_pct.is_empty() {
            list.push(TraceSeries {
                label: "Load".into(),
                unit: "%".into(),
                color: "#3ec47c".into(),
                values: h.gpu_load_pct.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_fan_pct.is_empty() {
            list.push(TraceSeries {
                label: "Fan".into(),
                unit: "%".into(),
                color: "#a78bfa".into(),
                values: h.gpu_fan_pct.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            });
        }
        list
    });

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"Graphics"</h1>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Detecting graphics adapters…"</div> }.into_any();
                };
                if snap.gpus.is_empty() {
                    return view! { <div class="panel empty-state">"No graphics adapters detected."</div> }.into_any();
                }

                let idx = state.selected_gpu_idx.get().min(snap.gpus.len() - 1);
                let live_gpu_idx = snap
                    .gpus
                    .iter()
                    .position(|g| !g.is_integrated)
                    .unwrap_or(0);
                let is_live_gpu = idx == live_gpu_idx;
                let gpu = snap.gpus[idx].clone();

                let rop_mismatch = match (gpu.rops, gpu.expected_rops) {
                    (Some(actual), Some(expected)) if actual < expected => Some((actual, expected)),
                    _ => None,
                };

                let pcie_cur_str = format_pcie_pair(gpu.pcie_current_gen, gpu.pcie_current_width);
                let pcie_max_str = format_pcie_pair(gpu.pcie_max_gen, gpu.pcie_max_width);
                let pcie_link_label = match (pcie_cur_str, pcie_max_str) {
                    (Some(cur), Some(max)) => format!("{cur} @ {max}"),
                    (Some(cur), None) => cur,
                    (None, Some(max)) => format!("Max {max}"),
                    (None, None) => "—".to_string(),
                };
                let pcie_downgraded = matches!(
                    (gpu.pcie_current_gen, gpu.pcie_max_gen),
                    (Some(c), Some(m)) if c < m
                ) || matches!(
                    (gpu.pcie_current_width, gpu.pcie_max_width),
                    (Some(c), Some(m)) if c < m
                );

                let pci_ids = format!(
                    "{:04X}:{:04X} (Rev {:02X} · Subsys {:08X})",
                    gpu.vendor_id, gpu.device_id, gpu.revision, gpu.subsys_id
                );

                let mut api_badges = gpu.apis;
                if !gpu.directx_level.trim().is_empty()
                    && !api_badges
                        .iter()
                        .any(|a| a.to_ascii_lowercase().contains("directx") || a.to_ascii_lowercase().contains("dx"))
                {
                    api_badges.insert(0, format!("DirectX {}", gpu.directx_level));
                }

                let fb_temp = gpu.temp_c;
                let fb_hotspot = gpu.hotspot_temp_c;
                let fb_mem_temp = gpu.mem_temp_c;
                let fb_clk = gpu.core_clock_mhz;
                let fb_mem_clk = gpu.mem_clock_mhz;
                let fb_pow = gpu.power_draw_w;
                let power_limit = gpu.power_limit_w;
                let fb_vram = gpu.vram_used_mb;
                let vram_total = gpu.vram_total_mb;
                let fb_load = gpu.load_pct;
                let fb_fan_pct = gpu.fan_speed_pct;
                let fb_fan_rpm = gpu.fan_rpm;
                let perf_cap = gpu.perf_cap_reason;

                let driver_line = match gpu.driver_date {
                    Some(dt) if !dt.trim().is_empty() => format!("{} ({dt})", gpu.driver_version),
                    _ => gpu.driver_version,
                };

                let shaders_tmus_rops = format!(
                    "{} / {} / {}",
                    gpu.shaders.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                    gpu.tmus.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                    match (gpu.rops, gpu.expected_rops) {
                        (Some(r), Some(exp)) if r < exp => format!("{r} (exp {exp})"),
                        (Some(r), _) => r.to_string(),
                        _ => "—".into(),
                    }
                );

                let subvendor_line = if gpu.subvendor.trim().is_empty() {
                    gpu.vendor
                } else {
                    gpu.subvendor
                };

                view! {
                    {(snap.gpus.len() > 1).then(|| view! {
                        <div class="tab-strip">
                            {snap.gpus.iter().enumerate().map(|(i, g)| {
                                let active = i == idx;
                                view! {
                                    <button
                                        class=if active { "tab-item active" } else { "tab-item" }
                                        on:click=move |_| state.selected_gpu_idx.set(i)
                                    >
                                        <span class="tab-item-title">{g.name.clone()}</span>
                                        <span class="tab-item-meta">
                                            {format!(
                                                "{} {}{}",
                                                format_mb_gb(g.vram_total_mb),
                                                g.vram_type,
                                                if g.is_integrated { " · Integrated" } else { "" }
                                            )}
                                        </span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    })}

                    {rop_mismatch.map(|(actual, expected)| view! {
                        <div class="notice notice-err">
                            <span>{format!("Missing ROPs detected: {actual} reported vs {expected} expected.")}</span>
                        </div>
                    })}

                    {gpu.fake_gpu_suspected.then(|| view! {
                        <div class="notice notice-err">
                            <span>{gpu.fake_gpu_reason.unwrap_or_else(|| "PCI device ID does not match reported GPU name.".into())}</span>
                        </div>
                    })}

                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            model=HardwareModel::Gpu
                            activity=gpu_activity
                            boost=Signal::derive(move || burn_active.get())
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{gpu.name}</h2>
                                <div class="hud-badges">
                                    {perf_cap.clone().map(|cap| {
                                        let cls = perfcap_class(&cap);
                                        view! {
                                            <span class=cls title="GPU Performance Cap Reason">
                                                {format!("PerfCap: {cap}")}
                                            </span>
                                        }
                                    })}
                                    <span class="hud-badge mono">{format!("{} · {}", gpu.codename, gpu.process_nm)}</span>
                                </div>
                            </div>

                            <div class="hud-dial-and-numbers">
                                {move || {
                                    let live = state.live_sample.get();
                                    let live_temp = if is_live_gpu {
                                        live.as_ref().and_then(|l| l.gpu_temp_c).or(fb_temp)
                                    } else {
                                        fb_temp
                                    };
                                    let temp_pct = live_temp.map(|t| t.clamp(0.0, 100.0)).unwrap_or(35.0);
                                    view! {
                                        <StudioArcGauge
                                            pct=temp_pct
                                            value_text=live_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
                                            subtitle="Core".into()
                                            color="var(--accent)"
                                            size=164
                                        />
                                    }
                                }}

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">
                                            {move || {
                                                let live = state.live_sample.get();
                                                let clk = if is_live_gpu {
                                                    live.as_ref().and_then(|l| l.gpu_clock_mhz).or(fb_clk)
                                                } else {
                                                    fb_clk
                                                };
                                                clk.map(|c| format!("{c} MHz")).unwrap_or_else(|| "—".into())
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">
                                            {match fb_mem_clk {
                                                Some(mc) => format!("Core Clock · Mem {mc} MHz"),
                                                None => "Core Clock".into(),
                                            }}
                                        </span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {move || {
                                                let live = state.live_sample.get();
                                                let pow = if is_live_gpu {
                                                    live.as_ref().and_then(|l| l.gpu_power_w).or(fb_pow)
                                                } else {
                                                    fb_pow
                                                };
                                                match (pow, power_limit) {
                                                    (Some(w), Some(lim)) => format!("{w:.1} / {lim:.0} W"),
                                                    (Some(w), None) => format!("{w:.1} W"),
                                                    _ => "—".into(),
                                                }
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">"Power / Limit"</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {move || {
                                                let live = state.live_sample.get();
                                                let vram = if is_live_gpu {
                                                    live.as_ref().and_then(|l| l.gpu_vram_used_mb).or(fb_vram)
                                                } else {
                                                    fb_vram
                                                };
                                                match vram {
                                                    Some(u) => format!("{} / {}", format_mb_gb(u), format_mb_gb(vram_total)),
                                                    None => format_mb_gb(vram_total),
                                                }
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">{format!("VRAM · {}", gpu.vram_type)}</span>
                                    </div>
                                </div>
                            </div>

                            <div class="header-actions">
                                <button
                                    class=move || if burn_active.get() { "btn btn-danger" } else { "btn btn-primary" }
                                    on:click=move |_| burn_active.update(|v| *v = !*v)
                                >
                                    {move || if burn_active.get() { "■ Stop Burn" } else { "▶ Wake PCIe / GPU Burn" }}
                                </button>
                                <Show when=move || burn_active.get()>
                                    <span class="status-pill sev-caution mono">
                                        <span class="status-dot"></span>
                                        {move || format!("{:.0} FPS", burn_fps.get())}
                                    </span>
                                </Show>
                            </div>
                        </div>
                    </div>

                    // Real WebGL2 GPU Shader Stress & PCIe Wake Stage
                    <Show when=move || burn_active.get()>
                        <div class="panel gpu-burn-stage">
                            <div class="panel-head">
                                <div class="gpu-burn-head-left">
                                    <span class="pulse-dot"></span>
                                    <h3 class="panel-title">"WebGL2 Raymarch GPU Burn & PCIe Wake"</h3>
                                    <span class="gpu-burn-fps mono accent-text">
                                        {move || format!("{:.0} FPS", burn_fps.get())}
                                    </span>
                                </div>
                                <div class="header-actions">
                                    <div class="segmented seg-sm">
                                        <button
                                            class=move || if burn_intensity.get() == 1 { "seg-btn active" } else { "seg-btn" }
                                            on:click=move |_| burn_intensity.set(1)
                                        >
                                            "Wake"
                                        </button>
                                        <button
                                            class=move || if burn_intensity.get() == 2 { "seg-btn active" } else { "seg-btn" }
                                            on:click=move |_| burn_intensity.set(2)
                                        >
                                            "High"
                                        </button>
                                        <button
                                            class={move || if burn_intensity.get() >= 3 { "seg-btn active" } else { "seg-btn" }}
                                            on:click=move |_| burn_intensity.set(3)
                                        >
                                            "Extreme"
                                        </button>
                                    </div>
                                    <button
                                        class="btn btn-sm"
                                        title="Re-probe live PCIe link speed and PerfCap status under load"
                                        on:click=move |_| state.refresh_all()
                                    >
                                        "↻ Re-probe PCIe"
                                    </button>
                                    <button
                                        class="btn btn-sm btn-danger"
                                        on:click=move |_| burn_active.set(false)
                                    >
                                        "Stop Burn"
                                    </button>
                                </div>
                            </div>
                            <div class="gpu-burn-viewport">
                                <GpuStressCanvas
                                    active=Signal::derive(move || burn_active.get())
                                    intensity=burn_intensity
                                    fps_out=burn_fps
                                />
                            </div>
                        </div>
                    </Show>

                    // Live GPU-Z Sensor Strip (Load %, Fan % + RPM, Hotspot/Mem Temp, Mem Clock, Power, PerfCap)
                    <div class="gpu-live-strip">
                        <div class="metric-cell">
                            <span class="micro-label">"GPU LOAD"</span>
                            <span class="metric-big mono accent-text">
                                {move || {
                                    let live = state.live_sample.get();
                                    let l = if is_live_gpu {
                                        live.as_ref().and_then(|s| s.gpu_load_pct).or(fb_load)
                                    } else {
                                        fb_load
                                    };
                                    l.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into())
                                }}
                            </span>
                            <span class="metric-sub">"Core utilization"</span>
                        </div>

                        <div class="metric-cell">
                            <span class="micro-label">"FAN SPEED"</span>
                            <span class="metric-big mono steel-text">
                                {move || {
                                    let live = state.live_sample.get();
                                    let pct = if is_live_gpu {
                                        live.as_ref().and_then(|s| s.gpu_fan_pct).or(fb_fan_pct)
                                    } else {
                                        fb_fan_pct
                                    };
                                    pct.map(|v| format!("{v}%")).unwrap_or_else(|| "—".into())
                                }}
                            </span>
                            <span class="metric-sub mono">
                                {fb_fan_rpm.map(|r| format!("{r} RPM")).unwrap_or_else(|| "Fan telemetry".into())}
                            </span>
                        </div>

                        <div class="metric-cell">
                            <span class="micro-label">"MEMORY CLOCK"</span>
                            <span class="metric-big mono">
                                {fb_mem_clk.map(|m| format!("{m}")).unwrap_or_else(|| "—".into())}
                            </span>
                            <span class="metric-sub mono">
                                {if fb_mem_clk.is_some() { "MHz" } else { "—" }}
                            </span>
                        </div>

                        <div class="metric-cell">
                            <span class="micro-label">"HOTSPOT / MEM"</span>
                            <span class="metric-big mono">
                                {move || {
                                    let live = state.live_sample.get();
                                    let hs = if is_live_gpu {
                                        live.as_ref().and_then(|s| s.gpu_hotspot_c).or(fb_hotspot)
                                    } else {
                                        fb_hotspot
                                    };
                                    match (hs, fb_mem_temp) {
                                        (Some(h), Some(m)) => format!("{h:.0}° / {m:.0}°"),
                                        (Some(h), None) => format!("{h:.0}°C"),
                                        (None, Some(m)) => format!("{m:.0}°C"),
                                        (None, None) => "—".into(),
                                    }
                                }}
                            </span>
                            <span class="metric-sub">"Thermal sensors"</span>
                        </div>

                        <div class="metric-cell">
                            <span class="micro-label">"PERFCAP"</span>
                            <div style="padding-top: 4px;">
                                {match perf_cap {
                                    Some(cap) => {
                                        let cls = perfcap_class(&cap);
                                        view! { <span class=cls>{cap}</span> }.into_any()
                                    }
                                    None => view! { <span class="perfcap-pill perfcap-idle mono">"Idle / None"</span> }.into_any(),
                                }}
                            </div>
                            <span class="metric-sub">"Limit reason"</span>
                        </div>
                    </div>

                    // Bottom 2 Frosted-Glass Panels: Full GPU-Z Specifications + 5-Trace Oscilloscope
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"GPU-Z Silicon & Driver Specifications"</h3>
                            </div>

                            {(!api_badges.is_empty()).then(|| view! {
                                <div class="api-badge-row">
                                    {api_badges.into_iter().map(|api| view! {
                                        <span class="api-badge mono">{api}</span>
                                    }).collect_view()}
                                </div>
                            })}

                            <div class="kv-list">
                                <div class="kv-row">
                                    <span class="kv-k">"Architecture / Process"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{format!("{} · {}", gpu.architecture, gpu.process_nm)}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Shaders / TMUs / ROPs"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{shaders_tmus_rops}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"PCIe Link (Cur @ Max)"</span>
                                    <span class=if pcie_downgraded { "kv-v mono warn-text" } else { "kv-v mono" }>
                                        <span class="kv-arrow">"→"</span>{pcie_link_label}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Bus & Bandwidth"</span>
                                    <span class="kv-v mono">
                                        <span class="kv-arrow">"→"</span>
                                        {format!(
                                            "{} · {}",
                                            gpu.bus_width_bits.map(|b| format!("{b}-bit")).unwrap_or_else(|| "—".into()),
                                            gpu.bandwidth_gbps.map(|bw| format!("{bw:.0} GB/s")).unwrap_or_else(|| "—".into())
                                        )}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Resizable BAR"</span>
                                    <span class=if gpu.rebar_enabled == Some(true) { "kv-v ok-text" } else { "kv-v" }>
                                        {match gpu.rebar_enabled {
                                            Some(true) => "✓ Enabled",
                                            Some(false) => "Disabled",
                                            None => "Unknown",
                                        }}
                                    </span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"VBIOS Version"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{gpu.vbios_version.unwrap_or_else(|| "—".into())}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Driver Version & Date"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{driver_line}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"Subvendor"</span>
                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{subvendor_line}</span>
                                </div>
                                <div class="kv-row">
                                    <span class="kv-k">"PCI Device IDs"</span>
                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{pci_ids}</span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live Telemetry"</h3>
                                <span class="mono faint" style="font-size: 11.5px;">"Click trace rows to toggle"</span>
                            </div>
                            <OscilloscopeCanvas
                                traces=gpu_traces
                                theme=state.theme
                                height_px=210
                                show_legend=true
                                on_reset=Callback::new(move |_| state.reset_history())
                            />
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
