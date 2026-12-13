use crate::components::hardware_meshes::HardwareModel;
use crate::components::hardware_stage::{HardwareHeroStage, StudioArcGauge};
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::{AppState, BenchHistoryEntry, NavTab};
use crate::tauri_api::{self, format_mb_gb, mask_serial};
use leptos::prelude::*;

#[component]
pub fn MemoryView(state: AppState) -> impl IntoView {
    let mem_bench_running = RwSignal::new(false);

    let mem_activity = Signal::derive(move || {
        let (u, t) = state
            .live_sample
            .get()
            .map(|l| (l.ram_used_mb, l.ram_total_mb))
            .or_else(|| {
                state
                    .snapshot
                    .get()
                    .map(|s| (s.memory.used_mb, s.memory.total_mb))
            })
            .unwrap_or((1, 2));
        (u as f32 / t.max(1) as f32).clamp(0.15, 1.0)
    });

    let ram_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.ram_pct.is_empty() {
            list.push(TraceSeries {
                label: "RAM Usage".into(),
                unit: "%".into(),
                color: "#6fa8dc".into(),
                values: h.ram_pct.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            });
        }
        list
    });

    let run_inline_mem_bench = move |_| {
        if mem_bench_running.get_untracked() {
            return;
        }
        mem_bench_running.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::run_mem_bench(Some(256)).await {
                Ok(res) => {
                    state.record_bench_history(BenchHistoryEntry {
                        kind: "RAM".into(),
                        label: format!("{} MiB · {}T", res.block_mb, res.threads_used),
                        primary_metric: format!(
                            "R {:.1} / W {:.1} GB/s",
                            res.read_gb_s, res.write_gb_s
                        ),
                        secondary_metric: format!("{:.1} ns", res.latency_ns),
                    });
                    state.mem_bench_result.set(Some(res));
                    state.push_toast("Memory bandwidth benchmark complete.", false);
                }
                Err(e) => {
                    state.push_toast(format!("Memory benchmark stopped: {e}"), true);
                }
            }
            mem_bench_running.set(false);
        });
    };

    let cancel_inline_mem_bench = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::cancel_mem_bench().await;
        });
    };

    view! {
        <div class="page">
            <div class="page-header">
                <h1 class="page-title">"Memory"</h1>
                <div class="header-actions">
                    <button
                        class="btn btn-sm"
                        on:click=move |_| state.mask_serials_ui.update(|m| *m = !*m)
                    >
                        {move || if state.mask_serials_ui.get() { "Show serials" } else { "Mask serials" }}
                    </button>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="panel empty-state">"Reading memory modules…"</div> }.into_any();
                };
                let mem = snap.memory;
                let fallback_used = mem.used_mb;
                let fallback_total = mem.total_mb;
                let underclocked = mem.rated_max_mts > 0 && mem.configured_mts < mem.rated_max_mts;
                let slots_for_map = mem.slots.clone();
                let slots_for_spd = mem.slots;

                let channel_cls = if mem.active_channels >= 2 {
                    "status-pill sev-optimal mono"
                } else {
                    "status-pill sev-caution mono"
                };
                let (profile_lbl, profile_cls) = if mem.xmp_expo_active {
                    ("XMP/EXPO Active", "status-pill sev-optimal mono")
                } else if underclocked {
                    ("JEDEC Default · Underclocked", "status-pill sev-caution mono")
                } else {
                    ("JEDEC Default", "status-pill sev-info mono")
                };

                view! {
                    {underclocked.then(|| view! {
                        <div class="notice notice-warn">
                            <span>
                                {format!(
                                    "Memory is running at {} MT/s (rated {} MT/s). Enable XMP/EXPO in BIOS for full rated speed.",
                                    mem.configured_mts, mem.rated_max_mts
                                )}
                            </span>
                        </div>
                    })}

                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            model=HardwareModel::Memory
                            activity=mem_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{format!("{} {}", format_mb_gb(fallback_total), mem.mem_type)}</h2>
                                <span class="hud-badge mono">{mem.channel_label.clone()}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                {move || {
                                    let (used_mb, total_mb) = state
                                        .live_sample
                                        .get()
                                        .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                        .unwrap_or((fallback_used, fallback_total));
                                    let usage_pct = (used_mb as f32 / total_mb.max(1) as f32) * 100.0;
                                    view! {
                                        <StudioArcGauge
                                            pct=usage_pct
                                            value_text=format!("{usage_pct:.0}%")
                                            subtitle="In Use".into()
                                            color="var(--steel)"
                                            size=164
                                        />
                                    }
                                }}

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">{format!("{} MT/s", mem.configured_mts)}</span>
                                        <span class="hud-stat-lbl">{format!("Speed · Rated {} MT/s", mem.rated_max_mts)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">
                                            {move || {
                                                let (used_mb, total_mb) = state
                                                    .live_sample
                                                    .get()
                                                    .map(|l| (l.ram_used_mb, l.ram_total_mb))
                                                    .unwrap_or((fallback_used, fallback_total));
                                                format!("{} / {}", format_mb_gb(used_mb), format_mb_gb(total_mb))
                                            }}
                                        </span>
                                        <span class="hud-stat-lbl">"Allocated"</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">{format!("{:.0} MHz", mem.dram_freq_mhz)}</span>
                                        <span class="hud-stat-lbl">
                                            {format!("DRAM Clock · {}/{} slots", mem.populated_slots, mem.total_slots)}
                                        </span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Visual Motherboard DIMM Channel Map
                    <div class="panel">
                        <div class="panel-head">
                            <div class="dimm-head-left">
                                <h3 class="panel-title">"Motherboard DIMM Channel Map"</h3>
                                <span class=channel_cls>
                                    <span class="status-dot"></span>
                                    {mem.channel_label}
                                </span>
                                <span class=profile_cls>
                                    <span class="status-dot"></span>
                                    {profile_lbl}
                                </span>
                            </div>
                            <span class="mono faint" style="font-size: 11.5px;">
                                {format!("{}/{} populated · click a DIMM to inspect SPD", mem.populated_slots, mem.total_slots)}
                            </span>
                        </div>

                        {if slots_for_map.is_empty() {
                            view! { <div class="empty-state">"No physical memory slots reported by SMBIOS."</div> }.into_any()
                        } else {
                            view! {
                                <div class="dimm-channel-grid">
                                    {slots_for_map.into_iter().enumerate().map(|(idx, slot)| {
                                        let populated = slot.populated;
                                        let locator = slot.locator;
                                        let bank = slot.bank_locator;
                                        let size_txt = format_mb_gb(slot.size_mb);
                                        let speed_txt = format!("{} MT/s", slot.configured_mts);
                                        let mfr = if slot.manufacturer.trim().is_empty() {
                                            "Unknown".to_string()
                                        } else {
                                            slot.manufacturer
                                        };
                                        let ff = slot.form_factor;
                                        view! {
                                            <button
                                                class=move || {
                                                    let is_sel = state.selected_dimm_idx.get().unwrap_or(0) == idx;
                                                    format!(
                                                        "dimm-slot-card {} {}",
                                                        if populated { "dimm-populated" } else { "dimm-empty" },
                                                        if is_sel { "selected" } else { "" }
                                                    )
                                                }
                                                on:click=move |_| state.selected_dimm_idx.set(Some(idx))
                                            >
                                                <div class="dimm-pcb-bar"></div>
                                                <div class="dimm-slot-top">
                                                    <span class="dimm-slot-loc mono">{locator}</span>
                                                    <span class="dimm-slot-bank mono faint">{bank}</span>
                                                </div>
                                                {if populated {
                                                    view! {
                                                        <div class="dimm-slot-cap mono">{size_txt}</div>
                                                        <div class="dimm-slot-speed mono accent-text">{speed_txt}</div>
                                                        <div class="dimm-slot-mfr muted">{mfr}</div>
                                                    }.into_any()
                                                } else {
                                                    view! {
                                                        <div class="dimm-slot-empty-lbl faint">"Empty Slot"</div>
                                                        <div class="dimm-slot-mfr faint">{ff}</div>
                                                    }.into_any()
                                                }}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    </div>

                    // Live RAM Utilization Oscilloscope + Inline Bandwidth Benchmark
                    <div class="cols-2">
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live RAM Utilization"</h3>
                            </div>
                            <OscilloscopeCanvas
                                traces=ram_traces
                                theme=state.theme
                                height_px=165
                                show_legend=true
                                on_reset=Callback::new(move |_| state.reset_history())
                            />
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"RAM Bandwidth & Latency"</h3>
                                <div class="header-actions">
                                    <Show
                                        when=move || mem_bench_running.get()
                                        fallback=move || view! {
                                            <button class="btn btn-sm btn-primary" on:click=run_inline_mem_bench>
                                                "▶ Run RAM Bench (256 MiB)"
                                            </button>
                                        }
                                    >
                                        <button class="btn btn-sm btn-danger" on:click=cancel_inline_mem_bench>
                                            "■ Cancel"
                                        </button>
                                    </Show>
                                    <button
                                        class="btn-link"
                                        on:click=move |_| state.active_tab.set(NavTab::Benchmarks)
                                    >
                                        "Bench Suite →"
                                    </button>
                                </div>
                            </div>

                            <Show when=move || mem_bench_running.get()>
                                <div class="running-note">
                                    <span class="pulse-dot"></span>
                                    <span>"Streaming 256 MiB read/write/copy & pointer-chase latency probe…"</span>
                                </div>
                            </Show>

                            {move || {
                                if let Some(res) = state.mem_bench_result.get() {
                                    let err_cls = if res.integrity_errors == 0 {
                                        "status-pill sev-optimal mono"
                                    } else {
                                        "status-pill sev-critical mono"
                                    };
                                    view! {
                                        <div class="metrics-strip">
                                            <div class="metric-cell">
                                                <span class="micro-label">"READ"</span>
                                                <span class="metric-big mono accent-text">{format!("{:.1}", res.read_gb_s)}</span>
                                                <span class="metric-sub mono">"GB/s"</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"WRITE"</span>
                                                <span class="metric-big mono steel-text">{format!("{:.1}", res.write_gb_s)}</span>
                                                <span class="metric-sub mono">"GB/s"</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"COPY"</span>
                                                <span class="metric-big mono">{format!("{:.1}", res.copy_gb_s)}</span>
                                                <span class="metric-sub mono">"GB/s"</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"LATENCY"</span>
                                                <span class="metric-big mono">{format!("{:.1}", res.latency_ns)}</span>
                                                <span class="metric-sub mono">"ns"</span>
                                            </div>
                                        </div>
                                        <div class="mem-bench-foot mono">
                                            <span class="faint">
                                                {format!("{} MiB · {} threads · {:.2}s", res.block_mb, res.threads_used, res.elapsed_secs)}
                                            </span>
                                            <span class=err_cls>
                                                <span class="status-dot"></span>
                                                {if res.integrity_errors == 0 {
                                                    "0 Integrity Errors".to_string()
                                                } else {
                                                    format!("{} Integrity Errors", res.integrity_errors)
                                                }}
                                            </span>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div class="empty-state">
                                            "Run the inline 256 MiB STREAM-style benchmark to measure live Read / Write / Copy GB/s and pointer-chase latency."
                                        </div>
                                    }.into_any()
                                }
                            }}
                        </div>
                    </div>

                    // Module SPD Specifications Panel (reacts only to selected_dimm_idx & mask_serials_ui)
                    <div class="panel">
                        {move || {
                            let selected_idx = state.selected_dimm_idx.get().unwrap_or(0);
                            let selected_slot = slots_for_spd
                                .get(selected_idx)
                                .cloned()
                                .or_else(|| slots_for_spd.first().cloned());
                            let masked = state.mask_serials_ui.get();

                            view! {
                                <div class="panel-head">
                                    <h3 class="panel-title">"Module SPD Specifications"</h3>
                                    {selected_slot.as_ref().map(|s| view! {
                                        <span class="tag mono">{s.locator.clone()}</span>
                                    })}
                                </div>

                                {match selected_slot {
                                    Some(slot) if slot.populated => {
                                        let volt = slot.voltage_mv
                                            .map(|v| format!("{:.2} V", v as f32 / 1000.0))
                                            .unwrap_or_else(|| "—".into());
                                        let ranks = slot.ranks.map(|r| format!("{r}R")).unwrap_or_else(|| "—".into());
                                        view! {
                                            <div class="kv-list">
                                                <div class="kv-row">
                                                    <span class="kv-k">"Slot / Bank"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{} · {}", slot.locator, slot.bank_locator)}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Capacity & Form Factor"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{} {} ({})", format_mb_gb(slot.size_mb), slot.mem_type, slot.form_factor)}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Manufacturer"</span>
                                                    <span class="kv-v"><span class="kv-arrow">"→"</span>{slot.manufacturer}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Part Number"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{slot.part_number}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Configured / Rated"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{} / {} MT/s", slot.configured_mts, slot.rated_mts)}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Voltage & Ranks"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{format!("{volt} · {ranks}")}</span>
                                                </div>
                                                <div class="kv-row">
                                                    <span class="kv-k">"Serial Number"</span>
                                                    <span class="kv-v mono"><span class="kv-arrow">"→"</span>{mask_serial(&slot.serial_number, masked)}</span>
                                                </div>
                                            </div>
                                        }.into_any()
                                    }
                                    Some(slot) => view! {
                                        <div class="empty-state">{format!("{} is empty ({}).", slot.locator, slot.form_factor)}</div>
                                    }.into_any(),
                                    None => view! {
                                        <div class="empty-state">"No memory slots reported."</div>
                                    }.into_any(),
                                }}
                            }
                        }}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
