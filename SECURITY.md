# Security Policy

Rust-Z inspects low-level hardware state, storage SMART health, firmware tables, and serial numbers on personal and secondhand machines — where system integrity, anti-cheat safety, and user privacy are non-negotiable.

## Supported Versions

| Version | Supported |
| :--- | :---: |
| `1.0.x` | Yes |

## Security Architecture

- **Zero-Kernel-Driver Policy (No `WinRing0` / No Ring-0 `.sys`)**: Rust-Z runs 100% in Windows user mode using standard APIs (`raw-cpuid`, `GetLogicalProcessorInformationEx`, PDH, `GetSystemFirmwareTable`, DXGI, `D3DKMT`, optional dynamic `nvml.dll`, inbox `stornvme.sys` IOCTLs, `GUID_DEVICE_BATTERY`). It never installs kernel drivers, never injects DLLs into games (even for the always-on-top Mini-HUD), and will not trigger Windows Defender quarantines, Win11 HVCI conflicts, or kernel anti-cheats (Vanguard, FACEIT, EAC, BattlEye).
- **Strict Unsafe Quarantine**: Every crate outside `crates/hw-win32` enforces `#![forbid(unsafe_code)]` at compile time — including all parsers/decoders (`hw-decode`), diagnostic rules (`hw-doctor`), benchmarks & stress engines (`hw-bench`), PNG/SVG/PDF rendering (`hw-card`), CLI/TUI/MCP (`rustz-cli`), Tauri shell (`rustz-desktop`), and the Leptos WebAssembly UI (`rustz-ui`).
- **Hardened Release Builds**: Release artifacts compile with `overflow-checks = true`, `lto = "fat"`, `strip = true`, and `panic = "abort"`.
- **Zero-Network Desktop Sandbox**: The Tauri 2 desktop app enforces a strict offline Content Security Policy (`default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; connect-src 'self' ipc: http://ipc.localhost`), zero Node.js/JS dependencies, and zero telemetry.
- **Privacy Shield by Default**: Serial numbers, MAC-adjacent identifiers, and hostnames are masked by default in the UI and exported PC Passport Cards unless the user explicitly opts in.
- **Cryptographic Passport Tamper Detection**: Exported PC Passport PNGs and JSON files embed a deterministic SHA-256 verification digest (`tEXt` PNG chunk) verifiable offline via the built-in Passport Verifier UI or `rustz verify`.
- **Opt-In Sandboxed MCP Server**: `rustz mcp` opens zero network ports, runs strictly over stdin/stdout, is **read-only by default**, requires `--allow-benchmarks` to permit active disk/CPU benchmarks, and supports `--write-root <DIR>` to jail passport exports.
- **Verified Checksums**: Every GitHub Release ships with `SHA256SUMS.txt` so installers and binaries can be verified before execution.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately via **GitHub Security Advisories** on `TargetZero1/rust-z` (**Security → Advisories → Report a vulnerability**). Include:
1. Affected crate or binary (`hw-win32`, `hw-decode`, `hw-bench`, `hw-card`, `rustz-cli`, or `rustz-desktop`) and version.
2. Minimal reproduction steps or malformed input sample (e.g., crafted SMBIOS/SMART dump or Passport PNG).
3. Expected vs. observed impact.

We aim to acknowledge reports within 48 hours and ship a patched release promptly.
