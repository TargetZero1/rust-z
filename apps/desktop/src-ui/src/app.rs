use crate::components::icons::{
    IconHud, IconMoon, IconRefresh, IconShield, IconSidebarToggle, IconSun, LogoDie, NavIcon,
};
use crate::state::{AppState, NavTab, UiTheme};
use crate::tauri_api::{self, HealthSeverity, PrivilegeLevel};
use crate::views::{
    battery_power::BatteryPowerView, benchmarks::BenchmarksView, cpu_board::CpuBoardView,
    graphics::GraphicsView, memory::MemoryView, overview::OverviewView, passport::PassportView,
    sensors::SensorsView, storage::StorageView,
};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::JsCast;

const SYSTEM_TABS: [NavTab; 6] = [
    NavTab::Overview,
    NavTab::CpuBoard,
    NavTab::Memory,
    NavTab::Graphics,
    NavTab::Storage,
    NavTab::BatteryPower,
];

const TOOL_TABS: [NavTab; 3] = [NavTab::Sensors, NavTab::Benchmarks, NavTab::Passport];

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

    // Global keyboard shortcuts: 1-9 switch views, R refresh, T toggle theme
    let key_handle =
        window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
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

    // Keep Mini HUD button synced when user closes Mini HUD directly or toggles via tray
    let focus_handle = window_event_listener(leptos::ev::focus, move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(hud_open) = tauri_api::is_mini_hud_open().await {
                state.mini_hud_open.set(hud_open);
            }
        });
    });
    on_cleanup(move || focus_handle.remove());

    let on_elevate = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::elevate_admin().await {
                Ok(()) => state.push_toast("Relaunching as Administrator…", false),
                Err(e) => state.push_toast(format!("Elevation error: {e}"), true),
            }
        });
    };

    let on_toggle_hud = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::toggle_mini_hud().await {
                Ok(opened) => {
                    state.mini_hud_open.set(opened);
                    state.push_toast(
                        if opened {
                            "Mini HUD pinned (drag anywhere, always on top)."
                        } else {
                            "Mini HUD closed."
                        },
                        false,
                    );
                }
                Err(e) => state.push_toast(format!("Mini HUD error: {e}"), true),
            }
        });
    };

    let render_nav_button = move |tab: NavTab| {
        view! {
            <button
                class=move || if state.active_tab.get() == tab { "nav-item active" } else { "nav-item" }
                title=format!("{} ({})", tab.label(), tab.shortcut())
                on:click=move |_| state.active_tab.set(tab)
            >
                <span class="nav-icon"><NavIcon tab=tab/></span>
                <span class="nav-label">{tab.label()}</span>
                {move || {
                    if tab != NavTab::Overview {
                        return None;
                    }
                    let doc = state.doctor.get()?;
                    let has_crit = doc.findings.iter().any(|f| f.severity == HealthSeverity::Critical);
                    let has_warn = doc.findings.iter().any(|f| f.severity == HealthSeverity::Caution);
                    if has_crit {
                        Some(view! { <span class="nav-dot nav-dot-err"></span> })
                    } else if has_warn {
                        Some(view! { <span class="nav-dot nav-dot-warn"></span> })
                    } else {
                        None
                    }
                }}
            </button>
        }
    };

    view! {
        <div class="app-shell">
            <header class="top-bar">
                <div class="top-bar-left">
                    <button
                        class="icon-btn"
                        title="Toggle sidebar"
                        on:click=move |_| state.rail_collapsed.update(|c| *c = !*c)
                    >
                        <IconSidebarToggle/>
                    </button>
                    <button
                        class="brand-button"
                        on:click=move |_| state.active_tab.set(NavTab::Overview)
                    >
                        <LogoDie/>
                        <span class="brand-wordmark">"Rust-Z"</span>
                    </button>
                </div>

                <div class="top-bar-right">
                    <button
                        class=move || if state.mini_hud_open.get() { "hud-toggle-btn active" } else { "hud-toggle-btn" }
                        title="Pin always-on-top Mini Telemetry HUD"
                        on:click=on_toggle_hud
                    >
                        <IconHud/>
                        <span>"Mini HUD"</span>
                    </button>

                    <div class="poll-group" title="Live update interval">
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
                        title="Toggle theme (T)"
                        on:click=move |_| state.toggle_theme()
                    >
                        {move || match state.theme.get() {
                            UiTheme::Obsidian => view! { <IconSun/> }.into_any(),
                            UiTheme::Lab => view! { <IconMoon/> }.into_any(),
                        }}
                    </button>

                    <button
                        class=move || if state.loading.get() { "icon-btn spinning" } else { "icon-btn" }
                        title="Refresh (R)"
                        on:click=move |_| state.refresh_all()
                    >
                        <IconRefresh/>
                    </button>
                </div>
            </header>

            <div class="workspace-body">
                <aside class=move || if state.rail_collapsed.get() { "nav-rail collapsed" } else { "nav-rail" }>
                    <nav class="nav-groups" aria-label="Navigation">
                        <div class="nav-group">
                            <span class="nav-section-label">"System"</span>
                            {SYSTEM_TABS.into_iter().map(render_nav_button).collect_view()}
                        </div>
                        <div class="nav-group">
                            <span class="nav-section-label">"Tools"</span>
                            {TOOL_TABS.into_iter().map(render_nav_button).collect_view()}
                        </div>
                    </nav>

                    <div class="rail-footer">
                        {move || {
                            let is_admin = state.snapshot.get()
                                .map(|s| s.privilege == PrivilegeLevel::ElevatedAdmin)
                                .unwrap_or(false);
                            if is_admin {
                                view! {
                                    <div class="priv-status" title="Running as Administrator">
                                        <IconShield/>
                                        <span class="priv-text">"Administrator"</span>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <button
                                        class="priv-btn"
                                        title="Relaunch as Administrator for raw SATA/SMART access"
                                        on:click=on_elevate
                                    >
                                        <IconShield/>
                                        <span class="priv-text">"Run as Admin"</span>
                                    </button>
                                }.into_any()
                            }
                        }}
                    </div>
                </aside>

                <main class="main-stage">
                    {move || state.error_banner.get().map(|err| view! {
                        <div class="notice notice-err" style="max-width: 960px; margin: 0 auto 20px;">
                            <span>{err}</span>
                            <button class="btn btn-sm" on:click=move |_| state.refresh_all()>
                                "Retry"
                            </button>
                        </div>
                    })}

                    {move || match state.active_tab.get() {
                        NavTab::Overview => view! { <OverviewView state=state/> }.into_any(),
                        NavTab::CpuBoard => view! { <CpuBoardView state=state/> }.into_any(),
                        NavTab::Memory => view! { <MemoryView state=state/> }.into_any(),
                        NavTab::Graphics => view! { <GraphicsView state=state/> }.into_any(),
                        NavTab::Storage => view! { <StorageView state=state/> }.into_any(),
                        NavTab::BatteryPower => view! { <BatteryPowerView state=state/> }.into_any(),
                        NavTab::Sensors => view! { <SensorsView state=state/> }.into_any(),
                        NavTab::Benchmarks => view! { <BenchmarksView state=state/> }.into_any(),
                        NavTab::Passport => view! { <PassportView state=state/> }.into_any(),
                    }}
                </main>
            </div>

            {move || state.toast.get().map(|(msg, is_err)| view! {
                <div class=if is_err { "toast toast-error" } else { "toast" } role="status">
                    {msg}
                </div>
            })}
        </div>
    }
}
