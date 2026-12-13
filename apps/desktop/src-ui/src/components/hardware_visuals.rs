use crate::tauri_api::{CoreKind, CoreTelemetry, MemorySlotInfo, format_mb_gb};
use leptos::prelude::*;

/// Precision 240-degree machined instrument arc gauge with 40 fine radial tick marks.
#[component]
pub fn MachinedArcGauge(
    /// Value between 0.0 and 100.0
    pct: f32,
    /// Large primary readout string (e.g. "96", "42°C", "3.42")
    value_text: String,
    /// Optional small unit next to / under readout (e.g. "/ 100", "GHz", "%")
    #[prop(default = "")]
    unit: &'static str,
    /// Bottom instrument caption (e.g. "RIG HEALTH", "ENDURANCE")
    label: &'static str,
    /// Accent color for the active arc sweep
    #[prop(default = "var(--accent)")]
    color: &'static str,
    /// Rendered diameter in px
    #[prop(default = 158)]
    size: u32,
) -> impl IntoView {
    let clamped = pct.clamp(0.0, 100.0) as f64;
    let cx = 100.0f64;
    let cy = 100.0f64;
    let r_arc = 76.0f64;

    // Sweep from 150 deg (bottom-left) clockwise by 240 deg to 390 deg (bottom-right)
    let start_deg = 150.0f64;
    let sweep_total = 240.0f64;
    let active_sweep = sweep_total * (clamped / 100.0);

    let polar = |radius: f64, deg: f64| -> (f64, f64) {
        let rad = deg.to_radians();
        (cx + radius * rad.cos(), cy + radius * rad.sin())
    };

    let arc_path = |sweep: f64| -> String {
        if sweep <= 0.1 {
            return String::new();
        }
        let (x0, y0) = polar(r_arc, start_deg);
        let (x1, y1) = polar(r_arc, start_deg + sweep);
        let large_arc = if sweep > 180.0 { 1 } else { 0 };
        format!("M {x0:.2} {y0:.2} A {r_arc:.2} {r_arc:.2} 0 {large_arc} 1 {x1:.2} {y1:.2}")
    };

    let track_d = arc_path(sweep_total);
    let active_d = arc_path(active_sweep);
    let (tip_x, tip_y) = polar(r_arc, start_deg + active_sweep);

    // 41 fine tick marks along outer bevel (every 6 degrees across 240 deg)
    let ticks: Vec<(f64, f64, f64, f64, bool, bool)> = (0..=40)
        .map(|i| {
            let deg = start_deg + (i as f64) * (sweep_total / 40.0);
            let major = i % 10 == 0;
            let lit = (i as f64 / 40.0) * 100.0 <= clamped + 0.5;
            let r_in = if major { 86.0 } else { 89.0 };
            let r_out = 94.5;
            let (x1, y1) = polar(r_in, deg);
            let (x2, y2) = polar(r_out, deg);
            (x1, y1, x2, y2, major, lit)
        })
        .collect();

    view! {
        <div class="arc-gauge-wrap" style=format!("width: {size}px; height: {size}px;")>
            <svg viewBox="0 0 200 200" class="arc-gauge-svg" aria-hidden="true">
                // Recessed dial face
                <circle cx="100" cy="100" r="64" fill="var(--well-bg)" stroke="var(--border)" stroke-width="1"/>

                // Perimeter machined tick marks
                {ticks.into_iter().map(|(x1, y1, x2, y2, major, lit)| {
                    let stroke = if lit { color } else { "var(--tick-off)" };
                    let w = if major { "1.6" } else { "1.0" };
                    let opacity = if lit { if major { "0.95" } else { "0.6" } } else { "1" };
                    view! {
                        <line
                            x1=format!("{x1:.2}") y1=format!("{y1:.2}")
                            x2=format!("{x2:.2}") y2=format!("{y2:.2}")
                            stroke=stroke
                            stroke-width=w
                            stroke-opacity=opacity
                            stroke-linecap="round"
                        />
                    }
                }).collect_view()}

                // Track arc
                <path
                    d=track_d
                    fill="none"
                    stroke="var(--ring-track)"
                    stroke-width="7.5"
                    stroke-linecap="round"
                />

                // Active sweep arc
                {(!active_d.is_empty()).then(|| view! {
                    <path
                        d=active_d
                        fill="none"
                        stroke=color
                        stroke-width="7.5"
                        stroke-linecap="round"
                        class="arc-gauge-sweep"
                    />
                })}

                // Machined indicator pip at arc tip
                {(clamped > 1.0).then(|| view! {
                    <circle cx=format!("{tip_x:.2}") cy=format!("{tip_y:.2}") r="4" fill="var(--ink)"/>
                })}
            </svg>

            <div class="arc-gauge-center">
                <div class="arc-gauge-val mono">{value_text}</div>
                {(!unit.is_empty()).then(|| view! {
                    <div class="arc-gauge-unit mono">{unit}</div>
                })}
                <div class="arc-gauge-lbl">{label}</div>
            </div>
        </div>
    }
}

