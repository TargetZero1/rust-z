use crate::state::AppState;
use crate::tauri_api::{format_mb_gb, mask_serial};
use leptos::prelude::*;

#[component]
pub fn MemoryView(state: AppState) -> impl IntoView {
    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"Memory (RAM) & Physical DIMM Topology"</h1>
                    <p class="view-subtitle">"SMBIOS Type 17 SPD decode, XMP/EXPO profile check & interactive PCB slot inspector"</p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-ghost"
                        on:click=move |_| state.mask_serials_ui.update(|m| *m = !*m)
                    >
                        {move || if state.mask_serials_ui.get() { "Show Serials" } else { "Mask Serials" }}
                    </button>
                </div>
            </div>

            {move || {
                let Some(snap) = state.snapshot.get() else {
                    return view! { <div class="card empty-state">"Probing SMBIOS memory slots…"</div> }.into_any();
                };
                let mem = snap.memory;
                let live = state.live_sample.get();
                let used_mb = live.as_ref().map(|l| l.ram_used_mb).unwrap_or(mem.used_mb);
                let total_mb = live.as_ref().map(|l| l.ram_total_mb).unwrap_or(mem.total_mb);
                let usage_pct = (used_mb as f32 / total_mb.max(1) as f32) * 100.0;

                let underclocked = mem.rated_max_mts > 0 && mem.configured_mts < mem.rated_max_mts;
                let banner_cls = if mem.xmp_expo_active && !underclocked {
                    "card xmp-banner xmp-ok"
                } else {
                    "card xmp-banner xmp-warn"
                };

                let selected_idx = state.selected_dimm_idx.get().unwrap_or(0);
                let selected_slot = mem.slots.get(selected_idx).cloned().or_else(|| mem.slots.first().cloned());

                view! {
                    // Active vs Rated XMP/EXPO Comparison Banner
                    <div class=banner_cls>
                        <div class="xmp-left">
                            <span class=if mem.xmp_expo_active && !underclocked { "chip sev-optimal" } else { "chip sev-caution" }>
                                {if mem.xmp_expo_active && !underclocked { "XMP / EXPO ACTIVE" } else { "BELOW RATED PROFILE" }}
                            </span>
                            <h2 class="xmp-headline">
                                {format!("{} {} · {}", format_mb_gb(total_mb), mem.mem_type, mem.channel_label)}
                            </h2>
                            <p class="xmp-sub">
                                {if mem.xmp_expo_active && !underclocked {
                                    format!("Running at rated {} MT/s (DRAM {:.0} MHz) across {} active channel(s).", mem.configured_mts, mem.dram_freq_mhz, mem.active_channels)
                                } else {
                                    format!("Configured at {} MT/s while sticks are rated for {} MT/s — enable XMP/EXPO/DOCP in UEFI BIOS.", mem.configured_mts, mem.rated_max_mts)
                                }}
                            </p>
                        </div>
                        <div class="xmp-meters">
                            <div class="xmp-stat">
                                <span class="stat-label">"ACTIVE SPEED"</span>
                                <span class="stat-big metric-value cyan">{format!("{} MT/s", mem.configured_mts)}</span>
                            </div>
                            <div class="xmp-divider">"/"</div>
                            <div class="xmp-stat">
                                <span class="stat-label">"RATED MAX"</span>
                                <span class="stat-big metric-value">{format!("{} MT/s", mem.rated_max_mts)}</span>
                            </div>
                            <div class="xmp-stat">
                                <span class="stat-label">"DRAM CLOCK"</span>
                                <span class="stat-big metric-value muted">{format!("{:.0} MHz", mem.dram_freq_mhz)}</span>
                            </div>
                        </div>
                    </div>

                    // Live RAM Utilization Strip
                    <div class="card ram-usage-card">
                        <div class="card-header-row">
                            <span class="card-title">"Live Memory Allocation"</span>
                            <span class="metric-value">
                                {format!("{} / {} ({usage_pct:.1}%)", format_mb_gb(used_mb), format_mb_gb(total_mb))}
                            </span>
                        </div>
                        <div class="progress-track progress-thick">
                            <div class="progress-fill" style=format!("width: {usage_pct:.1}%; background: var(--cyan);")></div>
                        </div>
                    </div>

                    // Interactive Physical DIMM Slot PCB Diagram + SPD Inspector
                    <div class="bento-dimm">
                        <div class="card pcb-card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Physical DIMM Slot PCB Layout"</h2>
                                <span class="muted small-label">"Click any slot to inspect SPD"</span>
                            </div>

                            <div class="pcb-board">
                                <div class="pcb-silkscreen">
                                    <span>"MOTHERBOARD DIMM BANK"</span>
                                    <span class="metric-value">{format!("{}/{} POPULATED", mem.populated_slots, mem.total_slots)}</span>
                                </div>
                                <div class="pcb-slots-row">
                                    {mem.slots.iter().enumerate().map(|(idx, slot)| {
                                        let is_sel = selected_idx == idx;
                                        let cls = format!(
                                            "dimm-slot {} {}",
                                            if slot.populated { "dimm-populated" } else { "dimm-empty" },
                                            if is_sel { "dimm-selected" } else { "" }
                                        );
                                        let cap = if slot.populated {
                                            format!("{} GB", slot.size_mb / 1024)
                                        } else {
                                            "EMPTY".to_string()
                                        };
                                        let mfr = if slot.populated {
                                            if slot.manufacturer.is_empty() { "DIMM".to_string() } else { slot.manufacturer.clone() }
                                        } else {
                                            "Open Socket".to_string()
                                        };
                                        let mts = if slot.populated {
                                            format!("{} MT/s", slot.configured_mts)
                                        } else {
                                            "—".to_string()
                                        };
                                        view! {
                                            <button
                                                class=cls
                                                on:click=move |_| state.selected_dimm_idx.set(Some(idx))
                                            >
                                                <div class="dimm-latch"></div>
                                                <div class="dimm-stick-body">
                                                    <span class="dimm-locator metric-value">{slot.locator.clone()}</span>
                                                    <span class="dimm-cap metric-value">{cap}</span>
                                                    <span class="dimm-mfr">{mfr}</span>
                                                    <span class="dimm-mts metric-value">{mts}</span>
                                                </div>
                                                <div class="dimm-gold-pins"></div>
                                                <div class="dimm-latch"></div>
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>

                        <div class="card spd-card">
                            <div class="card-header-row">
                                <h2 class="card-title">"Slot SPD Inspector"</h2>
                                {selected_slot.as_ref().map(|s| view! {
                                    <span class=if s.populated { "chip sev-optimal" } else { "chip chip-subtle" }>
                                        {if s.populated { format!("{} · POPULATED", s.locator) } else { format!("{} · EMPTY", s.locator) }}
                                    </span>
                                })}
                            </div>

                            {match selected_slot {
                                Some(slot) if slot.populated => {
                                    let masked = state.mask_serials_ui.get();
                                    let volt = slot.voltage_mv.map(|v| format!("{:.2} V ({v} mV)", v as f32 / 1000.0)).unwrap_or_else(|| "—".into());
                                    let ranks = slot.ranks.map(|r| format!("{r}R (Rank)")).unwrap_or_else(|| "—".into());
                                    view! {
                                        <div class="spec-grid">
                                            <div class="spec-row">
                                                <span class="spec-k">"Slot / Bank Locator"</span>
                                                <span class="spec-v metric-value">{format!("{} · {}", slot.locator, slot.bank_locator)}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Capacity & Type"</span>
                                                <span class="spec-v metric-value">{format!("{} {} ({})", format_mb_gb(slot.size_mb), slot.mem_type, slot.form_factor)}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Manufacturer"</span>
                                                <span class="spec-v">{slot.manufacturer}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Part Number"</span>
                                                <span class="spec-v metric-value">{slot.part_number}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Configured / Rated"</span>
                                                <span class="spec-v metric-value cyan">{format!("{} / {} MT/s", slot.configured_mts, slot.rated_mts)}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Operating Voltage"</span>
                                                <span class="spec-v metric-value">{volt}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Rank Organization"</span>
                                                <span class="spec-v metric-value">{ranks}</span>
                                            </div>
                                            <div class="spec-row">
                                                <span class="spec-k">"Serial Number"</span>
                                                <span class="spec-v metric-value">{mask_serial(&slot.serial_number, masked)}</span>
                                            </div>
                                        </div>
                                    }.into_any()
                                }
                                Some(slot) => view! {
                                    <div class="empty-slot-info">
                                        <p class="empty-slot-title">{format!("{} is currently empty", slot.locator)}</p>
                                        <p class="muted">{format!("Bank: {} · Supported Form Factor: {}", slot.bank_locator, slot.form_factor)}</p>
                                        <p class="muted">"Install a matched capacity & speed module in paired channel slots to maximize bandwidth."</p>
                                    </div>
                                }.into_any(),
                                None => view! {
                                    <div class="empty-state">"No SMBIOS memory slots reported."</div>
                                }.into_any(),
                            }}
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
