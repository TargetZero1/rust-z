# Changelog

All notable changes to **Rust-Z** are documented in this file.

## 1.0.0

Initial public release of **Rust-Z** — an all-in-one, zero-kernel-driver, ad-free Pure-Rust Windows Hardware Studio replacing **CPU-Z**, **GPU-Z**, **HWiNFO64**, **OCCT**, **CrystalDiskInfo**, **CrystalDiskMark**, and `powercfg /batteryreport` in one **~5 MB** native Desktop Studio (Tauri 2 + Leptos 0.8 WebAssembly + pure-Rust WebGL2 PBR 3D engine), standalone portable CLI + live terminal dashboard (`rustz watch`), and 14-tool stdio MCP server (`rustz mcp`).

### Highlights
- **Zero-Kernel-Driver Policy (No `WinRing0`, Zero Anti-Cheat Bans)**:
  - Runs 100% in Windows user mode — zero Windows Defender quarantines, zero Win11 HVCI conflicts, zero Riot Vanguard / FACEIT / EAC / BattlEye bans, and full core telemetry without UAC elevation.
  - Strict `#![forbid(unsafe_code)]` across every engine, decoder, benchmark, card renderer, CLI, MCP, and UI crate, with all Win32 APIs quarantined inside one audited RAII leaf crate (`crates/hw-win32`).
- **Interactive 3D WebGL2 PBR Hardware Stage**:
  - Real Blender PBR `.glb` models rendered by a zero-JS pure-Rust WebGL2 glTF 2.0 PBR shader (Khronos PBR Neutral tone mapping, normal/ORM/emissive maps, live fan rotation).
  - Free **360° quaternion trackball orbit** with release inertia, auto-centered bounding-box pivots, scroll zoom, in-memory GLB caching, and one-click camera reset.
- **Active Stress & Benchmark Lab (`Bench & Stress`)**:
  - **OCCT-Parity Real-Time Stability Stress Engine**: multi-threaded golden-checked CPU ALU/FMA/bit-mix burn, RAM Stability rotating moving-inversions bit-flip detector (128–2048 MiB), Combined CPU+RAM stress, and real WebGL2 multi-pass raymarched FBM GPU Shader Burn-In / PCIe Wake test — with live `0 ERRORS` counter, live oscilloscope, and background persistence across tabs.
  - **AIDA64-Parity RAM Bandwidth & Latency Benchmark**: multi-threaded Read / Write / STREAM Copy (GB/s), 32 MiB cacheline-strided pointer-chase DRAM latency (ns), and bit-flip integrity verification.
  - **CrystalDiskMark-Parity Storage & CPU Benchmarks**: native Win32 IOCP unbuffered async disk benchmark (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH | FILE_FLAG_OVERLAPPED | FILE_FLAG_DELETE_ON_CLOSE`) with pre-run TBW Wear Estimator and live SSD thermal watchdog, plus deterministic 4-kernel `rayon` 1T/nT CPU benchmark, live per-stage progress bar, Cancel controls, and session Run History.
- **HWiNFO64-Parity Sensors Matrix & Interactive Oscilloscopes**:
  - Searchable, category-filterable **Current / Min / Avg / Max** sensor table with inline sparklines, live Bottleneck & PerfCap Diagnostic Strip, Reset Min/Max, and 1-click **CSV Telemetry Logger**.
  - Interactive 60 FPS oscilloscopes with mouse-hover vertical crosshair, floating timestamped value tooltips, and clickable trace isolation.
- **Always-On-Top Floating Mini-HUD & Native Windows Polish**:
  - One-click frameless always-on-top **Mini-HUD** bar (`CPU % · GHz | GPU °C · W | RAM GB | SSD °C`) using zero kernel/DLL hooks (100% anti-cheat safe).
  - Native Dark Windows titlebar, Obsidian Dark & Lab Light themes, live-updating Windows System Tray tooltip, and keyboard tab shortcuts (`1`–`9`).
- **Complete Hardware Inspector Tabs**:
  - **CPU & Board**: always-visible Per-Core Silicon Heatmap Matrix (P/E/LP/3D V-Cache badges + live MHz & load heat), proportional L1/L2/L3 cache strip, ISA matrix, SMBIOS & BIOS/UEFI/Secure Boot/TPM/MDM audit.
  - **Memory**: clickable physical DIMM Channel Slot Map, active vs rated XMP/EXPO MT/s banner, JEDEC die vendor decoding, single-channel alert, and inline RAM benchmark.
  - **Graphics**: multi-GPU switcher, real WebGL2 GPU Shader Burn-In / PCIe Wake, GPU-Z telemetry (Load %, Fan %/RPM, Power / Limit W, Mem Clock, PerfCap Reason, PCIe Current @ Max, VBIOS, Shaders/TMUs/ROPs, API badges), Fake GPU & RTX 50-series Missing-ROP detection.
  - **Storage & Battery**: pure-Rust NVMe Health Log Page `0x02` & SATA SMART decoder visible by default + live SSD Thermal Oscilloscope + SMART CSV export; Laptop Battery Health Grade (`A+`–`F`), wear decay bar, cycle count, live wattage & Desktop AC mode.
- **Automated Rig Doctor (14 Rules) & Cryptographic PC Passport Studio**:
  - Always-visible Rig Doctor Audit Strip on Overview with `0–100` Rig Health Score and explicit `BUY` / `NEGOTIATE` / `WALK AWAY` Used-PC Buyer Verdict.
  - 4-theme × 2-aspect 2× Retina PNG / SVG / PDF / Reddit Markdown / Signed JSON Passport generator with Privacy Shield serial masking ON by default, **built-in Cryptographic PNG/JSON Verifier UI** (`VERIFIED AUTHENTIC` vs `TAMPERED`), and 1-click AI MCP config snippet.
- **Standalone Portable CLI, `ratatui` Live TUI & 14-Tool MCP Server**:
  - Zero-dependency `rustz.exe` works on USB sticks, SSH, and WinPE, exposing 14 typed read-only-by-default MCP tools for AI hardware troubleshooting and used-PC buyer audits.