/// Top-down silicon CPU package & live core die floorplan schematic.
#[component]
pub fn CpuDieSchematic(
    vendor: String,
    architecture: String,
    socket: String,
    cores: Vec<CoreTelemetry>,
    live_usages: Vec<f32>,
) -> impl IntoView {
    let display_count = cores.len().clamp(1, 32);
    let cols = if display_count <= 4 {
        2
    } else if display_count <= 16 {
        4
    } else if display_count <= 24 {
        6
    } else {
        8
    };
    let rows = display_count.div_ceil(cols);

    let die_x = 58.0f64;
    let die_y = 48.0f64;
    let die_w = 184.0f64;
    let die_h = 114.0f64;
    let gap = 4.0f64;
    let cell_w = (die_w - gap * (cols as f64 + 1.0)) / cols as f64;
    let cell_h = (die_h - gap * (rows as f64 + 1.0)) / rows as f64;

    let short_vendor = if vendor.to_ascii_lowercase().contains("intel") {
        "INTEL"
    } else if vendor.to_ascii_lowercase().contains("amd") {
        "AMD"
    } else {
        "SILICON"
    };

    view! {
        <div class="schematic-well">
            <svg viewBox="0 0 300 220" class="schematic-svg" aria-label="CPU Silicon Die Map">
                // Substrate edge contact pads
                <g stroke="var(--gold-dim)" stroke-width="2" stroke-linecap="round">
                    {(0..11).map(|i| {
                        let x = 44.0 + i as f64 * 21.2;
                        view! {
                            <line x1=format!("{x:.1}") y1="14" x2=format!("{x:.1}") y2="21"/>
                            <line x1=format!("{x:.1}") y1="199" x2=format!("{x:.1}") y2="206"/>
                        }
                    }).collect_view()}
                    {(0..7).map(|i| {
                        let y = 44.0 + i as f64 * 22.0;
                        view! {
                            <line x1="22" y1=format!("{y:.1}") x2="29" y2=format!("{y:.1}")/>
                            <line x1="271" y1=format!("{y:.1}") x2="278" y2=format!("{y:.1}")/>
                        }
                    }).collect_view()}
                </g>

                // Outer package fiberglass substrate
                <rect x="30" y="22" width="240" height="176" rx="10" fill="var(--pcb-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
                // Pin-1 orientation triangle
                <polygon points="39,189 48,189 39,180" fill="var(--accent)" opacity="0.85"/>

                // Machined IHS / inner frame
                <rect x="44" y="34" width="212" height="152" rx="6" fill="var(--surface-1)" stroke="var(--border)" stroke-width="1"/>

                // Top silicon markings
                <text x="54" y="45" fill="var(--ink-muted)" font-size="7.5" font-family="JetBrains Mono, Consolas, monospace" letter-spacing="1.2">
                    {format!("{short_vendor} // {}", architecture.to_uppercase())}
                </text>
                <text x="246" y="45" text-anchor="end" fill="var(--ink-muted)" font-size="7.5" font-family="JetBrains Mono, Consolas, monospace">
                    {socket}
                </text>

                // Active silicon die recess
                <rect x="56" y="50" width="188" height="114" rx="4" fill="var(--well-bg)" stroke="var(--border-strong)" stroke-width="1"/>

                // Live per-core silicon blocks
                {cores.into_iter().take(display_count).enumerate().map(|(i, core)| {
                    let r = i / cols;
                    let c = i % cols;
                    let x = die_x + gap + c as f64 * (cell_w + gap);
                    let y = die_y + 2.0 + gap + r as f64 * (cell_h + gap);
                    let usage = live_usages.get(i).copied().unwrap_or(core.usage_pct).clamp(0.0, 100.0);
                    let intensity = 0.10 + (usage as f64 / 100.0) * 0.78;
                    let (fill_rgb, tag) = match core.kind {
                        CoreKind::Performance => ("232, 101, 44", "P"),
                        CoreKind::Efficiency => ("122, 162, 196", "E"),
                        CoreKind::LowPowerEfficiency => ("94, 168, 134", "L"),
                        CoreKind::Standard => ("232, 101, 44", "C"),
                    };
                    let fill = format!("rgba({fill_rgb}, {intensity:.2})");
                    let stroke = if usage > 55.0 {
                        format!("rgba({fill_rgb}, 0.9)")
                    } else {
                        "var(--border)".to_string()
                    };
                    let show_label = cell_w >= 22.0 && cell_h >= 16.0;
                    view! {
                        <g>
                            <rect
                                x=format!("{x:.1}") y=format!("{y:.1}")
                                width=format!("{cell_w:.1}") height=format!("{cell_h:.1}")
                                rx="2.5"
                                fill=fill
                                stroke=stroke
                                stroke-width="0.9"
                            />
                            {show_label.then(|| view! {
                                <text
                                    x=format!("{:.1}", x + cell_w * 0.5)
                                    y=format!("{:.1}", y + cell_h * 0.5 + 3.0)
                                    text-anchor="middle"
                                    fill="var(--ink)"
                                    fill-opacity="0.88"
                                    font-size="7.5"
                                    font-family="JetBrains Mono, Consolas, monospace"
                                >
                                    {format!("{tag}{i}")}
                                </text>
                            })}
                        </g>
                    }
                }).collect_view()}

                // Bottom shared L3 cache / ring bus strip
                <rect x="56" y="168" width="188" height="12" rx="2.5" fill="var(--surface-2)" stroke="var(--border)" stroke-width="0.8"/>
                <text x="150" y="176.5" text-anchor="middle" fill="var(--ink-dim)" font-size="7" font-family="JetBrains Mono, Consolas, monospace" letter-spacing="1.4">
                    "SHARED L3 FABRIC · LIVE CORE LOAD MAP"
                </text>
            </svg>
        </div>
    }
}

