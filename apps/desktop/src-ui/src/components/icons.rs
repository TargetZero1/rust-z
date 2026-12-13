use crate::state::NavTab;
use leptos::prelude::*;

/// Beveled silicon die logo for RUST-Z Top Instrument Bar.
#[component]
pub fn LogoDie() -> impl IntoView {
    view! {
        <svg class="brand-die-svg" width="24" height="24" viewBox="0 0 28 28" fill="none" aria-hidden="true">
            // Gold micro-pins around perimeter
            <g stroke="currentColor" stroke-opacity="0.55" stroke-width="1.4" stroke-linecap="round">
                <line x1="8" y1="1.5" x2="8" y2="4"/>
                <line x1="14" y1="1.5" x2="14" y2="4"/>
                <line x1="20" y1="1.5" x2="20" y2="4"/>
                <line x1="8" y1="24" x2="8" y2="26.5"/>
                <line x1="14" y1="24" x2="14" y2="26.5"/>
                <line x1="20" y1="24" x2="20" y2="26.5"/>
                <line x1="1.5" y1="8" x2="4" y2="8"/>
                <line x1="1.5" y1="14" x2="4" y2="14"/>
                <line x1="1.5" y1="20" x2="4" y2="20"/>
                <line x1="24" y1="8" x2="26.5" y2="8"/>
                <line x1="24" y1="14" x2="26.5" y2="14"/>
                <line x1="24" y1="20" x2="26.5" y2="20"/>
            </g>
            // Beveled substrate package
            <polygon points="6.5,4 21.5,4 24,6.5 24,21.5 21.5,24 6.5,24 4,21.5 4,6.5" fill="var(--surface-2)" stroke="var(--border-strong)" stroke-width="1.4"/>
            // Inner silicon die
            <rect x="7.5" y="7.5" width="13" height="13" rx="1.8" fill="var(--canvas)" stroke="var(--border)" stroke-width="1"/>
            // Precision 'Z' trace
            <path d="M10.4 10.6H17.6L10.4 17.4H17.6" stroke="var(--accent)" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>
        </svg>
    }
}

#[component]
pub fn NavIcon(tab: NavTab) -> impl IntoView {
    match tab {
        NavTab::Overview => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="3" width="8" height="8" rx="1.5"/>
                <rect x="13" y="3" width="8" height="5" rx="1.5"/>
                <rect x="13" y="10" width="8" height="11" rx="1.5"/>
                <rect x="3" y="13" width="8" height="8" rx="1.5"/>
            </svg>
        }
        .into_any(),
        NavTab::CpuBoard => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="6" y="6" width="12" height="12" rx="2"/>
                <rect x="9.5" y="9.5" width="5" height="5" rx="0.5"/>
                <path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>
            </svg>
        }
        .into_any(),
        NavTab::Memory => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2.5" y="7" width="19" height="9" rx="1.5"/>
                <path d="M6 16v3M9 16v3M12 16v3M15 16v3M18 16v3"/>
                <rect x="5.5" y="9.5" width="3" height="4" rx="0.4"/>
                <rect x="10.5" y="9.5" width="3" height="4" rx="0.4"/>
                <rect x="15.5" y="9.5" width="3" height="4" rx="0.4"/>
            </svg>
        }
        .into_any(),
        NavTab::Graphics => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2.5" y="6" width="19" height="11" rx="2"/>
                <circle cx="8.5" cy="11.5" r="2.7"/>
                <circle cx="15.5" cy="11.5" r="2.7"/>
                <path d="M6 17v2.5M12 17v2.5M18 17v2.5"/>
            </svg>
        }
        .into_any(),
        NavTab::Storage => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="4" width="18" height="7" rx="1.5"/>
                <rect x="3" y="13" width="18" height="7" rx="1.5"/>
                <circle cx="7" cy="7.5" r="1" fill="currentColor"/>
                <circle cx="7" cy="16.5" r="1" fill="currentColor"/>
                <line x1="11" y1="7.5" x2="17" y2="7.5"/>
                <line x1="11" y1="16.5" x2="17" y2="16.5"/>
            </svg>
        }
        .into_any(),
        NavTab::Sensors => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <polyline points="2 12 6 12 9 4 14 20 17 12 22 12"/>
            </svg>
        }
        .into_any(),
        NavTab::Benchmarks => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12 14l4-4"/>
                <path d="M3.34 19a10 10 0 1 1 17.32 0"/>
                <circle cx="12" cy="14" r="1.5"/>
            </svg>
        }
        .into_any(),
        NavTab::BatteryPower => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="2.5" y="7" width="16.5" height="10" rx="2"/>
                <line x1="21.5" y1="10" x2="21.5" y2="14"/>
                <path d="M11 9.5L8.5 12.5h3L10 15.5l3.5-3.5h-2.8L11 9.5z"/>
            </svg>
        }
        .into_any(),
        NavTab::Passport => view! {
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <rect x="3" y="4" width="18" height="16" rx="2"/>
                <circle cx="9" cy="10.5" r="2.2"/>
                <path d="M6 16c.6-1.7 1.8-2.5 3-2.5s2.4.8 3 2.5"/>
                <line x1="14.5" y1="9" x2="18.5" y2="9"/>
                <line x1="14.5" y1="12.5" x2="18.5" y2="12.5"/>
                <line x1="14.5" y1="16" x2="17" y2="16"/>
            </svg>
        }
        .into_any(),
    }
}

#[component]
pub fn IconRefresh() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 12a9 9 0 1 1-2.64-6.36"/>
            <polyline points="21 3 21 9 15 9"/>
        </svg>
    }
}

#[component]
pub fn IconSun() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="4"/>
            <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>
        </svg>
    }
}

#[component]
pub fn IconMoon() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z"/>
        </svg>
    }
}

#[component]
pub fn IconShield() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>
        </svg>
    }
}

#[component]
pub fn IconDownload() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
            <polyline points="7 10 12 15 17 10"/>
            <line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
    }
}

#[component]
pub fn IconHud() -> impl IntoView {
    view! {
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <rect x="2" y="5" width="20" height="14" rx="2"/>
            <rect x="11" y="9" width="8" height="5" rx="1"/>
        </svg>
    }
}

#[component]
pub fn IconSidebarToggle() -> impl IntoView {
    view! {
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="4" width="18" height="16" rx="2"/>
            <line x1="9" y1="4" x2="9" y2="20"/>
        </svg>
    }
}
