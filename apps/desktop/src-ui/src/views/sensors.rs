use crate::components::oscilloscope::{OscilloscopeCanvas, SparklineCanvas, TraceSeries};
use crate::state::{AppState, TelemetryHistory};
use crate::tauri_api::{self, LiveTelemetrySample, SystemSnapshot};
use leptos::prelude::*;
use std::collections::VecDeque;
use wasm_bindgen::JsValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SensorCategory {
    All,
    Cpu,
    Gpu,
    Memory,
    Storage,
    Power,
}

impl SensorCategory {
    const ALL: [Self; 6] = [
        Self::All,
        Self::Cpu,
        Self::Gpu,
        Self::Memory,
        Self::Storage,
        Self::Power,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Cpu => "CPU",
            Self::Gpu => "GPU",
            Self::Memory => "Memory",
            Self::Storage => "Storage",
            Self::Power => "Power",
        }
    }

    fn badge_class(self) -> &'static str {
        match self {
            Self::Cpu => "sensor-cat-badge cat-cpu",
            Self::Gpu => "sensor-cat-badge cat-gpu",
            Self::Memory => "sensor-cat-badge cat-memory",
            Self::Storage => "sensor-cat-badge cat-storage",
            Self::Power => "sensor-cat-badge cat-power",
            Self::All => "sensor-cat-badge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiveSensorKind {
    CpuLoad,
    CpuClock,
    CpuTemp,
    RamUsed,
    GpuTemp,
    GpuHotspot,
    GpuClock,
    GpuPower,
    GpuLoad,
    GpuFan,
    GpuVram,
    SsdTemp,
    BatteryPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StaticSensorKind {
    DimmSpeed,
    DimmVoltage,
    GpuMemClock,
    SsdHealth,
    BatteryHealth,
    CpuPackagePower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SensorRowSource {
    Live(LiveSensorKind),
    Static(StaticSensorKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SensorSpec {
    id: &'static str,
    category: SensorCategory,
    secondary_category: Option<SensorCategory>,
    name: &'static str,
    unit: &'static str,
    color: &'static str,
    fixed_min: Option<i32>,
    fixed_max: Option<i32>,
    decimals: u8,
    source: SensorRowSource,
}

const SENSOR_SPECS: [SensorSpec; 19] = [
    SensorSpec {
        id: "cpu_load",
        category: SensorCategory::Cpu,
        secondary_category: None,
        name: "CPU Package Load",
        unit: "%",
        color: "#e8652c",
        fixed_min: Some(0),
        fixed_max: Some(100),
        decimals: 0,
        source: SensorRowSource::Live(LiveSensorKind::CpuLoad),
    },
    SensorSpec {
        id: "cpu_clock",
        category: SensorCategory::Cpu,
        secondary_category: None,
        name: "CPU Effective Clock",
        unit: " GHz",
        color: "#6fa8dc",
        fixed_min: Some(0),
        fixed_max: None,
        decimals: 2,
        source: SensorRowSource::Live(LiveSensorKind::CpuClock),
    },
    SensorSpec {
        id: "cpu_temp",
        category: SensorCategory::Cpu,
        secondary_category: None,
        name: "CPU Package Temp",
        unit: "°C",
        color: "#f59e0b",
        fixed_min: Some(20),
        fixed_max: Some(105),
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::CpuTemp),
    },
    SensorSpec {
        id: "cpu_pkg_power",
        category: SensorCategory::Power,
        secondary_category: Some(SensorCategory::Cpu),
        name: "CPU Package Power",
        unit: " W",
        color: "#a855f7",
        fixed_min: None,
        fixed_max: None,
        decimals: 1,
        source: SensorRowSource::Static(StaticSensorKind::CpuPackagePower),
    },
    SensorSpec {
        id: "ram_used",
        category: SensorCategory::Memory,
        secondary_category: None,
        name: "RAM Utilization",
        unit: "%",
        color: "#3ec47c",
        fixed_min: Some(0),
        fixed_max: Some(100),
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::RamUsed),
    },
    SensorSpec {
        id: "dimm_speed",
        category: SensorCategory::Memory,
        secondary_category: None,
        name: "Configured Memory Speed",
        unit: " MT/s",
        color: "#3ec47c",
        fixed_min: None,
        fixed_max: None,
        decimals: 0,
        source: SensorRowSource::Static(StaticSensorKind::DimmSpeed),
    },
    SensorSpec {
        id: "dimm_voltage",
        category: SensorCategory::Memory,
        secondary_category: Some(SensorCategory::Power),
        name: "DIMM Operating Voltage",
        unit: " V",
        color: "#3ec47c",
        fixed_min: None,
        fixed_max: None,
        decimals: 2,
        source: SensorRowSource::Static(StaticSensorKind::DimmVoltage),
    },
    SensorSpec {
        id: "gpu_temp",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Core Temp",
        unit: "°C",
        color: "#e8652c",
        fixed_min: Some(20),
        fixed_max: Some(100),
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::GpuTemp),
    },
    SensorSpec {
        id: "gpu_hotspot",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Hotspot Temp",
        unit: "°C",
        color: "#e25858",
        fixed_min: Some(20),
        fixed_max: Some(110),
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::GpuHotspot),
    },
    SensorSpec {
        id: "gpu_clock",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Core Clock",
        unit: " MHz",
        color: "#6fa8dc",
        fixed_min: Some(0),
        fixed_max: None,
        decimals: 0,
        source: SensorRowSource::Live(LiveSensorKind::GpuClock),
    },
    SensorSpec {
        id: "gpu_mem_clock",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Memory Clock",
        unit: " MHz",
        color: "#6fa8dc",
        fixed_min: None,
        fixed_max: None,
        decimals: 0,
        source: SensorRowSource::Static(StaticSensorKind::GpuMemClock),
    },
    SensorSpec {
        id: "gpu_power",
        category: SensorCategory::Power,
        secondary_category: Some(SensorCategory::Gpu),
        name: "GPU Board Power",
        unit: " W",
        color: "#a855f7",
        fixed_min: Some(0),
        fixed_max: None,
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::GpuPower),
    },
    SensorSpec {
        id: "gpu_load",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Core Load",
        unit: "%",
        color: "#e8652c",
        fixed_min: Some(0),
        fixed_max: Some(100),
        decimals: 0,
        source: SensorRowSource::Live(LiveSensorKind::GpuLoad),
    },
    SensorSpec {
        id: "gpu_fan",
        category: SensorCategory::Gpu,
        secondary_category: None,
        name: "GPU Fan Duty",
        unit: "%",
        color: "#38bdf8",
        fixed_min: Some(0),
        fixed_max: Some(100),
        decimals: 0,
        source: SensorRowSource::Live(LiveSensorKind::GpuFan),
    },
    SensorSpec {
        id: "gpu_vram",
        category: SensorCategory::Gpu,
        secondary_category: Some(SensorCategory::Memory),
        name: "GPU VRAM Dedicated",
        unit: " GB",
        color: "#818cf8",
        fixed_min: Some(0),
        fixed_max: None,
        decimals: 2,
        source: SensorRowSource::Live(LiveSensorKind::GpuVram),
    },
    SensorSpec {
        id: "ssd_temp",
        category: SensorCategory::Storage,
        secondary_category: None,
        name: "Primary SSD Temp",
        unit: "°C",
        color: "#ec4899",
        fixed_min: Some(20),
        fixed_max: Some(90),
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::SsdTemp),
    },
    SensorSpec {
        id: "ssd_health",
        category: SensorCategory::Storage,
        secondary_category: None,
        name: "Primary SSD Health",
        unit: "%",
        color: "#3ec47c",
        fixed_min: None,
        fixed_max: None,
        decimals: 0,
        source: SensorRowSource::Static(StaticSensorKind::SsdHealth),
    },
    SensorSpec {
        id: "bat_power",
        category: SensorCategory::Power,
        secondary_category: None,
        name: "Battery Power Rate",
        unit: " W",
        color: "#e0a22e",
        fixed_min: Some(0),
        fixed_max: None,
        decimals: 1,
        source: SensorRowSource::Live(LiveSensorKind::BatteryPower),
    },
    SensorSpec {
        id: "bat_health",
        category: SensorCategory::Power,
        secondary_category: None,
        name: "Battery Wear / Health",
        unit: "%",
        color: "#3ec47c",
        fixed_min: None,
        fixed_max: None,
        decimals: 1,
        source: SensorRowSource::Static(StaticSensorKind::BatteryHealth),
    },
];

