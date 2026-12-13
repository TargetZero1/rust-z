<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/wordmark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/wordmark.png">
    <img src="docs/wordmark.png" alt="Rust-Z — Pure-Rust Windows Hardware Studio, Stress Lab, CLI &amp; 14-Tool MCP" width="760">
  </picture>
</p>

<p align="center"><b>All-in-one, zero-kernel-driver Windows Hardware Studio — Interactive 3D Inspector, Sensors Matrix, Stress &amp; Bench Lab, Floating Mini-HUD, CLI &amp; 14-Tool MCP Server in pure Rust.</b></p>

<p align="center">
  <a href="https://github.com/TargetZero1/rust-z/releases/latest"><img src="https://img.shields.io/github/v/release/TargetZero1/rust-z?color=ff6b2c&amp;label=release" alt="Release"></a>
  <img src="https://img.shields.io/badge/kernel_drivers-zero_(no_WinRing0)-22d3ee" alt="Zero Kernel Drivers">
  <img src="https://img.shields.io/badge/unsafe_code-quarantined_Win32_leaf-34d399" alt="Quarantined Unsafe Boundary">
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-e05a3a" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Windows%20Installer-5.03%20MB-38bdf8" alt="5.03 MB Installer">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License">
</p>

<p align="center">
  <a href="#why-rust-z">Why Rust-Z</a> ·
  <a href="#desktop-studio">Screenshots</a> ·
  <a href="#measured-footprint">Footprint</a> ·
  <a href="#install">Install</a> ·
  <a href="#capabilities">9 Tabs &amp; 14 MCP Tools</a> ·
  <a href="#security--zero-kernel-driver-boundary">Security</a> ·
  <a href="#cli-quick-reference">CLI</a> ·
  <a href="#architecture">Architecture</a>
</p>

<br>

<p align="center">
  <img src="docs/images/rustz-overview.png" alt="Rust-Z Overview — Interactive 3D WebGL2 PBR rig model, Rig Doctor 14-check Used-PC Buyer Verdict, live telemetry callouts, and Health Score" width="100%">
  <br>
  <sub>Rust-Z Studio Overview — free 360° interactive 3D PBR rig stage, live hardware callouts, and automated 14-check Rig Doctor audit.</sub>
</p>

---

<table>
<tr>
<td width="33%" valign="top">

### Replaces 7 Legacy Tools
Unifies **CPU-Z**, **GPU-Z**, **HWiNFO64**, **OCCT**, **CrystalDiskInfo**, **CrystalDiskMark**, and `powercfg /batteryreport` inside one sleek **5.03 MB** pure-Rust studio — with interactive 3D PBR hardware models, a searchable **Sensors Matrix**, and an anti-cheat-safe **Floating Mini-HUD**.

</td>
<td width="33%" valign="top">

### Active Stress &amp; Benchmarks
Not just passive specs: **OCCT-parity** multi-threaded CPU &amp; RAM stability burn-in with live `0 ERRORS` checking, real **WebGL2 raymarched GPU shader burn-in / PCIe wake**, **AIDA64-parity** RAM bandwidth &amp; latency, and **CrystalDiskMark-parity** unbuffered IOCP disk benchmarks.

</td>
<td width="33%" valign="top">

### Zero Drivers · Humans &amp; AI
Runs 100% in Windows user mode — **no `WinRing0`**, no Defender quarantines, no Vanguard/FACEIT/EAC anti-cheat bans. Ships with cryptographic **PC Passport Cards** (SHA-256 tamper verifier), a **4.04 MB** portable CLI/TUI, and a **14-tool stdio MCP server**.

</td>
</tr>
</table>

---

## Why Rust-Z

Every PC builder, overclocker, gamer, and secondhand-laptop buyer ends up juggling half a dozen 1990s Win32 utilities, ad-bloated disk checkers, and risky ring-0 kernel drivers (`WinRing0`) that trip Windows Defender, Win11 HVCI, and kernel anti-cheats. **Rust-Z packs the entire inspection, sensor, stress-testing, and verification lab into one 100% offline pure-Rust binary:**