/// Interactive anodized DIMM module bank schematic (replaces loud green PCB).
#[component]
pub fn DimmModuleSchematic(
    slots: Vec<MemorySlotInfo>,
    selected_idx: usize,
    on_select: Callback<usize>,
) -> impl IntoView {
    view! {
        <div class="dimm-bank-well">
            <div class="dimm-bank-header">
                <span class="micro-label">"DIMM CHANNEL BANK"</span>
                <span class="micro-label mono">{format!("{} SLOTS", slots.len())}</span>
            </div>
            <div class="dimm-rack">
                {slots.into_iter().enumerate().map(|(idx, slot)| {
                    let is_sel = idx == selected_idx;
                    let populated = slot.populated;
                    let cls = format!(
                        "dimm-module {} {}",
                        if populated { "populated" } else { "empty" },
                        if is_sel { "selected" } else { "" }
                    );
                    let cap_txt = if populated {
                        format_mb_gb(slot.size_mb)
                    } else {
                        "EMPTY".into()
                    };
                    let sub_txt = if populated {
                        format!("{} MT/s", slot.configured_mts)
                    } else {
                        "Open Slot".into()
                    };
                    let mfr = if populated && !slot.manufacturer.is_empty() {
                        slot.manufacturer.clone()
                    } else {
                        slot.form_factor.clone()
                    };

                    view! {
                        <button class=cls on:click=move |_| on_select.run(idx)>
                            <span class="dimm-clip"></span>
                            <div class="dimm-body">
                                <div class="dimm-top-row">
                                    <span class="dimm-loc mono">{slot.locator.clone()}</span>
                                    <span class=if populated { "status-led led-ok" } else { "status-led led-off" }></span>
                                </div>
                                <div class="dimm-cap mono">{cap_txt}</div>
                                <div class="dimm-meta">{mfr}</div>
                                <div class="dimm-speed mono">{sub_txt}</div>
                                <div class="dimm-ic-row">
                                    <span class="dimm-ic"></span>
                                    <span class="dimm-ic"></span>
                                    <span class="dimm-ic"></span>
                                    <span class="dimm-ic"></span>
                                </div>
                            </div>
                            <div class="dimm-pins"></div>
                            <span class="dimm-clip"></span>
                        </button>
                    }
                }).collect_view()}
            </div>
        </div>
    }
}

