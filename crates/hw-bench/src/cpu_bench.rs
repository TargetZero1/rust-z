use std::hint::black_box;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aes::Aes256;
use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use flate2::{Compression, write::DeflateEncoder};
use hw_model::{CpuBenchResult, HwError, Result};
use rand_xoshiro::Xoshiro256PlusPlus;
use rand_xoshiro::rand_core::{Rng, SeedableRng};
use rayon::ThreadPoolBuilder;
use sha2::{Digest, Sha256};

/// Fixed deterministic benchmark seed so every machine executes identical workloads.
pub const BENCH_SEED: u64 = 0x5EED_CAFE_BABE_1337;

/// Kernel weights (must sum to 1.0).
const WEIGHT_INTEGER: f64 = 0.30;
const WEIGHT_CRYPTO: f64 = 0.20;
const WEIGHT_FP_MATRIX: f64 = 0.35;
const WEIGHT_CACHE_MEM: f64 = 0.15;

/// Reference single-thread throughput (work-units/sec) calibrated so a modern
/// mid-range core (Intel Core i5-12400F / Ryzen 5 5600X class) scores ~1000 ST
/// under `opt-level = 3`.
const REF_INTEGER_UPS: f64 = 75.0;
const REF_CRYPTO_UPS: f64 = 1730.0;
const REF_FP_MATRIX_UPS: f64 = 148.0;
const REF_CACHE_MEM_UPS: f64 = 90.0;

const CORPUS_SIZE_BYTES: usize = 1024 * 1024; // 1 MiB
const MATRIX_DIM: usize = 128;
const MATRIX_BLOCK: usize = 16;
const CACHE_BUFFER_U32S: usize = (8 * 1024 * 1024) / std::mem::size_of::<u32>(); // 8 MiB
const CACHE_LINE_U32S: usize = 16; // 64 bytes per cache line

struct BenchDatasets {
    lz_corpus: Vec<u8>,
    crypto_buf: Vec<u8>,
    aes_key: [u8; 32],
    mat_a: Vec<f64>,
    mat_b: Vec<f64>,
    pointer_ring: Vec<u32>,
}