fn live_ring(h: &TelemetryHistory, kind: LiveSensorKind) -> &VecDeque<f32> {
    match kind {
        LiveSensorKind::CpuLoad => &h.cpu_load,
        LiveSensorKind::CpuClock => &h.cpu_clock_ghz,
        LiveSensorKind::CpuTemp => &h.cpu_temp,
        LiveSensorKind::RamUsed => &h.ram_pct,
        LiveSensorKind::GpuTemp => &h.gpu_temp,
        LiveSensorKind::GpuHotspot => &h.gpu_hotspot,
        LiveSensorKind::GpuClock => &h.gpu_clock_mhz,
        LiveSensorKind::GpuPower => &h.gpu_power_w,
        LiveSensorKind::GpuLoad => &h.gpu_load_pct,
        LiveSensorKind::GpuFan => &h.gpu_fan_pct,
        LiveSensorKind::GpuVram => &h.gpu_vram_gb,
        LiveSensorKind::SsdTemp => &h.ssd_temp,
        LiveSensorKind::BatteryPower => &h.battery_power_w,
    }
}

fn ring_stats(q: &VecDeque<f32>) -> Option<(f32, f32, f32, f32)> {
    if q.is_empty() {
        return None;
    }
    let cur = *q.back()?;
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    let mut sum = 0.0f32;
    for &v in q {
        if v < min {
            min = v;
        }
        if v > max {
            max = v;
        }
        sum += v;
    }
    Some((cur, min, sum / q.len() as f32, max))
}

