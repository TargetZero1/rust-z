use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use hw_model::HwError;
use serde::{Deserialize, Serialize};

const MIN_RAM_MB: usize = 128;
const MAX_RAM_MB: usize = 2048;
const BYTES_PER_MIB: usize = 1024 * 1024;
const RAM_STOP_CHECK_STRIDE: usize = 65_536; // 512 KiB of u64s

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StressMode {
    CpuBurn,
    RamStability,
    Combined,
}

impl StressMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CpuBurn => "cpu_burn",
            Self::RamStability => "ram_stability",
            Self::Combined => "combined",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, HwError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cpu_burn" => Ok(Self::CpuBurn),
            "ram_stability" => Ok(Self::RamStability),
            "combined" => Ok(Self::Combined),
            other => Err(HwError::InvalidInput(format!(
                "Unknown stress mode '{other}'. Expected 'cpu_burn', 'ram_stability', or 'combined'."
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressStatus {
    pub running: bool,
    pub mode: String,
    pub elapsed_secs: f64,
    pub iterations: u64,
    pub errors: u64,
    pub threads: usize,
    pub ram_checked_mb: usize,
    pub status_text: String,
}

impl Default for StressStatus {
    fn default() -> Self {
        Self {
            running: false,
            mode: "idle".to_string(),
            elapsed_secs: 0.0,
            iterations: 0,
            errors: 0,
            threads: 0,
            ram_checked_mb: 0,
            status_text: "Idle — ready to run stability stress test".to_string(),
        }
    }
}

pub struct StressController {
    stop_flag: Arc<AtomicBool>,
    status: Arc<Mutex<StressStatus>>,
    iterations: Arc<AtomicU64>,
    errors: Arc<AtomicU64>,
    start_time: Arc<Mutex<Option<Instant>>>,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

impl Default for StressController {
    fn default() -> Self {
        Self::new()
    }
}

impl StressController {
    pub fn new() -> Self {
        Self {
            stop_flag: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(StressStatus::default())),
            iterations: Arc::new(AtomicU64::new(0)),
            errors: Arc::new(AtomicU64::new(0)),
            start_time: Arc::new(Mutex::new(None)),
            handles: Mutex::new(Vec::new()),
        }
    }

    pub fn start(&self, mode: StressMode, ram_mb: usize) -> StressStatus {
        // Ensure any previous stress workers have exited before spawning new ones.
        let _ = self.stop();

        let num_cpus = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);

        let (cpu_threads, ram_threads, ram_checked_mb) = match mode {
            StressMode::CpuBurn => (num_cpus, 0, 0),
            StressMode::RamStability => (0, num_cpus, ram_mb.clamp(MIN_RAM_MB, MAX_RAM_MB)),
            StressMode::Combined => {
                let cpu_t = (num_cpus / 2).max(1);
                let ram_t = (num_cpus.saturating_sub(cpu_t)).max(1);
                (cpu_t, ram_t, ram_mb.clamp(MIN_RAM_MB, MAX_RAM_MB))
            }
        };
        let total_threads = cpu_threads + ram_threads;

        self.stop_flag.store(false, Ordering::SeqCst);
        self.iterations.store(0, Ordering::SeqCst);
        self.errors.store(0, Ordering::SeqCst);

        {
            let mut st = self.start_time.lock().unwrap_or_else(|e| e.into_inner());
            *st = Some(Instant::now());
        }

        {
            let mut st = self.status.lock().unwrap_or_else(|e| e.into_inner());
            st.running = true;
            st.mode = mode.as_str().to_string();
            st.elapsed_secs = 0.0;
            st.iterations = 0;
            st.errors = 0;
            st.threads = total_threads;
            st.ram_checked_mb = ram_checked_mb;
            st.status_text = format_running_status(mode, total_threads, ram_checked_mb, 0, 0);
        }

        let mut spawned = Vec::with_capacity(total_threads);

        for tid in 0..cpu_threads {
            let stop = Arc::clone(&self.stop_flag);
            let iterations = Arc::clone(&self.iterations);
            let errors = Arc::clone(&self.errors);
            let handle = thread::Builder::new()
                .name(format!("rustz-stress-cpu-{tid}"))
                .spawn(move || cpu_burn_worker(tid, &stop, &iterations, &errors));
            if let Ok(h) = handle {
                spawned.push(h);
            }
        }

        let total_bytes = ram_checked_mb * BYTES_PER_MIB;
        if let Some(per_thread) = total_bytes.checked_div(ram_threads) {
            let bytes_per_thread = per_thread.max(BYTES_PER_MIB);
            let words_per_thread = (bytes_per_thread / std::mem::size_of::<u64>()).max(1024);

            for tid in 0..ram_threads {
                let stop = Arc::clone(&self.stop_flag);
                let iterations = Arc::clone(&self.iterations);
                let errors = Arc::clone(&self.errors);
                let handle = thread::Builder::new()
                    .name(format!("rustz-stress-ram-{tid}"))
                    .spawn(move || {
                        ram_stability_worker(tid, words_per_thread, &stop, &iterations, &errors);
                    });
                if let Ok(h) = handle {
                    spawned.push(h);
                }
            }
        }

        {
            let mut handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
            *handles = spawned;
        }

        self.status()
    }

    pub fn stop(&self) -> StressStatus {
        self.stop_flag.store(true, Ordering::SeqCst);

        let handles: Vec<JoinHandle<()>> = {
            let mut guard = self.handles.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        for handle in handles {
            let _ = handle.join();
        }

        let elapsed = {
            let mut st = self.start_time.lock().unwrap_or_else(|e| e.into_inner());
            let secs = st.map_or(0.0, |t| t.elapsed().as_secs_f64());
            *st = None;
            secs
        };

        let iters = self.iterations.load(Ordering::Relaxed);
        let errs = self.errors.load(Ordering::Relaxed);

        let mut guard = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if guard.running {
            guard.running = false;
            guard.elapsed_secs = elapsed;
            guard.iterations = iters;
            guard.errors = errs;
            guard.status_text = if errs > 0 {
                format!(
                    "Stopped ({}) · {iters} iterations · {errs} ERRORS in {elapsed:.1}s",
                    guard.mode
                )
            } else {
                format!(
                    "Stopped ({}) · {iters} iterations · 0 errors in {elapsed:.1}s",
                    guard.mode
                )
            };
        }
        guard.clone()
    }

    pub fn status(&self) -> StressStatus {
        let mut snapshot = self
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        if snapshot.running {
            let elapsed = self
                .start_time
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .map_or(0.0, |t| t.elapsed().as_secs_f64());
            let iters = self.iterations.load(Ordering::Relaxed);
            let errs = self.errors.load(Ordering::Relaxed);
            snapshot.elapsed_secs = elapsed;
            snapshot.iterations = iters;
            snapshot.errors = errs;
            if let Ok(mode) = StressMode::parse(&snapshot.mode) {
                snapshot.status_text = format_running_status(
                    mode,
                    snapshot.threads,
                    snapshot.ram_checked_mb,
                    iters,
                    errs,
                );
            }
        }
        snapshot
    }
}

impl Drop for StressController {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn format_running_status(
    mode: StressMode,
    threads: usize,
    ram_checked_mb: usize,
    iterations: u64,
    errors: u64,
) -> String {
    let base = match mode {
        StressMode::CpuBurn => {
            format!("CPU Burn active ({threads}T) · {iterations} verified blocks")
        }
        StressMode::RamStability => {
            format!("RAM Stability active ({ram_checked_mb} MiB, {threads}T) · {iterations} sweeps")
        }
        StressMode::Combined => {
            format!(
                "Combined CPU + RAM stress ({ram_checked_mb} MiB, {threads}T) · {iterations} ops"
            )
        }
    };
    if errors > 0 {
        format!("{base} · {errors} ERRORS DETECTED")
    } else {
        base
    }
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Deterministic heavy ALU + FMA + bit-mix kernel block.
/// Returns an exact checksum used to verify computational stability under full load.
fn cpu_burn_block(seed: u64) -> u64 {
    let seed = black_box(seed);
    let mut i0 = seed ^ 0xA5A5_5A5A_1234_5678;
    let mut i1 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut i2 = seed.rotate_left(23) ^ 0xDEAD_BEEF_CAFE_BABE;
    let mut i3 = !seed;

    let mut f0 = 1.000_000_119_209_289_6_f64;
    let mut f1 = -0.750_000_238_418_579_1_f64;
    let mut f2 = 0.625_000_059_604_644_8_f64;
    let mut f3 = -0.375_000_119_209_289_6_f64;

    const BLOCK_ITERS: u32 = 8_192;
    for step in 0..BLOCK_ITERS {
        // Integer + bit-mix lane
        i0 = i0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        i1 = i1.rotate_left(13) ^ i0.wrapping_add(u64::from(step));
        i2 = i2.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ (i1 >> 17);
        i3 = i3.rotate_right(19).wrapping_add(i2 ^ 0x55AA_33CC_0F0F_F0F0);

        // Bounded FMA lane (stays strictly finite, exercises FP/FMA execution units)
        f0 = f0.mul_add(0.999_938_964_843_75, 0.000_122_070_312_5);
        f1 = f1.mul_add(-0.999_877_929_687_5, f0 * 0.25);
        f2 = f2.mul_add(0.999_908_447_265_625, -f1 * 0.25);
        f3 = f3.mul_add(-0.999_969_482_421_875, f2 * 0.25);
    }

    let mix = splitmix64(i0 ^ i1.rotate_left(7) ^ i2.rotate_left(19) ^ i3.rotate_left(31))
        ^ f0.to_bits().rotate_left(5)
        ^ f1.to_bits().rotate_left(13)
        ^ f2.to_bits().rotate_left(29)
        ^ f3.to_bits().rotate_left(43);

    black_box(mix)
}

fn cpu_burn_worker(tid: usize, stop: &AtomicBool, iterations: &AtomicU64, errors: &AtomicU64) {
    let seed_a = 0xCAFE_BABE_1337_0001_u64 ^ ((tid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let seed_b = 0xFEED_FACE_DEAD_BEEF_u64 ^ ((tid as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));

    let golden_a = cpu_burn_block(seed_a);
    let golden_b = cpu_burn_block(seed_b);

    let mut toggle = false;
    while !stop.load(Ordering::Relaxed) {
        let (seed, golden) = if toggle {
            (seed_b, golden_b)
        } else {
            (seed_a, golden_a)
        };
        toggle = !toggle;

        let got = cpu_burn_block(seed);
        if got != golden {
            errors.fetch_add(1, Ordering::Relaxed);
        }
        iterations.fetch_add(1, Ordering::Relaxed);
    }
}

fn ram_stability_worker(
    tid: usize,
    words: usize,
    stop: &AtomicBool,
    iterations: &AtomicU64,
    errors: &AtomicU64,
) {
    let mut buf = vec![0u64; words];
    let mut sweep: u64 = 0;

    while !stop.load(Ordering::Relaxed) {
        let mode = sweep % 3;
        let sm_seed = (tid as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(sweep.wrapping_mul(0xBF58_476D_1CE4_E5B9));

        // Write pass
        let mut aborted = false;
        let mut sm_state = sm_seed;
        for chunk in buf.chunks_mut(RAM_STOP_CHECK_STRIDE) {
            if stop.load(Ordering::Relaxed) {
                aborted = true;
                break;
            }
            match mode {
                0 => chunk.fill(0xAAAA_AAAA_AAAA_AAAA),
                1 => chunk.fill(0x5555_5555_5555_5555),
                _ => {
                    for slot in chunk.iter_mut() {
                        sm_state = splitmix64(sm_state);
                        *slot = sm_state;
                    }
                }
            }
        }
        if aborted {
            break;
        }
        black_box(buf.first().copied().unwrap_or(0));
        black_box(buf.last().copied().unwrap_or(0));

        // Verify pass
        let mut sm_check = sm_seed;
        let mut local_errors: u64 = 0;
        for chunk in buf.chunks(RAM_STOP_CHECK_STRIDE) {
            if stop.load(Ordering::Relaxed) {
                aborted = true;
                break;
            }
            match mode {
                0 => {
                    for &w in chunk {
                        if w != 0xAAAA_AAAA_AAAA_AAAA {
                            local_errors += 1;
                        }
                    }
                }
                1 => {
                    for &w in chunk {
                        if w != 0x5555_5555_5555_5555 {
                            local_errors += 1;
                        }
                    }
                }
                _ => {
                    for &w in chunk {
                        sm_check = splitmix64(sm_check);
                        if w != sm_check {
                            local_errors += 1;
                        }
                    }
                }
            }
        }

        if local_errors > 0 {
            errors.fetch_add(local_errors, Ordering::Relaxed);
        }
        if aborted {
            break;
        }

        iterations.fetch_add(1, Ordering::Relaxed);
        sweep = sweep.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn cpu_burn_runs_verifies_golden_and_stops_cleanly() {
        let controller = StressController::new();
        let started = controller.start(StressMode::CpuBurn, 256);
        assert!(started.running);
        assert_eq!(started.mode, "cpu_burn");
        assert!(started.threads >= 1);
        assert_eq!(started.ram_checked_mb, 0);

        thread::sleep(Duration::from_millis(150));

        let live = controller.status();
        assert!(live.running);
        assert!(
            live.iterations > 0,
            "expected completed CPU burn iterations after 150ms"
        );
        assert_eq!(live.errors, 0, "expected zero CPU burn checksum errors");
        assert!(live.elapsed_secs > 0.0);

        let stopped = controller.stop();
        assert!(!stopped.running);
        assert!(stopped.iterations > 0);
        assert_eq!(stopped.errors, 0);
    }

    #[test]
    fn stress_mode_parsing_handles_valid_and_invalid_inputs() {
        assert_eq!(StressMode::parse("cpu_burn").unwrap(), StressMode::CpuBurn);
        assert_eq!(
            StressMode::parse("ram_stability").unwrap(),
            StressMode::RamStability
        );
        assert_eq!(StressMode::parse("combined").unwrap(), StressMode::Combined);
        assert!(StressMode::parse("invalid_mode").is_err());
    }
}
