#![forbid(unsafe_code)]

mod app;
mod components;
mod state;
mod tauri_api;
mod views;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
