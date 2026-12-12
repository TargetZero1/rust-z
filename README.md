<div align="center">
  <img src="docs/logo.png" alt="Rust-Z Logo" width="112" />
  <h1>Rust-Z</h1>
  <p><strong>All-in-One Pure-Rust CPU-Z + GPU-Z + CrystalDiskInfo + CrystalDiskMark + Battery Health + Verified PC Passport Studio</strong></p>
  <p>Zero Kernel Drivers · Zero Anti-Cheat Bans · Zero Ads · Zero JavaScript/TypeScript · 100% Offline</p>
  <p>
    <img src="https://img.shields.io/badge/Rust-100%25_Pure_Rust-orange?style=flat-square&logo=rust" alt="Pure Rust" />
    <img src="https://img.shields.io/badge/Unsafe-Quarantined_Win32_Leaf-10b981?style=flat-square" alt="Safe Rust" />
    <img src="https://img.shields.io/badge/Kernel_Drivers-Zero_(No_WinRing0)-22d3ee?style=flat-square" alt="Zero Kernel Drivers" />
    <img src="https://img.shields.io/badge/Installer-2.70_MB_NSIS-0284c7?style=flat-square" alt="2.70 MB Installer" />
    <img src="https://img.shields.io/badge/MCP_Server-14_Tools-ff6b2c?style=flat-square" alt="14 MCP Tools" />
    <img src="https://img.shields.io/badge/License-MIT-slate?style=flat-square" alt="MIT License" />
  </p>
</div>

---

Every PC builder, gamer, and secondhand-laptop buyer ends up installing **5 separate legacy Windows tools** — **CPU-Z**, **GPU-Z**, **CrystalDiskInfo** (with ads & anime skin bloat), **CrystalDiskMark**, and `powercfg /batteryreport` — plus risky ring-0 kernel drivers (`WinRing0`) that trigger Windows Defender and kernel anti-cheats (Riot Vanguard, FACEIT, EAC, BattlEye).

**Rust-Z** replaces all five with one **2.70 MB installer** (or **4.03 MB** USB-portable CLI/TUI/MCP binary) built from scratch in **100% Pure Rust** (Tauri 2 + Leptos 0.8 WebAssembly UI — zero JS, zero TS, zero `node_modules`).

### Verified PC Passport Cards (Real Output from `rustz card`)

| Dark Obsidian Instrument (`1200×630` Landscape) | Marketplace Buyer Receipt (`1080×1350` Portrait) |
| :---: | :---: |
| <img src="docs/passport-obsidian.png" alt="Rust-Z Obsidian Passport Card" width="520" /> | <img src="docs/passport-receipt.png" alt="Rust-Z Marketplace Buyer Receipt Card" width="320" /> |

> Every exported PNG and JSON Passport embeds a **cryptographic SHA-256 verification digest** (`tEXt` PNG metadata chunk) verifiable offline with `rustz verify passport.png` — so used-PC & laptop buyers know screenshots weren't Photoshopped, while Privacy Shield masks hostnames and serial numbers by default.

---

## Feature Highlights

- **Zero-Kernel-Driver Policy (No `WinRing0` / Zero Anti-Cheat Bans):** 100% user-mode Win32 APIs (`raw-cpuid`, `GetLogicalProcessorInformationEx`, `PdhAddEnglishCounterW`, `GetSystemFirmwareTable('RSMB')`, DXGI, `D3DKMT`, `nvml.dll`, inbox `stornvme.sys` IOCTLs, `GUID_DEVICE_BATTERY`). Works out-of-the-box as a **Standard User with zero UAC popup** (optional 1-click elevation only if OEM NVMe/SATA SMART drivers restrict access).
- **CPU & Motherboard (`CPU-Z` Parity+):** Brand, codename, process node, live non-admin per-core clocks & loads with **P-core / E-core / LP-E / 3D V-Cache** badges, proportional L1/L2/L3 cache hierarchy diagram, ISA instruction set matrix, BIOS/UEFI/Secure Boot/TPM/MDM audit.
- **Memory / RAM (`CPU-Z Memory + SPD` Parity+):** Interactive physical **PCB DIMM slot diagram**, configured vs rated **XMP/EXPO MT/s** banner, JEDEC die vendor decoding (`SK Hynix`, `Samsung`, `Micron`, `G.Skill`, `Corsair`), and automatic single-channel misconfiguration alerts.
- **Graphics (`GPU-Z` Parity+):** Multi-GPU switcher, offline spec database (Architecture, Die, Shaders/TMUs/ROPs, VRAM Bus/Bandwidth), **PCIe Current @ Max link pill + built-in Render Test**, Resizable BAR status, **60 FPS multi-trace Canvas oscilloscope**, Fake GPU detector, and **RTX 50-series Missing-ROP defect alert**.
- **Storage & SMART Health (`CrystalDiskInfo` Parity+):** Exact pure-Rust NVMe Health Log Page `0x02` decoder (Health %, TBW, Data Read, Power-On Hours, Unsafe Shutdowns, Media Errors, Composite Temp, Thermal Throttle Minutes) + SATA SMART attributes + PCIe Gen/Lane transfer mode, in plain English with a 1-click Raw Hex drawer.
- **Storage & CPU Benchmarks (`CrystalDiskMark 8/9` + `CPU-Z Bench` Parity+):**
  - Native Win32 **IOCP unbuffered async engine** (`FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH | FILE_FLAG_OVERLAPPED | FILE_FLAG_DELETE_ON_CLOSE`) with incompressible `Xoshiro256PlusPlus` buffers, CDM warm-up + MAX pass scoring (`SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1`, `RND4K Q1T1`, `NVMe Peak`), `hdrhistogram` avg/p99 µs latency, **pre-run TBW Wear Estimator**, and **live SSD thermal watchdog**.
  - Deterministic 4-kernel `rayon` CPU benchmark (`1T` + `nT`: LZ77 compression, SHA-256/AES-256 crypto, cache-blocked DGEMM FP, L2/L3 pointer-chase) ranked against 12 reference CPUs.
