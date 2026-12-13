use crate::components::hardware_stage::{HardwareHeroStage, StageEffect, StudioArcGauge};
use crate::state::AppState;
use crate::tauri_api::{format_mb_gb, mask_serial};
use leptos::prelude::*;

#[component]
pub fn MemoryView(state: AppState) -> impl IntoView {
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
                let live = state.live_sample.get();
                let used_mb = live.as_ref().map(|l| l.ram_used_mb).unwrap_or(mem.used_mb);
                let total_mb = live.as_ref().map(|l| l.ram_total_mb).unwrap_or(mem.total_mb);
                let usage_pct = (used_mb as f32 / total_mb.max(1) as f32) * 100.0;
                let underclocked = mem.rated_max_mts > 0 && mem.configured_mts < mem.rated_max_mts;

                let selected_idx = state.selected_dimm_idx.get().unwrap_or(0);
                let selected_slot = mem.slots.get(selected_idx).cloned().or_else(|| mem.slots.first().cloned());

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

                    // Concept B Open-Canvas 3D DDR5 RAM Hero + HUD
                    <div class="cockpit-hero">
                        <HardwareHeroStage
                            image_src="assets/hero-ram.webp"
                            alt="3D DDR5 Memory Modules"
                            effect=StageEffect::Memory
                            activity=mem_activity
                        />

                        <div class="cockpit-hud">
                            <div class="hud-title-row">
                                <h2 class="hud-model">{format!("{} {}", format_mb_gb(total_mb), mem.mem_type)}</h2>
                                <span class="hud-badge mono">{mem.channel_label.clone()}</span>
                            </div>

                            <div class="hud-dial-and-numbers">
                                <StudioArcGauge
                                    pct=usage_pct
                                    value_text=format!("{usage_pct:.0}%")
                                    subtitle="In Use".into()
                                    color="var(--steel)"
                                    size=164
                                />

                                <div class="hud-big-stack">
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono steel-text">{format!("{} MT/s", mem.configured_mts)}</span>
                                        <span class="hud-stat-lbl">{format!("Speed · Rated {} MT/s", mem.rated_max_mts)}</span>
                                    </div>
                                    <div class="hud-stat">
                                        <span class="hud-stat-val mono">{format!("{} / {}", format_mb_gb(used_mb), format_mb_gb(total_mb))}</span>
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

                    // Slot Selector + SPD Inspector Panel
                    <div class="tab-strip">
                        {mem.slots.iter().enumerate().map(|(idx, slot)| {
                            let is_sel = selected_idx == idx;
                            let cls = format!(
                                "tab-item {} {}",
                                if is_sel { "active" } else { "" },
                                if slot.populated { "" } else { "tab-item-empty" }
                            );
                            let sub = if slot.populated {
                                format!("{} · {} MT/s", format_mb_gb(slot.size_mb), slot.configured_mts)
                            } else {
                                "Empty".to_string()
                            };
                            view! {
                                <button class=cls on:click=move |_| state.selected_dimm_idx.set(Some(idx))>
                                    <span class="tab-item-title mono">{slot.locator.clone()}</span>
                                    <span class="tab-item-meta">{sub}</span>
                                </button>
                            }
                        }).collect_view()}
                    </div>

                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">"Module SPD Specifications"</h3>
                            {selected_slot.as_ref().map(|s| view! {
                                <span class="tag mono">{s.locator.clone()}</span>
                            })}
                        </div>

                        {match selected_slot {
                            Some(slot) if slot.populated => {
                                let masked = state.mask_serials_ui.get();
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
                    </div>
                }.into_any()
            }}
        </div>
    }
}
