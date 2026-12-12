#![forbid(unsafe_code)]

mod mcp;
mod watch;

use clap::{Parser, Subcommand, ValueEnum};
use hw_bench::{estimate_disk_wear, run_cpu_benchmark, run_disk_benchmark};
use hw_card::{
    build_signed_passport, copy_png_to_clipboard, render_passport_pdf, render_passport_png,
    render_passport_svg, render_reddit_markdown, verify_passport_json, verify_passport_png,
};
use hw_decode::WindowsHardwareBackend;
use hw_doctor::evaluate_rig;
use hw_model::{
    DiskBenchPreset, HardwareBackend, HealthSeverity, PassportAspect, PassportOptions,
    PassportTheme, redact_snapshot,
};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

#[derive(Parser)]
#[command(
    name = "rustz",
    version,
    about = "Rust-Z — Pure-Rust CPU-Z + GPU-Z + CrystalDiskInfo + CrystalDiskMark + Battery Health + Verified PC Passport CLI & MCP Server"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum SectionArg {
    All,
    Cpu,
    Gpu,
    Ram,
    Board,
    Storage,
    Battery,
}

#[derive(Clone, Copy, ValueEnum)]
enum BenchTargetArg {
    Storage,
    Cpu,
}

#[derive(Clone, Copy, ValueEnum)]
enum PresetArg {
    Quick,
    Standard,
    NvmePeak,
    RealWorld,
}