fn fmt_val(v: f32, unit: &str, decimals: u8) -> String {
    match decimals {
        0 => format!("{v:.0}{unit}"),
        1 => format!("{v:.1}{unit}"),
        _ => format!("{v:.2}{unit}"),
    }
}

fn static_sensor_value(
    snap: Option<&SystemSnapshot>,
    kind: StaticSensorKind,
) -> Option<(String, String)> {
    let s = snap?;
    match kind {
        StaticSensorKind::DimmSpeed => {
            if s.memory.configured_mts == 0 {
                return None;
            }
            let detail = if s.memory.rated_max_mts > s.memory.configured_mts {
                format!("Rated {} MT/s", s.memory.rated_max_mts)
            } else if s.memory.xmp_expo_active {
                "XMP/EXPO Active".to_string()
            } else {
                s.memory.mem_type.clone()
            };
            Some((format!("{} MT/s", s.memory.configured_mts), detail))
        }
        StaticSensorKind::DimmVoltage => {
            let mv = s
                .memory
                .slots
                .iter()
                .filter(|slot| slot.populated)
                .find_map(|slot| slot.voltage_mv)?;
            Some((format!("{:.2} V", mv as f32 / 1000.0), format!("{mv} mV")))
        }
        StaticSensorKind::GpuMemClock => {
            let gpu = s.gpus.first()?;
            let clk = gpu.mem_clock_mhz?;
            Some((format!("{clk} MHz"), gpu.vram_type.clone()))
        }
        StaticSensorKind::SsdHealth => {
            let drive = s.drives.first()?;
            let pct = drive.health_pct?;
            Some((format!("{pct}%"), drive.model.clone()))
        }
        StaticSensorKind::BatteryHealth => {
            if !s.battery.present {
                return None;
            }
            Some((
                format!("{:.1}%", s.battery.health_pct),
                format!(
                    "Grade {} · Wear {:.1}%",
                    s.battery.grade, s.battery.wear_pct
                ),
            ))
        }
        StaticSensorKind::CpuPackagePower => {
            let w = s.cpu.package_power_w?;
            let detail = s
                .cpu
                .tdp_watts
                .map(|t| format!("TDP {t} W"))
                .unwrap_or_else(|| "Snapshot".to_string());
            Some((format!("{w:.1} W"), detail))
        }
    }
}

fn is_sensor_available(
    spec: SensorSpec,
    h: &TelemetryHistory,
    snap: Option<&SystemSnapshot>,
) -> bool {
    match spec.source {
        SensorRowSource::Live(kind) => match kind {
            LiveSensorKind::CpuLoad | LiveSensorKind::CpuClock | LiveSensorKind::RamUsed => true,
            LiveSensorKind::CpuTemp
            | LiveSensorKind::GpuTemp
            | LiveSensorKind::GpuHotspot
            | LiveSensorKind::GpuClock
            | LiveSensorKind::GpuPower
            | LiveSensorKind::GpuLoad
            | LiveSensorKind::GpuFan
            | LiveSensorKind::GpuVram
            | LiveSensorKind::SsdTemp
            | LiveSensorKind::BatteryPower => !live_ring(h, kind).is_empty(),
        },
        SensorRowSource::Static(kind) => static_sensor_value(snap, kind).is_some(),
    }
}

