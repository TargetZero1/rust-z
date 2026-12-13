# Contributing to Rust-Z

Thanks for helping make Rust-Z a faster, cleaner, zero-kernel-driver Windows hardware studio!

## Prerequisites

- **Windows 10/11 x64** (required for Win32 hardware probes, IOCP unbuffered benchmarks, and desktop installers)
- **Rust 1.92+** (Edition 2024) with `rustfmt`, `clippy`, and `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`)
- **Trunk** + **Tauri CLI** (`cargo install trunk tauri-cli`) — **no Node.js or npm required**

## Workspace Layout

- `crates/hw-model` — Shared domain types, telemetry snapshots & `HardwareBackend` trait (`#![forbid(unsafe_code)]`)
- `crates/hw-db` — Offline PCI, JEDEC, GPU (incl. RTX 50 ROP specs), CPU & benchmark reference databases (`#![forbid(unsafe_code)]`)
- `crates/hw-win32` — Audited user-mode Win32 leaf (**ONLY crate allowed `unsafe`**, strictly RAII-wrapped, zero kernel drivers)
- `crates/hw-decode` — Pure-Rust SMBIOS, NVMe Log Page `0x02`, SATA SMART & CPUID decoders (`#![forbid(unsafe_code)]`)
- `crates/hw-doctor` — 14 Rig Doctor diagnostic rules, `0–100` Rig Health Score & Used-PC Buyer Verdict (`#![forbid(unsafe_code)]`)
- `crates/hw-bench` — Unbuffered IOCP storage bench, 4-kernel CPU bench, multi-threaded RAM bandwidth/latency bench & OCCT-parity CPU/RAM stability stress engine (`#![forbid(unsafe_code)]`)
- `crates/hw-card` — 4-theme SVG → `resvg`/`tiny-skia` 2× Retina PNG + SHA-256 `tEXt` signing & verification + PDF + Markdown (`#![forbid(unsafe_code)]`)
- `apps/cli` — Standalone `rustz` CLI, `ratatui` live TUI (`rustz watch`) & 14-tool stdio MCP server (`#![forbid(unsafe_code)]`)
- `apps/desktop/src-ui` — Pure-Rust Leptos 0.8 WASM desktop UI, WebGL2 PBR 3D engine, interactive oscilloscopes & Mini-HUD (`#![forbid(unsafe_code)]`)
- `apps/desktop/src-tauri` — Tauri 2.0 native Windows shell, IPC commands, live system tray & floating Mini-HUD window (`#![forbid(unsafe_code)]`)

## Before Opening a Pull Request

Run all checks locally:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --exclude rustz-desktop

cd apps\desktop\src-ui
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
trunk build --release
```

## Guidelines

1. **Zero kernel drivers & anti-cheat safe**: never add `WinRing0`, ring-0 `.sys` drivers, or DLL injection hooks. Every probe must use sanctioned user-mode Win32/DXGI/NVML/IOCTL APIs.
2. **Preserve the safety boundary**: keep `#![forbid(unsafe_code)]` across every crate outside `crates/hw-win32`. Any new Win32 FFI goes in `crates/hw-win32` behind safe RAII wrappers.
3. **100% offline & zero telemetry**: never add analytics, update pings, cloud accounts, or external network calls.
4. **Stay trademark-safe**: never use third-party product names in crate names, binary names, or UI branding.
