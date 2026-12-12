use crate::state::AppState;
use crate::tauri_api::{
    self, DiskBenchPreset, DiskWearEstimate, disk_bench_to_markdown, format_iops,
};
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BenchMode {
    Storage,
    Cpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CpuChartMetric {
    MultiCore,
    SingleCore,
}

#[component]
pub fn BenchmarksView(state: AppState) -> impl IntoView {
    let mode = RwSignal::new(BenchMode::Storage);

    // Storage bench state
    let target_path = RwSignal::new("C:\\".to_string());
    let preset = RwSignal::new(DiskBenchPreset::Quick);
    let wear_estimate = RwSignal::new(Option::<DiskWearEstimate>::None);
    let disk_running = RwSignal::new(false);

    // CPU bench state
    let cpu_running = RwSignal::new(false);
    let cpu_chart_metric = RwSignal::new(CpuChartMetric::MultiCore);

    // Initialize default drive letter from snapshot
    Effect::new(move |_| {
        if let Some(snap) = state.snapshot.get()
            && target_path.get_untracked() == "C:\\"
            && let Some(first_letter) = snap.drives.first().and_then(|d| d.drive_letters.first())
        {
            let normalized = if first_letter.ends_with('\\') {
                first_letter.clone()
            } else {
                format!("{first_letter}\\")
            };
            target_path.set(normalized);
        }
    });

    // Fetch pre-run TBW wear estimate whenever preset changes
    Effect::new(move |_| {
        let p = preset.get();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(est) = tauri_api::estimate_disk_wear(p).await {
                wear_estimate.set(Some(est));
            }
        });
    });

    let start_disk_bench = move |_| {
        if disk_running.get_untracked() {
            return;
        }
        let path = target_path.get_untracked();
        let p = preset.get_untracked();
        disk_running.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::run_disk_bench(path, p).await {
                Ok(res) => {
                    state.disk_bench_result.set(Some(res));
                    state.push_toast("Storage benchmark completed.", false);
                }
                Err(e) => {
                    state.push_toast(format!("Storage benchmark stopped: {e}"), true);
                }
            }
            disk_running.set(false);
        });
    };

    let abort_disk_bench = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::cancel_disk_bench().await;
            state.push_toast("Cancelling storage benchmark…", false);
        });
    };

    let start_cpu_bench = move |_| {
        if cpu_running.get_untracked() {
            return;
        }
        cpu_running.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::run_cpu_bench().await {
                Ok(res) => {
                    state.cpu_bench_result.set(Some(res));
                    state.push_toast("CPU multi-kernel benchmark completed.", false);
                }
                Err(e) => {
                    state.push_toast(format!("CPU benchmark failed: {e}"), true);
                }
            }
            cpu_running.set(false);
        });
    };

    view! {
        <div class="view-stack">
            <div class="view-header">
                <div>
                    <h1 class="view-title">"Precision Hardware Benchmarks"</h1>
                    <p class="view-subtitle">"Wear-transparent NVMe/SATA IOPS + p99 latency & deterministic pure-Rust CPU scoring"</p>
                </div>
                <div class="segmented-control">
                    <button
                        class=move || if mode.get() == BenchMode::Storage { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Storage)
                    >
                        "Storage Benchmark"
                    </button>
                    <button
                        class=move || if mode.get() == BenchMode::Cpu { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Cpu)
                    >
                        "CPU Benchmark"
                    </button>
                </div>
            </div>

            // STORAGE BENCHMARK MODE
            <Show when=move || mode.get() == BenchMode::Storage>
                <div class="view-stack">
                    <div class="card bench-control-card">
                        <div class="bench-controls-grid">
                            <div class="control-group">
                                <label class="stat-label">"TARGET DRIVE / FOLDER"</label>
                                <div class="target-row">
                                    <input
                                        type="text"
                                        class="text-input metric-value"
                                        prop:value=move || target_path.get()
                                        on:input=move |ev| target_path.set(event_target_value(&ev))
                                    />
                                    <button
                                        class="btn btn-ghost"
                                        disabled=move || disk_running.get()
                                        on:click=move |_| {
                                            wasm_bindgen_futures::spawn_local(async move {
                                                if let Some(dir) = tauri_api::pick_folder().await {
                                                    target_path.set(dir);
                                                }
                                            });
                                        }
                                    >
                                        "Browse…"
                                    </button>
                                </div>
                                {move || state.snapshot.get().map(|snap| {
                                    let letters: Vec<String> = snap.drives.iter()
                                        .flat_map(|d| d.drive_letters.iter().cloned())
                                        .collect();
                                    view! {
                                        <div class="quick-drives">
                                            {letters.into_iter().map(|dl| {
                                                let path_val = if dl.ends_with('\\') { dl.clone() } else { format!("{dl}\\") };
                                                let path_chk = path_val.clone();
                                                view! {
                                                    <button
                                                        class=move || if target_path.get() == path_chk { "chip chip-active clickable" } else { "chip chip-subtle clickable" }
                                                        on:click=move |_| target_path.set(path_val.clone())
                                                    >
                                                        {dl}
                                                    </button>
                                                }
                                            }).collect_view()}
                                        </div>
                                    }
                                })}
                            </div>

                            <div class="control-group">
                                <label class="stat-label">"WORKLOAD PRESET"</label>
                                <div class="preset-pills">
                                    {[DiskBenchPreset::Quick, DiskBenchPreset::Standard, DiskBenchPreset::NvmePeak, DiskBenchPreset::RealWorld]
                                        .into_iter()
                                        .map(|p| {
                                            view! {
                                                <button
                                                    class=move || if preset.get() == p { "preset-pill active" } else { "preset-pill" }
                                                    disabled=move || disk_running.get()
                                                    on:click=move |_| preset.set(p)
                                                >
                                                    <span class="preset-title">{p.label()}</span>
                                                    <span class="preset-sub">{p.subtitle()}</span>
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            </div>
                        </div>

                        <div class="bench-action-bar">
                            <div class="wear-estimate-badge">
                                <span class="stat-label">"PRE-RUN TBW WEAR ESTIMATE"</span>
                                {move || match wear_estimate.get() {
                                    Some(est) => view! {
                                        <div class="metric-value">
                                            <span class="orange">{format!("~{:.2} GB written", est.estimated_write_gb)}</span>
                                            <span class="muted">
                                                {format!(" ({:.4}% of 600 TBW · {} MiB × {} passes)", est.pct_of_600tbw, est.test_size_mib, est.passes)}
                                            </span>
                                        </div>
                                    }.into_any(),
                                    None => view! {
                                        <span class="muted metric-value">"Calculating write footprint…"</span>
                                    }.into_any(),
                                }}
                            </div>

                            <div class="bench-buttons">
                                <Show
                                    when=move || disk_running.get()
                                    fallback=move || view! {
                                        <button class="btn btn-orange btn-lg" on:click=start_disk_bench>
                                            "▶ Start Storage Benchmark"
                                        </button>
                                    }
                                >
                                    <button class="btn btn-crimson btn-lg" on:click=abort_disk_bench>
                                        "■ Abort Benchmark"
                                    </button>
                                </Show>
                            </div>
                        </div>
                    </div>

                    <Show when=move || disk_running.get()>
                        <div class="card running-banner">
                            <div class="pulse-dot"></div>
                            <div>
                                <strong>"Running unbuffered sequential & random I/O suite…"</strong>
                                <p class="muted">"Measuring MB/s throughput, IOPS, average & p99 tail latency in microseconds while monitoring drive thermals."</p>
                            </div>
                        </div>
                    </Show>

                    {move || state.disk_bench_result.get().map(|res| {
                        let max_mbs = res.rows.iter()
                            .fold(100.0f64, |acc, r| acc.max(r.read_mb_s).max(r.write_mb_s));
                        let md_res = res.clone();

                        view! {
                            <div class="card">
                                <div class="card-header-row">
                                    <div>
                                        <h2 class="card-title">{format!("Results · {}", res.drive_model)}</h2>
                                        <span class="muted small-label metric-value">
                                            {format!(
                                                "{} · {} ({} MiB × {}) · {:.2} GB written",
                                                res.target_path,
                                                res.preset.label(),
                                                res.test_size_mib,
                                                res.passes,
                                                res.total_written_gb
                                            )}
                                        </span>
                                    </div>
                                    <div class="header-actions">
                                        {res.peak_temp_c.map(|t| view! {
                                            <span class=if res.thermal_warning { "chip sev-critical metric-value" } else { "chip chip-subtle metric-value" }>
                                                {format!("Peak SSD {t:.0}°C")}
                                            </span>
                                        })}
                                        <button
                                            class="btn btn-sm btn-ghost"
                                            on:click=move |_| {
                                                let md = disk_bench_to_markdown(&md_res);
                                                wasm_bindgen_futures::spawn_local(async move {
                                                    match tauri_api::copy_text_to_clipboard(&md).await {
                                                        Ok(()) => state.push_toast("Storage benchmark Markdown copied!", false),
                                                        Err(e) => state.push_toast(format!("Clipboard error: {e}"), true),
                                                    }
                                                });
                                            }
                                        >
                                            "Copy Markdown"
                                        </button>
                                        <button
                                            class=move || if state.pin_disk_bench.get() { "btn btn-sm btn-primary" } else { "btn btn-sm btn-ghost" }
                                            on:click=move |_| state.pin_disk_bench.update(|v| *v = !*v)
                                        >
                                            {move || if state.pin_disk_bench.get() { "✓ Pinned to Passport" } else { "Pin to Passport" }}
                                        </button>
                                    </div>
                                </div>

                                <div class="disk-meters-grid">
                                    {res.rows.into_iter().map(|row| {
                                        let r_pct = ((row.read_mb_s / max_mbs) * 100.0).clamp(4.0, 100.0);
                                        let w_pct = ((row.write_mb_s / max_mbs) * 100.0).clamp(4.0, 100.0);
                                        view! {
                                            <div class="disk-meter-row">
                                                <div class="disk-meter-head">
                                                    <div>
                                                        <span class="disk-row-label metric-value">{row.label}</span>
                                                        <span class="muted small-label">{format!(" — {}", row.description)}</span>
                                                    </div>
                                                    <span class="chip chip-subtle metric-value">
                                                        {format!("{}KB · Q{}T{}", row.block_kb, row.queue_depth, row.threads)}
                                                    </span>
                                                </div>

                                                <div class="rw-bars">
                                                    <div class="rw-line">
                                                        <span class="rw-tag cyan">"READ"</span>
                                                        <div class="rw-track">
                                                            <div class="rw-fill rw-fill-read" style=format!("width: {r_pct:.1}%;")></div>
                                                        </div>
                                                        <span class="rw-mbs metric-value cyan">{format!("{:.1} MB/s", row.read_mb_s)}</span>
                                                        <span class="rw-meta metric-value muted">{format!("{} IOPS", format_iops(row.read_iops))}</span>
                                                        <span class="rw-lat metric-value muted">{format!("{:.0} / {:.0} µs", row.read_avg_us, row.read_p99_us)}</span>
                                                    </div>
                                                    <div class="rw-line">
                                                        <span class="rw-tag orange">"WRITE"</span>
                                                        <div class="rw-track">
                                                            <div class="rw-fill rw-fill-write" style=format!("width: {w_pct:.1}%;")></div>
                                                        </div>
                                                        <span class="rw-mbs metric-value orange">{format!("{:.1} MB/s", row.write_mb_s)}</span>
                                                        <span class="rw-meta metric-value muted">{format!("{} IOPS", format_iops(row.write_iops))}</span>
                                                        <span class="rw-lat metric-value muted">{format!("{:.0} / {:.0} µs", row.write_avg_us, row.write_p99_us)}</span>
                                                    </div>
                                                </div>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    })}
                </div>
            </Show>

            // CPU BENCHMARK MODE
            <Show when=move || mode.get() == BenchMode::Cpu>
                <div class="view-stack">
                    <div class="card bench-control-card">
                        <div class="bench-action-bar">
                            <div>
                                <h2 class="card-title">"Deterministic Pure-Rust Multi-Kernel CPU Benchmark"</h2>
                                <p class="muted">
                                    "Runs 4 compute kernels (Integer, AES/SHA Crypto, FP Matrix, Cache/Memory) across Single-Core and All-Core Rayon threads."
                                </p>
                            </div>
                            <div class="bench-buttons">
                                <button
                                    class="btn btn-primary btn-lg"
                                    disabled=move || cpu_running.get()
                                    on:click=start_cpu_bench
                                >
                                    {move || if cpu_running.get() { "Running CPU Suite…" } else { "▶ Run CPU Benchmark" }}
                                </button>
                            </div>
                        </div>
                    </div>

                    <Show when=move || cpu_running.get()>
                        <div class="card running-banner">
                            <div class="pulse-dot"></div>
                            <div>
                                <strong>"Executing single-thread & all-core saturation kernels…"</strong>
                                <p class="muted">"Please leave the system idle for accurate reproducible scores."</p>
                            </div>
                        </div>
                    </Show>

                    {move || state.cpu_bench_result.get().map(|res| {
                        let metric = cpu_chart_metric.get();
                        let mut entries: Vec<(String, String, u32, bool)> = res.references.iter().map(|r| {
                            let val = match metric {
                                CpuChartMetric::MultiCore => r.multi_core,
                                CpuChartMetric::SingleCore => r.single_core,
                            };
                            (r.name.clone(), r.cores_label.clone(), val, false)
                        }).collect();
                        let my_score = match metric {
                            CpuChartMetric::MultiCore => res.multi_core_score,
                            CpuChartMetric::SingleCore => res.single_core_score,
                        };
                        entries.push((
                            format!("Your Rig — {}", res.cpu_name),
                            format!("{}T", res.threads_used),
                            my_score,
                            true,
                        ));
                        entries.sort_by_key(|b| std::cmp::Reverse(b.2));
                        let max_score = entries.iter().map(|e| e.2).max().unwrap_or(1).max(1) as f64;

                        view! {
                            <div class="bento-3">
                                <div class="card score-hero-card">
                                    <span class="stat-label">"SINGLE-CORE SCORE"</span>
                                    <span class="score-mega metric-value cyan">{res.single_core_score}</span>
                                    <span class="muted small-label">"1 Thread · Latency & Gaming"</span>
                                </div>
                                <div class="card score-hero-card">
                                    <span class="stat-label">"MULTI-CORE SCORE"</span>
                                    <span class="score-mega metric-value orange">{res.multi_core_score}</span>
                                    <span class="muted small-label">{format!("{} Threads · Rendering & Compile", res.threads_used)}</span>
                                </div>
                                <div class="card score-hero-card">
                                    <span class="stat-label">"MP SCALING RATIO"</span>
                                    <span class="score-mega metric-value emerald">{format!("{:.2}×", res.mp_ratio)}</span>
                                    <span class="muted small-label metric-value">
                                        {format!(
                                            "Elapsed {:.1}s{}",
                                            res.elapsed_secs,
                                            res.peak_temp_c.map(|t| format!(" · Peak {t:.0}°C")).unwrap_or_default()
                                        )}
                                    </span>
                                </div>
                            </div>

                            <div class="card">
                                <div class="card-header-row">
                                    <h2 class="card-title">"Sub-Kernel Breakdown (Single-Thread)"</h2>
                                    <button
                                        class=move || if state.pin_cpu_bench.get() { "btn btn-sm btn-primary" } else { "btn btn-sm btn-ghost" }
                                        on:click=move |_| state.pin_cpu_bench.update(|v| *v = !*v)
                                    >
                                        {move || if state.pin_cpu_bench.get() { "✓ Pinned to Passport" } else { "Pin to Passport" }}
                                    </button>
                                </div>
                                <div class="bento-4">
                                    <div class="vital-tile">
                                        <span class="stat-label">"INTEGER ALU"</span>
                                        <span class="metric-value cyan vital-val">{res.integer_st}</span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"CRYPTO (AES/SHA)"</span>
                                        <span class="metric-value cyan vital-val">{res.crypto_st}</span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"FP MATRIX"</span>
                                        <span class="metric-value orange vital-val">{res.fp_matrix_st}</span>
                                    </div>
                                    <div class="vital-tile">
                                        <span class="stat-label">"CACHE & MEMORY"</span>
                                        <span class="metric-value emerald vital-val">{res.cache_mem_st}</span>
                                    </div>
                                </div>
                            </div>

                            <div class="card">
                                <div class="card-header-row">
                                    <h2 class="card-title">"Reference CPU Ranking"</h2>
                                    <div class="segmented-control seg-sm">
                                        <button
                                            class=move || if cpu_chart_metric.get() == CpuChartMetric::MultiCore { "seg-btn active" } else { "seg-btn" }
                                            on:click=move |_| cpu_chart_metric.set(CpuChartMetric::MultiCore)
                                        >
                                            "Multi-Core"
                                        </button>
                                        <button
                                            class=move || if cpu_chart_metric.get() == CpuChartMetric::SingleCore { "seg-btn active" } else { "seg-btn" }
                                            on:click=move |_| cpu_chart_metric.set(CpuChartMetric::SingleCore)
                                        >
                                            "Single-Core"
                                        </button>
                                    </div>
                                </div>

                                <div class="ref-chart">
                                    {entries.into_iter().map(|(name, cores, score, is_mine)| {
                                        let pct = ((score as f64 / max_score) * 100.0).clamp(4.0, 100.0);
                                        view! {
                                            <div class=if is_mine { "ref-row ref-row-mine" } else { "ref-row" }>
                                                <div class="ref-name">
                                                    <span>{name}</span>
                                                    <span class="muted metric-value">{cores}</span>
                                                </div>
                                                <div class="ref-track">
                                                    <div
                                                        class=if is_mine { "ref-fill ref-fill-mine" } else { "ref-fill" }
                                                        style=format!("width: {pct:.1}%;")
                                                    ></div>
                                                </div>
                                                <span class="ref-score metric-value">{score}</span>
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    })}
                </div>
            </Show>
        </div>
    }
}
