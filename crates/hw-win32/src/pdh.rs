use crate::handle::OwnedPdhQuery;
use hw_model::{HwError, Result};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

#[derive(Debug, Clone, Default)]
pub struct PdhSample {
    /// Total `\Processor Information(_Total)\% Processor Performance` (e.g., 118.5 means 118.5% of base clock).
    pub total_cpu_perf_pct: Option<f32>,
    /// Total `\Processor Information(_Total)\% Processor Utility`.
    pub total_cpu_util_pct: Option<f32>,
    /// Per-logical-processor `(logical_index, perf_pct)`.
    pub per_logical_perf_pct: Vec<(u32, f32)>,
    /// Per-logical-processor `(logical_index, util_pct)`.
    pub per_logical_util_pct: Vec<(u32, f32)>,
    /// System-wide GPU dedicated VRAM used (bytes) across adapters.
    pub gpu_vram_used_bytes: Option<u64>,
    /// Per-adapter LUID `(low, high) -> dedicated_vram_used_bytes`.
    pub gpu_vram_by_luid: HashMap<(u32, i32), u64>,
    /// Peak GPU engine utilization across engine types (0..=100%), matching Task Manager.
    pub gpu_util_pct: Option<f32>,
}

/// Safe RAII wrapper around a Windows PDH performance query.
pub struct PdhSampler {
    query: OwnedPdhQuery,
    cpu_perf: Option<PDH_HCOUNTER>,
    cpu_util: Option<PDH_HCOUNTER>,
    gpu_vram: Option<PDH_HCOUNTER>,
    gpu_engine: Option<PDH_HCOUNTER>,
    primed_at: Instant,
    has_sampled_once: bool,
}

// SAFETY: All PDH handles belong exclusively to this `PdhSampler` and are accessed via `&mut self`.
unsafe impl Send for PdhSampler {}

impl PdhSampler {
    /// Create and prime a new `PdhSampler`. Gracefully tolerates any missing/unavailable counters.
    pub fn new() -> Result<Self> {
        unsafe {
            let mut query_raw = PDH_HQUERY::default();
            let status = PdhOpenQueryW(PCWSTR::null(), 0, &mut query_raw);
            if status != 0 {
                return Err(HwError::Platform(format!(
                    "PdhOpenQueryW failed with status 0x{status:08X}"
                )));
            }
            let query = OwnedPdhQuery::new(query_raw);

            let cpu_perf = add_counter(
                query.as_raw(),
                w!(r"\Processor Information(*)\% Processor Performance"),
            );
            let cpu_util = add_counter(
                query.as_raw(),
                w!(r"\Processor Information(*)\% Processor Utility"),
            );
            let gpu_vram = add_counter(
                query.as_raw(),
                w!(r"\GPU Adapter Memory(*)\Dedicated Usage"),
            );
            let gpu_engine =
                add_counter(query.as_raw(), w!(r"\GPU Engine(*)\Utilization Percentage"));

            // Prime the first sample so rate-based counters can compute deltas on the next call.
            let _ = PdhCollectQueryData(query.as_raw());

            Ok(Self {
                query,
                cpu_perf,
                cpu_util,
                gpu_vram,
                gpu_engine,
                primed_at: Instant::now(),
                has_sampled_once: false,
            })
        }
    }

