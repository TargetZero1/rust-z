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

    let target_path = RwSignal::new("C:\\".to_string());
    let preset = RwSignal::new(DiskBenchPreset::Quick);
    let wear_estimate = RwSignal::new(Option::<DiskWearEstimate>::None);
    let disk_running = RwSignal::new(false);

    let cpu_running = RwSignal::new(false);
    let cpu_chart_metric = RwSignal::new(CpuChartMetric::MultiCore);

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
                    state.push_toast("Storage benchmark finished.", false);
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
            state.push_toast("Cancelling benchmark…", false);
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
                    state.push_toast("CPU benchmark finished.", false);
                }
                Err(e) => {
                    state.push_toast(format!("CPU benchmark failed: {e}"), true);
                }
            }
            cpu_running.set(false);
        });
    };

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Benchmarks"</h1>
                </div>
                <div class="segmented">
                    <button
                        class=move || if mode.get() == BenchMode::Storage { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Storage)
                    >
                        "Storage"
                    </button>
                    <button
                        class=move || if mode.get() == BenchMode::Cpu { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Cpu)
                    >
                        "CPU"
                    </button>
                </div>
            </div>

            // STORAGE BENCHMARK
            <Show when=move || mode.get() == BenchMode::Storage>
                <div class="panel">
                    <div class="panel-head">
                        <h2 class="panel-title">
                            <span class="panel-index mono">"01"</span>
                            "Storage Test Deck"
                        </h2>
                        <span class="mono faint" style="font-size: 11.5px;">
                            {move || match wear_estimate.get() {
                                Some(est) => format!("~{:.2} GB write footprint ({:.4}% of 600 TBW)", est.estimated_write_gb, est.pct_of_600tbw),
                                None => "Estimating write footprint…".into(),
                            }}
                        </span>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Target Drive"</label>
                        <div class="target-row">
                            <input
                                type="text"
                                class="text-input mono"
                                prop:value=move || target_path.get()
                                on:input=move |ev| target_path.set(event_target_value(&ev))
                            />
                            <button
                                class="btn"
                                disabled=move || disk_running.get()
                                on:click=move |_| {
                                    wasm_bindgen_futures::spawn_local(async move {
                                        if let Some(dir) = tauri_api::pick_folder().await {
                                            target_path.set(dir);
                                        }
                                    });
                                }
                            >
                                "Browse"
                            </button>
                            {move || state.snapshot.get().map(|snap| {
                                let letters: Vec<String> = snap.drives.iter()
                                    .flat_map(|d| d.drive_letters.iter().cloned())
                                    .collect();
                                letters.into_iter().map(|dl| {
                                    let path_val = if dl.ends_with('\\') { dl.clone() } else { format!("{dl}\\") };
                                    let path_chk = path_val.clone();
                                    view! {
                                        <button
                                            class=move || if target_path.get() == path_chk { "btn btn-sm btn-primary mono" } else { "btn btn-sm mono" }
                                            on:click=move |_| target_path.set(path_val.clone())
                                        >
                                            {dl}
                                        </button>
                                    }
                                }).collect_view()
                            })}
                        </div>
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Workload Preset"</label>
                        <div class="preset-row">
                            {[DiskBenchPreset::Quick, DiskBenchPreset::Standard, DiskBenchPreset::NvmePeak, DiskBenchPreset::RealWorld]
                                .into_iter()
                                .map(|p| {
                                    view! {
                                        <button
                                            class=move || if preset.get() == p { "preset-btn active" } else { "preset-btn" }
                                            disabled=move || disk_running.get()
                                            on:click=move |_| preset.set(p)
                                        >
                                            <span class="preset-name">{p.label()}</span>
                                            <span class="preset-sub">{p.subtitle()}</span>
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="bench-bar-row">
                        <span class="muted" style="font-size: 12px;">
                            "Unbuffered Win32 IOCP sequential & 4K random suite with thermal watchdog."
                        </span>
                        <div>
                            <Show
                                when=move || disk_running.get()
                                fallback=move || view! {
                                    <button class="btn btn-primary btn-lg" on:click=start_disk_bench>
                                        "Run Storage Benchmark"
                                    </button>
                                }
                            >
                                <button class="btn btn-danger btn-lg" on:click=abort_disk_bench>
                                    "Stop"
                                </button>
                            </Show>
                        </div>
                    </div>
                </div>

                <Show when=move || disk_running.get()>
                    <div class="running-note">
                        <div class="pulse-dot"></div>
                        <span>"Measuring unbuffered sequential & random 4K throughput and p99 latency…"</span>
                    </div>
                </Show>

                {move || state.disk_bench_result.get().map(|res| {
                    let max_mbs = res.rows.iter()
                        .fold(100.0f64, |acc, r| acc.max(r.read_mb_s).max(r.write_mb_s));
                    let md_res = res.clone();

                    view! {
                        <div class="panel">
                            <div class="panel-head">
                                <div>
                                    <h3 class="panel-title">
                                        <span class="panel-index mono">"02"</span>
                                        {res.drive_model.clone()}
                                    </h3>
                                    <div class="muted mono" style="font-size: 11.5px; margin-top: 3px;">
                                        {format!(
                                            "{} · {} · {:.2} GB written{}",
                                            res.target_path,
                                            res.preset.label(),
                                            res.total_written_gb,
                                            res.peak_temp_c.map(|t| format!(" · Peak {t:.0}°C")).unwrap_or_default()
                                        )}
                                    </div>
                                </div>
                                <div class="header-actions">
                                    <button
                                        class="btn btn-sm"
                                        on:click=move |_| {
                                            let md = disk_bench_to_markdown(&md_res);
                                            wasm_bindgen_futures::spawn_local(async move {
                                                match tauri_api::copy_text_to_clipboard(&md).await {
                                                    Ok(()) => state.push_toast("Copied Markdown table.", false),
                                                    Err(e) => state.push_toast(format!("Clipboard error: {e}"), true),
                                                }
                                            });
                                        }
                                    >
                                        "Copy Markdown"
                                    </button>
                                    <button
                                        class=move || if state.pin_disk_bench.get() { "btn btn-sm btn-primary" } else { "btn btn-sm" }
                                        on:click=move |_| state.pin_disk_bench.update(|v| *v = !*v)
                                    >
                                        {move || if state.pin_disk_bench.get() { "Pinned to Passport" } else { "Pin to Passport" }}
                                    </button>
                                </div>
                            </div>

                            <div class="bench-meter-list">
                                {res.rows.into_iter().map(|row| {
                                    let r_pct = ((row.read_mb_s / max_mbs) * 100.0).clamp(3.0, 100.0);
                                    let w_pct = ((row.write_mb_s / max_mbs) * 100.0).clamp(3.0, 100.0);
                                    view! {
                                        <div class="bench-meter-row">
                                            <div class="bench-meter-head">
                                                <span class="mono" style="font-weight: 600;">{row.label}</span>
                                                <span class="faint mono" style="font-size: 11.5px;">
                                                    {format!("{}KB · Q{}T{}", row.block_kb, row.queue_depth, row.threads)}
                                                </span>
                                            </div>
                                            <div class="rw-stack">
                                                <div class="rw-line">
                                                    <span class="rw-tag">"READ"</span>
                                                    <div class="bar-track bar-track-md">
                                                        <div class="bar-fill bar-fill-accent" style=format!("width: {r_pct:.1}%;")></div>
                                                    </div>
                                                    <span class="rw-num mono">{format!("{:.1} MB/s", row.read_mb_s)}</span>
                                                    <span class="rw-num rw-hide-sm mono muted">{format!("{} IOPS", format_iops(row.read_iops))}</span>
                                                    <span class="rw-num rw-hide-sm mono faint">{format!("p99 {:.0} µs", row.read_p99_us)}</span>
                                                </div>
                                                <div class="rw-line">
                                                    <span class="rw-tag">"WRITE"</span>
                                                    <div class="bar-track bar-track-md">
                                                        <div class="bar-fill" style=format!("width: {w_pct:.1}%;")></div>
                                                    </div>
                                                    <span class="rw-num mono">{format!("{:.1} MB/s", row.write_mb_s)}</span>
                                                    <span class="rw-num rw-hide-sm mono muted">{format!("{} IOPS", format_iops(row.write_iops))}</span>
                                                    <span class="rw-num rw-hide-sm mono faint">{format!("p99 {:.0} µs", row.write_p99_us)}</span>
                                                </div>
                                            </div>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }
                })}
            </Show>

            // CPU BENCHMARK
            <Show when=move || mode.get() == BenchMode::Cpu>
                <div class="panel">
                    <div class="bench-bar-row">
                        <div>
                            <h2 class="panel-title">
                                <span class="panel-index mono">"01"</span>
                                "Multi-Kernel CPU Benchmark"
                            </h2>
                            <p class="hero-subline">
                                "Deterministic Integer, Crypto, Matrix FP, and Cache kernels across 1T and all threads."
                            </p>
                        </div>
                        <button
                            class="btn btn-primary btn-lg"
                            disabled=move || cpu_running.get()
                            on:click=start_cpu_bench
                        >
                            {move || if cpu_running.get() { "Running…" } else { "Run CPU Benchmark" }}
                        </button>
                    </div>
                </div>

                <Show when=move || cpu_running.get()>
                    <div class="running-note">
                        <div class="pulse-dot"></div>
                        <span>"Measuring single-core and multi-core throughput…"</span>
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
                    entries.push((res.cpu_name.clone(), format!("{}T", res.threads_used), my_score, true));
                    entries.sort_by_key(|b| std::cmp::Reverse(b.2));
                    let max_score = entries.iter().map(|e| e.2).max().unwrap_or(1).max(1) as f64;

                    view! {
                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"02"</span>
                                    "Results"
                                </h3>
                                <button
                                    class=move || if state.pin_cpu_bench.get() { "btn btn-sm btn-primary" } else { "btn btn-sm" }
                                    on:click=move |_| state.pin_cpu_bench.update(|v| *v = !*v)
                                >
                                    {move || if state.pin_cpu_bench.get() { "Pinned to Passport" } else { "Pin to Passport" }}
                                </button>
                            </div>

                            <div class="metrics-strip">
                                <div class="metric-cell">
                                    <span class="micro-label">"Single-Core"</span>
                                    <span class="metric-big mono">{res.single_core_score}</span>
                                    <span class="metric-sub">"1 thread"</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Multi-Core"</span>
                                    <span class="metric-big mono accent-text">{res.multi_core_score}</span>
                                    <span class="metric-sub">{format!("{} threads", res.threads_used)}</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"MP Scaling"</span>
                                    <span class="metric-big mono">{format!("{:.2}×", res.mp_ratio)}</span>
                                    <span class="metric-sub mono">{format!("{:.1}s", res.elapsed_secs)}</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Sub-Kernels (1T)"</span>
                                    <span class="metric-sub mono" style="margin-top: 4px;">
                                        {format!("INT {} · CRY {}", res.integer_st, res.crypto_st)}
                                    </span>
                                    <span class="metric-sub mono">
                                        {format!("FMA {} · MEM {}", res.fp_matrix_st, res.cache_mem_st)}
                                    </span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">
                                    <span class="panel-index mono">"03"</span>
                                    "Reference Comparison"
                                </h3>
                                <div class="segmented seg-sm">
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

                            <div class="ref-list">
                                {entries.into_iter().map(|(name, cores, score, is_mine)| {
                                    let pct = ((score as f64 / max_score) * 100.0).clamp(4.0, 100.0);
                                    view! {
                                        <div class=if is_mine { "ref-row ref-row-mine" } else { "ref-row" }>
                                            <div class="ref-name">
                                                <span>{name}</span>
                                                <span class="faint mono" style="font-size: 11px;">{cores}</span>
                                            </div>
                                            <div class="bar-track bar-track-md">
                                                <div
                                                    class=if is_mine { "bar-fill bar-fill-accent" } else { "bar-fill" }
                                                    style=format!("width: {pct:.1}%; opacity: {};", if is_mine { "1" } else { "0.42" })
                                                ></div>
                                            </div>
                                            <span class="ref-score mono">{score}</span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }
                })}
            </Show>
        </div>
    }
}
