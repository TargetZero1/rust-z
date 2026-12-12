#![forbid(unsafe_code)]

use hw_bench::{estimate_disk_wear, run_cpu_benchmark, run_disk_benchmark};
use hw_card::{
    build_signed_passport, render_passport_pdf, render_passport_png, render_passport_svg,
    verify_passport_json, verify_passport_png,
};
use hw_decode::WindowsHardwareBackend;
use hw_doctor::evaluate_rig;
use hw_model::{
    DiskBenchPreset, HardwareBackend, PassportAspect, PassportOptions, PassportTheme,
    redact_snapshot,
};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const MAX_JSONRPC_LINE_BYTES: usize = 4 * 1024 * 1024;

struct McpPolicy {
    allow_benchmarks: bool,
    write_root: Option<PathBuf>,
}

impl McpPolicy {
    fn check_write_path(&self, raw: &str) -> Result<PathBuf, String> {
        let p = PathBuf::from(raw);
        if p.exists()
            && let Ok(meta) = std::fs::symlink_metadata(&p)
            && meta.file_type().is_symlink()
        {
            return Err("Refusing to overwrite symlink path".into());
        }
        if let Some(root) = &self.write_root {
            let canon_root = std::fs::canonicalize(root).map_err(|e| e.to_string())?;
            let parent = p
                .parent()
                .filter(|x| !x.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let canon_parent = std::fs::canonicalize(parent).map_err(|e| e.to_string())?;
            if !canon_parent.starts_with(&canon_root) {
                return Err(format!(
                    "Path '{}' escapes configured --write-root '{}'",
                    p.display(),
                    canon_root.display()
                ));
            }
        }
        Ok(p)
    }
}

/// Bounded streaming JSON-RPC line reader (hard cap 4 MiB) preventing unbounded allocation.
fn read_bounded_line<R: BufRead>(reader: &mut R, limit: usize) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    let mut oversized = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buf.is_empty() && !oversized {
                return Ok(None);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            if !oversized && buf.len() + pos <= limit {
                buf.extend_from_slice(&available[..pos]);
            } else {
                oversized = true;
            }
            reader.consume(pos + 1);
            break;
        }
        let len = available.len();
        if !oversized && buf.len() + len <= limit {
            buf.extend_from_slice(available);
        } else {
            oversized = true;
        }
        reader.consume(len);
    }
    if oversized {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "JSON-RPC frame exceeds 4 MiB limit",
        ));
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "get_rig_overview",
            "description": "Returns full hardware overview (CPU, GPU, RAM, Motherboard, Storage, Battery), form factor, and 0-100 Rig Health Score.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "hide_serials": { "type": "boolean", "default": true }
                }
            }
        },
        {
            "name": "run_rig_doctor",
            "description": "Runs 14 automated hardware diagnostic rules (XMP/EXPO off, single-channel RAM, PCIe downgrade, missing ROPs, fake GPU, SMART faults, battery wear, MDM check) with actionable fixes.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_cpu_details",
            "description": "Returns CPUID identity, P/E/3D topology, L1/L2/L3 cache hierarchy, ISA flags, live per-core clocks, and motherboard/BIOS metadata.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_memory_topology",
            "description": "Returns physical DIMM slot inventory, active vs rated XMP/EXPO MT/s, channel mode, and per-stick JEDEC manufacturer/part details.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_gpu_details",
            "description": "Returns multi-GPU specs (VRAM, bus, ROPs, PCIe current vs max link, ReBAR, VBIOS, driver) and live sensor telemetry.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "sample_live_telemetry",
            "description": "Samples live CPU/GPU/SSD temperatures, clocks, loads, and power over 1-15 seconds to detect active thermal throttling.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "duration_secs": { "type": "integer", "minimum": 1, "maximum": 15, "default": 3 }
                }
            }
        },
        {
            "name": "get_storage_smart",
            "description": "Returns per-drive NVMe/SATA SMART health %, temperature, TBW, power-on hours, unsafe shutdowns, media errors, and PCIe transfer mode.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "drive_index": { "type": "integer" }
                }
            }
        },
        {
            "name": "get_battery_health",
            "description": "Returns laptop battery Health Grade (A+-F), Design vs Full Charge mWh, wear %, cycle count, live wattage, or desktop AC power plan.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "audit_used_pc",
            "description": "Runs a complete Used-PC / Used-Laptop Buyer Audit combining SMART hours/TBW anomalies, battery wear, fake/defective GPU check, MDM lock check, and returns a Buy / Negotiate / Walk Away dossier.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "estimate_storage_benchmark_wear",
            "description": "Dry-run calculator returning exact GB to be written and % of rated 600 TBW before running a disk benchmark.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": { "type": "string", "enum": ["quick", "standard", "nvme_peak", "real_world"], "default": "quick" }
                }
            }
        },
        {
            "name": "run_storage_benchmark",
            "description": "Runs bounded unbuffered IOCP storage benchmark (CrystalDiskMark parity). Requires --allow-benchmarks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target_dir": { "type": "string", "default": "." },
                    "preset": { "type": "string", "enum": ["quick", "standard", "nvme_peak", "real_world"], "default": "quick" }
                }
            }
        },
        {
            "name": "run_cpu_benchmark",
            "description": "Runs deterministic 4-kernel pure-Rust 1T/nT CPU benchmark and compares against reference CPUs. Requires --allow-benchmarks.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "generate_pc_passport",
            "description": "Generates a Verified PC Passport Card (PNG, SVG, PDF, or signed JSON) with embedded SHA-256 tamper-check digest.",
            "inputSchema": {
                "type": "object",
                "required": ["output_path"],
                "properties": {
                    "output_path": { "type": "string" },
                    "theme": { "type": "string", "enum": ["obsidian", "cyber", "lab_light", "receipt"], "default": "obsidian" },
                    "aspect": { "type": "string", "enum": ["landscape", "portrait"], "default": "landscape" },
                    "hide_serials": { "type": "boolean", "default": true },
                    "custom_title": { "type": "string" }
                }
            }
        },
        {
            "name": "verify_pc_passport",
            "description": "Verifies the SHA-256 tamper-check digest of a PC Passport PNG or JSON file.",
            "inputSchema": {
                "type": "object",
                "required": ["file_path"],
                "properties": {
                    "file_path": { "type": "string" }
                }
            }
        }
    ])
}