    /// Collect a fresh PDH telemetry sample.
    /// On the very first call after `new()`, waits up to 85 ms if needed so rate counters have valid deltas.
    pub fn sample(&mut self) -> PdhSample {
        if !self.has_sampled_once {
            let min_prime = Duration::from_millis(85);
            let elapsed = self.primed_at.elapsed();
            if elapsed < min_prime {
                std::thread::sleep(min_prime - elapsed);
            }
            self.has_sampled_once = true;
        }

        let status = unsafe { PdhCollectQueryData(self.query.as_raw()) };
        if status != 0 {
            return PdhSample::default();
        }

        let mut out = PdhSample::default();

        if let Some(c) = self.cpu_perf {
            let items = read_counter_array(c);
            for (name, val) in items {
                if !val.is_finite() || val <= 0.0 {
                    continue;
                }
                let val_f = val as f32;
                if name.eq_ignore_ascii_case("_Total") {
                    out.total_cpu_perf_pct = Some(val_f);
                } else if let Some(idx) = parse_proc_info_instance(&name) {
                    out.per_logical_perf_pct.push((idx, val_f));
                }
            }
            out.per_logical_perf_pct.sort_by_key(|&(i, _)| i);
        }

        if let Some(c) = self.cpu_util {
            let items = read_counter_array(c);
            for (name, val) in items {
                if !val.is_finite() || val < 0.0 {
                    continue;
                }
                let val_f = (val as f32).clamp(0.0, 100.0);
                if name.eq_ignore_ascii_case("_Total") {
                    out.total_cpu_util_pct = Some(val_f);
                } else if let Some(idx) = parse_proc_info_instance(&name) {
                    out.per_logical_util_pct.push((idx, val_f));
                }
            }
            out.per_logical_util_pct.sort_by_key(|&(i, _)| i);
        }

        if let Some(c) = self.gpu_vram {
            let items = read_counter_array(c);
            let mut total_bytes: u64 = 0;
            let mut any = false;
            for (name, val) in items {
                if !val.is_finite() || val < 0.0 {
                    continue;
                }
                let bytes = val as u64;
                any = true;
                total_bytes = total_bytes.saturating_add(bytes);
                if let Some(luid) = parse_gpu_luid(&name) {
                    *out.gpu_vram_by_luid.entry(luid).or_insert(0) += bytes;
                }
            }
            if any {
                out.gpu_vram_used_bytes = Some(total_bytes);
            }
        }

        if let Some(c) = self.gpu_engine {
            let items = read_counter_array(c);
            // Aggregate utilization per engine type (3D, Copy, VideoDecode, etc.) and take the max.
            let mut per_engine_type: HashMap<String, f64> = HashMap::new();
            for (name, val) in items {
                if !val.is_finite() || val < 0.0 {
                    continue;
                }
                let eng = extract_engtype(&name);
                *per_engine_type.entry(eng).or_insert(0.0) += val;
            }
            if let Some(peak) = per_engine_type.values().copied().reduce(f64::max) {
                out.gpu_util_pct = Some((peak as f32).clamp(0.0, 100.0));
            }
        }

        out
    }
}

unsafe fn add_counter(query: PDH_HQUERY, path: PCWSTR) -> Option<PDH_HCOUNTER> {
    let mut counter = PDH_HCOUNTER::default();
    let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
    if status == 0 { Some(counter) } else { None }
}

fn read_counter_array(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let mut buf_size: u32 = 0;
        let mut item_count: u32 = 0;
        let status = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            None,
        );
        if status != PDH_MORE_DATA || buf_size == 0 {
            return Vec::new();
        }

        // Allocate 8-byte-aligned buffer suitable for PDH_FMT_COUNTERVALUE_ITEM_W.
        let u64_len = (buf_size as usize).div_ceil(std::mem::size_of::<u64>());
        let mut aligned_buf = vec![0u64; u64_len];
        let ptr = aligned_buf
            .as_mut_ptr()
            .cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let status2 = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            Some(ptr),
        );
        if status2 != 0 || item_count == 0 {
            return Vec::new();
        }

        let items = std::slice::from_raw_parts(ptr, item_count as usize);
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let cstatus = item.FmtValue.CStatus;
            if cstatus != PDH_CSTATUS_VALID_DATA && cstatus != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            if item.szName.0.is_null() {
                continue;
            }
            let name = item.szName.to_string().unwrap_or_default();
            let val = item.FmtValue.Anonymous.doubleValue;
            out.push((name, val));
        }
        out
    }
}

/// Parse `"0,3"` -> `Some(3)`, `"1,2"` -> `Some(66)`, skipping `"0,_Total"` and `"_Total"`.
fn parse_proc_info_instance(name: &str) -> Option<u32> {
    let (grp_s, idx_s) = name.split_once(',')?;
    let grp: u32 = grp_s.trim().parse().ok()?;
    let idx: u32 = idx_s.trim().parse().ok()?;
    Some(grp * 64 + idx)
}

/// Parse `"luid_0x00000000_0x00012ABC_phys_0"` -> `Some((low, high))`.
fn parse_gpu_luid(instance: &str) -> Option<(u32, i32)> {
    let lower = instance.to_ascii_lowercase();
    let pos = lower.find("luid_0x")?;
    let rest = &lower[pos + 5..];
    let mut parts = rest.split('_');
    let high_hex = parts.next()?.strip_prefix("0x")?;
    let low_hex = parts.next()?.strip_prefix("0x")?;
    let high = u32::from_str_radix(high_hex, 16).ok()? as i32;
    let low = u32::from_str_radix(low_hex, 16).ok()?;
    Some((low, high))
}

/// Extract `engtype_3D`, `engtype_Copy`, etc. from GPU Engine instance name.
fn extract_engtype(instance: &str) -> String {
    if let Some(idx) = instance.find("engtype_") {
        instance[idx + 8..].to_string()
    } else {
        "Other".to_string()
    }
}
