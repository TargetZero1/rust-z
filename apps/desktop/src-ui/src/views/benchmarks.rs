use crate::components::gpu_burn::GpuStressCanvas;
use crate::components::oscilloscope::{OscilloscopeCanvas, TraceSeries};
use crate::state::{AppState, BenchHistoryEntry};
use crate::tauri_api::{
    self, BenchProgress, DiskBenchPreset, DiskWearEstimate, StressStatus, disk_bench_to_markdown,
    format_iops,
};
use leptos::prelude::*;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BenchMode {
    Storage,
    Cpu,
    Memory,
    Stress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CpuChartMetric {
    MultiCore,
    SingleCore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StressMode {
    CpuBurn,
    RamStability,
    Combined,
    GpuBurn,
}

impl StressMode {
    const ALL: [Self; 4] = [
        Self::CpuBurn,
        Self::RamStability,
        Self::Combined,
        Self::GpuBurn,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::CpuBurn => "CPU Burn",
            Self::RamStability => "RAM Stability",
            Self::Combined => "Combined CPU+RAM",
            Self::GpuBurn => "GPU Shader Burn",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::CpuBurn => "All-core FMA/INT thermal & VRM load",
            Self::RamStability => "Moving-inversions bit-flip memory check",
            Self::Combined => "Simultaneous CPU + IMC full-rig torture",
            Self::GpuBurn => "WebGL2 raymarched FBM plasma + PCIe wake",
        }
    }

    fn backend_key(self) -> Option<&'static str> {
        match self {
            Self::CpuBurn => Some("cpu_burn"),
            Self::RamStability => Some("ram_stability"),
            Self::Combined => Some("combined"),
            Self::GpuBurn => None,
        }
    }

    fn from_backend_key(key: &str) -> Option<Self> {
        match key {
            "cpu_burn" => Some(Self::CpuBurn),
            "ram_stability" => Some(Self::RamStability),
            "combined" => Some(Self::Combined),
            _ => None,
        }
    }

    fn uses_ram_size(self) -> bool {
        matches!(self, Self::RamStability | Self::Combined)
    }
}

fn format_mm_ss(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins:02}:{rem:02}")
}