/// Top-down M.2 2280 NVMe SSD module schematic with integrated wear & thermal strip.
#[component]
pub fn NvmeDriveSchematic(
    model: String,
    interface: String,
    capacity_label: String,
    wear_used_pct: u8,
    temp_c: Option<f32>,
) -> impl IntoView {
    let wear_clamped = wear_used_pct.min(100) as f64;
    let wear_bar_w = (128.0 * (wear_clamped / 100.0)).max(3.0);
    let wear_col = if wear_used_pct >= 80 {
        "var(--err)"
    } else if wear_used_pct >= 50 {
        "var(--warn)"
    } else {
        "var(--accent)"
    };
    let short_model: String = model.chars().take(26).collect();
    let temp_str = temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "—".into());

    view! {
        <div class="schematic-well">
            <svg viewBox="0 0 380 146" class="schematic-svg" aria-label="NVMe M.2 Drive Schematic">
                // M.2 Key-M Gold Edge Connector Fingers (left)
                <g fill="var(--gold-dim)">
                    {(0..9).map(|i| {
                        let y = 30.0 + i as f64 * 9.5;
                        view! { <rect x="14" y=format!("{y:.1}") width="18" height="5" rx="1"/> }
                    }).collect_view()}
                </g>
                // Connector notch
                <rect x="12" y="84" width="22" height="9" rx="2" fill="var(--well-bg)"/>

                // Matte Black M.2 2280 PCB Body
                <path
                    d="M 30 22 H 356 A 6 6 0 0 1 362 28 V 59 A 14 14 0 0 0 362 87 V 118 A 6 6 0 0 1 356 124 H 30 Z"
                    fill="var(--pcb-surface)"
                    stroke="var(--border-strong)"
                    stroke-width="1.4"
                />

                // Mounting screw half-ring (right)
                <path
                    d="M 362 59 A 14 14 0 0 0 362 87"
                    fill="none"
                    stroke="var(--gold-dim)"
                    stroke-width="2.5"
                />

                // Metallic Controller IC (left-center)
                <rect x="46" y="42" width="54" height="54" rx="4" fill="var(--surface-2)" stroke="var(--border-strong)" stroke-width="1.2"/>
                <rect x="52" y="48" width="42" height="42" rx="2" fill="var(--surface-1)" stroke="var(--border)" stroke-width="0.8"/>
                <text x="73" y="67" text-anchor="middle" fill="var(--ink-dim)" font-size="7" font-family="JetBrains Mono, Consolas, monospace">"CTRL"</text>
                <text x="73" y="78" text-anchor="middle" fill="var(--accent)" font-size="7.5" font-family="JetBrains Mono, Consolas, monospace">{temp_str}</text>

                // DRAM Cache IC
                <rect x="110" y="50" width="28" height="38" rx="3" fill="var(--surface-2)" stroke="var(--border)" stroke-width="1"/>
                <text x="124" y="71" text-anchor="middle" fill="var(--ink-muted)" font-size="6.5" font-family="JetBrains Mono, Consolas, monospace">"DRAM"</text>

                // Dual NAND Flash Packages (right)
                <rect x="150" y="34" width="88" height="72" rx="4" fill="var(--surface-1)" stroke="var(--border-strong)" stroke-width="1.1"/>
                <rect x="248" y="34" width="88" height="72" rx="4" fill="var(--surface-1)" stroke="var(--border-strong)" stroke-width="1.1"/>

                // Silkscreen model & specs etched on NAND
                <text x="158" y="51" fill="var(--ink)" font-size="8.5" font-weight="600" font-family="JetBrains Mono, Consolas, monospace">
                    {short_model}
                </text>
                <text x="158" y="64" fill="var(--ink-muted)" font-size="7.2" font-family="JetBrains Mono, Consolas, monospace">
                    {format!("{interface} · {capacity_label}")}
                </text>

                // Integrated Flash Wear Ruler across bottom of NAND packages
                <text x="158" y="84" fill="var(--ink-dim)" font-size="6.8" font-family="JetBrains Mono, Consolas, monospace">
                    {format!("NAND WEAR · {wear_used_pct}% USED")}
                </text>
                <rect x="158" y="90" width="168" height="5.5" rx="2.75" fill="var(--well-bg)"/>
                <rect x="158" y="90" width=format!("{wear_bar_w:.1}") height="5.5" rx="2.75" fill=wear_col/>

                // PCB Bottom Silkscreen
                <text x="46" y="114" fill="var(--ink-muted)" font-size="6.8" font-family="JetBrains Mono, Consolas, monospace" letter-spacing="1.2">
                    "M.2 2280 · SOLID STATE MODULE"
                </text>
            </svg>
        </div>
    }
}

