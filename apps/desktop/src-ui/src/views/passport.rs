use crate::state::AppState;
use crate::tauri_api::{
    self, PassportAspect, PassportOptions, PassportPreview, PassportTheme,
};
use leptos::prelude::*;

#[component]
pub fn PassportView(state: AppState) -> impl IntoView {
    let aspect = RwSignal::new(PassportAspect::Landscape);
    let theme = RwSignal::new(PassportTheme::Obsidian);
    let hide_serials = RwSignal::new(true);
    let include_benchmarks = RwSignal::new(true);
    let custom_title = RwSignal::new(String::new());

    let preview = RwSignal::new(Option::<PassportPreview>::None);
    let rendering = RwSignal::new(false);
    let preview_err = RwSignal::new(Option::<String>::None);
    let busy_export = RwSignal::new(false);
    let show_markdown = RwSignal::new(false);

    let build_options = move || PassportOptions {
        theme: theme.get(),
        aspect: aspect.get(),
        hide_serials: hide_serials.get(),
        include_benchmarks: include_benchmarks.get(),
        custom_title: {
            let trimmed = custom_title.get().trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        },
    };

    let build_options_untracked = move || PassportOptions {
        theme: theme.get_untracked(),
        aspect: aspect.get_untracked(),
        hide_serials: hide_serials.get_untracked(),
        include_benchmarks: include_benchmarks.get_untracked(),
        custom_title: {
            let trimmed = custom_title.get_untracked().trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        },
    };

    let current_benches_untracked = move || {
        let cpu = if state.pin_cpu_bench.get_untracked() {
            state.cpu_bench_result.get_untracked()
        } else {
            None
        };
        let disk = if state.pin_disk_bench.get_untracked() {
            state.disk_bench_result.get_untracked()
        } else {
            None
        };
        (cpu, disk)
    };

    // Re-render live 1:1 SVG preview whenever options, snapshot, or pinned benchmarks change
    Effect::new(move |_| {
        let opts = build_options();
        let _snap = state.snapshot.get();
        let cpu = if state.pin_cpu_bench.get() {
            state.cpu_bench_result.get()
        } else {
            None
        };
        let disk = if state.pin_disk_bench.get() {
            state.disk_bench_result.get()
        } else {
            None
        };

        rendering.set(true);
        preview_err.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::render_passport_svg(opts, cpu, disk).await {
                Ok(prev) => preview.set(Some(prev)),
                Err(e) => preview_err.set(Some(e)),
            }
            rendering.set(false);
        });
    });

    let on_copy_png = move |_| {
        if busy_export.get_untracked() {
            return;
        }
        let opts = build_options_untracked();
        let (cpu, disk) = current_benches_untracked();
        busy_export.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::export_passport(opts, "clipboard_png".into(), None, cpu, disk).await {
                Ok(msg) => state.push_toast(
                    if msg.is_empty() { "Passport PNG copied to clipboard!".into() } else { msg },
                    false,
                ),
                Err(e) => state.push_toast(format!("Copy PNG failed: {e}"), true),
            }
            busy_export.set(false);
        });
    };

    let on_save_file = move |format: &'static str, default_name: &'static str, filter: &'static str, ext: &'static str| {
        move |_| {
            if busy_export.get_untracked() {
                return;
            }
            let opts = build_options_untracked();
            let (cpu, disk) = current_benches_untracked();
            busy_export.set(true);
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(path) = tauri_api::pick_save_file(default_name, filter, ext).await {
                    match tauri_api::export_passport(opts, format.into(), Some(path.clone()), cpu, disk).await {
                        Ok(_) => state.push_toast(format!("Saved {ext} passport to {path}"), false),
                        Err(e) => state.push_toast(format!("Export failed: {e}"), true),
                    }
                }
                busy_export.set(false);
            });
        }
    };

    let on_copy_markdown = move |_| {
        if let Some(prev) = preview.get_untracked() {
            let md = prev.markdown;
            wasm_bindgen_futures::spawn_local(async move {
                match tauri_api::copy_text_to_clipboard(&md).await {
                    Ok(()) => state.push_toast("Reddit Markdown spec sheet copied!", false),
                    Err(e) => state.push_toast(format!("Clipboard failed: {e}"), true),
                }
            });
        } else {
            state.push_toast("Preview not ready yet.", true);
        }
    };

    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"PC Passport Studio"</h1>
                    <p class="view-subtitle">"Tamper-evident SHA-256 hardware proof cards for builds, marketplaces & Reddit / Discord"</p>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-primary"
                        disabled=move || busy_export.get()
                        on:click=on_copy_png
                    >
                        "Copy PNG to Clipboard"
                    </button>
                </div>
            </div>

            <div class="passport-workbench">
                // Left Controls Column
                <div class="card passport-controls">
                    <div class="control-group">
                        <label class="stat-label">"CARD ASPECT RATIO"</label>
                        <div class="segmented-control">
                            <button
                                class=move || if aspect.get() == PassportAspect::Landscape { "seg-btn active" } else { "seg-btn" }
                                on:click=move |_| aspect.set(PassportAspect::Landscape)
                            >
                                "1200×630 Landscape"
                            </button>
                            <button
                                class=move || if aspect.get() == PassportAspect::Portrait { "seg-btn active" } else { "seg-btn" }
                                on:click=move |_| aspect.set(PassportAspect::Portrait)
                            >
                                "1080×1350 Portrait"
                            </button>
                        </div>
                    </div>

                    <div class="control-group">
                        <label class="stat-label">"PASSPORT THEME"</label>
                        <div class="theme-grid-4">
                            {[
                                (PassportTheme::Obsidian, "theme-swatch-obsidian"),
                                (PassportTheme::Cyber, "theme-swatch-cyber"),
                                (PassportTheme::LabLight, "theme-swatch-lab"),
                                (PassportTheme::Receipt, "theme-swatch-receipt"),
                            ]
                            .into_iter()
                            .map(|(th, swatch_cls)| {
                                view! {
                                    <button
                                        class=move || if theme.get() == th { "theme-tile active" } else { "theme-tile" }
                                        on:click=move |_| theme.set(th)
                                    >
                                        <span class=format!("theme-swatch {swatch_cls}")></span>
                                        <span class="theme-tile-name">{th.label()}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                        </div>
                    </div>

                    <div class="control-group">
                        <label class="stat-label">"CUSTOM HEADER TITLE (OPTIONAL)"</label>
                        <input
                            type="text"
                            class="text-input"
                            placeholder="e.g. Custom 7800X3D + RTX 4080 Workstation"
                            prop:value=move || custom_title.get()
                            on:input=move |ev| custom_title.set(event_target_value(&ev))
                        />
                    </div>

                    <div class="control-group">
                        <label class="stat-label">"PRIVACY & TELEMETRY OPTIONS"</label>
                        <label class="toggle-row">
                            <input
                                type="checkbox"
                                prop:checked=move || hide_serials.get()
                                on:change=move |ev| hide_serials.set(event_target_checked(&ev))
                            />
                            <div>
                                <div class="toggle-title">"Hide Serials & Hostname"</div>
                                <div class="muted small-label">"Redacts drive, RAM, battery serials & PC hostname before hashing."</div>
                            </div>
                        </label>
                        <label class="toggle-row">
                            <input
                                type="checkbox"
                                prop:checked=move || include_benchmarks.get()
                                on:change=move |ev| include_benchmarks.set(event_target_checked(&ev))
                            />
                            <div>
                                <div class="toggle-title">"Include Pinned Benchmarks"</div>
                                <div class="muted small-label">
                                    {move || {
                                        let has_cpu = state.cpu_bench_result.get().is_some() && state.pin_cpu_bench.get();
                                        let has_disk = state.disk_bench_result.get().is_some() && state.pin_disk_bench.get();
                                        match (has_cpu, has_disk) {
                                            (true, true) => "CPU & Storage benchmark results pinned.".into(),
                                            (true, false) => "CPU benchmark result pinned.".into(),
                                            (false, true) => "Storage benchmark result pinned.".into(),
                                            (false, false) => "Run CPU or Storage benchmarks to pin scores.".to_string(),
                                        }
                                    }}
                                </div>
                            </div>
                        </label>
                    </div>

                    <div class="control-group">
                        <label class="stat-label">"1-CLICK EXPORT"</label>
                        <div class="export-actions-stack">
                            <button
                                class="btn btn-primary"
                                disabled=move || busy_export.get()
                                on:click=on_copy_png
                            >
                                "Copy PNG to Clipboard"
                            </button>
                            <div class="export-row-2">
                                <button
                                    class="btn btn-ghost"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("png", "rust-z-passport.png", "PNG Image", "png")
                                >
                                    "Save PNG"
                                </button>
                                <button
                                    class="btn btn-ghost"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("pdf", "rust-z-passport.pdf", "PDF Document", "pdf")
                                >
                                    "Save PDF"
                                </button>
                            </div>
                            <div class="export-row-2">
                                <button
                                    class="btn btn-ghost"
                                    on:click=on_copy_markdown
                                >
                                    "Copy Reddit Markdown"
                                </button>
                                <button
                                    class="btn btn-orange"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("json", "rust-z-passport.json", "Signed JSON Passport", "json")
                                >
                                    "Export Signed JSON"
                                </button>
                            </div>
                        </div>
                    </div>
                </div>

                // Right Live 1:1 SVG Preview Stage
                <div class="card passport-stage">
                    <div class="card-header-row">
                        <div class="stage-title-row">
                            <h2 class="card-title">"Live 1:1 Vector Preview"</h2>
                            <span class="chip chip-subtle metric-value">
                                {move || aspect.get().label()}
                            </span>
                        </div>
                        <button
                            class="btn btn-sm btn-ghost"
                            on:click=move |_| show_markdown.update(|v| *v = !*v)
                        >
                            {move || if show_markdown.get() { "Show SVG Card" } else { "Inspect Markdown" }}
                        </button>
                    </div>

                    {move || preview_err.get().map(|err| view! {
                        <div class="alert-banner alert-critical">
                            <strong>"Passport Render Error: "</strong>
                            <span>{err}</span>
                        </div>
                    })}

                    <Show
                        when=move || !show_markdown.get()
                        fallback=move || view! {
                            <pre class="markdown-preview metric-value">
                                {move || preview.get().map(|p| p.markdown).unwrap_or_else(|| "Generating Markdown…".into())}
                            </pre>
                        }
                    >
                        <div class=move || {
                            if aspect.get() == PassportAspect::Portrait {
                                "svg-preview-frame svg-portrait"
                            } else {
                                "svg-preview-frame svg-landscape"
                            }
                        }>
                            {move || {
                                if let Some(prev) = preview.get() {
                                    view! {
                                        <div class="svg-preview-inner" inner_html=prev.svg></div>
                                    }.into_any()
                                } else if rendering.get() {
                                    view! { <div class="empty-state">"Rendering vector passport card…"</div> }.into_any()
                                } else {
                                    view! { <div class="empty-state">"No passport preview available."</div> }.into_any()
                                }
                            }}
                        </div>
                    </Show>

                    // SHA-256 Verification Badge
                    {move || preview.get().map(|prev| {
                        let hash = prev.sha256_hex.clone();
                        let hash_copy = hash.clone();
                        view! {
                            <div class="sha-badge-bar">
                                <div class="sha-left">
                                    <span class="chip sev-optimal">"SHA-256 VERIFIED"</span>
                                    <code class="sha-hash metric-value">{hash}</code>
                                </div>
                                <button
                                    class="btn btn-sm btn-ghost"
                                    on:click=move |_| {
                                        let h = hash_copy.clone();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            if tauri_api::copy_text_to_clipboard(&h).await.is_ok() {
                                                state.push_toast("SHA-256 digest copied.", false);
                                            }
                                        });
                                    }
                                >
                                    "Copy Hash"
                                </button>
                            </div>
                        }
                    })}
                </div>
            </div>
        </div>
    }
}