fn sensor_matches_category(spec: SensorSpec, cat: SensorCategory) -> bool {
    cat == SensorCategory::All || spec.category == cat || spec.secondary_category == Some(cat)
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt_ring_val(q: &VecDeque<f32>, row_idx: usize, max_len: usize, decimals: usize) -> String {
    if q.is_empty() {
        return String::new();
    }
    let offset = max_len.saturating_sub(q.len());
    if row_idx < offset {
        return String::new();
    }
    match q.get(row_idx - offset) {
        Some(v) => format!("{v:.prec$}", prec = decimals),
        None => String::new(),
    }
}

fn build_telemetry_csv(
    h: &TelemetryHistory,
    snap: Option<&SystemSnapshot>,
    live: Option<&LiveTelemetrySample>,
    poll_ms: u32,
) -> String {
    let mut out = String::with_capacity(8192);
    let now_ms = live
        .map(|s| s.timestamp_ms as f64)
        .unwrap_or_else(js_sys::Date::now);
    let step_ms = if poll_ms == 0 {
        1000.0
    } else {
        f64::from(poll_ms)
    };

    let rings: [&VecDeque<f32>; 13] = [
        &h.cpu_load,
        &h.cpu_clock_ghz,
        &h.cpu_temp,
        &h.ram_pct,
        &h.gpu_temp,
        &h.gpu_hotspot,
        &h.gpu_clock_mhz,
        &h.gpu_power_w,
        &h.gpu_load_pct,
        &h.gpu_fan_pct,
        &h.gpu_vram_gb,
        &h.ssd_temp,
        &h.battery_power_w,
    ];
    let max_len = rings.iter().map(|r| r.len()).max().unwrap_or(0);

    out.push_str(
        "timestamp_utc,sample_index,cpu_load_pct,cpu_clock_ghz,cpu_temp_c,ram_used_pct,\
         gpu_temp_c,gpu_hotspot_c,gpu_clock_mhz,gpu_power_w,gpu_load_pct,gpu_fan_pct,\
         gpu_vram_gb,primary_ssd_temp_c,battery_power_w\n",
    );

    for idx in 0..max_len {
        let back_steps = (max_len - 1 - idx) as f64;
        let ts_ms = now_ms - back_steps * step_ms;
        let iso = String::from(js_sys::Date::new(&JsValue::from_f64(ts_ms)).to_iso_string());

        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            iso,
            idx + 1,
            opt_ring_val(&h.cpu_load, idx, max_len, 1),
            opt_ring_val(&h.cpu_clock_ghz, idx, max_len, 3),
            opt_ring_val(&h.cpu_temp, idx, max_len, 1),
            opt_ring_val(&h.ram_pct, idx, max_len, 1),
            opt_ring_val(&h.gpu_temp, idx, max_len, 1),
            opt_ring_val(&h.gpu_hotspot, idx, max_len, 1),
            opt_ring_val(&h.gpu_clock_mhz, idx, max_len, 0),
            opt_ring_val(&h.gpu_power_w, idx, max_len, 1),
            opt_ring_val(&h.gpu_load_pct, idx, max_len, 1),
            opt_ring_val(&h.gpu_fan_pct, idx, max_len, 0),
            opt_ring_val(&h.gpu_vram_gb, idx, max_len, 2),
            opt_ring_val(&h.ssd_temp, idx, max_len, 1),
            opt_ring_val(&h.battery_power_w, idx, max_len, 2),
        ));
    }

    if let Some(s) = snap {
        out.push_str("\n# Snapshot Static Sensors\ncategory,sensor,value,detail\n");
        out.push_str(&format!(
            "CPU,Processor,{},{}C/{}T\n",
            csv_escape(&s.cpu.brand),
            s.cpu.physical_cores,
            s.cpu.logical_threads
        ));
        if let Some((val, detail)) = static_sensor_value(Some(s), StaticSensorKind::DimmSpeed) {
            out.push_str(&format!(
                "Memory,Configured Memory Speed,{},{}\n",
                csv_escape(&val),
                csv_escape(&detail)
            ));
        }
        if let Some((val, detail)) = static_sensor_value(Some(s), StaticSensorKind::DimmVoltage) {
            out.push_str(&format!(
                "Memory,DIMM Operating Voltage,{},{}\n",
                csv_escape(&val),
                csv_escape(&detail)
            ));
        }
        if let Some((val, detail)) = static_sensor_value(Some(s), StaticSensorKind::GpuMemClock) {
            out.push_str(&format!(
                "GPU,GPU Memory Clock,{},{}\n",
                csv_escape(&val),
                csv_escape(&detail)
            ));
        }
        if let Some((val, detail)) = static_sensor_value(Some(s), StaticSensorKind::SsdHealth) {
            out.push_str(&format!(
                "Storage,Primary SSD Health,{},{}\n",
                csv_escape(&val),
                csv_escape(&detail)
            ));
        }
        if let Some((val, detail)) = static_sensor_value(Some(s), StaticSensorKind::BatteryHealth) {
            out.push_str(&format!(
                "Power,Battery Health,{},{}\n",
                csv_escape(&val),
                csv_escape(&detail)
            ));
        }
        out.push_str(&format!(
            "Power,Active Power Plan,{},\n",
            csv_escape(&s.battery.power_plan)
        ));
    }

    out
}

