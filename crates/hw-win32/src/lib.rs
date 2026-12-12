//! Rust-Z user-mode Win32 hardware probe & async I/O layer.
//!
//! This is the **ONLY** crate in the Rust-Z workspace permitted to contain `unsafe` FFI code.
//! Zero kernel drivers are used (no WinRing0), and every Win32 handle is wrapped in an RAII `Drop` guard.

mod handle;

pub mod async_io;
pub mod battery_ioctl;
pub mod cpu_topo;
pub mod gpu_probe;
pub mod pdh;
pub mod privilege;
pub mod smbios_raw;
pub mod storage_ioctl;