impl BenchDatasets {
    fn build() -> Self {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(BENCH_SEED);

        // 1. Deterministic 1 MiB structured corpus for LZ77 + Huffman compression.
        let mut lz_corpus = Vec::with_capacity(CORPUS_SIZE_BYTES);
        let templates: [&[u8]; 6] = [
            b"{\"sensor\":\"cpu_pkg\",\"clock_mhz\":4850.5,\"temp_c\":54.2,\"vcore\":1.215,\"status\":\"optimal\"}\n",
            b"{\"sensor\":\"nvme0\",\"read_mb_s\":7120.4,\"write_mb_s\":6410.8,\"queue_depth\":32,\"temp_c\":43.0}\n",
            b"{\"device\":\"gpu0\",\"arch\":\"Ada\",\"rops\":112,\"pcie\":\"Gen4x16\",\"rebar\":true,\"fan_pct\":38}\n",
            b"RUST-Z-BENCH-RECORD:0001-FFAA-9910-DEADBEEF;payload=deterministic_lz77_window_probe;\n",
            b"frame_id=004291;frametime_us=6944;p99_us=8120;vram_mb=9420;shader_occ=0.9421;\n",
            b"smbios_slot=DIMM_A2;type=DDR5;speed_mts=6000;manufacturer=SK_Hynix;rank=1;ecc=false;\n",
        ];
        let mut seq: u32 = 0;
        while lz_corpus.len() < CORPUS_SIZE_BYTES {
            let pick = (rng.next_u64() as usize) % templates.len();
            let tpl = templates[pick];
            let rem = CORPUS_SIZE_BYTES - lz_corpus.len();
            let take = tpl.len().min(rem);
            lz_corpus.extend_from_slice(&tpl[..take]);
            // Periodically splice deterministic high-entropy bytes so Huffman & literal streams work hard.
            if seq.is_multiple_of(5) && lz_corpus.len() + 32 <= CORPUS_SIZE_BYTES {
                let mut noise = [0u8; 32];
                rng.fill_bytes(&mut noise);
                lz_corpus.extend_from_slice(&noise);
            }
            seq = seq.wrapping_add(1);
        }

        // 2. Deterministic 256 KiB buffer + 256-bit key for SHA-256 + AES-256.
        let mut crypto_buf = vec![0u8; 256 * 1024];
        rng.fill_bytes(&mut crypto_buf);
        let mut aes_key = [0u8; 32];
        rng.fill_bytes(&mut aes_key);

        // 3. Deterministic 128x128 f64 matrices for cache-blocked DGEMM FMA.
        let mat_len = MATRIX_DIM * MATRIX_DIM;
        let mut mat_a = Vec::with_capacity(mat_len);
        let mut mat_b = Vec::with_capacity(mat_len);
        for _ in 0..mat_len {
            let va = ((rng.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) * 2.0 - 1.0;
            let vb = ((rng.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) * 2.0 - 1.0;
            mat_a.push(va);
            mat_b.push(vb);
        }

        // 4. Deterministic 8 MiB single-cycle cache-line pointer-chase ring (Sattolo permutation).
        let num_lines = CACHE_BUFFER_U32S / CACHE_LINE_U32S; // 131_072 cache lines
        let mut line_order: Vec<usize> = (0..num_lines).collect();
        for i in (1..num_lines).rev() {
            let j = (rng.next_u64() as usize) % i;
            line_order.swap(i, j);
        }
        let mut pointer_ring = vec![0u32; CACHE_BUFFER_U32S];
        for idx in 0..num_lines {
            let cur_line = line_order[idx];
            let next_line = line_order[(idx + 1) % num_lines];
            let base = cur_line * CACHE_LINE_U32S;
            pointer_ring[base] = (next_line * CACHE_LINE_U32S) as u32;
            // Fill remaining words of the 64-byte line with deterministic payload for radix mixing.
            for w in 1..CACHE_LINE_U32S {
                pointer_ring[base + w] = rng.next_u32();
            }
        }

        Self {
            lz_corpus,
            crypto_buf,
            aes_key,
            mat_a,
            mat_b,
            pointer_ring,
        }
    }
}

/// Kernel 1: Integer / LZ77 compression (`flate2` default compression over 1 MiB corpus).
fn kernel_integer_lz77(corpus: &[u8]) -> u64 {
    let mut encoder = DeflateEncoder::new(Vec::with_capacity(512 * 1024), Compression::default());
    let _ = encoder.write_all(corpus);
    let compressed = encoder.finish().unwrap_or_default();
    let checksum = compressed
        .iter()
        .step_by(257)
        .fold(compressed.len() as u64, |acc, &b| {
            acc.wrapping_mul(31).wrapping_add(u64::from(b))
        });
    black_box(checksum)
}

/// Kernel 2: Crypto (`sha2::Sha256` + `aes::Aes256` cipher rounds).
fn kernel_crypto(buf: &[u8], key: &[u8; 32], seed_offset: u64) -> u64 {
    let cipher = Aes256::new_from_slice(key).expect("32-byte AES-256 key is always valid");

    // AES-256: 64 parallel blocks * 64 chained rounds = 4096 block encryptions (exercises AES-NI/VAES ILP)
    let mut state_blocks = [Array::from([0u8; 16]); 64];
    for (idx, blk) in state_blocks.iter_mut().enumerate() {
        let start = ((idx * 16) + (seed_offset as usize * 16)) % (buf.len() - 16);
        blk.as_mut_slice().copy_from_slice(&buf[start..start + 16]);
    }
    for _round in 0..64 {
        cipher.encrypt_blocks(&mut state_blocks);
    }

    // SHA-256: hash the 256 KiB buffer + AES output twice, chaining digest forward.
    let mut hasher = Sha256::new();
    hasher.update(buf);
    for blk in &state_blocks {
        hasher.update(blk.as_slice());
    }
    let first = hasher.finalize();

    let mut hasher2 = Sha256::new();
    hasher2.update(first);
    hasher2.update(buf);
    let second = hasher2.finalize();

    let digest_word = u64::from_le_bytes([
        second[0], second[1], second[2], second[3], second[4], second[5], second[6], second[7],
    ]);
    black_box(digest_word)
}

/// Kernel 3: Floating-point cache-blocked 128x128 DGEMM using FMA (`f64::mul_add`).
fn kernel_fp_dgemm(a: &[f64], b: &[f64], c: &mut [f64]) -> u64 {
    c.fill(0.0);
    for ii in (0..MATRIX_DIM).step_by(MATRIX_BLOCK) {
        for kk in (0..MATRIX_DIM).step_by(MATRIX_BLOCK) {
            for jj in (0..MATRIX_DIM).step_by(MATRIX_BLOCK) {
                for i in ii..(ii + MATRIX_BLOCK) {
                    let row_a = i * MATRIX_DIM;
                    let row_c = i * MATRIX_DIM;
                    for k in kk..(kk + MATRIX_BLOCK) {
                        let a_ik = a[row_a + k];
                        let row_b = k * MATRIX_DIM;
                        for j in jj..(jj + MATRIX_BLOCK) {
                            c[row_c + j] = a_ik.mul_add(b[row_b + j], c[row_c + j]);
                        }
                    }
                }
            }
        }
    }

    let mut trace = 0.0f64;
    for i in 0..MATRIX_DIM {
        trace += c[i * MATRIX_DIM + i];
    }
    black_box(trace.to_bits())
}

/// Kernel 4: L2/L3 cache 8 MiB pointer-chase + 256-bucket radix scatter-mix.
fn kernel_cache_mem(ring: &[u32], start_slot: usize) -> u64 {
    // 1. Dependent pointer chase across 8 MiB ring (defeats hardware prefetcher).
    let mut idx = (start_slot * CACHE_LINE_U32S) % ring.len();
    let mut acc: u64 = 0;
    for _ in 0..65_536 {
        let next = ring[idx] as usize;
        acc = acc.wrapping_add(u64::from(ring[idx + 1]));
        idx = next;
    }

    // 2. 256-bucket 8-bit radix histogram + prefix-sum mix over a 64 KiB window.
    let window_len = 16_384; // 64 KiB of u32s
    let window_start = (idx & !0xF) % (ring.len() - window_len);
    let slice = &ring[window_start..window_start + window_len];

    let mut counts = [0u32; 256];
    for &val in slice {
        counts[(val & 0xFF) as usize] += 1;
    }
    let mut running = 0u32;
    for slot in &mut counts {
        let c = *slot;
        *slot = running;
        running = running.wrapping_add(c);
    }

    let mut mix: u64 = acc;
    for &val in slice {
        let b = (val & 0xFF) as usize;
        let pos = counts[b];
        counts[b] = pos.wrapping_add(1);
        mix = mix.wrapping_add(u64::from(pos ^ (val >> 8)));
    }

    black_box(mix)
}

fn check_cancelled(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(HwError::Cancelled)
    } else {
        Ok(())
    }
}

/// Measure single-thread throughput (work units per second) over `budget`.
fn measure_st<F>(budget: Duration, cancel: &AtomicBool, mut work: F) -> Result<f64>
where
    F: FnMut(u64) -> u64,
{
    check_cancelled(cancel)?;
    let start = Instant::now();
    let mut units: u64 = 0;
    let mut sink: u64 = 0;
    loop {
        sink ^= work(units);
        units += 1;
        check_cancelled(cancel)?;
        if start.elapsed() >= budget {
            break;
        }
    }
    black_box(sink);
    let secs = start.elapsed().as_secs_f64().max(1e-6);
    Ok(units as f64 / secs)
}

/// Measure multi-thread aggregate throughput (work units per second) across `threads`
/// using an explicit Rayon thread pool.
fn measure_mt<F>(
    pool: &rayon::ThreadPool,
    threads: usize,
    budget: Duration,
    cancel: &AtomicBool,
    work_factory: F,
) -> Result<f64>
where
    F: Fn(usize, u64) -> u64 + Sync,
{
    check_cancelled(cancel)?;
    let total_units = AtomicU64::new(0);
    let start = Instant::now();

    pool.scope(|s| {
        for tid in 0..threads {
            let total_units = &total_units;
            let work_factory = &work_factory;
            s.spawn(move |_| {
                let mut local_units: u64 = 0;
                let mut sink: u64 = 0;
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    sink ^= work_factory(tid, local_units);
                    local_units += 1;
                    if start.elapsed() >= budget {
                        break;
                    }
                }
                black_box(sink);
                total_units.fetch_add(local_units, Ordering::Relaxed);
            });
        }
    });