#[derive(Debug, Clone)]
struct DiagnosticPill {
    label: &'static str,
    value: String,
    sev_class: &'static str,
}

fn compute_bottlenecks(
    snap: Option<&SystemSnapshot>,
    live: Option<&LiveTelemetrySample>,
) -> Vec<DiagnosticPill> {
    let mut pills = Vec::with_capacity(6);

    // 1. CPU Load
    let cpu_pct = live
        .map(|l| l.cpu_usage_pct)
        .or_else(|| snap.map(|s| s.cpu.usage_pct));
    let (cpu_val, cpu_sev) = match cpu_pct {
        Some(p) if p >= 92.0 => (format!("Saturated ({p:.0}%)"), "sev-critical"),
        Some(p) if p >= 75.0 => (format!("High Load ({p:.0}%)"), "sev-caution"),
        Some(p) if p >= 20.0 => (format!("Active ({p:.0}%)"), "sev-info"),
        Some(p) => (format!("Idle ({p:.0}%)"), "sev-optimal"),
        None => ("Sampling…".to_string(), "sev-info"),
    };
    pills.push(DiagnosticPill {
        label: "CPU Load",
        value: cpu_val,
        sev_class: cpu_sev,
    });

    // 2. GPU PerfCap
    let gpu = snap.and_then(|s| s.gpus.first());
    let (gpu_cap_val, gpu_cap_sev) = match gpu {
        Some(g) => match g.perf_cap_reason.as_deref().map(str::trim) {
            Some(r)
                if !r.is_empty()
                    && !r.eq_ignore_ascii_case("none")
                    && !r.eq_ignore_ascii_case("nominal") =>
            {
                let lower = r.to_ascii_lowercase();
                let sev = if lower.contains("therm") || lower.contains("throttl") {
                    "sev-critical"
                } else if lower.contains("pwr") || lower.contains("power") || lower.contains("vrel")
                {
                    "sev-caution"
                } else {
                    "sev-info"
                };
                (r.to_string(), sev)
            }
            _ => ("Nominal".to_string(), "sev-optimal"),
        },
        None => ("No GPU".to_string(), "sev-info"),
    };
    pills.push(DiagnosticPill {
        label: "GPU PerfCap",
        value: gpu_cap_val,
        sev_class: gpu_cap_sev,
    });

    // 3. Memory (XMP/EXPO vs JEDEC + % used)
    let (mem_val, mem_sev) = match snap {
        Some(s) => {
            let (used, total) = live
                .filter(|l| l.ram_total_mb > 0)
                .map(|l| (l.ram_used_mb, l.ram_total_mb))
                .unwrap_or((s.memory.used_mb, s.memory.total_mb));
            let pct = if total > 0 {
                (used as f32 / total as f32) * 100.0
            } else {
                0.0
            };
            let profile = if s.memory.xmp_expo_active {
                "XMP/EXPO Active"
            } else if s.memory.rated_max_mts > s.memory.configured_mts
                && s.memory.configured_mts > 0
            {
                "JEDEC Limited"
            } else {
                "Standard JEDEC"
            };
            let sev = if pct >= 90.0 {
                "sev-critical"
            } else if (!s.memory.xmp_expo_active
                && s.memory.rated_max_mts > s.memory.configured_mts)
                || pct >= 80.0
            {
                "sev-caution"
            } else {
                "sev-optimal"
            };
            (format!("{profile} · {pct:.0}%"), sev)
        }
        None => ("Detecting…".to_string(), "sev-info"),
    };
    pills.push(DiagnosticPill {
        label: "Memory",
        value: mem_val,
        sev_class: mem_sev,
    });

    // 4. PCIe Link
    let (pcie_val, pcie_sev) = match gpu {
        Some(g) => match (
            g.pcie_current_gen,
            g.pcie_current_width,
            g.pcie_max_gen,
            g.pcie_max_width,
        ) {
            (Some(cg), Some(cw), Some(mg), Some(mw)) => {
                if cw < mw {
                    (format!("Gen{cg} x{cw} (Max Gen{mg} x{mw})"), "sev-caution")
                } else if cg < mg {
                    (format!("Gen{cg} x{cw} / Max Gen{mg}"), "sev-info")
                } else {
                    (format!("Gen{cg} x{cw} Full"), "sev-optimal")
                }
            }
            (Some(cg), Some(cw), _, _) => (format!("Gen{cg} x{cw}"), "sev-optimal"),
            _ => ("Integrated / N/A".to_string(), "sev-info"),
        },
        None => ("—".to_string(), "sev-info"),
    };
    pills.push(DiagnosticPill {
        label: "PCIe Link",
        value: pcie_val,
        sev_class: pcie_sev,
    });

    // 5. Storage Thermal
    let ssd_temp = live
        .and_then(|l| l.primary_ssd_temp_c)
        .or_else(|| snap.and_then(|s| s.drives.first().and_then(|d| d.temp_c)));
    let (ssd_val, ssd_sev) = match ssd_temp {
        Some(t) if t > 70.0 => (format!("Hot ({t:.0}°C)"), "sev-critical"),
        Some(t) if t > 60.0 => (format!("Warm ({t:.0}°C)"), "sev-caution"),
        Some(t) => (format!("Nominal ({t:.0}°C)"), "sev-optimal"),
        None => ("No Temp Sensor".to_string(), "sev-info"),
    };
    pills.push(DiagnosticPill {
        label: "Storage Thermal",
        value: ssd_val,
        sev_class: ssd_sev,
    });

    // 6. Power Plan
    let plan = snap
        .map(|s| s.battery.power_plan.trim())
        .filter(|p| !p.is_empty())
        .unwrap_or("Balanced");
    let plan_lower = plan.to_ascii_lowercase();
    let plan_sev = if plan_lower.contains("saver") || plan_lower.contains("low") {
        "sev-caution"
    } else if plan_lower.contains("high")
        || plan_lower.contains("ultimate")
        || plan_lower.contains("perf")
    {
        "sev-optimal"
    } else {
        "sev-info"
    };
    pills.push(DiagnosticPill {
        label: "Power Plan",
        value: plan.to_string(),
        sev_class: plan_sev,
    });

    pills
}

