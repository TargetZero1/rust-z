use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use hw_model::{DiskBenchPreset, DiskBenchResult, DiskBenchRow, DiskWearEstimate, HwError, Result};
use hw_win32::async_io::{DiskIoStats, DiskPhaseConfig, UnbufferedBenchFile};

const BYTES_PER_MIB: u64 = 1024 * 1024;
const DECIMAL_MB: f64 = 1_000_000.0;
const DECIMAL_GB: f64 = 1_000_000_000.0;
const REFERENCE_ENDURANCE_GB: f64 = 600_000.0; // 600 TBW
const THERMAL_WARNING_THRESHOLD_C: f32 = 75.0;
const WARMUP_SECS: f64 = 0.35;

#[derive(Debug, Clone, Copy)]
struct PresetSpec {
    test_size_mib: u32,
    passes: u32,
    pass_duration_secs: f64,
}

fn preset_spec(preset: DiskBenchPreset) -> PresetSpec {
    match preset {
        DiskBenchPreset::Quick => PresetSpec {
            test_size_mib: 256,
            passes: 2,
            pass_duration_secs: 2.5,
        },
        DiskBenchPreset::Standard => PresetSpec {
            test_size_mib: 1024,
            passes: 3,
            pass_duration_secs: 4.0,
        },
        DiskBenchPreset::NvmePeak => PresetSpec {
            test_size_mib: 1024,
            passes: 5,
            pass_duration_secs: 5.0,
        },
        DiskBenchPreset::RealWorld => PresetSpec {
            test_size_mib: 512,
            passes: 3,
            pass_duration_secs: 3.0,
        },
    }
}

/// Exact CrystalDiskMark 8/9 benchmark row definitions per preset:
/// `(label, description, block_kb, queue_depth, threads, random)`.
pub fn preset_rows(preset: DiskBenchPreset) -> Vec<(String, String, u32, u32, u32, bool)> {
    match preset {
        DiskBenchPreset::Quick | DiskBenchPreset::Standard => vec![
            (
                "SEQ1M Q8T1".into(),
                "Sequential Peak — Large File Transfers".into(),
                1024,
                8,
                1,
                false,
            ),
            (
                "SEQ1M Q1T1".into(),
                "Sequential Single-Queue — Video & Copy".into(),
                1024,
                1,
                1,
                false,
            ),
            (
                "RND4K Q32T1".into(),
                "Random 4K Multi-Queue — App & Game Loading".into(),
                4,
                32,
                1,
                true,
            ),
            (
                "RND4K Q1T1".into(),
                "Random 4K Single-Queue — OS Snappiness".into(),
                4,
                1,
                1,
                true,
            ),
        ],
        DiskBenchPreset::NvmePeak => vec![
            (
                "SEQ1M Q8T1".into(),
                "Sequential Peak — PCIe Gen4/Gen5 Bandwidth".into(),
                1024,
                8,
                1,
                false,
            ),
            (
                "SEQ128K Q32T1".into(),
                "Sequential 128K High-QD — NVMe Controller Peak".into(),
                128,
                32,
                1,
                false,
            ),
            (
                "RND4K Q32T16".into(),
                "Random 4K Saturated — Peak NVMe IOPS".into(),
                4,
                32,
                16,
                true,
            ),
            (
                "RND4K Q1T1".into(),
                "Random 4K Single-Queue — OS Latency Floor".into(),
                4,
                1,
                1,
                true,
            ),
        ],
        DiskBenchPreset::RealWorld => vec![
            (
                "SEQ1M Q1T1".into(),
                "Real-World Sequential — Single-Thread Copy".into(),
                1024,
                1,
                1,
                false,
            ),
            (
                "RND4K Q1T1".into(),
                "Real-World Random 4K — OS & App Responsiveness".into(),
                4,
                1,
                1,
                true,
            ),
        ],
    }
}