- **Laptop Battery Health (`powercfg /batteryreport` Parity+):** Health Grade (`A+`–`F`), Design vs Full Charge mWh visual decay bar, wear %, cycle count, live charge/discharge wattage, voltage, chemistry, and graceful Desktop AC Power mode.
- **Automated Rig Doctor (14 Rules) & Used-PC Buyer Verdict:** `0–100` Rig Health Score + `Buy` / `Negotiate` / `Walk Away` audit catching Fake GPUs, Missing ROPs, failing SSDs, thermal throttling, corporate MDM/Intune locks, disabled XMP/EXPO, single-channel RAM, PCIe downgrades, and degraded batteries.

---

## Measured Footprint (v1.0.0 Windows x64 Release)

| Artifact | Size | Description |
| :--- | :---: | :--- |
| `Rust-Z_1.0.0_x64-setup.exe` | **2.70 MB** | Windows NSIS Desktop Installer (Tauri 2 + Pure-Rust Leptos WASM) |
| `Rust-Z_1.0.0_x64_en-US.msi` | **3.58 MB** | Windows MSI Enterprise Installer |
| `rustz-desktop.exe` | **6.92 MB** | Portable Desktop Studio binary |
| `rustz.exe` | **4.03 MB** | Zero-dependency standalone CLI + `ratatui` live TUI + 14-tool MCP server (runs on USB sticks & WinPE!) |

---

## Quick Start (CLI & 14-Tool MCP Server)

```bash
# Full hardware inspection
rustz inspect
rustz inspect --json --hide-serials

# Run 14 automated health & used-PC buyer checks
rustz doctor

# Human-readable NVMe/SATA SMART & Laptop Battery health
rustz smart
rustz battery

# Preview SSD write wear before benchmarking, then run Quick storage or CPU bench
rustz bench --target storage --preset quick --dry-run
rustz bench --target storage --drive C:\Temp --preset quick
rustz bench --target cpu

# Generate & cryptographically verify a PC Passport Card
rustz card --theme obsidian --aspect landscape --out passport.png
rustz card --theme receipt --aspect portrait --out buyer-receipt.png
rustz verify buyer-receipt.png

# Live terminal hardware dashboard (works over SSH & WinPE)
rustz watch
```

### MCP Server Configuration (Claude Desktop / Cursor / Antigravity / Codex)

Add `rustz mcp` to your MCP client config (read-only by default; pass `--allow-benchmarks` only if you want AI agents to trigger disk/CPU benchmarks):

```json
{
  "mcpServers": {
    "rust-z": {
      "command": "rustz",
      "args": ["mcp"]
    }
  }
}
```

Exposes **14 typed tools**: `get_rig_overview`, `run_rig_doctor`, `get_cpu_details`, `get_memory_topology`, `get_gpu_details`, `sample_live_telemetry`, `get_storage_smart`, `get_battery_health`, `audit_used_pc`, `estimate_storage_benchmark_wear`, `run_storage_benchmark`, `run_cpu_benchmark`, `generate_pc_passport`, `verify_pc_passport`.

---

## Architecture & Safety Boundary

```text
rust-z/
├── crates/
│   ├── hw-model/   # #![forbid(unsafe_code)] Shared domain models & HardwareBackend trait
│   ├── hw-db/      # #![forbid(unsafe_code)] Offline PCI, JEDEC, GPU (incl. RTX 50 ROPs), CPU & bench reference DB
│   ├── hw-win32/   # Audited Win32 user-mode leaf (ONLY crate with unsafe; RAII handle wrappers, zero kernel drivers)
│   ├── hw-decode/  # #![forbid(unsafe_code)] SMBIOS, NVMe Log 0x02, SATA SMART & CPUID decoders
│   ├── hw-doctor/  # #![forbid(unsafe_code)] 14 Rig Doctor rules, 0–100 Health Score & Used-PC Buyer Audit
│   ├── hw-bench/   # #![forbid(unsafe_code)] 4-kernel deterministic CPU bench & CDM-parity IOCP Storage bench
│   └── hw-card/    # #![forbid(unsafe_code)] 4-theme SVG -> resvg/tiny-skia 2x PNG + SHA-256 tEXt + PDF + Markdown
└── apps/
    ├── cli/        # #![forbid(unsafe_code)] 4.03 MB standalone CLI, ratatui watch TUI & 14-tool stdio MCP server
    └── desktop/
        ├── src-tauri/  # #![forbid(unsafe_code)] Tauri 2 shell, IPC commands, system tray & single-instance
        └── src-ui/     # #![forbid(unsafe_code)] Pure-Rust Leptos 0.8 WASM UI (8 screens + 60fps Canvas oscilloscopes)
```

---

## Building from Source (Windows)

```powershell
# 1. Verify workspace clippy & tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --exclude rustz-desktop

# 2. Build pure-Rust WASM UI
cd apps\desktop\src-ui
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
trunk build --release

# 3. Build standalone CLI + Desktop installers
cd ..\..\..
cargo build --release -p rustz-cli
cd apps\desktop\src-tauri
cargo tauri build
```

## License

MIT — see [LICENSE](LICENSE).