/// Sculpted dual-fan machined GPU shroud schematic with live spinning fans.
#[component]
pub fn GpuCardSchematic(
    name: String,
    architecture: String,
    temp_c: Option<f32>,
    fan_pct: Option<u32>,
    spinning_fast: bool,
) -> impl IntoView {
    let fan_class = if spinning_fast {
        "gpu-fan-rotor spin-fast"
    } else if fan_pct.unwrap_or(0) > 0 {
        "gpu-fan-rotor spin-idle"
    } else {
        "gpu-fan-rotor"
    };
    let short_name: String = name.chars().take(28).collect();
    let temp_lbl = temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "—".into());

    view! {
        <div class="schematic-well">
            <svg viewBox="0 0 360 156" class="schematic-svg" aria-label="GPU Hardware Shroud">
                // PCIe x16 Gold Fingers along bottom edge
                <g fill="var(--gold-dim)">
                    <rect x="64" y="132" width="18" height="10" rx="1"/>
                    <rect x="88" y="132" width="112" height="10" rx="1"/>
                </g>

                // I/O Bracket (left metallic edge)
                <rect x="18" y="16" width="8" height="128" rx="2" fill="var(--surface-3)" stroke="var(--border-strong)" stroke-width="1"/>

                // Anodized Aluminum Shroud Body
                <path
                    d="M 28 24 H 334 L 344 34 V 122 L 334 132 H 28 Z"
                    fill="var(--pcb-surface)"
                    stroke="var(--border-strong)"
                    stroke-width="1.4"
                />

                // Top chamfered accent strip + power socket
                <rect x="284" y="17" width="32" height="8" rx="1.5" fill="var(--surface-2)" stroke="var(--border-strong)" stroke-width="1"/>
                <line x1="42" y1="32" x2="266" y2="32" stroke="var(--accent)" stroke-width="1.6" stroke-opacity="0.75"/>

                // Left Axial Fan Housing
                <circle cx="104" cy="82" r="39" fill="var(--well-bg)" stroke="var(--border-strong)" stroke-width="1.2"/>
                <g class=fan_class style="transform-origin: 104px 82px;">
                    {(0..9).map(|i| {
                        let ang = i as f64 * 40.0;
                        view! {
                            <path
                                d="M 104 82 Q 116 58 134 62 Q 124 78 104 82"
                                fill="var(--surface-3)"
                                stroke="var(--border)"
                                stroke-width="0.6"
                                transform=format!("rotate({ang:.0} 104 82)")
                            />
                        }
                    }).collect_view()}
                    <circle cx="104" cy="82" r="10" fill="var(--surface-2)" stroke="var(--border-strong)" stroke-width="1"/>
                </g>

                // Right Axial Fan Housing
                <circle cx="212" cy="82" r="39" fill="var(--well-bg)" stroke="var(--border-strong)" stroke-width="1.2"/>
                <g class=fan_class style="transform-origin: 212px 82px;">
                    {(0..9).map(|i| {
                        let ang = i as f64 * 40.0;
                        view! {
                            <path
                                d="M 212 82 Q 224 58 242 62 Q 232 78 212 82"
                                fill="var(--surface-3)"
                                stroke="var(--border)"
                                stroke-width="0.6"
                                transform=format!("rotate({ang:.0} 212 82)")
                            />
                        }
                    }).collect_view()}
                    <circle cx="212" cy="82" r="10" fill="var(--surface-2)" stroke="var(--border-strong)" stroke-width="1"/>
                </g>

                // Right Vented Heatsink Fin Array & Telemetry Plate
                <g stroke="var(--border-strong)" stroke-width="1.2">
                    {(0..8).map(|i| {
                        let y = 48.0 + i as f64 * 9.5;
                        view! { <line x1="268" y1=format!("{y:.1}") x2="330" y2=format!("{y:.1}")/> }
                    }).collect_view()}
                </g>
                <rect x="266" y="46" width="66" height="34" rx="4" fill="var(--surface-1)" stroke="var(--border-strong)" stroke-width="1"/>
                <text x="299" y="61" text-anchor="middle" fill="var(--ink)" font-size="11" font-weight="600" font-family="JetBrains Mono, Consolas, monospace">{temp_lbl}</text>
                <text x="299" y="73" text-anchor="middle" fill="var(--ink-muted)" font-size="6.8" font-family="JetBrains Mono, Consolas, monospace">{architecture}</text>

                // Bottom model nameplate
                <text x="42" y="127" fill="var(--ink-dim)" font-size="7.5" font-family="JetBrains Mono, Consolas, monospace">
                    {short_name}
                </text>
            </svg>
        </div>
    }
}