    check_cancelled(cancel)?;
    let secs = start.elapsed().as_secs_f64().max(1e-6);
    Ok(total_units.load(Ordering::Relaxed) as f64 / secs)
}

fn score_from_ups(ups: f64, reference_ups: f64) -> f64 {
    ((ups / reference_ups) * 1000.0).max(1.0)
}

fn composite_score(integer: f64, crypto: f64, fp: f64, mem: f64) -> u32 {
    // Weighted geometric mean (standard across industry CPU suites like Geekbench)
    let weighted = integer.powf(WEIGHT_INTEGER)
        * crypto.powf(WEIGHT_CRYPTO)
        * fp.powf(WEIGHT_FP_MATRIX)
        * mem.powf(WEIGHT_CACHE_MEM);
    weighted.round().clamp(1.0, u32::MAX as f64) as u32
}

fn detect_fallback_cpu_name() -> String {
    let raw = raw_cpuid::CpuId::new()
        .get_processor_brand_string()
        .map(|b| b.as_str().trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(hw_win32::cpu_topo::read_registry_cpu_name)
        .unwrap_or_else(|| "System CPU".to_string());
    let cleaned = hw_model::sanitize_cpu_brand(&raw);
    if cleaned.is_empty() {
        "System CPU".to_string()
    } else {
        cleaned
    }
}

/// Run the deterministic 4-kernel Rust-Z CPU benchmark (1T single-core + nT multi-core).
///
/// Runs in ~4–5 seconds total on modern systems and returns calibrated single-core,
/// multi-core, MP ratio, per-kernel sub-scores, and offline reference CPUs from `hw-db`.
pub fn run_cpu_benchmark(
    cancel: &AtomicBool,
    on_progress: impl Fn(f32, &str),
) -> Result<CpuBenchResult> {
    run_cpu_benchmark_with_budget(
        detect_fallback_cpu_name(),
        Duration::from_millis(450),
        Duration::from_millis(550),
        || None,
        cancel,
        on_progress,
    )
}

/// Full-featured variant allowing callers to pass the exact marketing CPU name and
/// an optional live temperature sampler.
pub fn run_cpu_benchmark_with_context(
    cpu_name: String,
    temp_probe: impl Fn() -> Option<f32>,
    cancel: &AtomicBool,
    on_progress: impl Fn(f32, &str),
) -> Result<CpuBenchResult> {
    run_cpu_benchmark_with_budget(
        cpu_name,
        Duration::from_millis(450),
        Duration::from_millis(550),
        temp_probe,
        cancel,
        on_progress,
    )
}

pub(crate) fn run_cpu_benchmark_with_budget(
    cpu_name: String,
    st_budget: Duration,
    mt_budget: Duration,
    temp_probe: impl Fn() -> Option<f32>,
    cancel: &AtomicBool,
    on_progress: impl Fn(f32, &str),
) -> Result<CpuBenchResult> {
    check_cancelled(cancel)?;
    let overall_start = Instant::now();
    let mut peak_temp_c: Option<f32> = None;

    let mut sample_temp = || {
        if let Some(t) = temp_probe() {
            peak_temp_c = Some(peak_temp_c.map_or(t, |cur| cur.max(t)));
        }
    };

    on_progress(0.02, "Preparing deterministic benchmark datasets...");
    let data = BenchDatasets::build();
    sample_temp();

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("rustz-bench-{i}"))
        .build()
        .map_err(|e| HwError::Platform(format!("Failed to build benchmark thread pool: {e}")))?;

    // ------------------- Single-Core (1T) -------------------
    on_progress(0.10, "1T · Integer / LZ77 Compression");
    let int_st_ups = measure_st(st_budget, cancel, |_| kernel_integer_lz77(&data.lz_corpus))?;
    sample_temp();

    on_progress(0.22, "1T · Crypto (SHA-256 + AES-256)");
    let crypto_st_ups = measure_st(st_budget, cancel, |iter| {
        kernel_crypto(&data.crypto_buf, &data.aes_key, iter)
    })?;
    sample_temp();

    on_progress(0.35, "1T · Floating-Point Matrix (128×128 DGEMM FMA)");
    let mut mat_c = vec![0.0f64; MATRIX_DIM * MATRIX_DIM];
    let fp_st_ups = measure_st(st_budget, cancel, |_| {
        kernel_fp_dgemm(&data.mat_a, &data.mat_b, &mut mat_c)
    })?;
    sample_temp();

    on_progress(0.47, "1T · L2/L3 Cache Pointer-Chase & Radix Mix");
    let mem_st_ups = measure_st(st_budget, cancel, |iter| {
        kernel_cache_mem(&data.pointer_ring, (iter as usize).wrapping_mul(997))
    })?;
    sample_temp();

    // ------------------- Multi-Core (nT) -------------------
    on_progress(0.58, "nT · Multi-Core Integer / LZ77 Compression");
    let int_mt_ups = measure_mt(&pool, threads, mt_budget, cancel, |_tid, _iter| {
        kernel_integer_lz77(&data.lz_corpus)
    })?;
    sample_temp();

    on_progress(0.70, "nT · Multi-Core Crypto (SHA-256 + AES-256)");
    let crypto_mt_ups = measure_mt(&pool, threads, mt_budget, cancel, |tid, iter| {
        kernel_crypto(
            &data.crypto_buf,
            &data.aes_key,
            iter.wrapping_add(tid as u64),
        )
    })?;
    sample_temp();

    on_progress(0.82, "nT · Multi-Core Floating-Point DGEMM FMA");
    let fp_mt_ups = measure_mt(&pool, threads, mt_budget, cancel, |_tid, _iter| {
        let mut local_c = vec![0.0f64; MATRIX_DIM * MATRIX_DIM];
        kernel_fp_dgemm(&data.mat_a, &data.mat_b, &mut local_c)
    })?;
    sample_temp();

    on_progress(0.94, "nT · Multi-Core L2/L3 Cache & Radix Mix");
    let mem_mt_ups = measure_mt(&pool, threads, mt_budget, cancel, |tid, iter| {
        kernel_cache_mem(
            &data.pointer_ring,
            (tid.wrapping_mul(4099)).wrapping_add((iter as usize).wrapping_mul(997)),
        )
    })?;
    sample_temp();

    let int_st_f = score_from_ups(int_st_ups, REF_INTEGER_UPS);
    let crypto_st_f = score_from_ups(crypto_st_ups, REF_CRYPTO_UPS);
    let fp_st_f = score_from_ups(fp_st_ups, REF_FP_MATRIX_UPS);
    let mem_st_f = score_from_ups(mem_st_ups, REF_CACHE_MEM_UPS);

    let int_mt_f = score_from_ups(int_mt_ups, REF_INTEGER_UPS);
    let crypto_mt_f = score_from_ups(crypto_mt_ups, REF_CRYPTO_UPS);
    let fp_mt_f = score_from_ups(fp_mt_ups, REF_FP_MATRIX_UPS);
    let mem_mt_f = score_from_ups(mem_mt_ups, REF_CACHE_MEM_UPS);

    let single_core_score = composite_score(int_st_f, crypto_st_f, fp_st_f, mem_st_f);
    let multi_core_score = composite_score(int_mt_f, crypto_mt_f, fp_mt_f, mem_mt_f);
    let mp_ratio = multi_core_score as f32 / single_core_score.max(1) as f32;

    on_progress(1.0, "CPU benchmark complete");

    Ok(CpuBenchResult {
        cpu_name,
        threads_used: threads as u32,
        single_core_score,
        multi_core_score,
        mp_ratio,
        integer_st: int_st_f.round() as u32,
        crypto_st: crypto_st_f.round() as u32,
        fp_matrix_st: fp_st_f.round() as u32,
        cache_mem_st: mem_st_f.round() as u32,
        elapsed_secs: overall_start.elapsed().as_secs_f32(),
        peak_temp_c,
        references: hw_db::cpu_bench_references(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_benchmark_runs_and_returns_valid_scores() {
        let cancel = AtomicBool::new(false);
        let last_pct = std::cell::Cell::new(0.0f32);
        let res = run_cpu_benchmark_with_budget(
            "Test CPU".into(),
            Duration::from_millis(30),
            Duration::from_millis(40),
            || Some(52.5),
            &cancel,
            |pct, _stage| {
                assert!(pct >= last_pct.get());
                last_pct.set(pct);
            },
        )
        .expect("CPU benchmark should succeed");

        assert_eq!(res.cpu_name, "Test CPU");
        assert!(res.threads_used >= 1);
        assert!(res.single_core_score > 0);
        assert!(res.multi_core_score > 0);
        assert!(res.mp_ratio > 0.0);
        assert!(res.integer_st > 0);
        assert!(res.crypto_st > 0);
        assert!(res.fp_matrix_st > 0);
        assert!(res.cache_mem_st > 0);
        assert_eq!(res.peak_temp_c, Some(52.5));
        assert!(!res.references.is_empty());
        assert!((last_pct.get() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn cpu_benchmark_respects_cancellation() {
        let cancel = AtomicBool::new(true);
        let err = run_cpu_benchmark(&cancel, |_, _| {}).expect_err("should cancel");
        assert!(matches!(err, HwError::Cancelled));
    }
}
