use crate::components::icons::{
    IconDownload, IconMoon, IconRefresh, IconShield, IconSidebarToggle, IconSun, LogoDie, NavIcon,
};
use crate::state::{AppState, NavTab, UiTheme};
use crate::tauri_api::{self, PrivilegeLevel, format_ghz};
use crate::views::{
    battery_power::BatteryPowerView, benchmarks::BenchmarksView, cpu_board::CpuBoardView,
    graphics::GraphicsView, memory::MemoryView, overview::OverviewView, passport::PassportView,
    storage::StorageView,
};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::init();

    // Initial full hardware snapshot + doctor report load
    Effect::new(move |_| {
        state.refresh_all();
    });

    // Reactive live telemetry polling loop (1s / 2s / Pause)
    Effect::new(move |_| {
        let interval = state.poll_ms.get();
        if interval == 0 {
            return;
        }
        if let Ok(handle) = set_interval_with_handle(
            move || {
                state.poll_once();
            },
            Duration::from_millis(u64::from(interval)),
        ) {
            on_cleanup(move || handle.clear());
        }
    });

    // Global keyboard shortcuts: 1-8 switch views, R refresh, T toggle theme
    let key_handle = window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
        if ev.ctrl_key() || ev.alt_key() || ev.meta_key() {
            return;
        }
        if let Some(target) = ev.target()
            && let Ok(el) = target.dyn_into::<web_sys::Element>()
        {
            let tag = el.tag_name().to_ascii_uppercase();
            if tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT" {
                return;
            }
        }
        let key = ev.key();
        if let Some(tab) = NavTab::from_digit(&key) {
            ev.prevent_default();
            state.active_tab.set(tab);
        } else if key.eq_ignore_ascii_case("r") {
            ev.prevent_default();
            state.refresh_all();
        } else if key.eq_ignore_ascii_case("t") {
            ev.prevent_default();
            state.toggle_theme();
        }
    });
    on_cleanup(move || key_handle.remove());

    let on_elevate = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::elevate_admin().await {
                Ok(()) => state.push_toast("Admin elevation requested — relaunching…", false),
                Err(e) => state.push_toast(format!("Elevation error: {e}"), true),
            }
        });
    };

    view! {
        <div class="app-shell">
            // Top Instrument Bar (42px)
            <header class="top-bar">
                <div class="top-bar-left">
                    <button
                        class="icon-btn"
                        title="Toggle Navigation Rail"
                        on:click=move |_| state.rail_collapsed.update(|c| *c = !*c)
                    >
                        <IconSidebarToggle/>
                    </button>
                    <button
                        class="brand-button"
                        on:click=move |_| state.active_tab.set(NavTab::Overview)
                    >
                        <LogoDie/>
                        <span class="brand-wordmark">"RUST-Z"</span>
                        <span class="brand-version metric-value">
                            {move || {
                                state.snapshot.get()
                                    .map(|s| format!("v{}", s.app_version))
                                    .unwrap_or_else(|| "v1.0".into())
                            }}
                        </span>
                    </button>
                </div>

                // Clickable Live Telemetry Ticker
                <div class="telemetry-ticker" aria-label="Live Telemetry Ticker">
                    <button
                        class="ticker-seg"
                        title="Jump to CPU & Board (2)"
                        on:click=move |_| state.active_tab.set(NavTab::CpuBoard)
                    >
                        <span class="ticker-key">"CPU"</span>
                        <span class="metric-value cyan">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let temp = live.as_ref().and_then(|l| l.cpu_temp_c)
                                    .or_else(|| snap.as_ref().and_then(|s| s.cpu.temp_c));
                                let clk = live.as_ref().map(|l| l.cpu_clock_mhz)
                                    .or_else(|| snap.as_ref().map(|s| s.cpu.live_clock_mhz));
                                match (temp, clk) {
                                    (Some(t), Some(c)) => format!("{t:.0}°C · {}", format_ghz(c)),
                                    (None, Some(c)) => format_ghz(c),
                                    _ => "—".into(),
                                }
                            }}
                        </span>
                    </button>

                    <span class="ticker-sep">"|"</span>

                    <button
                        class="ticker-seg"
                        title="Jump to Graphics (4)"
                        on:click=move |_| state.active_tab.set(NavTab::Graphics)
                    >
                        <span class="ticker-key">"GPU"</span>
                        <span class="metric-value orange">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let temp = live.as_ref().and_then(|l| l.gpu_temp_c)
                                    .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)));
                                let pow = live.as_ref().and_then(|l| l.gpu_power_w)
                                    .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.power_draw_w)));
                                match (temp, pow) {
                                    (Some(t), Some(w)) => format!("{t:.0}°C · {w:.0} W"),
                                    (Some(t), None) => format!("{t:.0}°C"),
                                    _ => "—".into(),
                                }
                            }}
                        </span>
                    </button>

                    <span class="ticker-sep">"|"</span>

                    <button
                        class="ticker-seg"
                        title="Jump to Memory (3)"
                        on:click=move |_| state.active_tab.set(NavTab::Memory)
                    >
                        <span class="ticker-key">"RAM"</span>
                        <span class="metric-value emerald">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                let pair = live.as_ref().map(|l| (l.ram_used_mb, l.ram_total_mb))
                                    .or_else(|| snap.as_ref().map(|s| (s.memory.used_mb, s.memory.total_mb)));
                                match pair {
                                    Some((u, t)) if t > 0 => format!("{:.1}/{:.0} GB", u as f64 / 1024.0, t as f64 / 1024.0),
                                    _ => "—".into(),
                                }
                            }}
                        </span>
                    </button>

                    <span class="ticker-sep">"|"</span>

                    <button
                        class="ticker-seg"
                        title="Jump to Storage (5)"
                        on:click=move |_| state.active_tab.set(NavTab::Storage)
                    >
                        <span class="ticker-key">"SSD"</span>
                        <span class="metric-value amber">
                            {move || {
                                let live = state.live_sample.get();
                                let snap = state.snapshot.get();
                                live.as_ref().and_then(|l| l.primary_ssd_temp_c)
                                    .or_else(|| snap.as_ref().and_then(|s| s.drives.first().and_then(|d| d.temp_c)))
                                    .map(|t| format!("{t:.0}°C"))
                                    .unwrap_or_else(|| "—".into())
                            }}
                        </span>
                    </button>
                </div>

                // Right Controls: Poll selector, Theme toggle, Export Passport, Refresh
                <div class="top-bar-right">
                    <div class="poll-group" title="Telemetry Polling Rate">
                        <button
                            class=move || if state.poll_ms.get() == 1000 { "poll-btn active" } else { "poll-btn" }
                            on:click=move |_| state.set_poll(1000)
                        >"1s"</button>
                        <button
                            class=move || if state.poll_ms.get() == 2000 { "poll-btn active" } else { "poll-btn" }
                            on:click=move |_| state.set_poll(2000)
                        >"2s"</button>
                        <button
                            class=move || if state.poll_ms.get() == 0 { "poll-btn active" } else { "poll-btn" }
                            on:click=move |_| state.set_poll(0)
                        >"Pause"</button>
                    </div>

                    <button
                        class="icon-btn"
                        title="Toggle Theme (T)"
                        on:click=move |_| state.toggle_theme()
                    >
                        {move || match state.theme.get() {
                            UiTheme::Obsidian => view! { <IconSun/> }.into_any(),
                            UiTheme::Lab => view! { <IconMoon/> }.into_any(),
                        }}
                    </button>

                    <button
                        class="btn btn-sm btn-primary top-export-btn"
                        title="Open PC Passport Studio (8)"
                        on:click=move |_| state.active_tab.set(NavTab::Passport)
                    >
                        <IconDownload/>
                        <span>"Export Passport"</span>
                    </button>

                    <button
                        class=move || if state.loading.get() { "icon-btn spinning" } else { "icon-btn" }
                        title="Refresh Snapshot (R)"
                        on:click=move |_| state.refresh_all()
                    >
                        <IconRefresh/>
                    </button>
                </div>
            </header>

            <div class="workspace-body">
                // Left Navigation Rail (216px collapsible)
                <aside class=move || if state.rail_collapsed.get() { "nav-rail collapsed" } else { "nav-rail" }>
                    <nav class="nav-list" aria-label="Hardware Views">
                        {NavTab::ALL.into_iter().map(|tab| {
                            view! {
                                <button
                                    class=move || if state.active_tab.get() == tab { "nav-item active" } else { "nav-item" }
                                    title=format!("{} ({})", tab.label(), tab.shortcut())
                                    on:click=move |_| state.active_tab.set(tab)
                                >
                                    <span class="nav-icon"><NavIcon tab=tab/></span>
                                    <span class="nav-label">{tab.label()}</span>
                                    <span class="nav-pill metric-value">
                                        {move || nav_status_pill(state, tab)}
                                    </span>
                                </button>
                            }
                        }).collect_view()}
                    </nav>

                    <div class="rail-footer">
                        {move || {
                            let is_admin = state.snapshot.get()
                                .map(|s| s.privilege == PrivilegeLevel::ElevatedAdmin)
                                .unwrap_or(false);
                            if is_admin {
                                view! {
                                    <div class="priv-pill priv-admin" title="Running with Elevated Administrator privileges">
                                        <IconShield/>
                                        <span class="priv-text">"Admin Elevated"</span>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <button
                                        class="priv-pill priv-std"
                                        title="Click to elevate for raw NVMe/SATA SMART & deep sensors"
                                        on:click=on_elevate
                                    >
                                        <IconShield/>
                                        <span class="priv-text">"Standard User — Elevate"</span>
                                    </button>
                                }.into_any()
                            }
                        }}
                        <div class="shortcut-hint">
                            "Keys: 1–8 Views · R Refresh · T Theme"
                        </div>
                    </div>
                </aside>

                // Main Content Stage
                <main class="main-stage">
                    {move || state.error_banner.get().map(|err| view! {
                        <div class="alert-banner alert-critical">
                            <div>
                                <strong>"Telemetry Notice: "</strong>
                                <span>{err}</span>
                            </div>
                            <button
                                class="btn btn-sm btn-ghost"
                                on:click=move |_| state.error_banner.set(None)
                            >
                                "Dismiss"
                            </button>
                        </div>
                    })}

                    {move || match state.active_tab.get() {
                        NavTab::Overview => view! { <OverviewView state=state/> }.into_any(),
                        NavTab::CpuBoard => view! { <CpuBoardView state=state/> }.into_any(),
                        NavTab::Memory => view! { <MemoryView state=state/> }.into_any(),
                        NavTab::Graphics => view! { <GraphicsView state=state/> }.into_any(),
                        NavTab::Storage => view! { <StorageView state=state/> }.into_any(),
                        NavTab::Benchmarks => view! { <BenchmarksView state=state/> }.into_any(),
                        NavTab::BatteryPower => view! { <BatteryPowerView state=state/> }.into_any(),
                        NavTab::Passport => view! { <PassportView state=state/> }.into_any(),
                    }}
                </main>
            </div>

            // Floating Toast Notification
            {move || state.toast.get().map(|(msg, is_err)| view! {
                <div class=if is_err { "toast toast-error" } else { "toast toast-ok" }>
                    {msg}
                </div>
            })}
        </div>
    }
}