/// Multi-cell sculpted battery pack visual showing charge fill & full-vs-design capacity retention.
#[component]
pub fn BatteryPackSchematic(
    charge_pct: f32,
    health_pct: f32,
    charging: bool,
    full_mwh: u32,
    design_mwh: u32,
) -> impl IntoView {
    let charge = charge_pct.clamp(0.0, 100.0);
    let health = health_pct.clamp(0.0, 100.0);
    let cell_fill = if charge <= 20.0 {
        "var(--err)"
    } else if charging {
        "var(--ok)"
    } else {
        "var(--accent)"
    };

    view! {
        <div class="schematic-well">
            <svg viewBox="0 0 360 144" class="schematic-svg" aria-label="Battery Cell Pack Schematic">
                // Outer machined battery enclosure
                <rect x="20" y="20" width="306" height="84" rx="10" fill="var(--pcb-surface)" stroke="var(--border-strong)" stroke-width="1.5"/>
                // Positive terminal cap
                <rect x="326" y="46" width="12" height="32" rx="3" fill="var(--surface-3)" stroke="var(--border-strong)" stroke-width="1.2"/>

                // 4 Internal Li-Ion cells filled sequentially by charge_pct
                {(0..4).map(|i| {
                    let x = 32.0 + i as f64 * 72.0;
                    let cell_lo = i as f32 * 25.0;
                    let cell_ratio = ((charge - cell_lo) / 25.0).clamp(0.0, 1.0) as f64;
                    let fill_h = 56.0 * cell_ratio;
                    let fill_y = 34.0 + (56.0 - fill_h);
                    view! {
                        <g>
                            <rect x=format!("{x:.1}") y="34" width="64" height="56" rx="5" fill="var(--well-bg)" stroke="var(--border)" stroke-width="1"/>
                            {(fill_h > 1.0).then(|| view! {
                                <rect
                                    x=format!("{:.1}", x + 3.0)
                                    y=format!("{:.1}", fill_y + 2.0)
                                    width="58"
                                    height=format!("{:.1}", (fill_h - 4.0).max(2.0))
                                    rx="3"
                                    fill=cell_fill
                                    fill-opacity="0.82"
                                />
                            })}
                            <text
                                x=format!("{:.1}", x + 32.0)
                                y="65"
                                text-anchor="middle"
                                fill="var(--ink)"
                                font-size="8"
                                font-family="JetBrains Mono, Consolas, monospace"
                                opacity="0.85"
                            >
                                {format!("CELL {}", i + 1)}
                            </text>
                        </g>
                    }
                }).collect_view()}

                // Bottom Design vs Full-Charge Capacity Retention Ruler
                <text x="20" y="122" fill="var(--ink-dim)" font-size="8" font-family="JetBrains Mono, Consolas, monospace">
                    {format!("CAPACITY RETENTION · {full_mwh} / {design_mwh} mWh ({health:.1}%)")}
                </text>
                <rect x="20" y="128" width="318" height="6" rx="3" fill="var(--well-bg)"/>
                <rect
                    x="20" y="128"
                    width=format!("{:.1}", 318.0 * (health as f64 / 100.0))
                    height="6" rx="3"
                    fill="var(--ok)"
                />
            </svg>
        </div>
    }
}