fn format_iterations(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[component]
pub fn BenchmarksView(state: AppState) -> impl IntoView {
    let mode = RwSignal::new(BenchMode::Storage);

    // Storage bench state
    let target_path = RwSignal::new("C:\\".to_string());
    let preset = RwSignal::new(DiskBenchPreset::Quick);
    let wear_estimate = RwSignal::new(Option::<DiskWearEstimate>::None);
    let disk_running = state.disk_running;

    // CPU bench state
    let cpu_running = state.cpu_running;
    let cpu_chart_metric = RwSignal::new(CpuChartMetric::MultiCore);

    // Memory bench state
    let mem_block_mb = RwSignal::new(256usize);
    let mem_running = state.mem_running;

    // Live shared benchmark progress state
    let bench_progress = RwSignal::new(BenchProgress::default());

    // Stability stress state
    let stress_mode = RwSignal::new(StressMode::CpuBurn);
    let stress_ram_mb = RwSignal::new(512usize);
    let stress_status = RwSignal::new(StressStatus::default());
    let stress_busy = RwSignal::new(false);

    // GPU WebGL2 shader burn state
    let gpu_burn_active = RwSignal::new(false);
    let gpu_intensity = RwSignal::new(2u32);
    let gpu_fps = RwSignal::new(0.0f32);
    let gpu_elapsed_secs = RwSignal::new(0.0f64);

    // Default drive letter from snapshot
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

    // Live storage wear estimate when preset changes
    Effect::new(move |_| {
        let p = preset.get();
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(est) = tauri_api::estimate_disk_wear(p).await {
                wear_estimate.set(Some(est));
            }
        });
    });

    // Poll backend stress status immediately on mount so an ongoing stress test
    // survives tab switches (e.g. user visits Sensors Matrix and returns here).
    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(st) = tauri_api::get_stress_status().await {
                if st.running
                    && let Some(m) = StressMode::from_backend_key(&st.mode)
                {
                    stress_mode.set(m);
                    if !disk_running.get_untracked()
                        && !cpu_running.get_untracked()
                        && !mem_running.get_untracked()
                    {
                        mode.set(BenchMode::Stress);
                    }
                }
                stress_status.set(st);
            }
        });
    });

    // Poll benchmark progress every 250ms while ANY benchmark is running
    Effect::new(move |_| {
        let any_running = disk_running.get() || cpu_running.get() || mem_running.get();
        if !any_running {
            bench_progress.set(BenchProgress::default());
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(prog) = tauri_api::get_bench_progress().await {
                bench_progress.set(prog);
            }
        });
        if let Ok(handle) = set_interval_with_handle(
            move || {
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(prog) = tauri_api::get_bench_progress().await {
                        bench_progress.set(prog);
                    }
                });
            },
            Duration::from_millis(250),
        ) {
            on_cleanup(move || handle.clear());
        }
    });

    // Poll CPU/RAM/Combined stress status every 500ms while backend stress is active.
    // Deliberately does NOT stop backend stress on unmount so users can inspect Sensors Matrix live.
    Effect::new(move |_| {
        let running = stress_status.with(|s| s.running);
        if !running {
            return;
        }
        if let Ok(handle) = set_interval_with_handle(
            move || {
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(st) = tauri_api::get_stress_status().await {
                        stress_status.set(st);
                    }
                });
            },
            Duration::from_millis(500),
        ) {
            on_cleanup(move || handle.clear());
        }
    });

    // Elapsed timer for GPU shader burn
    Effect::new(move |_| {
        if !gpu_burn_active.get() {
            return;
        }
        if let Ok(handle) = set_interval_with_handle(
            move || {
                gpu_elapsed_secs.update(|s| *s += 0.5);
            },
            Duration::from_millis(500),
        ) {
            on_cleanup(move || handle.clear());
        }
    });

    // Oscilloscope traces for Stress Lab
    let stress_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = vec![
            TraceSeries {
                label: "CPU Load".into(),
                unit: "%".into(),
                color: "#e8652c".into(),
                values: h.cpu_load.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            },
            TraceSeries {
                label: "CPU Clock".into(),
                unit: "GHz".into(),
                color: "#6fa8dc".into(),
                values: h.cpu_clock_ghz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            },
        ];
        if !h.gpu_temp.is_empty() {
            list.push(TraceSeries {
                label: "GPU Temp".into(),
                unit: "°C".into(),
                color: "#f59e0b".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "GPU Power".into(),
                unit: "W".into(),
                color: "#a855f7".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        list
    });

    let gpu_burn_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut list = Vec::new();
        if !h.gpu_temp.is_empty() {
            list.push(TraceSeries {
                label: "GPU Temp".into(),
                unit: "°C".into(),
                color: "#e8652c".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_power_w.is_empty() {
            list.push(TraceSeries {
                label: "GPU Power".into(),
                unit: "W".into(),
                color: "#a855f7".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.gpu_clock_mhz.is_empty() {
            list.push(TraceSeries {
                label: "GPU Clock".into(),
                unit: "MHz".into(),
                color: "#6fa8dc".into(),
                values: h.gpu_clock_mhz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        list.push(TraceSeries {
            label: "CPU Load".into(),
            unit: "%".into(),
            color: "#3ec47c".into(),
            values: h.cpu_load.iter().copied().collect(),
            fixed_min: Some(0.0),
            fixed_max: Some(100.0),
        });
        list
    });

    // Actions: Storage Benchmark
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
                    let primary = res
                        .rows
                        .first()
                        .map(|r| format!("R {:.0} / W {:.0} MB/s", r.read_mb_s, r.write_mb_s))
                        .unwrap_or_else(|| "Completed".to_string());
                    let secondary = res
                        .rows
                        .last()
                        .map(|r| {
                            format!(
                                "4K {} IOPS · p99 {:.0} µs",
                                format_iops(r.read_iops),
                                r.read_p99_us
                            )
                        })
                        .unwrap_or_else(|| format!("{:.2} GB written", res.total_written_gb));
                    state.record_bench_history(BenchHistoryEntry {
                        kind: "Storage".to_string(),
                        label: format!("{} · {}", res.target_path, res.preset.label()),
                        primary_metric: primary,
                        secondary_metric: secondary,
                    });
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
            state.push_toast("Cancelling storage benchmark…", false);
        });
    };

    // Actions: CPU Benchmark
    let start_cpu_bench = move |_| {
        if cpu_running.get_untracked() {
            return;
        }
        cpu_running.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::run_cpu_bench().await {
                Ok(res) => {
                    state.record_bench_history(BenchHistoryEntry {
                        kind: "CPU".to_string(),
                        label: format!("{} ({}T)", res.cpu_name, res.threads_used),
                        primary_metric: format!("MC {} pts", res.multi_core_score),
                        secondary_metric: format!(
                            "SC {} · {:.2}× ({:.1}s)",
                            res.single_core_score, res.mp_ratio, res.elapsed_secs
                        ),
                    });
                    state.cpu_bench_result.set(Some(res));
                    state.push_toast("CPU benchmark finished.", false);
                }
                Err(e) => {
                    state.push_toast(format!("CPU benchmark stopped: {e}"), true);
                }
            }
            cpu_running.set(false);
        });
    };

    let abort_cpu_bench = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::cancel_cpu_bench().await;
            state.push_toast("Cancelling CPU benchmark…", false);
        });
    };

    // Actions: Memory Benchmark
    let start_mem_bench = move |_| {
        if mem_running.get_untracked() {
            return;
        }
        let block = mem_block_mb.get_untracked();
        mem_running.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::run_mem_bench(Some(block)).await {
                Ok(res) => {
                    state.record_bench_history(BenchHistoryEntry {
                        kind: "Memory".to_string(),
                        label: format!("{} MiB · {}T", res.block_mb, res.threads_used),
                        primary_metric: format!(
                            "R {:.1} / W {:.1} GB/s",
                            res.read_gb_s, res.write_gb_s
                        ),
                        secondary_metric: format!(
                            "{:.1} ns · {} errs",
                            res.latency_ns, res.integrity_errors
                        ),
                    });
                    state.mem_bench_result.set(Some(res));
                    state.push_toast("Memory benchmark finished.", false);
                }
                Err(e) => {
                    state.push_toast(format!("Memory benchmark stopped: {e}"), true);
                }
            }
            mem_running.set(false);
        });
    };

    let abort_mem_bench = move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::cancel_mem_bench().await;
            state.push_toast("Cancelling memory benchmark…", false);
        });
    };

    // Unified cancel for the live progress bar
    let cancel_active_bench = move |_| {
        if disk_running.get_untracked() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tauri_api::cancel_disk_bench().await;
                state.push_toast("Cancelling storage benchmark…", false);
            });
        } else if cpu_running.get_untracked() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tauri_api::cancel_cpu_bench().await;
                state.push_toast("Cancelling CPU benchmark…", false);
            });
        } else if mem_running.get_untracked() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tauri_api::cancel_mem_bench().await;
                state.push_toast("Cancelling memory benchmark…", false);
            });
        }
    };

    // Actions: Stability Stress Lab
    let start_backend_stress = move |_| {
        if stress_busy.get_untracked() {
            return;
        }
        let selected = stress_mode.get_untracked();
        let Some(key) = selected.backend_key() else {
            return;
        };
        let ram_opt = selected
            .uses_ram_size()
            .then(|| stress_ram_mb.get_untracked());
        stress_busy.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::start_stress(key, ram_opt).await {
                Ok(st) => {
                    stress_status.set(st);
                    state.push_toast(format!("{} stress test started.", selected.label()), false);
                }
                Err(e) => {
                    state.push_toast(format!("Failed to start stress test: {e}"), true);
                }
            }
            stress_busy.set(false);
        });
    };

    let stop_backend_stress = move |_| {
        if stress_busy.get_untracked() {
            return;
        }
        stress_busy.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::stop_stress().await {
                Ok(st) => {
                    stress_status.set(st);
                    state.push_toast("Stress test stopped.", false);
                }
                Err(e) => {
                    state.push_toast(format!("Stop stress error: {e}"), true);
                }
            }
            stress_busy.set(false);
        });
    };

    let toggle_gpu_burn = move |_| {
        let next = !gpu_burn_active.get_untracked();
        if next {
            gpu_elapsed_secs.set(0.0);
        }
        gpu_burn_active.set(next);
    };

    let any_bench_running =
        Signal::derive(move || disk_running.get() || cpu_running.get() || mem_running.get());

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Bench & Stress Lab"</h1>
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
                    <button
                        class=move || if mode.get() == BenchMode::Memory { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Memory)
                    >
                        "Memory"
                    </button>
                    <button
                        class=move || if mode.get() == BenchMode::Stress { "seg-btn active" } else { "seg-btn" }
                        on:click=move |_| mode.set(BenchMode::Stress)
                    >
                        <span class="seg-btn-inner">
                            "Stability Stress"
                            <Show when=move || stress_status.with(|s| s.running) || gpu_burn_active.get()>
                                <span class="pulse-dot stress-nav-dot"></span>
                            </Show>
                        </span>
                    </button>
                </div>
            </div>

            // LIVE BENCHMARK PROGRESS BAR (shared across Storage, CPU, Memory)
            <Show when=move || any_bench_running.get()>
                <div class="bench-progress-box">
                    <div class="bench-progress-head">
                        <div class="bench-progress-info">
                            <div class="pulse-dot"></div>
                            <span class="tag mono">
                                {move || {
                                    let p = bench_progress.get();
                                    if !p.kind.is_empty() {
                                        p.kind
                                    } else if disk_running.get() {
                                        "Storage".to_string()
                                    } else if cpu_running.get() {
                                        "CPU".to_string()
                                    } else {
                                        "Memory".to_string()
                                    }
                                }}
                            </span>
                            <span class="bench-progress-stage">
                                {move || {
                                    let p = bench_progress.get();
                                    if !p.stage.is_empty() {
                                        p.stage
                                    } else if disk_running.get() {
                                        "Measuring unbuffered sequential & random 4K throughput…".to_string()
                                    } else if cpu_running.get() {
                                        "Measuring single-core and multi-core throughput…".to_string()
                                    } else {
                                        "Measuring DRAM bandwidth, latency & bit integrity…".to_string()
                                    }
                                }}
                            </span>
                        </div>
                        <div class="bench-progress-actions">
                            <span class="mono bench-progress-pct">
                                {move || {
                                    let pct = (bench_progress.get().pct * 100.0).clamp(0.0, 100.0);
                                    format!("{pct:.0}%")
                                }}
                            </span>
                            <button
                                class="btn btn-danger btn-sm"
                                on:click=cancel_active_bench
                            >
                                "Stop"
                            </button>
                        </div>
                    </div>
                    <div class="bench-progress-track">
                        <div
                            class="bench-progress-fill"
                            style=move || {
                                let pct = (bench_progress.get().pct * 100.0).clamp(2.0, 100.0);
                                format!("width: {pct:.1}%;")
                            }
                        ></div>
                    </div>
                </div>
            </Show>

            // =================================================================
            // TAB 1 — STORAGE BENCHMARK (CrystalDiskMark parity)
            // =================================================================
            <Show when=move || mode.get() == BenchMode::Storage>
                <div class="panel">
                    <div class="panel-head">
                        <h2 class="panel-title">"Storage Benchmark"</h2>
                        <span class="mono faint" style="font-size: 11.5px;">
                            {move || match wear_estimate.get() {
                                Some(est) => format!("~{:.2} GB write ({:.4}% of 600 TBW)", est.estimated_write_gb, est.pct_of_600tbw),
                                None => String::new(),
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

                    <div class="bench-bar-row" style="justify-content: flex-end;">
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

                {move || state.disk_bench_result.get().map(|res| {
                    let max_mbs = res.rows.iter()
                        .fold(100.0f64, |acc, r| acc.max(r.read_mb_s).max(r.write_mb_s));
                    let md_res = res.clone();
                    let temp_summary = match (res.start_temp_c, res.peak_temp_c) {
                        (Some(start), Some(peak)) => format!(" · Temp {start:.0}°C → {peak:.0}°C"),
                        (None, Some(peak)) => format!(" · Peak {peak:.0}°C"),
                        (Some(start), None) => format!(" · Start {start:.0}°C"),
                        (None, None) => String::new(),
                    };

                    view! {
                        <div class="panel">
                            <div class="panel-head">
                                <div>
                                    <div class="bench-result-title-row">
                                        <h3 class="panel-title">{res.drive_model.clone()}</h3>
                                        {res.thermal_warning.then(|| view! {
                                            <span class="status-pill sev-caution">
                                                <span class="status-dot"></span>
                                                <span>"Thermal Throttling Risk"</span>
                                            </span>
                                        })}
                                    </div>
                                    <div class="muted mono" style="font-size: 11.5px; margin-top: 3px;">
                                        {format!(
                                            "{} · {} · {:.2} GB written{}",
                                            res.target_path,
                                            res.preset.label(),
                                            res.total_written_gb,
                                            temp_summary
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
                                                    <span class="rw-num rw-hide-sm mono faint">{format!("avg {:.0} / p99 {:.0} µs", row.read_avg_us, row.read_p99_us)}</span>
                                                </div>
                                                <div class="rw-line">
                                                    <span class="rw-tag">"WRITE"</span>
                                                    <div class="bar-track bar-track-md">
                                                        <div class="bar-fill" style=format!("width: {w_pct:.1}%;")></div>
                                                    </div>
                                                    <span class="rw-num mono">{format!("{:.1} MB/s", row.write_mb_s)}</span>
                                                    <span class="rw-num rw-hide-sm mono muted">{format!("{} IOPS", format_iops(row.write_iops))}</span>
                                                    <span class="rw-num rw-hide-sm mono faint">{format!("avg {:.0} / p99 {:.0} µs", row.write_avg_us, row.write_p99_us)}</span>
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

            // =================================================================
            // TAB 2 — CPU BENCHMARK (Cinebench parity)
            // =================================================================
            <Show when=move || mode.get() == BenchMode::Cpu>
                <div class="panel">
                    <div class="bench-bar-row">
                        <div>
                            <h2 class="panel-title">"CPU Benchmark"</h2>
                            <p class="hero-subline">"4-kernel Single-Core & Multi-Core throughput (INT, Crypto, FP Matrix, Cache/Mem)"</p>
                        </div>
                        <div>
                            <Show
                                when=move || cpu_running.get()
                                fallback=move || view! {
                                    <button class="btn btn-primary btn-lg" on:click=start_cpu_bench>
                                        "Run CPU Benchmark"
                                    </button>
                                }
                            >
                                <button class="btn btn-danger btn-lg" on:click=abort_cpu_bench>
                                    "Stop"
                                </button>
                            </Show>
                        </div>
                    </div>
                </div>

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
                                <div>
                                    <h3 class="panel-title">"Results"</h3>
                                    {res.peak_temp_c.map(|t| view! {
                                        <span class="faint mono" style="font-size: 11.5px;">
                                            {format!("Peak Temp {t:.0}°C")}
                                        </span>
                                    })}
                                </div>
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
                                <h3 class="panel-title">"Reference Comparison"</h3>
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

            // =================================================================
            // TAB 3 — MEMORY BENCHMARK (AIDA64 Bandwidth & Latency parity)
            // =================================================================
            <Show when=move || mode.get() == BenchMode::Memory>
                <div class="panel">
                    <div class="panel-head">
                        <div>
                            <h2 class="panel-title">"Memory Bandwidth & Latency"</h2>
                            <p class="hero-subline">"Multi-threaded streaming Read/Write/Copy throughput, pointer-chase latency, and XMP/EXPO bit-flip verification."</p>
                        </div>
                    </div>

                    <div class="bench-bar-row">
                        <div class="field-group">
                            <label class="field-label">"Working Block Size"</label>
                            <div class="pill-group">
                                {[128usize, 256, 512].into_iter().map(|sz| {
                                    view! {
                                        <button
                                            class=move || if mem_block_mb.get() == sz { "btn btn-sm btn-primary mono" } else { "btn btn-sm mono" }
                                            disabled=move || mem_running.get()
                                            on:click=move |_| mem_block_mb.set(sz)
                                        >
                                            {format!("{sz} MiB")}
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>

                        <div>
                            <Show
                                when=move || mem_running.get()
                                fallback=move || view! {
                                    <button class="btn btn-primary btn-lg" on:click=start_mem_bench>
                                        "Run Memory Benchmark"
                                    </button>
                                }
                            >
                                <button class="btn btn-danger btn-lg" on:click=abort_mem_bench>
                                    "Stop"
                                </button>
                            </Show>
                        </div>
                    </div>
                </div>

                {move || state.mem_bench_result.get().map(|res| {
                    let clean = res.integrity_errors == 0;
                    view! {
                        <div class="panel">
                            <div class="panel-head">
                                <div>
                                    <h3 class="panel-title">"DRAM Benchmark Results"</h3>
                                    <div class="muted mono" style="font-size: 11.5px; margin-top: 3px;">
                                        {format!("{} MiB block · {} threads · {:.2}s elapsed", res.block_mb, res.threads_used, res.elapsed_secs)}
                                    </div>
                                </div>
                                <span class=if clean { "status-pill sev-optimal" } else { "status-pill sev-critical" }>
                                    <span class="status-dot"></span>
                                    <span>
                                        {if clean {
                                            "0 Bit-Flip Errors — XMP/EXPO Clean".to_string()
                                        } else {
                                            format!("{} Bit-Flip Errors Detected", res.integrity_errors)
                                        }}
                                    </span>
                                </span>
                            </div>

                            <div class="metrics-strip mem-result-grid">
                                <div class="metric-cell">
                                    <span class="micro-label">"Read Bandwidth"</span>
                                    <span class="metric-big mono accent-text">{format!("{:.1}", res.read_gb_s)}</span>
                                    <span class="metric-sub mono">"GB/s"</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Write Bandwidth"</span>
                                    <span class="metric-big mono">{format!("{:.1}", res.write_gb_s)}</span>
                                    <span class="metric-sub mono">"GB/s"</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Copy Bandwidth"</span>
                                    <span class="metric-big mono steel-text">{format!("{:.1}", res.copy_gb_s)}</span>
                                    <span class="metric-sub mono">"GB/s"</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"RAM Latency"</span>
                                    <span class="metric-big mono">{format!("{:.1}", res.latency_ns)}</span>
                                    <span class="metric-sub mono">"ns (pointer chase)"</span>
                                </div>
                            </div>
                        </div>
                    }
                })}
            </Show>

            // =================================================================
            // TAB 4 — STABILITY STRESS LAB (OCCT + FurMark parity)
            // =================================================================
            <Show when=move || mode.get() == BenchMode::Stress>
                <div class="panel">
                    <div class="panel-head">
                        <div>
                            <h2 class="panel-title">"Stability Stress Lab"</h2>
                            <p class="hero-subline">"Continuous thermal, memory integrity, and GPU shader burn testing. CPU/RAM tests stay active while you inspect Sensors Matrix."</p>
                        </div>
                        {move || {
                            let st = stress_status.get();
                            st.running.then(|| view! {
                                <div class="header-actions">
                                    <span class="status-pill sev-caution">
                                        <span class="status-dot"></span>
                                        <span>{format!("Active: {}", st.mode)}</span>
                                    </span>
                                    <button
                                        class="btn btn-danger btn-sm"
                                        disabled=move || stress_busy.get()
                                        on:click=stop_backend_stress
                                    >
                                        "■ Stop"
                                    </button>
                                </div>
                            })
                        }}
                    </div>

                    <div class="field-group">
                        <label class="field-label">"Stress Engine"</label>
                        <div class="preset-row stress-mode-grid">
                            {StressMode::ALL.into_iter().map(|sm| {
                                view! {
                                    <button
                                        class=move || if stress_mode.get() == sm { "preset-btn stress-mode-card active" } else { "preset-btn stress-mode-card" }
                                        disabled=move || {
                                            stress_status.with(|s| {
                                                s.running
                                                    && sm != StressMode::GpuBurn
                                                    && StressMode::from_backend_key(&s.mode) != Some(sm)
                                            })
                                        }
                                        on:click=move |_| stress_mode.set(sm)
                                    >
                                        <span class="preset-name">{sm.label()}</span>
                                        <span class="preset-sub">{sm.subtitle()}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </div>

                    <div class="bench-bar-row">
                        <Show when=move || stress_mode.get().uses_ram_size()>
                            <div class="field-group">
                                <label class="field-label">"RAM Test Allocation"</label>
                                <div class="pill-group">
                                    {[256usize, 512, 1024].into_iter().map(|sz| {
                                        view! {
                                            <button
                                                class=move || if stress_ram_mb.get() == sz { "btn btn-sm btn-primary mono" } else { "btn btn-sm mono" }
                                                disabled=move || stress_status.with(|s| s.running)
                                                on:click=move |_| stress_ram_mb.set(sz)
                                            >
                                                {format!("{sz} MiB")}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        </Show>

                        <Show when=move || stress_mode.get() == StressMode::GpuBurn>
                            <div class="field-group">
                                <label class="field-label">"Shader Burn Intensity"</label>
                                <div class="pill-group">
                                    {[(1u32, "PCIe Wake"), (2, "High Load"), (3, "Extreme Burn")]
                                        .into_iter()
                                        .map(|(lvl, lbl)| {
                                            view! {
                                                <button
                                                    class=move || if gpu_intensity.get() == lvl { "btn btn-sm btn-primary" } else { "btn btn-sm" }
                                                    on:click=move |_| gpu_intensity.set(lvl)
                                                >
                                                    {lbl}
                                                </button>
                                            }
                                        })
                                        .collect_view()}
                                </div>
                            </div>
                        </Show>

                        <div style="margin-left: auto;">
                            {move || {
                                let selected = stress_mode.get();
                                if selected == StressMode::GpuBurn {
                                    if gpu_burn_active.get() {
                                        view! {
                                            <button class="btn btn-danger btn-lg stress-cta-btn" on:click=toggle_gpu_burn>
                                                "STOP GPU BURN"
                                            </button>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <button class="btn btn-primary btn-lg stress-cta-btn" on:click=toggle_gpu_burn>
                                                "Start GPU Shader Burn"
                                            </button>
                                        }.into_any()
                                    }
                                } else if stress_status.with(|s| s.running) {
                                    view! {
                                        <button
                                            class="btn btn-danger btn-lg stress-cta-btn"
                                            disabled=move || stress_busy.get()
                                            on:click=stop_backend_stress
                                        >
                                            "STOP STRESS"
                                        </button>
                                    }.into_any()
                                } else {
                                    view! {
                                        <button
                                            class="btn btn-primary btn-lg stress-cta-btn"
                                            disabled=move || stress_busy.get()
                                            on:click=start_backend_stress
                                        >
                                            "Start Stress Test"
                                        </button>
                                    }.into_any()
                                }
                            }}
                        </div>
                    </div>
                </div>

                // CPU / RAM / Combined OCCT-parity Live Dashboard
                <Show when=move || stress_mode.get() != StressMode::GpuBurn>
                    <div class="stress-live-grid">
                        <div class="panel stress-telemetry-card">
                            <div class="panel-head">
                                <h3 class="panel-title">"Stability Monitor"</h3>
                                <span class=move || {
                                    let errs = stress_status.with(|s| s.errors);
                                    if errs == 0 {
                                        "stress-error-counter ok mono"
                                    } else {
                                        "stress-error-counter err mono"
                                    }
                                }>
                                    {move || {
                                        let errs = stress_status.with(|s| s.errors);
                                        if errs == 0 {
                                            "0 ERRORS".to_string()
                                        } else {
                                            format!("{errs} ERRORS DETECTED")
                                        }
                                    }}
                                </span>
                            </div>

                            <div class="metrics-strip">
                                <div class="metric-cell">
                                    <span class="micro-label">"Elapsed"</span>
                                    <span class="metric-big mono">
                                        {move || format_mm_ss(stress_status.with(|s| s.elapsed_secs))}
                                    </span>
                                    <span class="metric-sub">
                                        {move || if stress_status.with(|s| s.running) { "Running" } else { "Standby" }}
                                    </span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Completed Ops"</span>
                                    <span class="metric-big mono accent-text">
                                        {move || format_iterations(stress_status.with(|s| s.iterations))}
                                    </span>
                                    <span class="metric-sub">"sweeps / passes"</span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"Active Threads"</span>
                                    <span class="metric-big mono">
                                        {move || stress_status.with(|s| s.threads)}
                                    </span>
                                    <span class="metric-sub">
                                        {move || {
                                            let mb = stress_status.with(|s| s.ram_checked_mb);
                                            if mb > 0 {
                                                format!("{mb} MiB checked")
                                            } else {
                                                "CPU compute workers".to_string()
                                            }
                                        }}
                                    </span>
                                </div>
                            </div>

                            <div class="stress-status-line mono">
                                {move || {
                                    let txt = stress_status.with(|s| s.status_text.clone());
                                    if txt.is_empty() {
                                        "Ready. Select a stress profile and press Start Stress Test.".to_string()
                                    } else {
                                        txt
                                    }
                                }}
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"Live Thermal & Clock Scope"</h3>
                            </div>
                            <OscilloscopeCanvas
                                traces=stress_traces
                                theme=state.theme
                                height_px=195
                                show_legend=true
                                on_reset=Callback::new(move |()| state.reset_history())
                            />
                        </div>
                    </div>
                </Show>

                // GPU Shader Burn WebGL2 Stage + Oscilloscope
                <Show when=move || stress_mode.get() == StressMode::GpuBurn>
                    <div class="stress-live-grid">
                        <div class="panel">
                            <div class="panel-head">
                                <div>
                                    <h3 class="panel-title">"WebGL2 Raymarched Plasma Burn"</h3>
                                    <span class="faint mono" style="font-size: 11.5px;">
                                        {move || format!(
                                            "{} · Elapsed {}",
                                            match gpu_intensity.get() {
                                                1 => "PCIe Wake (32 steps)",
                                                2 => "High Load (68 steps)",
                                                _ => "Extreme Burn (112 steps × 2 passes)",
                                            },
                                            format_mm_ss(gpu_elapsed_secs.get())
                                        )}
                                    </span>
                                </div>
                                <span class=move || if gpu_burn_active.get() { "stress-error-counter ok mono" } else { "tag mono" }>
                                    {move || if gpu_burn_active.get() {
                                        format!("{:.1} FPS", gpu_fps.get())
                                    } else {
                                        "IDLE · 0 FPS".to_string()
                                    }}
                                </span>
                            </div>

                            <div class="gpu-burn-stage">
                                <GpuStressCanvas
                                    active=Signal::derive(move || gpu_burn_active.get())
                                    intensity=gpu_intensity
                                    fps_out=gpu_fps
                                />
                                <Show when=move || !gpu_burn_active.get()>
                                    <div class="gpu-burn-idle-overlay">
                                        <span>"Click Start GPU Shader Burn to ignite WebGL2 stress load"</span>
                                    </div>
                                </Show>
                            </div>

                            <div class="metrics-strip">
                                <div class="metric-cell">
                                    <span class="micro-label">"GPU Temp"</span>
                                    <span class="metric-big mono accent-text">
                                        {move || state.live_sample.get()
                                            .and_then(|l| l.gpu_temp_c)
                                            .map(|t| format!("{t:.0}°C"))
                                            .unwrap_or_else(|| "—".to_string())}
                                    </span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"GPU Power"</span>
                                    <span class="metric-big mono">
                                        {move || state.live_sample.get()
                                            .and_then(|l| l.gpu_power_w)
                                            .map(|w| format!("{w:.0} W"))
                                            .unwrap_or_else(|| "—".to_string())}
                                    </span>
                                </div>
                                <div class="metric-cell">
                                    <span class="micro-label">"GPU Clock"</span>
                                    <span class="metric-big mono steel-text">
                                        {move || state.live_sample.get()
                                            .and_then(|l| l.gpu_clock_mhz)
                                            .map(|c| format!("{c} MHz"))
                                            .unwrap_or_else(|| "—".to_string())}
                                    </span>
                                </div>
                            </div>
                        </div>

                        <div class="panel">
                            <div class="panel-head">
                                <h3 class="panel-title">"GPU Thermal & Power Scope"</h3>
                            </div>
                            <OscilloscopeCanvas
                                traces=gpu_burn_traces
                                theme=state.theme
                                height_px=240
                                show_legend=true
                                on_reset=Callback::new(move |()| state.reset_history())
                            />
                        </div>
                    </div>
                </Show>
            </Show>

            // =================================================================
            // BOTTOM SAVED RUN HISTORY PANEL
            // =================================================================
            <Show when=move || !state.bench_history.with(Vec::is_empty)>
                <div class="panel bench-history-panel">
                    <div class="panel-head">
                        <h3 class="panel-title">"Session Run History"</h3>
                        <button
                            class="btn-link"
                            on:click=move |_| state.bench_history.set(Vec::new())
                        >
                            "Clear history"
                        </button>
                    </div>
                    <div class="table-wrap">
                        <table class="data-table">
                            <thead>
                                <tr>
                                    <th>"Kind"</th>
                                    <th>"Preset / Config"</th>
                                    <th class="num-col">"Primary"</th>
                                    <th class="num-col">"Secondary"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || state.bench_history.get().into_iter().map(|entry| {
                                    view! {
                                        <tr>
                                            <td><span class="tag">{entry.kind}</span></td>
                                            <td class="muted">{entry.label}</td>
                                            <td class="num-col mono accent-text" style="font-weight: 600;">{entry.primary_metric}</td>
                                            <td class="num-col mono muted">{entry.secondary_metric}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
            </Show>
        </div>
    }
}