- **Zero-kernel-driver &amp; anti-cheat safe**: 100% user-mode Win32 APIs (`raw-cpuid`, `GetLogicalProcessorInformationEx`, `PdhAddEnglishCounterW`, `GetSystemFirmwareTable('RSMB')`, DXGI, `D3DKMT`, optional dynamic `nvml.dll`, inbox `stornvme.sys` IOCTLs, `GUID_DEVICE_BATTERY`). Works out-of-the-box as a Standard User with zero UAC prompt and zero DLL injection.
- **Interactive 3D WebGL2 PBR hardware stage**: real Blender PBR `.glb` models (full rig, CPU, RAM DIMM, GPU, NVMe SSD, battery) rendered in pure-Rust WebGL2 with Khronos PBR Neutral tone mapping, live spinning fans, and smooth **360° quaternion trackball orbit + inertia**.
- **HWiNFO64-parity Sensors Matrix &amp; interactive oscilloscopes**: searchable **Current / Min / Avg / Max** table with inline sparklines, Bottleneck &amp; PerfCap Diagnostic Strip, 1-click **CSV Telemetry Logger**, and 60 FPS oscilloscopes with hover crosshair tooltips and clickable trace isolation.
- **Active Stress &amp; Stability Lab**: golden-checked multi-threaded **CPU Burn**, rotating moving-inversions **RAM Stability** bit-flip detector, Combined CPU+RAM stress, real multi-pass **WebGL2 GPU Shader Burn-In / PCIe Wake**, **RAM Bandwidth &amp; DRAM Latency**, and **IOCP Unbuffered Storage + 4-Kernel CPU Benchmarks** with live stage progress, Cancel, TBW wear preview, and Run History.
- **Always-on-top Floating Mini-HUD**: frameless compact telemetry bar (`CPU % · GHz | GPU °C · W | RAM GB | SSD °C`) pinned to any corner or second monitor with zero game hooks.
- **Used-PC Buyer Audit &amp; Cryptographic PC Passport**: automated 14-rule **Rig Doctor** (`BUY` / `NEGOTIATE` / `WALK AWAY` verdict catching fake GPUs, RTX 50 missing ROPs, failing NVMe drives, corporate MDM/Intune locks, disabled XMP/EXPO, single-channel RAM, and worn batteries) + SHA-256 signed PNG/JSON Passports with a built-in **Cryptographic Verifier**.

---

## Desktop Studio

Built with **Tauri 2 + pure-Rust Leptos 0.8 WebAssembly** (zero TypeScript, zero JavaScript, zero `node_modules`) in dual **Obsidian Dark** and **Lab Light** themes.

<table>
<tr>
<td width="50%"><img src="docs/images/rustz-sensors.png" alt="Rust-Z Sensors Matrix — Searchable Current/Min/Avg/Max telemetry table, inline sparklines, PerfCap diagnostic strip, and CSV logger"></td>
<td width="50%"><img src="docs/images/rustz-stress.png" alt="Rust-Z Bench and Stress Lab — OCCT-parity CPU/RAM/GPU stability testing with live error counter, RAM bandwidth/latency, and unbuffered storage bench"></td>
</tr>
<tr>
<td align="center"><sub>Sensors Matrix — HWiNFO64-parity Cur/Min/Avg/Max table, sparklines &amp; CSV logger</sub></td>
<td align="center"><sub>Bench &amp; Stress Lab — CPU/RAM/GPU stability stress, RAM bandwidth &amp; IOCP disk bench</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/rustz-graphics.png" alt="Rust-Z Graphics — Interactive 3D GPU model, real WebGL2 shader burn-in / PCIe wake test, PerfCap telemetry, and 5-trace oscilloscope"></td>
<td width="50%"><img src="docs/images/rustz-cpu.png" alt="Rust-Z CPU and Board — Always-visible Per-Core Silicon Heatmap Matrix (P/E/LP/3D badges), proportional L1/L2/L3 cache strip, and live scope"></td>
</tr>
<tr>
<td align="center"><sub>Graphics — GPU-Z telemetry, PCIe Current @ Max &amp; live WebGL2 GPU shader burn-in</sub></td>
<td align="center"><sub>CPU &amp; Board — Always-visible per-core silicon heatmap &amp; cache hierarchy</sub></td>
</tr>
</table>

