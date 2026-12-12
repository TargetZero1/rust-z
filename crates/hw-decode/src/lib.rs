#![forbid(unsafe_code)]

//! Rust-Z safe hardware decoding and `WindowsHardwareBackend` implementation.
//!
//! Strictly `#![forbid(unsafe_code)]` — all Win32 FFI is isolated inside `hw-win32`.

pub mod backend;
pub mod smart;
pub mod smbios;

pub use backend::WindowsHardwareBackend;
pub use smart::{DecodedSmart, decode_nvme_smart_log, decode_sata_smart_raw};
pub use smbios::{DecodedSmbios, decode_smbios};
