use crate::state::AppState;
use crate::tauri_api::{
    self, BuyerVerdict, PassportAspect, PassportOptions, PassportPreview, PassportTheme,
    PassportVerifyResult, format_mb_gb, score_color,
};
use leptos::prelude::*;

const MCP_CONFIG_JSON: &str = r#"{
  "mcpServers": {
    "rust-z": {
      "command": "rustz",
      "args": ["mcp"]
    }
  }
}"#;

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
    let render_gen = RwSignal::new(0u64);
    let busy_export = RwSignal::new(false);
    let show_markdown = RwSignal::new(false);

    // Cryptographic Passport Verifier state
    let verifying = RwSignal::new(false);
    let verify_file = RwSignal::new(Option::<String>::None);
    let verify_result = RwSignal::new(Option::<PassportVerifyResult>::None);
    let verify_err = RwSignal::new(Option::<String>::None);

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

        let seq = render_gen.get_untracked().wrapping_add(1);
        render_gen.set(seq);
        rendering.set(true);
        preview_err.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            let res = tauri_api::render_passport_svg(opts, cpu, disk).await;
            if render_gen.get_untracked() != seq {
                return;
            }
            match res {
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

    let on_verify_passport = move |_| {
        if verifying.get_untracked() {
            return;
        }
        verifying.set(true);
        verify_err.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(path) = tauri_api::pick_open_file("Rust-Z Passport", &["png", "json"]).await
            {
                verify_file.set(Some(path.clone()));
                match tauri_api::verify_passport_file(path).await {
                    Ok(res) => {
                        let toast_msg = if res.valid {
                            "Passport cryptographically verified."
                        } else {
                            "Passport verification failed: hash mismatch or invalid signature."
                        };
                        state.push_toast(toast_msg, !res.valid);
                        verify_result.set(Some(res));
                    }
                    Err(e) => {
                        verify_result.set(None);
                        verify_err.set(Some(e.clone()));
                        state.push_toast(format!("Verify error: {e}"), true);
                    }
                }
            }
            verifying.set(false);
        });
    };

    let on_copy_mcp = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::copy_text_to_clipboard(MCP_CONFIG_JSON).await {
                Ok(()) => state.push_toast("Copied 14-tool Rust-Z MCP JSON config.", false),
                Err(e) => state.push_toast(format!("Clipboard failed: {e}"), true),
            }
        });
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
                <div class="passport-left-col">
                    <div class="panel passport-controls">
                        <div class="panel-head">
                            <h2 class="panel-title">"Configuration"</h2>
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
                                    <button
                                        class="btn"
                                        disabled=move || busy_export.get()
                                        on:click=on_save_file("svg", "rustz-passport.svg", "SVG Image", "svg")
                                    >
                                        "Save SVG"
                                    </button>
                                    <button
                                        class="btn"
                                        disabled=move || busy_export.get()
                                        on:click=on_save_file("json", "rust-z-passport.json", "Signed JSON Passport", "json")
                                    >
                                        "Save JSON"
                                    </button>
                                </div>
                                <button class="btn" on:click=on_copy_markdown>
                                    "Copy Markdown"
                                </button>
                            </div>
                        </div>
                    </div>

                    // CLI & 14-Tool AI MCP Server quick-copy card
                    <div class="panel mcp-card">
                        <div class="panel-head">
                            <h3 class="panel-title">"CLI & AI MCP Server"</h3>
                            <span class="status-pill sev-info">"14 Tools"</span>
                        </div>
                        <p class="mcp-desc">
                            "Expose live hardware telemetry, benchmarks, and cryptographic passport verification to Claude Desktop, Cursor, or any MCP agent via "
                            <code class="mono">"rustz mcp"</code>
                            "."
                        </p>
                        <pre class="mcp-snippet mono">{MCP_CONFIG_JSON}</pre>
                        <button class="btn btn-sm" on:click=on_copy_mcp>
                            "Copy MCP JSON"
                        </button>
                    </div>
                </div>

                <div class="passport-right-col">
                    <div class="panel passport-stage">
                        <div class="panel-head">
                            <h2 class="panel-title">"Preview"</h2>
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

                    // Built-in Cryptographic Passport Verifier panel
                    <div class="panel verifier-card">
                        <div class="panel-head">
                            <div>
                                <h2 class="panel-title">"Cryptographic Passport Verifier"</h2>
                                <div class="faint" style="font-size: 12px; margin-top: 2px;">
                                    "Inspect embedded PNG metadata or signed JSON passports to detect tampering."
                                </div>
                            </div>
                            <button
                                class="btn btn-primary btn-sm"
                                disabled=move || verifying.get()
                                on:click=on_verify_passport
                            >
                                {move || if verifying.get() { "Verifying…" } else { "Verify Passport File (PNG / JSON)" }}
                            </button>
                        </div>

                        {move || verify_file.get().map(|path| view! {
                            <div class="verifier-file-path mono faint">
                                {format!("File: {path}")}
                            </div>
                        })}

                        {move || verify_err.get().map(|err| view! {
                            <div class="notice notice-err">
                                <span>{err}</span>
                            </div>
                        })}

                        {move || verify_result.get().map(|res| {
                            let is_valid = res.valid;
                            let banner_cls = if is_valid {
                                "verifier-banner valid"
                            } else {
                                "verifier-banner invalid"
                            };
                            let pill_cls = if is_valid {
                                "status-pill sev-optimal"
                            } else {
                                "status-pill sev-critical"
                            };
                            let badge_txt = if is_valid {
                                "VERIFIED AUTHENTIC"
                            } else {
                                "TAMPERED / INVALID"
                            };

                            view! {
                                <div class=banner_cls>
                                    <div class="verifier-banner-head">
                                        <span class=pill_cls>
                                            <span class="status-dot"></span>
                                            <span class="mono">{badge_txt}</span>
                                        </span>
                                        <span class="verifier-summary">{res.summary}</span>
                                    </div>
                                    <div class="verifier-hashes mono">
                                        <div class="verifier-hash-row">
                                            <span class="micro-label">"Expected SHA-256"</span>
                                            <span class="verifier-hash-val">
                                                {if res.expected_sha256.is_empty() { "—".to_string() } else { res.expected_sha256 }}
                                            </span>
                                        </div>
                                        <div class="verifier-hash-row">
                                            <span class="micro-label">"Computed SHA-256"</span>
                                            <span class="verifier-hash-val">
                                                {if res.computed_sha256.is_empty() { "—".to_string() } else { res.computed_sha256 }}
                                            </span>
                                        </div>
                                    </div>
                                </div>

                                {res.payload.map(|p| {
                                    let gpu_name = p
                                        .snapshot
                                        .gpus
                                        .first()
                                        .map(|g| g.name.clone())
                                        .unwrap_or_else(|| "None".to_string());
                                    let gpu_vram = p
                                        .snapshot
                                        .gpus
                                        .first()
                                        .map(|g| format!("{} {}", format_mb_gb(g.vram_total_mb), g.vram_type))
                                        .unwrap_or_default();
                                    let ram_label = format!(
                                        "{} {}",
                                        format_mb_gb(p.snapshot.memory.total_mb),
                                        p.snapshot.memory.mem_type
                                    );
                                    let ram_sub = if p.snapshot.memory.configured_mts > 0 {
                                        format!(
                                            "{} MT/s · {}",
                                            p.snapshot.memory.configured_mts,
                                            p.snapshot.memory.channel_label
                                        )
                                    } else {
                                        p.snapshot.memory.channel_label.clone()
                                    };
                                    let score = p.doctor.health.overall;
                                    let (verdict_lbl, verdict_cls) = match p.doctor.verdict {
                                        BuyerVerdict::Buy => ("BUY", "verdict-badge verdict-buy"),
                                        BuyerVerdict::Negotiate => ("NEGOTIATE", "verdict-badge verdict-negotiate"),
                                        BuyerVerdict::WalkAway => ("WALK AWAY", "verdict-badge verdict-walk"),
                                    };

                                    view! {
                                        <div class="verifier-payload-grid metrics-strip">
                                            <div class="metric-cell">
                                                <span class="micro-label">"CPU"</span>
                                                <span class="verifier-spec-val">{p.snapshot.cpu.brand}</span>
                                                <span class="metric-sub mono">
                                                    {format!("{}C / {}T", p.snapshot.cpu.physical_cores, p.snapshot.cpu.logical_threads)}
                                                </span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"GPU"</span>
                                                <span class="verifier-spec-val">{gpu_name}</span>
                                                <span class="metric-sub mono">{gpu_vram}</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"RAM"</span>
                                                <span class="verifier-spec-val">{ram_label}</span>
                                                <span class="metric-sub mono">{ram_sub}</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"Health Score"</span>
                                                <span class="metric-big mono" style=format!("color: {};", score_color(score))>
                                                    {format!("{score}/100")}
                                                </span>
                                                <span class="metric-sub">{p.doctor.verdict_summary}</span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"Buyer Verdict"</span>
                                                <div style="margin-top: 4px;">
                                                    <span class=verdict_cls>{verdict_lbl}</span>
                                                </div>
                                                <span class="metric-sub">
                                                    {format!("{}/{} checks passed", p.doctor.passed_checks, p.doctor.total_checks)}
                                                </span>
                                            </div>
                                            <div class="metric-cell">
                                                <span class="micro-label">"Timestamp"</span>
                                                <span class="verifier-spec-val mono">{p.generated_at_utc}</span>
                                                <span class="metric-sub mono">
                                                    {format!("v{} · {}", p.app_version, p.schema_version)}
                                                </span>
                                            </div>
                                        </div>
                                    }
                                })}
                            }
                        })}
                    </div>
                </div>
            </div>
        </div>
    }
}