### Verified PC Passport Cards (Real Output from `rustz card`)

| Dark Obsidian Instrument (`1200×630` Landscape) | Marketplace Buyer Receipt (`1080×1350` Portrait) |
| :---: | :---: |
| <img src="docs/passport-obsidian.png" alt="Rust-Z Obsidian Passport Card" width="520" /> | <img src="docs/passport-receipt.png" alt="Rust-Z Marketplace Buyer Receipt Card" width="320" /> |

> Every exported PNG and JSON Passport embeds a deterministic **SHA-256 verification digest** (`tEXt` PNG metadata chunk) verifiable offline in the **PC Passport** tab or via `rustz verify passport.png` — so secondhand buyers know screenshots were never altered, while **Privacy Shield** masks hostnames and serial numbers by default.

---

## Measured Footprint

Measured on Windows 11 x64 (`--release`, `opt-level = "s"`, `lto = "fat"`, `strip = true`, `panic = "abort"`, `overflow-checks = true`).

| Artifact | Size (v1.0.0) | Description |
| :--- | :---: | :--- |
| **`Rust-Z_1.0.0_x64-setup.exe`** | **5.03 MB** | Windows NSIS Desktop Installer (Tauri 2 + Leptos WASM + 3D PBR `.glb` assets) |
| **`Rust-Z_1.0.0_x64_en-US.msi`** | **5.98 MB** | Standard Windows MSI Enterprise Installer |
| **`Rust-Z-Portable.exe`** | **9.56 MB** | Zero-install portable Desktop Studio executable |
| **`rustz.exe`** | **4.04 MB** | Zero-dependency standalone CLI + `ratatui` live TUI + 14-tool MCP server (USB &amp; WinPE ready) |

---

## Install

### Desktop App &amp; CLI (Windows x64)