impl From<PresetArg> for DiskBenchPreset {
    fn from(v: PresetArg) -> Self {
        match v {
            PresetArg::Quick => Self::Quick,
            PresetArg::Standard => Self::Standard,
            PresetArg::NvmePeak => Self::NvmePeak,
            PresetArg::RealWorld => Self::RealWorld,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum ThemeArg {
    Obsidian,
    Cyber,
    Lab,
    Receipt,
}

impl From<ThemeArg> for PassportTheme {
    fn from(v: ThemeArg) -> Self {
        match v {
            ThemeArg::Obsidian => Self::Obsidian,
            ThemeArg::Cyber => Self::Cyber,
            ThemeArg::Lab => Self::LabLight,
            ThemeArg::Receipt => Self::Receipt,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum AspectArg {
    Landscape,
    Portrait,
}

impl From<AspectArg> for PassportAspect {
    fn from(v: AspectArg) -> Self {
        match v {
            AspectArg::Landscape => Self::Landscape,
            AspectArg::Portrait => Self::Portrait,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Inspect full system hardware (CPU, GPU, RAM, Motherboard, Storage, Battery)
    Inspect {
        #[arg(long, value_enum, default_value_t = SectionArg::All)]
        section: SectionArg,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        hide_serials: bool,
    },
    /// Run Rig Doctor (14 automated bottleneck, health & used-PC buyer audit checks)
    Doctor {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        strict: bool,
    },
    /// Inspect NVMe/SATA storage SMART health, temperature, TBW & power-on hours
    Smart {
        #[arg(long)]
        drive: Option<u32>,
        #[arg(long)]
        raw: bool,
        #[arg(long)]
        json: bool,
    },
    /// Inspect laptop battery wear, cycles & live wattage (or desktop AC power plan)
    Battery {
        #[arg(long)]
        json: bool,
    },
    /// Run pure-Rust unbuffered Storage (CrystalDiskMark-parity) or CPU benchmark
    Bench {
        #[arg(long, value_enum, default_value_t = BenchTargetArg::Storage)]
        target: BenchTargetArg,
        #[arg(long, default_value = ".")]
        drive: PathBuf,
        #[arg(long, value_enum, default_value_t = PresetArg::Quick)]
        preset: PresetArg,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Generate a Verified PC Passport Card (PNG / SVG / PDF / JSON / Markdown)
    Card {
        #[arg(long, value_enum, default_value_t = ThemeArg::Obsidian)]
        theme: ThemeArg,
        #[arg(long, value_enum, default_value_t = AspectArg::Landscape)]
        aspect: AspectArg,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        clipboard: bool,
        #[arg(long)]
        markdown: bool,
        #[arg(long)]
        show_serials: bool,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        include_cpu_bench: bool,
    },
    /// Verify the SHA-256 tamper-check digest embedded in a PC Passport PNG or JSON file
    Verify {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Launch live terminal hardware telemetry dashboard (works over SSH & WinPE)
    Watch {
        #[arg(long, default_value_t = 1000)]
        interval_ms: u64,
    },
    /// Start the 14-tool stdio Model Context Protocol (MCP) server for AI assistants
    Mcp {
        /// Allow active write/stress benchmarks via MCP (read-only by default)
        #[arg(long)]
        allow_benchmarks: bool,
        /// Optional root directory restricting where `generate_pc_passport` may write files
        #[arg(long)]
        write_root: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("rustz error: {err}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> hw_model::Result<ExitCode> {
    match cli.command {
        Commands::Inspect {
            section,
            json,
            hide_serials,
        } => {
            let backend = WindowsHardwareBackend::new();
            let mut snap = backend.snapshot()?;
            if hide_serials {
                snap = redact_snapshot(snap);
            }
            if json {
                let text = match section {
                    SectionArg::All => serde_json::to_string_pretty(&snap),
                    SectionArg::Cpu => serde_json::to_string_pretty(&snap.cpu),
                    SectionArg::Gpu => serde_json::to_string_pretty(&snap.gpus),
                    SectionArg::Ram => serde_json::to_string_pretty(&snap.memory),
                    SectionArg::Board => serde_json::to_string_pretty(&snap.motherboard),
                    SectionArg::Storage => serde_json::to_string_pretty(&snap.drives),
                    SectionArg::Battery => serde_json::to_string_pretty(&snap.battery),
                }
                .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                println!("{text}");
                return Ok(ExitCode::SUCCESS);
            }
            println!(
                "RUST-Z v{} — {} ({:?}, {:?})",
                snap.app_version, snap.os.name, snap.form_factor, snap.privilege
            );
            println!(
                "  CPU:     {} ({}C/{}T, {} / {}, live {:.0} MHz, {:.1}%)",
                snap.cpu.brand,
                snap.cpu.physical_cores,
                snap.cpu.logical_threads,
                snap.cpu.codename,
                snap.cpu.process_nm,
                snap.cpu.live_clock_mhz,
                snap.cpu.usage_pct
            );
            println!(
                "  Board:   {} {} (BIOS {} {})",
                snap.motherboard.manufacturer,
                snap.motherboard.model,
                snap.motherboard.bios_version,
                snap.motherboard.bios_date
            );
            println!(
                "  Memory:  {:.1} GB {} @ {} MT/s ({}, {}/{} slots)",
                snap.memory.total_mb as f64 / 1024.0,
                snap.memory.mem_type,
                snap.memory.configured_mts,
                snap.memory.channel_label,
                snap.memory.populated_slots,
                snap.memory.total_slots
            );
            for gpu in &snap.gpus {
                let temp = gpu
                    .temp_c
                    .map(|t| format!("{t:.0}°C"))
                    .unwrap_or_else(|| "N/A".into());
                println!(
                    "  GPU #{}:  {} ({} MB {}, driver {}, temp {})",
                    gpu.index, gpu.name, gpu.vram_total_mb, gpu.vram_type, gpu.driver_version, temp
                );
            }
            for drv in &snap.drives {
                let health = drv
                    .health_pct
                    .map(|h| format!("{h}%"))
                    .unwrap_or_else(|| format!("{:?}", drv.smart_access));
                let temp = drv
                    .temp_c
                    .map(|t| format!("{t:.0}°C"))
                    .unwrap_or_else(|| "N/A".into());
                println!(
                    "  Disk #{}: {} ({:.0} GB {}, Health {}, Temp {}, {})",
                    drv.disk_index,
                    drv.model,
                    drv.capacity_bytes as f64 / 1e9,
                    drv.interface,
                    health,
                    temp,
                    drv.transfer_mode_label
                );
            }
            if snap.battery.present {
                println!(
                    "  Battery: Grade {} ({:.1}% health, {:.1}% wear, {:.0}% charge, plan: {})",
                    snap.battery.grade,
                    snap.battery.health_pct,
                    snap.battery.wear_pct,
                    snap.battery.charge_pct,
                    snap.battery.power_plan
                );
            } else {
                println!("  Power:   Desktop AC (Plan: {})", snap.battery.power_plan);
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Doctor { json, strict } => {
            let backend = WindowsHardwareBackend::new();
            let snap = backend.snapshot()?;
            let report = evaluate_rig(&snap);
            if json {
                let out = serde_json::to_string_pretty(&report)
                    .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                println!("{out}");
            } else {
                println!(
                    "RUST-Z v{} — RIG DOCTOR ({})",
                    snap.app_version, snap.cpu.brand
                );
                println!(
                    "Overall Rig Health: {} / 100  |  Verdict: {:?} — {}",
                    report.health.overall, report.verdict, report.verdict_summary
                );
                println!(
                    "Checks Passed: {}/{}\n",
                    report.passed_checks, report.total_checks
                );
                for f in &report.findings {
                    let tag = match f.severity {
                        HealthSeverity::Critical => "[CRIT]",
                        HealthSeverity::Caution => "[WARN]",
                        HealthSeverity::Info => "[INFO]",
                        HealthSeverity::Optimal => "[PASS]",
                    };
                    println!("  {tag:6} {:<24} {}", f.code, f.title);
                    println!("         {}", f.detail);
                    if !f.fix_hint.is_empty() && f.severity != HealthSeverity::Optimal {
                        println!("         Fix: {}", f.fix_hint);
                    }
                }
            }
            let has_crit = report
                .findings
                .iter()
                .any(|f| f.severity == HealthSeverity::Critical);
            let has_warn = report
                .findings
                .iter()
                .any(|f| f.severity == HealthSeverity::Caution);
            if has_crit {
                Ok(ExitCode::from(3))
            } else if strict && has_warn {
                Ok(ExitCode::from(2))
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
        Commands::Smart { drive, raw, json } => {
            let backend = WindowsHardwareBackend::new();
            let snap = backend.snapshot()?;
            let drives: Vec<_> = snap
                .drives
                .into_iter()
                .filter(|d| drive.is_none_or(|idx| d.disk_index == idx))
                .collect();
            if json {
                let out = serde_json::to_string_pretty(&drives)
                    .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                println!("{out}");
                return Ok(ExitCode::SUCCESS);
            }
            for d in drives {
                println!(
                    "Disk #{} — {} ({}, {})",
                    d.disk_index, d.model, d.interface, d.transfer_mode_label
                );
                println!(
                    "  Health: {} | Temp: {} | Hours: {} | Writes: {} | Access: {:?}",
                    d.health_pct
                        .map(|h| format!("{h}%"))
                        .unwrap_or_else(|| "N/A".into()),
                    d.temp_c
                        .map(|t| format!("{t:.0}°C"))
                        .unwrap_or_else(|| "N/A".into()),
                    d.power_on_hours
                        .map(|h| format!("{h} hrs"))
                        .unwrap_or_else(|| "N/A".into()),
                    d.total_writes_gb
                        .map(|g| format!("{:.1} GB ({:.2} TB)", g, g / 1000.0))
                        .unwrap_or_else(|| "N/A".into()),
                    d.smart_access
                );
                for attr in &d.attributes {
                    if raw {
                        println!(
                            "    {:>4}  {:<28} {:<18} raw={}  ({})",
                            attr.id_hex, attr.name, attr.human_value, attr.raw_hex, attr.assessment
                        );
                    } else {
                        println!(
                            "    {:<28} {:<18}  {}",
                            attr.name, attr.human_value, attr.assessment
                        );
                    }
                }
                println!();
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Battery { json } => {
            let backend = WindowsHardwareBackend::new();
            let snap = backend.snapshot()?;
            if json {
                let out = serde_json::to_string_pretty(&snap.battery)
                    .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                println!("{out}");
                return Ok(ExitCode::SUCCESS);
            }
            let b = &snap.battery;
            if !b.present {
                println!("Desktop AC Power (No battery detected)");
                println!("  Active Power Plan: {}", b.power_plan);
                return Ok(ExitCode::SUCCESS);
            }
            println!(
                "Battery: {} ({}, {}) — Grade {} ({:.1}% Health / {:.1}% Wear)",
                b.name, b.manufacturer, b.chemistry, b.grade, b.health_pct, b.wear_pct
            );
            println!(
                "  Design: {} mWh | Full Charge: {} mWh | Current: {} mWh ({:.0}%)",
                b.design_capacity_mwh,
                b.full_charge_capacity_mwh,
                b.current_capacity_mwh,
                b.charge_pct
            );
            println!(
                "  Cycles: {} | Live Power: {} | Voltage: {} | Plan: {}",
                b.cycle_count
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "Not reported".into()),
                b.power_rate_w
                    .map(|w| format!("{w:+.1} W"))
                    .unwrap_or_else(|| "N/A".into()),
                b.voltage_mv
                    .map(|v| format!("{:.2} V", v as f32 / 1000.0))
                    .unwrap_or_else(|| "N/A".into()),
                b.power_plan
            );
            Ok(ExitCode::SUCCESS)
        }
        Commands::Bench {
            target,
            drive,
            preset,
            dry_run,
            json,
        } => {
            let cancel = AtomicBool::new(false);
            match target {
                BenchTargetArg::Storage => {
                    let preset_enum: DiskBenchPreset = preset.into();
                    if dry_run {
                        let est = estimate_disk_wear(preset_enum);
                        if json {
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&est)
                                    .map_err(|e| hw_model::HwError::Decode(e.to_string()))?
                            );
                        } else {
                            println!(
                                "Dry-run wear estimate ({:?}): {} MiB × {} passes ≈ {:.2} GB written ({:.4}% of 600 TBW)",
                                est.preset,
                                est.test_size_mib,
                                est.passes,
                                est.estimated_write_gb,
                                est.pct_of_600tbw
                            );
                        }
                        return Ok(ExitCode::SUCCESS);
                    }
                    let backend = WindowsHardwareBackend::new();
                    let snap = backend.snapshot()?;
                    let model = snap
                        .drives
                        .first()
                        .map(|d| d.model.clone())
                        .unwrap_or_else(|| "Local Drive".into());
                    let res = run_disk_benchmark(
                        &drive,
                        model,
                        preset_enum,
                        || {
                            backend
                                .sample_live()
                                .ok()
                                .and_then(|s| s.primary_ssd_temp_c)
                        },
                        &cancel,
                        |pct, msg| {
                            if !json {
                                eprint!("\r[{:5.1}%] {:<48}", pct * 100.0, msg);
                            }
                        },
                    )?;
                    if !json {
                        eprintln!();
                    }
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&res)
                                .map_err(|e| hw_model::HwError::Decode(e.to_string()))?
                        );
                    } else {
                        println!(
                            "RUST-Z STORAGE BENCHMARK — {} ({:?}, {} MiB)",
                            res.drive_model, res.preset, res.test_size_mib
                        );
                        println!(
                            "  {:<14} {:>12} {:>12} {:>12} {:>12}",
                            "Profile", "Read MB/s", "Write MB/s", "Read IOPS", "Write IOPS"
                        );
                        for r in &res.rows {
                            println!(
                                "  {:<14} {:>12.1} {:>12.1} {:>12.0} {:>12.0}",
                                r.label, r.read_mb_s, r.write_mb_s, r.read_iops, r.write_iops
                            );
                        }
                        println!(
                            "  Total Written: {:.2} GB | Peak Temp: {}",
                            res.total_written_gb,
                            res.peak_temp_c
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| "N/A".into())
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
                BenchTargetArg::Cpu => {
                    let res = run_cpu_benchmark(&cancel, |pct, msg| {
                        if !json {
                            eprint!("\r[{:5.1}%] {:<48}", pct * 100.0, msg);
                        }
                    })?;
                    if !json {
                        eprintln!();
                    }
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&res)
                                .map_err(|e| hw_model::HwError::Decode(e.to_string()))?
                        );
                    } else {
                        println!("RUST-Z CPU BENCHMARK — {}", res.cpu_name);
                        println!(
                            "  Single-Core: {}  |  Multi-Core ({}T): {}  |  MP Ratio: {:.2}x",
                            res.single_core_score,
                            res.threads_used,
                            res.multi_core_score,
                            res.mp_ratio
                        );
                        println!(
                            "  Sub-scores (1T): Int {} | Crypto {} | FP Matrix {} | Cache/Mem {}",
                            res.integer_st, res.crypto_st, res.fp_matrix_st, res.cache_mem_st
                        );
                    }
                    Ok(ExitCode::SUCCESS)
                }
            }
        }
        Commands::Card {
            theme,
            aspect,
            out,
            clipboard,
            markdown,
            show_serials,
            title,
            include_cpu_bench,
        } => {
            let backend = WindowsHardwareBackend::new();
            let snap = backend.snapshot()?;
            let doctor = evaluate_rig(&snap);
            let cpu_bench = if include_cpu_bench {
                let cancel = AtomicBool::new(false);
                Some(run_cpu_benchmark(&cancel, |_, _| {})?)
            } else {
                None
            };
            let opts = PassportOptions {
                theme: theme.into(),
                aspect: aspect.into(),
                hide_serials: !show_serials,
                include_benchmarks: include_cpu_bench,
                custom_title: title,
            };
            let signed = build_signed_passport(&snap, &doctor, cpu_bench, None, &opts);
            if markdown {
                println!("{}", render_reddit_markdown(&signed));
                return Ok(ExitCode::SUCCESS);
            }
            if clipboard {
                let png = render_passport_png(&signed, &opts)?;
                copy_png_to_clipboard(&png)?;
                println!(
                    "Copied Verified PC Passport PNG to clipboard (SHA-256: {})",
                    &signed.sha256_hex[..16]
                );
                if out.is_none() {
                    return Ok(ExitCode::SUCCESS);
                }
            }
            let out_path = out.unwrap_or_else(|| PathBuf::from("rustz-passport.png"));
            let ext = out_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            match ext.as_str() {
                "svg" => {
                    let svg = render_passport_svg(&signed, &opts);
                    std::fs::write(&out_path, svg)?;
                }
                "json" => {
                    let json = serde_json::to_string_pretty(&signed)
                        .map_err(|e| hw_model::HwError::Decode(e.to_string()))?;
                    std::fs::write(&out_path, json)?;
                }
                "pdf" => {
                    let pdf = render_passport_pdf(&signed, &opts)?;
                    std::fs::write(&out_path, pdf)?;
                }
                "md" => {
                    std::fs::write(&out_path, render_reddit_markdown(&signed))?;
                }
                _ => {
                    let png = render_passport_png(&signed, &opts)?;
                    std::fs::write(&out_path, png)?;
                }
            }
            println!(
                "Saved Verified PC Passport to {} (SHA-256: {})",
                out_path.display(),
                &signed.sha256_hex[..16]
            );
            Ok(ExitCode::SUCCESS)
        }
        Commands::Verify { file, json } => {
            let bytes = std::fs::read(&file)?;
            let res = if bytes.starts_with(b"\x89PNG") {
                verify_passport_png(&bytes)
            } else {
                let text = String::from_utf8_lossy(&bytes);
                verify_passport_json(&text)
            };
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&res)
                        .map_err(|e| hw_model::HwError::Decode(e.to_string()))?
                );
            } else {
                println!(
                    "{} — {}",
                    if res.valid {
                        "VALID PC PASSPORT"
                    } else {
                        "INVALID / TAMPERED PASSPORT"
                    },
                    res.summary
                );
                println!("  Expected SHA-256: {}", res.expected_sha256);
                println!("  Computed SHA-256: {}", res.computed_sha256);
            }
            Ok(if res.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(3)
            })
        }
        Commands::Watch { interval_ms } => {
            watch::run_watch_tui(interval_ms)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Mcp {
            allow_benchmarks,
            write_root,
        } => {
            mcp::run_mcp_stdio(allow_benchmarks, write_root)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