#[component]
pub fn SensorsView(state: AppState) -> impl IntoView {
    let search_query = RwSignal::new(String::new());
    let active_category = RwSignal::new(SensorCategory::All);
    let show_oscilloscope = RwSignal::new(true);
    let exporting_csv = RwSignal::new(false);

    // Master Multi-Sensor Oscilloscope traces
    let master_traces = Signal::derive(move || {
        let h = state.history.get();
        let mut traces = vec![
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
                unit: " GHz".into(),
                color: "#6fa8dc".into(),
                values: h.cpu_clock_ghz.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            },
            TraceSeries {
                label: "RAM".into(),
                unit: "%".into(),
                color: "#3ec47c".into(),
                values: h.ram_pct.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: Some(100.0),
            },
        ];
        if !h.gpu_temp.is_empty() {
            traces.push(TraceSeries {
                label: "GPU Temp".into(),
                unit: "°C".into(),
                color: "#f59e0b".into(),
                values: h.gpu_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(100.0),
            });
        }
        if !h.gpu_power_w.is_empty() {
            traces.push(TraceSeries {
                label: "GPU Power".into(),
                unit: " W".into(),
                color: "#a855f7".into(),
                values: h.gpu_power_w.iter().copied().collect(),
                fixed_min: Some(0.0),
                fixed_max: None,
            });
        }
        if !h.ssd_temp.is_empty() {
            traces.push(TraceSeries {
                label: "SSD Temp".into(),
                unit: "°C".into(),
                color: "#ec4899".into(),
                values: h.ssd_temp.iter().copied().collect(),
                fixed_min: Some(20.0),
                fixed_max: Some(90.0),
            });
        }
        traces
    });

    // Memoize the set of visible SensorSpec rows so <For> only updates when
    // search/category/sensor-presence changes, preventing SparklineCanvas teardown every 1s.
    let visible_specs = Memo::new(move |_| {
        let q = search_query.get().trim().to_ascii_lowercase();
        let cat = active_category.get();
        let snap = state.snapshot.get();
        let h = state.history.get();

        SENSOR_SPECS
            .into_iter()
            .filter(|spec| {
                if !is_sensor_available(*spec, &h, snap.as_ref()) {
                    return false;
                }
                if !sensor_matches_category(*spec, cat) {
                    return false;
                }
                if !q.is_empty() {
                    let in_name = spec.name.to_ascii_lowercase().contains(&q);
                    let in_cat = spec.category.label().to_ascii_lowercase().contains(&q);
                    let in_unit = spec.unit.to_ascii_lowercase().contains(&q);
                    return in_name || in_cat || in_unit;
                }
                true
            })
            .collect::<Vec<_>>()
    });

    let on_export_csv = move |_| {
        if exporting_csv.get_untracked() {
            return;
        }
        exporting_csv.set(true);
        let h = state.history.get_untracked();
        let snap = state.snapshot.get_untracked();
        let live = state.live_sample.get_untracked();
        let poll_ms = state.poll_ms.get_untracked();
        let csv = build_telemetry_csv(&h, snap.as_ref(), live.as_ref(), poll_ms);

        wasm_bindgen_futures::spawn_local(async move {
            if let Some(path) = tauri_api::pick_save_file("rustz-telemetry.csv", "CSV", "csv").await
            {
                match tauri_api::export_csv_log(path.clone(), csv).await {
                    Ok(_) => state.push_toast(format!("Exported CSV log to {path}"), false),
                    Err(e) => state.push_toast(format!("CSV export failed: {e}"), true),
                }
            }
            exporting_csv.set(false);
        });
    };

    view! {
        <div class="page">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Sensors Matrix"</h1>
                    <div class="page-breadcrumb">
                        {move || {
                            let count = state.history.with(|h| h.cpu_load.len());
                            let shown = visible_specs.get().len();
                            format!("{shown} active sensors · {count} samples buffered")
                        }}
                    </div>
                </div>
                <div class="header-actions">
                    <button
                        class="btn btn-sm"
                        on:click=move |_| state.reset_history()
                    >
                        "Reset Min/Max"
                    </button>
                    <button
                        class="btn btn-primary btn-sm"
                        disabled=move || exporting_csv.get()
                        on:click=on_export_csv
                    >
                        {move || if exporting_csv.get() { "Exporting…" } else { "Export CSV Log" }}
                    </button>
                </div>
            </div>

            // Search + Category filter toolbar
            <div class="sensors-toolbar">
                <input
                    type="text"
                    class="text-input sensors-search-input"
                    placeholder="Filter sensors…"
                    prop:value=move || search_query.get()
                    on:input=move |ev| search_query.set(event_target_value(&ev))
                />
                <div class="sensors-cat-pills">
                    {SensorCategory::ALL.into_iter().map(|cat| {
                        view! {
                            <button
                                class=move || if active_category.get() == cat { "cat-pill active" } else { "cat-pill" }
                                on:click=move |_| active_category.set(cat)
                            >
                                {cat.label()}
                            </button>
                        }
                    }).collect_view()}
                </div>
            </div>

            // Live Bottleneck & PerfCap Diagnostic Strip
            <div class="bottleneck-strip">
                {move || {
                    let snap = state.snapshot.get();
                    let live = state.live_sample.get();
                    compute_bottlenecks(snap.as_ref(), live.as_ref())
                        .into_iter()
                        .map(|pill| {
                            view! {
                                <div class="bottleneck-item">
                                    <span class="micro-label">{pill.label}</span>
                                    <span class=format!("status-pill {}", pill.sev_class)>
                                        <span class="status-dot"></span>
                                        <span>{pill.value}</span>
                                    </span>
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </div>

            // Master Multi-Sensor Oscilloscope (toggleable)
            <div class="panel">
                <div class="panel-head">
                    <div>
                        <h2 class="panel-title">"Master Multi-Sensor Oscilloscope"</h2>
                    </div>
                    <button
                        class="btn btn-sm"
                        on:click=move |_| show_oscilloscope.update(|v| *v = !*v)
                    >
                        {move || if show_oscilloscope.get() { "Hide Scope" } else { "Show Scope" }}
                    </button>
                </div>
                <Show when=move || show_oscilloscope.get()>
                    <OscilloscopeCanvas
                        traces=master_traces
                        theme=state.theme
                        height_px=210
                        show_legend=true
                        on_reset=Callback::new(move |()| state.reset_history())
                    />
                </Show>
            </div>

            // Live HWiNFO64-Style Sensors Matrix Table
            <div class="panel">
                <div class="panel-head">
                    <h2 class="panel-title">"Live Hardware Sensors"</h2>
                    <span class="faint mono" style="font-size: 11.5px;">
                        {move || format!("{} rows", visible_specs.get().len())}
                    </span>
                </div>

                <div class="table-wrap">
                    <table class="data-table sensors-table">
                        <thead>
                            <tr>
                                <th>"Category"</th>
                                <th>"Sensor"</th>
                                <th class="num-col">"Current"</th>
                                <th class="num-col">"Min"</th>
                                <th class="num-col">"Avg"</th>
                                <th class="num-col">"Max"</th>
                                <th class="sensor-trend-col">"Trend"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For
                                each=move || visible_specs.get()
                                key=|spec| spec.id
                                children=move |spec| {
                                    match spec.source {
                                        SensorRowSource::Live(kind) => {
                                            let spark_vals = Signal::derive(move || {
                                                state.history.with(|h| {
                                                    live_ring(h, kind).iter().copied().collect::<Vec<f32>>()
                                                })
                                            });
                                            let fmin = spec.fixed_min.map(|v| v as f32);
                                            let fmax = spec.fixed_max.map(|v| v as f32);

                                            view! {
                                                <tr>
                                                    <td>
                                                        <span class=spec.category.badge_class()>
                                                            {spec.category.label()}
                                                        </span>
                                                    </td>
                                                    <td class="sensor-name-cell">{spec.name}</td>
                                                    <td class="num-col mono sensor-cur-cell">
                                                        {move || state.history.with(|h| {
                                                            ring_stats(live_ring(h, kind))
                                                                .map(|(cur, _, _, _)| fmt_val(cur, spec.unit, spec.decimals))
                                                                .unwrap_or_else(|| "—".to_string())
                                                        })}
                                                    </td>
                                                    <td class="num-col mono muted">
                                                        {move || state.history.with(|h| {
                                                            ring_stats(live_ring(h, kind))
                                                                .map(|(_, min, _, _)| fmt_val(min, spec.unit, spec.decimals))
                                                                .unwrap_or_else(|| "—".to_string())
                                                        })}
                                                    </td>
                                                    <td class="num-col mono muted">
                                                        {move || state.history.with(|h| {
                                                            ring_stats(live_ring(h, kind))
                                                                .map(|(_, _, avg, _)| fmt_val(avg, spec.unit, spec.decimals))
                                                                .unwrap_or_else(|| "—".to_string())
                                                        })}
                                                    </td>
                                                    <td class="num-col mono">
                                                        {move || state.history.with(|h| {
                                                            ring_stats(live_ring(h, kind))
                                                                .map(|(_, _, _, max)| fmt_val(max, spec.unit, spec.decimals))
                                                                .unwrap_or_else(|| "—".to_string())
                                                        })}
                                                    </td>
                                                    <td class="sensor-trend-col">
                                                        {match (fmin, fmax) {
                                                            (Some(lo), Some(hi)) => view! {
                                                                <SparklineCanvas
                                                                    values=spark_vals
                                                                    color=spec.color
                                                                    theme=state.theme
                                                                    height_px=24
                                                                    fixed_min=lo
                                                                    fixed_max=hi
                                                                />
                                                            }
                                                            .into_any(),
                                                            (Some(lo), None) => view! {
                                                                <SparklineCanvas
                                                                    values=spark_vals
                                                                    color=spec.color
                                                                    theme=state.theme
                                                                    height_px=24
                                                                    fixed_min=lo
                                                                />
                                                            }
                                                            .into_any(),
                                                            (None, Some(hi)) => view! {
                                                                <SparklineCanvas
                                                                    values=spark_vals
                                                                    color=spec.color
                                                                    theme=state.theme
                                                                    height_px=24
                                                                    fixed_max=hi
                                                                />
                                                            }
                                                            .into_any(),
                                                            (None, None) => view! {
                                                                <SparklineCanvas
                                                                    values=spark_vals
                                                                    color=spec.color
                                                                    theme=state.theme
                                                                    height_px=24
                                                                />
                                                            }
                                                            .into_any(),
                                                        }}
                                                    </td>
                                                </tr>
                                            }
                                            .into_any()
                                        }
                                        SensorRowSource::Static(kind) => {
                                            view! {
                                                <tr>
                                                    <td>
                                                        <span class=spec.category.badge_class()>
                                                            {spec.category.label()}
                                                        </span>
                                                    </td>
                                                    <td class="sensor-name-cell">{spec.name}</td>
                                                    <td class="num-col mono sensor-cur-cell">
                                                        {move || {
                                                            let snap = state.snapshot.get();
                                                            static_sensor_value(snap.as_ref(), kind)
                                                                .map(|(v, _)| v)
                                                                .unwrap_or_else(|| "—".to_string())
                                                        }}
                                                    </td>
                                                    <td class="num-col mono faint">"—"</td>
                                                    <td class="num-col mono faint">"—"</td>
                                                    <td class="num-col mono faint">"—"</td>
                                                    <td class="sensor-trend-col">
                                                        <span class="tag sensor-static-tag">
                                                            {move || {
                                                                let snap = state.snapshot.get();
                                                                static_sensor_value(snap.as_ref(), kind)
                                                                    .map(|(_, d)| d)
                                                                    .unwrap_or_else(|| "Static".to_string())
                                                            }}
                                                        </span>
                                                    </td>
                                                </tr>
                                            }
                                            .into_any()
                                        }
                                    }
                                }
                            />
                        </tbody>
                    </table>
                    <Show when=move || visible_specs.get().is_empty()>
                        <div class="empty-state">"No sensors match the current filter."</div>
                    </Show>
                </div>
            </div>
        </div>
    }
}