fn parse_preset(s: Option<&str>) -> DiskBenchPreset {
    match s.unwrap_or("quick") {
        "standard" => DiskBenchPreset::Standard,
        "nvme_peak" => DiskBenchPreset::NvmePeak,
        "real_world" => DiskBenchPreset::RealWorld,
        _ => DiskBenchPreset::Quick,
    }
}

fn handle_tool_call(
    name: &str,
    args: &Value,
    backend: &WindowsHardwareBackend,
    policy: &McpPolicy,
) -> Result<Value, String> {
    match name {
        "get_rig_overview" => {
            let hide = args
                .get("hide_serials")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let mut snap = backend.snapshot().map_err(|e| e.to_string())?;
            let doctor = evaluate_rig(&snap);
            if hide {
                snap = redact_snapshot(snap);
            }
            Ok(json!({ "snapshot": snap, "health": doctor.health, "verdict": doctor.verdict }))
        }
        "run_rig_doctor" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            let report = evaluate_rig(&snap);
            serde_json::to_value(report).map_err(|e| e.to_string())
        }
        "get_cpu_details" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            Ok(json!({ "cpu": snap.cpu, "motherboard": snap.motherboard }))
        }
        "get_memory_topology" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            serde_json::to_value(snap.memory).map_err(|e| e.to_string())
        }
        "get_gpu_details" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            serde_json::to_value(snap.gpus).map_err(|e| e.to_string())
        }
        "sample_live_telemetry" => {
            let secs = args
                .get("duration_secs")
                .and_then(Value::as_u64)
                .unwrap_or(3)
                .clamp(1, 15);
            let mut samples = Vec::new();
            for i in 0..secs {
                if i > 0 {
                    std::thread::sleep(Duration::from_secs(1));
                }
                if let Ok(s) = backend.sample_live() {
                    samples.push(s);
                }
            }
            let max_gpu_temp = samples.iter().filter_map(|s| s.gpu_temp_c).reduce(f32::max);
            let max_ssd_temp = samples
                .iter()
                .filter_map(|s| s.primary_ssd_temp_c)
                .reduce(f32::max);
            let throttling_suspected =
                max_gpu_temp.is_some_and(|t| t >= 85.0) || max_ssd_temp.is_some_and(|t| t >= 75.0);
            Ok(json!({
                "samples_count": samples.len(),
                "max_gpu_temp_c": max_gpu_temp,
                "max_ssd_temp_c": max_ssd_temp,
                "throttling_suspected": throttling_suspected,
                "samples": samples,
            }))
        }
        "get_storage_smart" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            let filter = args
                .get("drive_index")
                .and_then(Value::as_u64)
                .map(|v| v as u32);
            let drives: Vec<_> = snap
                .drives
                .into_iter()
                .filter(|d| filter.is_none_or(|i| d.disk_index == i))
                .collect();
            serde_json::to_value(drives).map_err(|e| e.to_string())
        }
        "get_battery_health" => {
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            serde_json::to_value(snap.battery).map_err(|e| e.to_string())
        }
        "audit_used_pc" => {
            let snap = redact_snapshot(backend.snapshot().map_err(|e| e.to_string())?);
            let doctor = evaluate_rig(&snap);
            Ok(json!({
                "verdict": doctor.verdict,
                "verdict_summary": doctor.verdict_summary,
                "health_score": doctor.health,
                "findings": doctor.findings,
                "cpu": snap.cpu.brand,
                "gpus": snap.gpus.iter().map(|g| json!({
                    "name": g.name, "vram_mb": g.vram_total_mb, "fake_suspected": g.fake_gpu_suspected
                })).collect::<Vec<_>>(),
                "drives": snap.drives.iter().map(|d| json!({
                    "model": d.model, "health_pct": d.health_pct, "hours": d.power_on_hours, "writes_gb": d.total_writes_gb
                })).collect::<Vec<_>>(),
                "battery": snap.battery,
                "mdm_enrolled": snap.motherboard.mdm_enrolled,
            }))
        }
        "estimate_storage_benchmark_wear" => {
            let preset = parse_preset(args.get("preset").and_then(Value::as_str));
            serde_json::to_value(estimate_disk_wear(preset)).map_err(|e| e.to_string())
        }
        "run_storage_benchmark" => {
            if !policy.allow_benchmarks {
                return Err(
                    "Active benchmarks disabled in read-only MCP mode (restart with --allow-benchmarks)"
                        .into(),
                );
            }
            let target = args
                .get("target_dir")
                .and_then(Value::as_str)
                .unwrap_or(".");
            let preset = parse_preset(args.get("preset").and_then(Value::as_str));
            let cancel = AtomicBool::new(false);
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            let model = snap
                .drives
                .first()
                .map(|d| d.model.clone())
                .unwrap_or_else(|| "Local Drive".into());
            let res = run_disk_benchmark(
                Path::new(target),
                model,
                preset,
                || {
                    backend
                        .sample_live()
                        .ok()
                        .and_then(|s| s.primary_ssd_temp_c)
                },
                &cancel,
                |_, _| {},
            )
            .map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "run_cpu_benchmark" => {
            if !policy.allow_benchmarks {
                return Err(
                    "Active benchmarks disabled in read-only MCP mode (restart with --allow-benchmarks)"
                        .into(),
                );
            }
            let cancel = AtomicBool::new(false);
            let res = run_cpu_benchmark(&cancel, |_, _| {}).map_err(|e| e.to_string())?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        "generate_pc_passport" => {
            let raw_out = args
                .get("output_path")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'output_path'".to_string())?;
            let out_path = policy.check_write_path(raw_out)?;
            let theme = match args
                .get("theme")
                .and_then(Value::as_str)
                .unwrap_or("obsidian")
            {
                "cyber" => PassportTheme::Cyber,
                "lab_light" => PassportTheme::LabLight,
                "receipt" => PassportTheme::Receipt,
                _ => PassportTheme::Obsidian,
            };
            let aspect = match args
                .get("aspect")
                .and_then(Value::as_str)
                .unwrap_or("landscape")
            {
                "portrait" => PassportAspect::Portrait,
                _ => PassportAspect::Landscape,
            };
            let hide_serials = args
                .get("hide_serials")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let custom_title = args
                .get("custom_title")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let opts = PassportOptions {
                theme,
                aspect,
                hide_serials,
                include_benchmarks: false,
                custom_title,
            };
            let snap = backend.snapshot().map_err(|e| e.to_string())?;
            let doctor = evaluate_rig(&snap);
            let signed = build_signed_passport(&snap, &doctor, None, None, &opts);
            let ext = out_path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            match ext.as_str() {
                "svg" => {
                    std::fs::write(&out_path, render_passport_svg(&signed, &opts))
                        .map_err(|e| e.to_string())?;
                }
                "json" => {
                    let s = serde_json::to_string_pretty(&signed).map_err(|e| e.to_string())?;
                    std::fs::write(&out_path, s).map_err(|e| e.to_string())?;
                }
                "pdf" => {
                    let pdf = render_passport_pdf(&signed, &opts).map_err(|e| e.to_string())?;
                    std::fs::write(&out_path, pdf).map_err(|e| e.to_string())?;
                }
                _ => {
                    let png = render_passport_png(&signed, &opts).map_err(|e| e.to_string())?;
                    std::fs::write(&out_path, png).map_err(|e| e.to_string())?;
                }
            }
            Ok(json!({
                "output_path": out_path.display().to_string(),
                "sha256_hex": signed.sha256_hex,
                "health_score": doctor.health.overall,
                "verdict": doctor.verdict,
            }))
        }
        "verify_pc_passport" => {
            let file_path = args
                .get("file_path")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing required 'file_path'".to_string())?;
            let bytes = std::fs::read(file_path).map_err(|e| e.to_string())?;
            let res = if bytes.starts_with(b"\x89PNG") {
                verify_passport_png(&bytes)
            } else {
                verify_passport_json(&String::from_utf8_lossy(&bytes))
            };
            serde_json::to_value(res).map_err(|e| e.to_string())
        }
        other => Err(format!("Unknown MCP tool '{other}'")),
    }
}