fn nav_status_pill(state: AppState, tab: NavTab) -> String {
    let snap = state.snapshot.get();
    let live = state.live_sample.get();
    match tab {
        NavTab::Overview => state
            .doctor
            .get()
            .map(|d| format!("{}", d.health.overall))
            .unwrap_or_else(|| "1".into()),
        NavTab::CpuBoard => live
            .as_ref()
            .map(|l| format!("{:.0}%", l.cpu_usage_pct))
            .or_else(|| snap.as_ref().map(|s| format!("{:.0}%", s.cpu.usage_pct)))
            .unwrap_or_else(|| "2".into()),
        NavTab::Memory => snap
            .as_ref()
            .map(|s| format!("{}G", s.memory.total_mb / 1024))
            .unwrap_or_else(|| "3".into()),
        NavTab::Graphics => live
            .as_ref()
            .and_then(|l| l.gpu_temp_c)
            .or_else(|| snap.as_ref().and_then(|s| s.gpus.first().and_then(|g| g.temp_c)))
            .map(|t| format!("{t:.0}°"))
            .unwrap_or_else(|| "4".into()),
        NavTab::Storage => snap
            .as_ref()
            .and_then(|s| s.drives.first().and_then(|d| d.health_pct))
            .map(|h| format!("{h}%"))
            .unwrap_or_else(|| "5".into()),
        NavTab::Benchmarks => {
            if state.cpu_bench_result.get().is_some() || state.disk_bench_result.get().is_some() {
                "✓".into()
            } else {
                "6".into()
            }
        }
        NavTab::BatteryPower => snap
            .as_ref()
            .map(|s| {
                if s.battery.present {
                    format!("{:.0}%", s.battery.charge_pct)
                } else {
                    "AC".into()
                }
            })
            .unwrap_or_else(|| "7".into()),
        NavTab::Passport => "SVG".into(),
    }
}
