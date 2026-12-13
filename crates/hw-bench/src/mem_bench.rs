use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use hw_model::HwError;
use rand_xoshiro::Xoshiro256PlusPlus;
use rand_xoshiro::rand_core::{Rng, SeedableRng};
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

const MIN_BLOCK_MB: usize = 64;
const MAX_BLOCK_MB: usize = 1024;
const BYTES_PER_MIB: usize = 1024 * 1024;
const DECIMAL_GB: f64 = 1_000_000_000.0;
const BANDWIDTH_PASSES: usize = 3;

const LATENCY_BUF_BYTES: usize = 32 * 1024 * 1024; // 32 MiB
const CACHE_LINE_BYTES: usize = 64;
const LATENCY_HOPS: usize = 4_000_000;
const LATENCY_WARMUP_HOPS: usize = 16_384;
const LATENCY_CHUNKS: usize = 8;
const LATENCY_SEED: u64 = 0x4D45_4D4C_4154_2026;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryBenchResult {
    pub block_mb: usize,
    pub threads_used: usize,
    pub read_gb_s: f64,
    pub write_gb_s: f64,
    pub copy_gb_s: f64,
    pub latency_ns: f64,
    pub integrity_errors: u64,
    pub elapsed_secs: f64,
}

#[inline]
fn pattern_word(idx: usize) -> u64 {
    let x = (idx as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    x.rotate_left(17) ^ 0xA5A5_5A5A_F00D_CAFE
}

fn check_cancelled(cancel: &AtomicBool) -> Result<(), HwError> {
    if cancel.load(Ordering::Relaxed) {
        Err(HwError::Cancelled)
    } else {
        Ok(())
    }
}

/// Run a multi-threaded RAM sequential bandwidth (Write, Read + Integrity, Copy)
/// and random pointer-chase cache/DRAM latency benchmark.
///
/// Copy bandwidth follows the STREAM Copy / AIDA64 convention: total memory traffic
/// equals `2 × buffer_bytes` (reading source + writing destination) per pass.
pub fn run_memory_benchmark<F>(
    block_mb: usize,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<MemoryBenchResult, HwError>
where
    F: FnMut(f32, &str),
{
    check_cancelled(cancel)?;
    let overall_start = Instant::now();

    let clamped_mb = block_mb.clamp(MIN_BLOCK_MB, MAX_BLOCK_MB);
    let total_bytes = clamped_mb * BYTES_PER_MIB;
    let total_u64s = total_bytes / std::mem::size_of::<u64>();

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("rustz-membench-{i}"))
        .build()
        .map_err(|e| HwError::Platform(format!("Failed to build memory bench thread pool: {e}")))?;

    let chunk_len = total_u64s.div_ceil(threads).max(1);

    on_progress(
        0.02,
        &format!("Allocating {clamped_mb} MiB working buffer across {threads} threads..."),
    );
    let mut buf = vec![0u64; total_u64s];

    // Warm up page commitments so Stage 1 measures DRAM write bandwidth instead of OS page faults.
    pool.install(|| {
        buf.par_chunks_mut(chunk_len)
            .for_each(|chunk| chunk.fill(0x5555_5555_5555_5555));
    });
    black_box(buf.first().copied().unwrap_or(0));
    check_cancelled(cancel)?;

    // ---------------- Stage 1 (0.05..0.30): Multi-threaded Sequential Write ----------------
    let mut write_secs = 0.0f64;
    for pass in 0..BANDWIDTH_PASSES {
        check_cancelled(cancel)?;
        let pct = 0.05 + 0.25 * (pass as f32 / BANDWIDTH_PASSES as f32);
        on_progress(
            pct,
            &format!(
                "Stage 1/4 · Multi-Thread Sequential Write ({}/{})",
                pass + 1,
                BANDWIDTH_PASSES
            ),
        );
        let t0 = Instant::now();
        pool.install(|| {
            buf.par_chunks_mut(chunk_len)
                .enumerate()
                .for_each(|(chunk_idx, chunk)| {
                    let base = chunk_idx * chunk_len;
                    for (offset, slot) in chunk.iter_mut().enumerate() {
                        *slot = pattern_word(base + offset);
                    }
                });
        });
        black_box(buf.first().copied().unwrap_or(0));
        black_box(buf.last().copied().unwrap_or(0));
        write_secs += t0.elapsed().as_secs_f64();
    }
    let write_gb_s =
        ((total_bytes * BANDWIDTH_PASSES) as f64 / write_secs.max(1e-9)) / DECIMAL_GB;

    // ---------------- Stage 2 (0.30..0.55): Multi-threaded Sequential Read + Pattern Check ----------------
    let mut read_secs = 0.0f64;
    let mut integrity_errors: u64 = 0;
    for pass in 0..BANDWIDTH_PASSES {
        check_cancelled(cancel)?;
        let pct = 0.30 + 0.25 * (pass as f32 / BANDWIDTH_PASSES as f32);
        on_progress(
            pct,
            &format!(
                "Stage 2/4 · Multi-Thread Sequential Read & Integrity ({}/{})",
                pass + 1,
                BANDWIDTH_PASSES
            ),
        );
        let pass_errors = AtomicU64::new(0);
        let pass_acc = AtomicU64::new(0);
        let t0 = Instant::now();
        pool.install(|| {
            buf.par_chunks(chunk_len)
                .enumerate()
                .for_each(|(chunk_idx, chunk)| {
                    let base = chunk_idx * chunk_len;
                    let mut local_err = 0u64;
                    let mut local_acc = 0u64;
                    for (offset, &val) in chunk.iter().enumerate() {
                        let expected = pattern_word(base + offset);
                        if val != expected {
                            local_err += 1;
                        }
                        local_acc = local_acc.wrapping_add(val);
                    }
                    if local_err > 0 {
                        pass_errors.fetch_add(local_err, Ordering::Relaxed);
                    }
                    pass_acc.fetch_xor(local_acc, Ordering::Relaxed);
                });
        });
        black_box(pass_acc.load(Ordering::Relaxed));
        read_secs += t0.elapsed().as_secs_f64();
        integrity_errors = integrity_errors.saturating_add(pass_errors.load(Ordering::Relaxed));
    }
    let read_gb_s =
        ((total_bytes * BANDWIDTH_PASSES) as f64 / read_secs.max(1e-9)) / DECIMAL_GB;

    // ---------------- Stage 3 (0.55..0.78): Multi-threaded Sequential Copy ----------------
    check_cancelled(cancel)?;
    on_progress(0.55, "Stage 3/4 · Preparing Copy Destination Buffer...");
    let mut dst = vec![0u64; total_u64s];
    // Pre-fault destination pages before timing.
    pool.install(|| {
        dst.par_chunks_mut(chunk_len)
            .zip(buf.par_chunks(chunk_len))
            .for_each(|(d, s)| d.copy_from_slice(s));
    });
    black_box(dst.first().copied().unwrap_or(0));

    let mut copy_secs = 0.0f64;
    for pass in 0..BANDWIDTH_PASSES {
        check_cancelled(cancel)?;
        let pct = 0.57 + 0.21 * (pass as f32 / BANDWIDTH_PASSES as f32);
        on_progress(
            pct,
            &format!(
                "Stage 3/4 · Multi-Thread Sequential Copy ({}/{})",
                pass + 1,
                BANDWIDTH_PASSES
            ),
        );
        let t0 = Instant::now();
        pool.install(|| {
            dst.par_chunks_mut(chunk_len)
                .zip(buf.par_chunks(chunk_len))
                .for_each(|(d, s)| d.copy_from_slice(s));
        });
        black_box(dst.first().copied().unwrap_or(0));
        black_box(dst.last().copied().unwrap_or(0));
        copy_secs += t0.elapsed().as_secs_f64();
    }
    // STREAM Copy convention: each copy pass transfers 2× buffer size (1× read + 1× write).
    let copy_gb_s =
        ((2 * total_bytes * BANDWIDTH_PASSES) as f64 / copy_secs.max(1e-9)) / DECIMAL_GB;

    // Free large bandwidth buffers before allocating the latency chase buffer.
    drop(dst);
    drop(buf);

    // ---------------- Stage 4 (0.78..0.98): Random Pointer-Chasing Latency ----------------
    check_cancelled(cancel)?;
    on_progress(
        0.78,
        "Stage 4/4 · Building 32 MiB Sattolo Cacheline Ring...",
    );

    let elem_bytes = std::mem::size_of::<usize>();
    let stride = (CACHE_LINE_BYTES / elem_bytes).max(1); // 8 usizes = 64B cache line on 64-bit
    let num_usizes = LATENCY_BUF_BYTES / elem_bytes;
    let num_lines = num_usizes / stride;

    let mut rng = Xoshiro256PlusPlus::seed_from_u64(LATENCY_SEED);
    let mut line_order: Vec<usize> = (0..num_lines).collect();
    // Sattolo shuffle: single uniform random cyclic permutation over all cache lines.
    for i in (1..num_lines).rev() {
        let j = (rng.next_u64() as usize) % i;
        line_order.swap(i, j);
    }

    let mut ring = vec![0usize; num_usizes];
    for idx in 0..num_lines {
        let cur = line_order[idx] * stride;
        let next = line_order[(idx + 1) % num_lines] * stride;
        ring[cur] = next;
    }

    let mut cur = line_order[0] * stride;
    for _ in 0..LATENCY_WARMUP_HOPS {
        cur = ring[cur];
    }
    cur = black_box(cur);

    let hops_per_chunk = LATENCY_HOPS / LATENCY_CHUNKS;
    let mut total_chase_ns = 0.0f64;
    for chunk in 0..LATENCY_CHUNKS {
        check_cancelled(cancel)?;
        let pct = 0.80 + 0.18 * (chunk as f32 / LATENCY_CHUNKS as f32);
        on_progress(
            pct,
            &format!(
                "Stage 4/4 · Random Pointer-Chase Latency ({}/{})",
                chunk + 1,
                LATENCY_CHUNKS
            ),
        );
        let t0 = Instant::now();
        let mut idx = cur;
        for _ in 0..hops_per_chunk {
            idx = ring[idx];
        }
        total_chase_ns += t0.elapsed().as_nanos() as f64;
        cur = black_box(idx);
    }

    let measured_hops = (hops_per_chunk * LATENCY_CHUNKS) as f64;
    let latency_ns = total_chase_ns / measured_hops.max(1.0);

    on_progress(1.0, "Memory benchmark complete");

    Ok(MemoryBenchResult {
        block_mb: clamped_mb,
        threads_used: threads,
        read_gb_s,
        write_gb_s,
        copy_gb_s,
        latency_ns,
        integrity_errors,
        elapsed_secs: overall_start.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_benchmark_runs_and_reports_valid_metrics() {
        let cancel = AtomicBool::new(false);
        let mut last_pct = 0.0f32;
        let res = run_memory_benchmark(64, &cancel, |pct, _stage| {
            assert!(pct >= last_pct, "progress regressed: {pct} < {last_pct}");
            last_pct = pct;
        })
        .expect("memory benchmark should succeed");

        assert_eq!(res.block_mb, 64);
        assert!(res.threads_used >= 1);
        assert!(res.write_gb_s > 0.0, "write_gb_s must be positive");
        assert!(res.read_gb_s > 0.0, "read_gb_s must be positive");
        assert!(res.copy_gb_s > 0.0, "copy_gb_s must be positive");
        assert!(res.latency_ns > 0.0, "latency_ns must be positive");
        assert_eq!(res.integrity_errors, 0, "expected zero integrity errors");
        assert!(res.elapsed_secs > 0.0);
        assert!((last_pct - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn memory_benchmark_respects_cancellation() {
        let cancel = AtomicBool::new(true);
        let err = run_memory_benchmark(64, &cancel, |_, _| {}).expect_err("should cancel");
        assert!(matches!(err, HwError::Cancelled));
    }
}
