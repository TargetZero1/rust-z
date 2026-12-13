use crate::state::AppState;
use crate::tauri_api::{self, PassportAspect, PassportOptions, PassportPreview, PassportTheme};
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
                    if msg.is_empty() {
                        "Passport PNG copied.".into()
                    } else {
                        msg
                    },
                    false,
                ),
                Err(e) => state.push_toast(format!("Copy failed: {e}"), true),
            }
            busy_export.set(false);
        });
    };

    let on_save_file = move |format: &'static str,
                             default_name: &'static str,
                             filter: &'static str,
                             ext: &'static str| {
        move |_| {
            if busy_export.get_untracked() {
                return;
            }
            let opts = build_options_untracked();
            let (cpu, disk) = current_benches_untracked();
            busy_export.set(true);
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(path) = tauri_api::pick_save_file(default_name, filter, ext).await {
                    match tauri_api::export_passport(
                        opts,
                        format.into(),
                        Some(path.clone()),
                        cpu,
                        disk,
                    )
                    .await
                    {
                        Ok(_) => state.push_toast(format!("Saved {path}"), false),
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
                    Ok(()) => state.push_toast("Markdown copied.", false),
                    Err(e) => state.push_toast(format!("Clipboard failed: {e}"), true),
                }
            });
        }
    };

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"PC Passport"</h1>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-sm"
                        on:click=move |_| show_markdown.update(|v| *v = !*v)
                    >
                        {move || if show_markdown.get() { "Show Card" } else { "View Markdown" }}
                    </button>
                    <button
                        class="btn btn-primary btn-sm"
                        disabled=move || busy_export.get()
                        on:click=on_copy_png
                    >
                        "Copy PNG"
                    </button>
                </div>
            </div>

            <div class="passport-grid">
                <div class="panel passport-controls">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"01"</span>
                            "Configuration"
                        </h2>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Format"</label>
                        <div class="segmented">
                            <button
                                class=move || if aspect.get() == PassportAspect::Landscape { "seg-btn active" } else { "seg-btn" }
                                on:click=move |_| aspect.set(PassportAspect::Landscape)
                            >
                                "Landscape"
                            </button>
                            <button
                                class=move || if aspect.get() == PassportAspect::Portrait { "seg-btn active" } else { "seg-btn" }
                                on:click=move |_| aspect.set(PassportAspect::Portrait)
                            >
                                "Portrait"
                            </button>
                        </div>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Card Theme"</label>
                        <div class="theme-grid">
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
                                        <span>{th.label()}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                        </div>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Custom Title"</label>
                        <input
                            type="text"
                            class="text-input"
                            style="min-width: 0; width: 100%;"
                            placeholder="e.g. Legion Pro 5 — Verified"
                            prop:value=move || custom_title.get()
                            on:input=move |ev| custom_title.set(event_target_value(&ev))
                        />
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Options"</label>
                        <label class="check-row">
                            <input
                                type="checkbox"
                                prop:checked=move || hide_serials.get()
                                on:change=move |ev| hide_serials.set(event_target_checked(&ev))
                            />
                            <div>
                                <div>"Hide serials & hostname"</div>
                                <div class="check-desc">"Redacts serials before SHA-256 signing."</div>
                            </div>
                        </label>
                        <label class="check-row">
                            <input
                                type="checkbox"
                                prop:checked=move || include_benchmarks.get()
                                on:change=move |ev| include_benchmarks.set(event_target_checked(&ev))
                            />
                            <div>
                                <div>"Include pinned benchmarks"</div>
                                <div class="check-desc">
                                    {move || {
                                        let has_cpu = state.cpu_bench_result.get().is_some() && state.pin_cpu_bench.get();
                                        let has_disk = state.disk_bench_result.get().is_some() && state.pin_disk_bench.get();
                                        match (has_cpu, has_disk) {
                                            (true, true) => "CPU & Storage pinned",
                                            (true, false) => "CPU score pinned",
                                            (false, true) => "Storage score pinned",
                                            (false, false) => "Run a benchmark to pin scores",
                                        }
                                    }}
                                </div>
                            </div>
                        </label>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Export"</label>
                        <div class="export-stack">
                            <div class="export-row-2">
                                <button
                                    class="btn"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("png", "rust-z-passport.png", "PNG Image", "png")
                                >
                                    "Save PNG"
                                </button>
                                <button
                                    class="btn"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("pdf", "rust-z-passport.pdf", "PDF Document", "pdf")
                                >
                                    "Save PDF"
                                </button>
                            </div>
                            <div class="export-row-2">
                                <button class="btn" on:click=on_copy_markdown>
                                    "Copy Markdown"
                                </button>
                                <button
                                    class="btn"
                                    disabled=move || busy_export.get()
                                    on:click=on_save_file("json", "rust-z-passport.json", "Signed JSON Passport", "json")
                                >
                                    "Save JSON"
                                </button>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="panel passport-stage">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"02"</span>
                            "Live 1:1 Vector Preview"
                        </h2>
                    </div>

                    {move || preview_err.get().map(|err| view! {
                        <div class="notice notice-err">
                            <span>{err}</span>
                        </div>
                    })}

                    <Show
                        when=move || !show_markdown.get()
                        fallback=move || view! {
                            <pre class="markdown-preview mono">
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
                                    view! { <div class="empty-state">"Rendering preview…"</div> }.into_any()
                                } else {
                                    view! { <div class="empty-state">"Preview unavailable."</div> }.into_any()
                                }
                            }}
                        </div>
                    </Show>

                    {move || preview.get().map(|prev| {
                        let hash = prev.sha256_hex.clone();
                        let hash_copy = hash.clone();
                        view! {
                            <div class="sha-line">
                                <span class="sha-hash mono">{format!("SHA-256 · {hash}")}</span>
                                <button
                                    class="btn-link"
                                    on:click=move |_| {
                                        let h = hash_copy.clone();
                                        wasm_bindgen_futures::spawn_local(async move {
                                            if tauri_api::copy_text_to_clipboard(&h).await.is_ok() {
                                                state.push_toast("SHA-256 hash copied.", false);
                                            }
                                        });
                                    }
                                >
                                    "Copy hash"
                                </button>
                            </div>
                        }
                    })}
                </div>
            </div>
        </div>
    }
}
