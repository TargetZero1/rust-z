#![forbid(unsafe_code)]

pub mod cpu_bench;
pub mod disk_bench;

pub use cpu_bench::{BENCH_SEED, run_cpu_benchmark, run_cpu_benchmark_with_context};
pub use disk_bench::{estimate_disk_wear, preset_rows, run_disk_benchmark};