/// Compute a pre-run TBW endurance cost estimate before writing a single byte to the SSD.
pub fn estimate_disk_wear(preset: DiskBenchPreset) -> DiskWearEstimate {
    let spec = preset_spec(preset);
    let rows = preset_rows(preset);

    let file_gb = (u64::from(spec.test_size_mib) * BYTES_PER_MIB) as f64 / DECIMAL_GB;
    let effective_passes = f64::from(spec.passes) + (WARMUP_SECS / spec.pass_duration_secs);

    // Preallocation writes 1x file size, plus write traffic across each benchmark row.
    let mut estimated_write_gb = file_gb;
    for (_label, _desc, _block_kb, qd, threads, random) in &rows {
        let row_factor = if !*random {
            1.0
        } else if qd.saturating_mul(*threads) >= 16 {
            0.45
        } else {
            0.12
        };
        estimated_write_gb += file_gb * effective_passes * row_factor;
    }

    let pct_of_600tbw = (estimated_write_gb / REFERENCE_ENDURANCE_GB) * 100.0;

    DiskWearEstimate {
        preset,
        test_size_mib: spec.test_size_mib,
        passes: spec.passes,
        estimated_write_gb,
        pct_of_600tbw,
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BestPhaseMetrics {
    mb_s: f64,
    iops: f64,
    avg_us: f64,
    p99_us: f64,
}

fn metrics_from_stats(stats: &DiskIoStats) -> BestPhaseMetrics {
    let secs = stats.elapsed_secs.max(1e-6);
    BestPhaseMetrics {
        mb_s: (stats.total_bytes as f64 / secs) / DECIMAL_MB,
        iops: stats.total_ops as f64 / secs,
        avg_us: stats.avg_latency_us,
        p99_us: stats.p99_latency_us,
    }
}

fn check_cancelled(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(HwError::Cancelled)
    } else {
        Ok(())
    }
}

/// Run the CrystalDiskMark-parity unbuffered Win32 IOCP storage benchmark on `target_dir`.
///
/// Executes 1 short warm-up pass followed by `passes` measured passes per read/write row,
/// reporting the **MAX** decimal `MB/s` (`bytes / secs / 1_000_000.0`) across passes,
/// along with `IOPS`, `avg_us`, `p99_us`, and live NVMe thermal guard (`>= 75°C`).
pub fn run_disk_benchmark(
    target_dir: &Path,
    drive_model: String,
    preset: DiskBenchPreset,
    temp_probe: impl Fn() -> Option<f32>,
    cancel: &AtomicBool,
    on_progress: impl Fn(f32, &str),
) -> Result<DiskBenchResult> {
    let spec = preset_spec(preset);
    let row_defs = preset_rows(preset);
    run_disk_benchmark_internal(
        target_dir,
        drive_model,
        preset,
        spec.test_size_mib,
        spec.passes,
        spec.pass_duration_secs,
        WARMUP_SECS,
        row_defs,
        temp_probe,
        cancel,
        on_progress,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_disk_benchmark_internal(
    target_dir: &Path,
    drive_model: String,
    preset: DiskBenchPreset,
    test_size_mib: u32,
    passes: u32,
    pass_duration_secs: f64,
    warmup_secs: f64,
    row_defs: Vec<(String, String, u32, u32, u32, bool)>,
    temp_probe: impl Fn() -> Option<f32>,
    cancel: &AtomicBool,
    on_progress: impl Fn(f32, &str),
) -> Result<DiskBenchResult> {
    check_cancelled(cancel)?;

    let start_temp_c = temp_probe();
    let mut peak_temp_c = start_temp_c;
    let mut sample_temp = || {
        if let Some(t) = temp_probe() {
            peak_temp_c = Some(peak_temp_c.map_or(t, |cur| cur.max(t)));
        }
    };

    on_progress(
        0.02,
        &format!("Preallocating {test_size_mib} MiB unbuffered test file..."),
    );
    let file_size_bytes = u64::from(test_size_mib).max(1) * BYTES_PER_MIB;
    let bench_file = UnbufferedBenchFile::create_preallocated(target_dir, file_size_bytes, cancel)?;
    let mut total_written_bytes: u64 = bench_file.file_size_bytes();
    sample_temp();

    let total_steps = (row_defs.len() as u32)
        .saturating_mul(2)
        .saturating_mul(passes.max(1))
        .max(1);
    let mut completed_steps: u32 = 0;

    let mut rows = Vec::with_capacity(row_defs.len());

    for (label, description, block_kb, queue_depth, threads, random) in row_defs {
        check_cancelled(cancel)?;
        let block_bytes = (block_kb as usize).saturating_mul(1024);

        // ---------------- READ PHASE (warmup + N measured passes, MAX MB/s) ----------------
        let read_warmup_cfg = DiskPhaseConfig {
            block_bytes,
            queue_depth: queue_depth as usize,
            threads: threads as usize,
            random,
            is_write: false,
            duration_secs: warmup_secs,
        };
        let _ = bench_file.run_phase(&read_warmup_cfg, cancel)?;
        sample_temp();

        let mut best_read = BestPhaseMetrics::default();
        let read_cfg = DiskPhaseConfig {
            block_bytes,
            queue_depth: queue_depth as usize,
            threads: threads as usize,
            random,
            is_write: false,
            duration_secs: pass_duration_secs,
        };
        for pass in 1..=passes.max(1) {
            let pct = 0.05 + 0.93 * (completed_steps as f32 / total_steps as f32);
            on_progress(pct, &format!("{label} Read (Pass {pass}/{passes})"));
            let stats = bench_file.run_phase(&read_cfg, cancel)?;
            let metrics = metrics_from_stats(&stats);
            if metrics.mb_s >= best_read.mb_s {
                best_read = metrics;
            }
            sample_temp();
            completed_steps += 1;
        }

        // ---------------- WRITE PHASE (warmup + N measured passes, MAX MB/s) ----------------
        let write_warmup_cfg = DiskPhaseConfig {
            block_bytes,
            queue_depth: queue_depth as usize,
            threads: threads as usize,
            random,
            is_write: true,
            duration_secs: warmup_secs,
        };
        let warmup_stats = bench_file.run_phase(&write_warmup_cfg, cancel)?;
        total_written_bytes = total_written_bytes.saturating_add(warmup_stats.total_bytes);
        sample_temp();

        let mut best_write = BestPhaseMetrics::default();
        let write_cfg = DiskPhaseConfig {
            block_bytes,
            queue_depth: queue_depth as usize,
            threads: threads as usize,
            random,
            is_write: true,
            duration_secs: pass_duration_secs,
        };
        for pass in 1..=passes.max(1) {
            let pct = 0.05 + 0.93 * (completed_steps as f32 / total_steps as f32);
            on_progress(pct, &format!("{label} Write (Pass {pass}/{passes})"));
            let stats = bench_file.run_phase(&write_cfg, cancel)?;
            total_written_bytes = total_written_bytes.saturating_add(stats.total_bytes);
            let metrics = metrics_from_stats(&stats);
            if metrics.mb_s >= best_write.mb_s {
                best_write = metrics;
            }
            sample_temp();
            completed_steps += 1;
        }

        rows.push(DiskBenchRow {
            label,
            description,
            block_kb,
            queue_depth,
            threads,
            random,
            read_mb_s: best_read.mb_s,
            write_mb_s: best_write.mb_s,
            read_iops: best_read.iops,
            write_iops: best_write.iops,
            read_avg_us: best_read.avg_us,
            write_avg_us: best_write.avg_us,
            read_p99_us: best_read.p99_us,
            write_p99_us: best_write.p99_us,
        });
    }

    drop(bench_file);
    on_progress(1.0, "Storage benchmark complete");

    let thermal_warning = peak_temp_c.is_some_and(|t| t >= THERMAL_WARNING_THRESHOLD_C);

    Ok(DiskBenchResult {
        target_path: target_dir.display().to_string(),
        drive_model,
        preset,
        test_size_mib,
        passes,
        start_temp_c,
        peak_temp_c,
        thermal_warning,
        total_written_gb: total_written_bytes as f64 / DECIMAL_GB,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_rows_match_cdm_profiles() {
        let std_rows = preset_rows(DiskBenchPreset::Standard);
        assert_eq!(std_rows.len(), 4);
        assert_eq!(std_rows[0].0, "SEQ1M Q8T1");
        assert_eq!(std_rows[1].0, "SEQ1M Q1T1");
        assert_eq!(std_rows[2].0, "RND4K Q32T1");
        assert_eq!(std_rows[3].0, "RND4K Q1T1");

        let peak_rows = preset_rows(DiskBenchPreset::NvmePeak);
        assert_eq!(peak_rows.len(), 4);
        assert_eq!(peak_rows[0].0, "SEQ1M Q8T1");
        assert_eq!(peak_rows[1].0, "SEQ128K Q32T1");
        assert_eq!(peak_rows[2].0, "RND4K Q32T16");
        assert_eq!(peak_rows[3].0, "RND4K Q1T1");

        let real_rows = preset_rows(DiskBenchPreset::RealWorld);
        assert_eq!(real_rows.len(), 2);
        assert_eq!(real_rows[0].0, "SEQ1M Q1T1");
        assert_eq!(real_rows[1].0, "RND4K Q1T1");
    }

    #[test]
    fn wear_estimates_scale_monotonically_with_presets() {
        let quick = estimate_disk_wear(DiskBenchPreset::Quick);
        let real = estimate_disk_wear(DiskBenchPreset::RealWorld);
        let std_est = estimate_disk_wear(DiskBenchPreset::Standard);
        let peak = estimate_disk_wear(DiskBenchPreset::NvmePeak);

        assert_eq!(quick.test_size_mib, 256);
        assert_eq!(quick.passes, 2);
        assert_eq!(real.test_size_mib, 512);
        assert_eq!(real.passes, 3);
        assert_eq!(std_est.test_size_mib, 1024);
        assert_eq!(std_est.passes, 3);
        assert_eq!(peak.test_size_mib, 1024);
        assert_eq!(peak.passes, 5);

        assert!(quick.estimated_write_gb > 0.0);
        assert!(quick.estimated_write_gb < std_est.estimated_write_gb);
        assert!(std_est.estimated_write_gb < peak.estimated_write_gb);
        assert!(peak.pct_of_600tbw > 0.0 && peak.pct_of_600tbw < 1.0);
    }

    #[test]
    fn disk_benchmark_executes_unbuffered_io_and_triggers_thermal_guard() {
        let temp_dir = std::env::temp_dir();
        let cancel = AtomicBool::new(false);
        let rows = vec![
            (
                "SEQ1M Q1T1".into(),
                "Test Sequential".into(),
                1024,
                1,
                1,
                false,
            ),
            ("RND4K Q1T1".into(), "Test Random 4K".into(), 4, 1, 1, true),
        ];

        let call_count = std::sync::atomic::AtomicU32::new(0);
        let res = run_disk_benchmark_internal(
            &temp_dir,
            "Test NVMe SSD".into(),
            DiskBenchPreset::Quick,
            16, // 16 MiB fast smoke test
            1,
            0.15,
            0.1,
            rows,
            || {
                let n = call_count.fetch_add(1, Ordering::Relaxed);
                if n == 0 { Some(42.0) } else { Some(77.5) }
            },
            &cancel,
            |_, _| {},
        )
        .expect("unbuffered disk benchmark smoke test should succeed");

        assert_eq!(res.drive_model, "Test NVMe SSD");
        assert_eq!(res.rows.len(), 2);
        assert_eq!(res.start_temp_c, Some(42.0));
        assert_eq!(res.peak_temp_c, Some(77.5));
        assert!(res.thermal_warning);
        assert!(res.total_written_gb > 0.01);
        for row in &res.rows {
            assert!(
                row.read_mb_s > 0.0,
                "expected positive read MB/s for {}",
                row.label
            );
            assert!(
                row.write_mb_s > 0.0,
                "expected positive write MB/s for {}",
                row.label
            );
            assert!(row.read_iops > 0.0);
            assert!(row.write_iops > 0.0);
        }
    }
}
