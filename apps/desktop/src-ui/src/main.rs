#![forbid(unsafe_code)]

mod app;
mod components;
mod state;
mod tauri_api;
mod views;

fn is_hud_mode() -> bool {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .map(|s| s.contains("mode=hud"))
        .unwrap_or(false)
}

fn main() {
    console_error_panic_hook::set_once();
    if is_hud_mode() {
        leptos::mount::mount_to_body(components::mini_hud::MiniHudApp);
    } else {
        leptos::mount::mount_to_body(app::App);
    }
}
