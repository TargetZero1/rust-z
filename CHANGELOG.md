# Changelog

All notable changes to **Rust-Z** are documented in this file.

## 1.0.0

Initial public release of **Rust-Z** — an all-in-one, zero-kernel-driver, ad-free Pure-Rust Windows Hardware Studio replacing **CPU-Z**, **GPU-Z**, **CrystalDiskInfo**, **CrystalDiskMark**, and `powercfg /batteryreport`, shipped as a native Desktop Studio (Tauri 2 + Leptos 0.8 WASM, zero JS/TS), standalone portable CLI + live terminal dashboard (`rustz watch`), and 14-tool stdio MCP server (`rustz mcp`).

### Highlights
- **Zero-Kernel-Driver Architecture (No `WinRing0`, Zero Anti-Cheat Bans)**:
  - Runs 100% in user mode — zero Windows Defender quarantines, zero Win11 HVCI conflicts, zero Riot Vanguard / FACEIT / EAC / BattlEye bans, and 95% of telemetry works without UAC elevation.
  - Strict `#![forbid(unsafe_code)]` across every engine, decoder, benchmark, card renderer, CLI, MCP, and UI crate, with all Win32 APIs isolated inside one audited RAII leaf crate (`crates/hw-win32`).
- **All-in-One Hardware Parity**:
  - **CPU & Motherboard (CPU-Z parity+)**: CPUID identity & ISA pills, `GetLogicalProcessorInformationEx` L1/L2/L3 cache hierarchy & P-core/E-core/LP-E topology, live non-admin per-core clocks via `PdhAddEnglishCounterW`, SMBIOS Type 0/1/2/4/16/17 decoding, BIOS/UEFI/Secure Boot/TPM/MDM audit.
  - **Memory (RAM)**: Physical PCB DIMM slot diagram, active vs rated XMP/EXPO MT/s comparison, JEDEC die manufacturer decoding, single-channel misconfiguration detection.
  - **Graphics (GPU-Z parity+)**: Multi-GPU DXGI + WDDM `D3DKMT` temp + PDH VRAM/Engine + CfgMgr32 PCIe Current/Max link speed & width + dynamic NVIDIA NVML telemetry, built-in PCIe Render Test, Fake GPU detection, and RTX 50-series missing-ROP defect detection.
  - **Storage & SMART (CrystalDiskInfo parity+)**: Pure-Rust NVMe Health Log Page `0x02` (Health %, TBW, Power-On Hours, Unsafe Shutdowns, Media Errors, Temp) & SATA SMART decoding, PCIe Gen/Lane transfer mode, human-readable table with 1-click Raw Hex toggle.
  - **Storage & CPU Benchmarks (CrystalDiskMark + CPU-Z Bench parity+)**: Unbuffered Win32 IOCP async disk benchmark (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH | FILE_FLAG_OVERLAPPED | FILE_FLAG_DELETE_ON_CLOSE`) with pre-run TBW Wear Estimator and live SSD thermal watchdog, plus deterministic 4-kernel `rayon` 1T/nT CPU benchmark ranked against curated reference CPUs.
  - **Laptop Battery Health**: Native `GUID_DEVICE_BATTERY` IOCTLs for Health Grade (`A+`–`F`), Design vs Full Charge mWh decay bar, wear %, cycle count, live wattage, and graceful Desktop AC Power mode.
- **Automated Rig Doctor (14 Rules) & Verified PC Passport Card**:
  - Instant `0–100` Rig Health Score and Used-PC Buyer Verdict (`Buy` / `Negotiate` / `Walk Away`).
  - 4-theme (`Obsidian`, `Cyber`, `Lab Light`, `Marketplace Receipt`) × 2-aspect (`1200×630`, `1080×1350`) 2× Retina PNG / SVG / PDF / Reddit Markdown / Signed JSON cards with embedded SHA-256 tamper-check verification (`rustz verify`) and privacy serial masking ON by default.
- **Standalone Portable CLI, `ratatui` TUI & 14-Tool MCP Server**:
  - Zero-dependency `rustz.exe` works on USB sticks, SSH, and WinPE, exposing 14 typed read-only-by-default MCP tools for AI hardware troubleshooting and used-laptop buyer audits.