pub fn run_mcp_stdio(allow_benchmarks: bool, write_root: Option<PathBuf>) -> hw_model::Result<()> {
    let backend = WindowsHardwareBackend::new();
    let policy = McpPolicy {
        allow_benchmarks,
        write_root,
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();

    while let Some(line_res) = match read_bounded_line(&mut reader, MAX_JSONRPC_LINE_BYTES) {
        Ok(Some(l)) => Some(Ok(l)),
        Ok(None) => None,
        Err(e) => Some(Err(e)),
    } {
        let line = match line_res {
            Ok(l) => l,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32600, "message": e.to_string() }
                });
                let _ = writeln!(writer, "{err_resp}");
                let _ = writer.flush();
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            let resp = json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": "Parse error" }
            });
            let _ = writeln!(writer, "{resp}");
            let _ = writer.flush();
            continue;
        };

        let id = req.get("id").cloned();
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        if id.is_none() && method.starts_with("notifications/") {
            continue;
        }

        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "rust-z", "version": env!("CARGO_PKG_VERSION") }
                }
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tool_definitions() }
            }),
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(Value::Null);
                let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match handle_tool_call(tool_name, &args, &backend, &policy) {
                    Ok(val) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{
                                "type": "text",
                                "text": serde_json::to_string_pretty(&val).unwrap_or_default()
                            }]
                        }
                    }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "isError": true,
                            "content": [{ "type": "text", "text": msg }]
                        }
                    }),
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            }),
        };

        writeln!(writer, "{resp}")?;
        writer.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_line_reader_rejects_oversized_frame() {
        let huge = format!("{}\n{{\"ok\":true}}\n", "a".repeat(128));
        let mut cur = io::Cursor::new(huge.as_bytes());
        let first = read_bounded_line(&mut cur, 64);
        assert!(first.is_err());
        let second = read_bounded_line(&mut cur, 64).unwrap();
        assert_eq!(second.as_deref(), Some("{\"ok\":true}"));
    }

    #[test]
    fn mcp_policy_blocks_write_root_escape() {
        let dir = std::env::temp_dir().join(format!("rustz_mcp_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let policy = McpPolicy {
            allow_benchmarks: false,
            write_root: Some(dir.clone()),
        };
        assert!(
            policy
                .check_write_path(&dir.join("ok.png").to_string_lossy())
                .is_ok()
        );
        assert!(
            policy
                .check_write_path(&std::env::temp_dir().join("escape.png").to_string_lossy())
                .is_err()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
