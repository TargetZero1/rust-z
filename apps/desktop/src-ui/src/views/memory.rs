use crate::components::hardware_visuals::{DimmModuleSchematic, MachinedArcGauge};
use crate::state::AppState;
use crate::tauri_api::{format_mb_gb, mask_serial};
use leptos::prelude::*;

#[component]
pub fn MemoryView(state: AppState) -> impl IntoView {
    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Memory"</h1>
                </div>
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
                                    "Memory is running at {} MT/s (rated {} MT/s). Enable XMP/EXPO in UEFI BIOS for full speed.",
                                    mem.configured_mts, mem.rated_max_mts
                                )}
                            </span>
                        </div>
                    })}

                    // Hero Panel: Interactive Anodized DIMM Rack + Machined Allocation Dial
                    <div class="panel">
                        <div class="hero-split">
                            <DimmModuleSchematic
                                slots=mem.slots.clone()
                                selected_idx=selected_idx
                                on_select=Callback::new(move |idx| state.selected_dimm_idx.set(Some(idx)))
                            />

                            <div class="hero-right-col">
                                <div>
                                    <span class="micro-label">{format!("{} · {}/{} SLOTS", mem.channel_label, mem.populated_slots, mem.total_slots)}</span>
                                    <h2 class="hero-model" style="margin-top: 4px;">
                                        {format!("{} {}", format_mb_gb(total_mb), mem.mem_type)}
                                    </h2>
                                    <p class="hero-subline">
                                        {if mem.xmp_expo_active && !underclocked {
                                            "Running at full rated XMP / EXPO speed"
                                        } else {
                                            "Running on standard JEDEC timing profile"
                                        }}
                                    </p>
                                </div>

                                <div class="gauge-and-stats">
                                    <MachinedArcGauge
                                        pct=usage_pct
                                        value_text=format!("{usage_pct:.0}")
                                        unit="%"
                                        label="IN USE"
                                        color="var(--steel)"
                                        size=142
                                    />
                                    <div class="metrics-strip" style="flex: 1;">
                                        <div class="metric-cell">
                                            <span class="micro-label">"Transfer Rate"</span>
                                            <span class="metric-big mono">{format!("{} MT/s", mem.configured_mts)}</span>
                                            <span class="metric-sub mono">{format!("Rated {} MT/s", mem.rated_max_mts)}</span>
                                        </div>
                                        <div class="metric-cell">
                                            <span class="micro-label">"Allocated"</span>
                                            <span class="metric-big mono">{format_mb_gb(used_mb)}</span>
                                            <span class="metric-sub mono">{format!("DRAM {:.0} MHz", mem.dram_freq_mhz)}</span>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Selected Slot SPD Inspector
                    <div class="panel">
                        <div class="panel-head">
                            <h3 class="panel-title">
                                <span class="panel-index mono">"01"</span>
                                "Selected Module SPD"
                            </h3>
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
                                            <span class="kv-v mono">{format!("{} · {}", slot.locator, slot.bank_locator)}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Capacity & Form Factor"</span>
                                            <span class="kv-v mono">{format!("{} {} ({})", format_mb_gb(slot.size_mb), slot.mem_type, slot.form_factor)}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Manufacturer"</span>
                                            <span class="kv-v">{slot.manufacturer}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Part Number"</span>
                                            <span class="kv-v mono">{slot.part_number}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Configured / Rated"</span>
                                            <span class="kv-v mono">{format!("{} / {} MT/s", slot.configured_mts, slot.rated_mts)}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Voltage & Ranks"</span>
                                            <span class="kv-v mono">{format!("{volt} · {ranks}")}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Serial Number"</span>
                                            <span class="kv-v mono">{mask_serial(&slot.serial_number, masked)}</span>
                                        </div>
                                    </div>
                                }.into_any()
                            }
                            Some(slot) => view! {
                                <div class="empty-state">
                                    {format!("{} is empty ({}). Click a populated DIMM module above to inspect SPD data.", slot.locator, slot.form_factor)}
                                </div>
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