Download directly from [**GitHub Releases (`v1.0.0`)**](https://github.com/TargetZero1/rust-z/releases/latest) — every release includes `SHA256SUMS.txt`:

| Package | Size | Best For |
| :--- | :---: | :--- |
| **`Rust-Z_1.0.0_x64-setup.exe`** | **5.03 MB** | Recommended Windows installer (Start Menu, native Dark titlebar, live System Tray, Mini-HUD) |
| **`Rust-Z_1.0.0_x64_en-US.msi`** | **5.98 MB** | Enterprise / standard MSI deployment |
| **`Rust-Z-Portable.exe`** | **9.56 MB** | Zero-install standalone desktop executable (run from USB or any folder) |
| **`rustz.exe`** | **4.04 MB** | Standalone CLI + `rustz watch` TUI + 14-tool MCP server for terminals, SSH, WinPE &amp; AI agents |

Verify your download against `SHA256SUMS.txt` in PowerShell:

```powershell
Get-FileHash .\Rust-Z_1.0.0_x64-setup.exe -Algorithm SHA256
```

### AI Agents (14-Tool Stdio MCP Server)

Rust-Z's MCP server is strictly **opt-in**, binds **no network ports**, and runs **read-only by default** over stdin/stdout (pass `--allow-benchmarks` only if you want an AI agent to trigger disk/CPU benchmarks).

**Claude Code:**

```sh
claude mcp add --scope user rust-z -- /path/to/rustz.exe mcp
```

**Claude Desktop, Cursor, Codex, or Antigravity:**

```json
{
  "mcpServers": {
    "rust-z": {
      "command": "/path/to/rustz.exe",
      "args": ["mcp", "--write-root", "/path/to/passports"]
    }
  }
}
```

---

## Security &amp; Zero-Kernel-Driver Boundary

Rust-Z is built to inspect real personal rigs without weakening Windows security or tripping anti-cheats. See [`SECURITY.md`](SECURITY.md) for the full policy.

- **Zero Ring-0 Drivers**: never ships `WinRing0` or custom `.sys` drivers and never injects DLLs into running processes.
- **Quarantined `unsafe` Leaf**: `#![forbid(unsafe_code)]` is enforced at compile time across **9 of 10** workspace crates; only `crates/hw-win32` calls Win32/DXGI/NVML APIs behind audited RAII wrappers.
- **Hardened Release Builds &amp; Zero-Network CSP**: `overflow-checks = true`, `lto = "fat"`, `strip = true`, `panic = "abort"`, strict offline Tauri CSP (`connect-src 'self' ipc: http://ipc.localhost`), zero external network requests, and Privacy Shield serial masking ON by default.
- **Opt-In Sandboxed MCP Gating**:

| Flag | Default | Purpose |
| :--- | :---: | :--- |
| `--allow-benchmarks` | `false` | Opt-in gate required before an AI agent may invoke `run_storage_benchmark` or `run_cpu_benchmark` |
| `--write-root <DIR>` | *(optional)* | Canonicalizes and jails `generate_pc_passport` file writes inside an approved directory |

---

## Capabilities

### Desktop Studio (9 Live Views)

| # | Tab | Highlights |
| :---: | :--- | :--- |
| `1` | **Overview** | Interactive 360° 3D Rig stage with live clickable callouts, `0–100` Rig Health Score, explicit `BUY` / `NEGOTIATE` / `WALK AWAY` verdict badge &amp; always-visible 14-check Rig Doctor Audit Strip |
| `2` | **CPU &amp; Board** | Interactive 3D CPU, always-visible **Per-Core Silicon Heatmap Matrix** (`P` / `E` / `LP-E` / `3D V-Cache` + live MHz &amp; load heat), proportional L1/L2/L3 cache strip, ISA pills, live CPU oscilloscope, BIOS/UEFI/Secure Boot/TPM/MDM audit |
| `3` | **Memory** | Interactive 3D DDR DIMM, clickable **Physical DIMM Channel Slot Map**, configured vs rated XMP/EXPO MT/s banner, JEDEC die vendor decoding, single-channel alert, live RAM scope &amp; inline RAM Bandwidth Bench |
| `4` | **Graphics** | Interactive 3D GPU, multi-GPU switcher, real **WebGL2 Raymarched GPU Shader Burn-In / PCIe Wake** (`Wake` / `High` / `Extreme`), Load %, Fan %/RPM, Power/Limit W, Mem Clock, PerfCap Reason, PCIe Current @ Max, VBIOS, Shaders/TMUs/ROPs, API badges, Fake GPU &amp; RTX 50 Missing-ROP checks |
| `5` | **Storage** | Interactive 3D NVMe SSD, live primary SSD temp + **Thermal Oscilloscope**, visible-by-default pure-Rust NVMe Log `0x02` &amp; SATA SMART table (Health %, TBW, POH, Unsafe Shutdowns, Media Errors, Raw Hex drawer) &amp; Export SMART CSV |
| `6` | **Battery &amp; Power** | Interactive 3D Battery, Health Grade (`A+`–`F`), Design vs Full Charge mWh decay bar, wear %, cycle count, live wattage scope &amp; Desktop AC Power mode |
| `7` | **Sensors Matrix** | HWiNFO64-parity searchable **Current / Min / Avg / Max** telemetry table with inline sparklines, live Bottleneck &amp; PerfCap Diagnostic Strip, Reset Min/Max &amp; 1-click **CSV Telemetry Logger** |
| `8` | **Bench &amp; Stress** | **4-Engine Lab**: OCCT-parity CPU / RAM / Combined / GPU Stability Stress (live `0 ERRORS` counter &amp; background persistence), AIDA64-parity RAM Bandwidth &amp; Latency, CrystalDiskMark-parity IOCP Storage Bench (with TBW wear preview &amp; thermal watchdog), 4-kernel CPU Bench, live stage progress, Cancel &amp; Run History |
| `9` | **PC Passport** | 4-theme × 2-aspect PNG / SVG / PDF / Reddit Markdown / Signed JSON generator, Privacy Shield toggle, built-in **Cryptographic PNG/JSON Verifier** (`VERIFIED AUTHENTIC` vs `TAMPERED`), and 1-click MCP config copy |

### 14 MCP Tools (`rustz mcp`)

| Group | Tool Names |
| :--- | :--- |
| **Inspect &amp; Telemetry** | `get_rig_overview` `get_cpu_details` `get_memory_topology` `get_gpu_details` `sample_live_telemetry` `get_storage_smart` `get_battery_health` |
| **Audit &amp; Diagnostics** | `run_rig_doctor` `audit_used_pc` `estimate_storage_benchmark_wear` |
| **Benchmarks (Opt-In)** | `run_storage_benchmark` `run_cpu_benchmark` |
| **PC Passport** | `generate_pc_passport` `verify_pc_passport` |

### CLI Quick Reference

```powershell
rustz inspect                                              # Full hardware report
rustz inspect --section gpu --json --hide-serials          # JSON hardware snapshot with Privacy Shield
rustz doctor                                               # 14 automated health & used-PC buyer checks
rustz smart --raw                                          # NVMe Log 0x02 / SATA SMART + raw hex
rustz battery                                              # Battery wear, cycles & live wattage
rustz bench --target storage --preset quick --dry-run      # Preview SSD TBW wear before running
rustz bench --target storage --drive C:\Temp --preset quick
rustz bench --target cpu                                   # 4-kernel deterministic 1T/nT CPU bench
rustz card --theme obsidian --aspect landscape --out passport.png
rustz card --theme receipt --aspect portrait --out buyer-receipt.png
rustz verify buyer-receipt.png                             # Offline SHA-256 tamper verification
rustz watch                                                # Live ratatui terminal dashboard (SSH & WinPE)
rustz mcp                                                  # Start 14-tool stdio MCP server (read-only default)
```

---

## Keyboard Shortcuts &amp; Windows Integration

| Shortcut / Gesture | Action | Shortcut / Gesture | Action |
| :--- | :--- | :--- | :--- |
| `1` – `9` | Jump directly to any Studio tab | **3D Drag / Scroll** | Free 360° trackball orbit + zoom |
| **3D Double-Click** | Reset 3D camera angle | **Scope Hover / Legend Click** | Crosshair tooltip / isolate trace |
| **Mini HUD button** | Pop out frameless always-on-top telemetry bar | **Theme toggle** | Switch Obsidian Dark / Lab Light |

- **Floating Mini-HUD (`640×44`, frameless, always-on-top)**: drag to any corner or second monitor for live `CPU % · GHz | GPU °C · W | RAM GB | SSD °C` monitoring with zero game hooks.
- **Native Dark Titlebar &amp; Live System Tray**: native Windows dark chrome with live telemetry directly in the tray tooltip and quick tray actions (**Show Rust-Z**, **Toggle Mini HUD**, **Quit**).
- **100% Pure-Rust UI**: built with **Leptos 0.8 WASM + Tauri 2 + pure-Rust WebGL2** — zero npm, zero TypeScript, zero JavaScript bundles.

---

## Architecture

One shared Rust workspace powers every surface — Desktop Studio, Mini-HUD, portable CLI, `ratatui` TUI, and 14-tool MCP server — while quarantining all Win32 FFI inside a single audited leaf crate.

```mermaid
flowchart LR
    subgraph Surfaces["Surfaces — #![forbid(unsafe_code)]"]
        UI["Desktop Studio + Mini-HUD<br/>(Tauri 2 + Leptos 0.8 WASM + WebGL2 3D)"]
        CLI["rustz CLI + watch TUI<br/>(USB &amp; WinPE portable)"]
        MCP["14-Tool MCP Server<br/>(stdio JSON-RPC 2.0)"]
    end

    subgraph Engine["Core Crates — #![forbid(unsafe_code)]"]
        DEC["hw-decode + hw-db<br/>SMBIOS, NVMe 0x02, SMART, CPUID, GPU DB"]
        DOC["hw-doctor + hw-card<br/>14 Rules, Buyer Verdict, SHA-256 Passport"]
        BEN["hw-bench<br/>IOCP Disk, 4-Kernel CPU, RAM BW/Lat, Stress"]
    end

    WIN["crates/hw-win32<br/>Audited User-Mode Win32 Leaf<br/>(Zero Kernel Drivers)"]

    UI --> Engine
    CLI --> Engine
    MCP --> Engine
    Engine --> WIN
```

```text
rust-z/
├── crates/
│   ├── hw-model/   # #![forbid(unsafe_code)] Shared domain models & HardwareBackend trait
│   ├── hw-db/      # #![forbid(unsafe_code)] Offline PCI, JEDEC, GPU (incl. RTX 50 ROPs), CPU & bench DB
│   ├── hw-win32/   # Audited Win32 user-mode leaf (ONLY crate with unsafe; RAII wrappers, zero ring-0)
│   ├── hw-decode/  # #![forbid(unsafe_code)] SMBIOS, NVMe Log 0x02, SATA SMART & CPUID decoders
│   ├── hw-doctor/  # #![forbid(unsafe_code)] 14 Rig Doctor rules, 0–100 Health Score & Used-PC Verdict
│   ├── hw-bench/   # #![forbid(unsafe_code)] IOCP Storage, 4-kernel CPU, RAM BW/Latency & Stability Stress
│   └── hw-card/    # #![forbid(unsafe_code)] 4-theme SVG -> 2x PNG + SHA-256 tEXt + PDF + Markdown
├── apps/
│   ├── cli/        # #![forbid(unsafe_code)] 4.04 MB standalone CLI, ratatui watch TUI & 14-tool MCP
│   └── desktop/
│       ├── src-tauri/  # #![forbid(unsafe_code)] Tauri 2 shell, IPC, live System Tray & Mini-HUD window
│       └── src-ui/     # #![forbid(unsafe_code)] Pure-Rust Leptos 0.8 WASM UI, WebGL2 PBR 3D & scopes
├── docs/           # Brand assets, Verified PC Passports & Desktop Studio screenshots
└── .github/        # CI, Release workflow (with SHA256SUMS) & Dependabot
```

---

## Build &amp; Test

Requires **Windows 10/11 x64** and **Rust 1.92+** (Edition 2024) — **zero Node.js or npm required**.

```powershell
# 1. Format, lint, and test workspace crates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --exclude rustz-desktop

# 2. Verify and build the pure-Rust Leptos WASM UI
rustup target add wasm32-unknown-unknown
cargo install trunk tauri-cli
cd apps\desktop\src-ui
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
trunk build --release

# 3. Build standalone CLI + Windows Desktop installers (NSIS + MSI + Portable)
cd ..\..\..
cargo build --release -p rustz-cli
cd apps\desktop\src-tauri
cargo tauri build
```

---

## Roadmap

- **v1.1**: Historical multi-session benchmark comparison charts, custom fan/thermal alert thresholds, and automated Playwright UI screenshot regression harness.
- **v1.2**: Linux &amp; macOS read-only CLI/TUI backend (`hw-linux` / `hw-macos`) and portable Winget / Scoop manifest publishing.

See [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`CHANGELOG.md`](CHANGELOG.md) to get involved.

---

## Star History

<a href="https://star-history.com/#TargetZero1/rust-z&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=TargetZero1/rust-z&type=Date&theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=TargetZero1/rust-z&type=Date">
    <img alt="Star history chart" src="https://api.star-history.com/svg?repos=TargetZero1/rust-z&type=Date" width="600">
  </picture>
</a>

---

## License

MIT — see [LICENSE](LICENSE).

Not affiliated with CPUID, TechPowerUp, HWiNFO, OCCT, Crystal Dew World, FinalWire, NVIDIA, AMD, or Intel. All product names and trademarks belong to their respective owners.
