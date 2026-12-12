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
                    return view! { <div class="empty-state">"Reading memory modules…"</div> }.into_any();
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
                    <section class="section">
                        <div>
                            <h2 class="hero-model">
                                {format!("{} {} · {}", format_mb_gb(total_mb), mem.mem_type, mem.channel_label)}
                            </h2>
                            <p class="hero-subline">
                                {format!("{} of {} slots populated", mem.populated_slots, mem.total_slots)}
                            </p>
                        </div>

                        {underclocked.then(|| view! {
                            <div class="notice notice-warn">
                                <span>
                                    {format!(
                                        "Memory is running at {} MT/s (rated for {} MT/s). Enable XMP/EXPO in BIOS for full rated speed.",
                                        mem.configured_mts, mem.rated_max_mts
                                    )}
                                </span>
                            </div>
                        })}

                        <div class="metrics-strip">
                            <div class="metric-item">
                                <span class="metric-label">"In Use"</span>
                                <span class="metric-big mono">{format_mb_gb(used_mb)}</span>
                                <span class="metric-sub mono">{format!("{usage_pct:.0}% of {}", format_mb_gb(total_mb))}</span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"Speed"</span>
                                <span class="metric-big mono">{format!("{} MT/s", mem.configured_mts)}</span>
                                <span class="metric-sub mono">{format!("Rated {} MT/s", mem.rated_max_mts)}</span>
                            </div>
                            <div class="metric-item">
                                <span class="metric-label">"DRAM Clock"</span>
                                <span class="metric-big mono">{format!("{:.0} MHz", mem.dram_freq_mhz)}</span>
                                <span class="metric-sub">{if mem.xmp_expo_active && !underclocked { "XMP / EXPO active" } else { "JEDEC profile" }}</span>
                            </div>
                        </div>

                        <div class="bar-track bar-track-md">
                            <div class="bar-fill bar-fill-accent" style=format!("width: {usage_pct:.1}%;")></div>
                        </div>
                    </section>

                    // Clean DIMM slot selector + flat SPD spec table
                    <section class="section">
                        <div class="section-head">
                            <h3 class="section-title">"Physical Slots"</h3>
                        </div>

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

                        {match selected_slot {
                            Some(slot) if slot.populated => {
                                let masked = state.mask_serials_ui.get();
                                let volt = slot.voltage_mv
                                    .map(|v| format!("{:.2} V", v as f32 / 1000.0))
                                    .unwrap_or_else(|| "—".into());
                                let ranks = slot.ranks.map(|r| format!("{r}R")).unwrap_or_else(|| "—".into());
                                view! {
                                    <div class="kv-list" style="margin-top: 8px;">
                                        <div class="kv-row">
                                            <span class="kv-k">"Slot"</span>
                                            <span class="kv-v mono">{format!("{} · {}", slot.locator, slot.bank_locator)}</span>
                                        </div>
                                        <div class="kv-row">
                                            <span class="kv-k">"Capacity"</span>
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
                                    {format!("{} is empty ({}).", slot.locator, slot.form_factor)}
                                </div>
                            }.into_any(),
                            None => view! {
                                <div class="empty-state">"No memory slots reported."</div>
                            }.into_any(),
                        }}
                    </section>
                }.into_any()
            }}
        </div>
    }
}
