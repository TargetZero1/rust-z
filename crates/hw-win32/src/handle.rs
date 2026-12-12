use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    HDEVINFO, SetupDiDestroyDeviceInfoList,
};
use windows::Win32::Foundation::{
    CloseHandle, DEVPROPKEY, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree,
};
use windows::core::GUID;

/// Standard Windows WDK `pciprop.h` PCIe device property keys (`{3ab22e31-8264-4b4e-9af5-a8d2d8e33e62}`).
const PCI_DEVICE_DEVPKEY_FMTID: GUID = GUID::from_values(
    0x3ab22e31,
    0x8264,
    0x4b4e,
    [0x9a, 0xf5, 0xa8, 0xd2, 0xd8, 0xe3, 0x3e, 0x62],
);

pub(crate) const DEVPKEY_PCI_DEVICE_CURRENT_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE_DEVPKEY_FMTID,
    pid: 9,
};
pub(crate) const DEVPKEY_PCI_DEVICE_CURRENT_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE_DEVPKEY_FMTID,
    pid: 10,
};
pub(crate) const DEVPKEY_PCI_DEVICE_MAX_LINK_SPEED: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE_DEVPKEY_FMTID,
    pid: 11,
};
pub(crate) const DEVPKEY_PCI_DEVICE_MAX_LINK_WIDTH: DEVPROPKEY = DEVPROPKEY {
    fmtid: PCI_DEVICE_DEVPKEY_FMTID,
    pid: 12,
};
use windows::Win32::System::Performance::{PDH_HQUERY, PdhCloseQuery};
use windows::Win32::System::Registry::{HKEY, RegCloseKey};

/// RAII wrapper for Win32 kernel `HANDLE`. Automatically closes on drop.
#[derive(Debug)]
pub(crate) struct OwnedHandle(HANDLE);

impl OwnedHandle {
    /// Wraps a valid Win32 `HANDLE`. Returns `None` if null or `INVALID_HANDLE_VALUE`.
    pub(crate) fn new(handle: HANDLE) -> Option<Self> {
        if handle.is_invalid() || handle == INVALID_HANDLE_VALUE || handle.0.is_null() {
            None
        } else {
            Some(Self(handle))
        }
    }

    pub(crate) fn as_raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && self.0 != INVALID_HANDLE_VALUE && !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

// SAFETY: Win32 kernel handles (file, token, IOCP) are process-wide handles safe to send/share.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

/// RAII wrapper for Win32 Registry `HKEY`.
#[derive(Debug)]
pub(crate) struct OwnedRegKey(HKEY);

impl OwnedRegKey {
    pub(crate) fn new(key: HKEY) -> Self {
        Self(key)
    }

    pub(crate) fn as_raw(&self) -> HKEY {
        self.0
    }
}

impl Drop for OwnedRegKey {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// RAII wrapper for SetupAPI `HDEVINFO`.
#[derive(Debug)]
pub(crate) struct OwnedDevInfo(HDEVINFO);

impl OwnedDevInfo {
    pub(crate) fn new(info: HDEVINFO) -> Option<Self> {
        if info.is_invalid() {
            None
        } else {
            Some(Self(info))
        }
    }

    pub(crate) fn as_raw(&self) -> HDEVINFO {
        self.0
    }
}

impl Drop for OwnedDevInfo {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = SetupDiDestroyDeviceInfoList(self.0);
            }
        }
    }
}

/// RAII wrapper for PDH query handle `PDH_HQUERY`.
#[derive(Debug)]
pub(crate) struct OwnedPdhQuery(PDH_HQUERY);

impl OwnedPdhQuery {
    pub(crate) fn new(query: PDH_HQUERY) -> Self {
        Self(query)
    }

    pub(crate) fn as_raw(&self) -> PDH_HQUERY {
        self.0
    }
}

impl Drop for OwnedPdhQuery {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = PdhCloseQuery(self.0);
            }
        }
    }
}

// SAFETY: Access to `OwnedPdhQuery` is serialized by `PdhSampler` (`&mut self`).
unsafe impl Send for OwnedPdhQuery {}

/// RAII wrapper for `LocalAlloc`-allocated memory freed via `LocalFree`.
pub(crate) struct OwnedLocalMem(*mut c_void);

impl OwnedLocalMem {
    pub(crate) fn new(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }
}

impl Drop for OwnedLocalMem {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0)));
            }
        }
    }
}

/// Encode a Rust `&str` or `&OsStr` as a NUL-terminated UTF-16 `Vec<u16>`.
pub(crate) fn to_wide_null(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Decode a NUL-terminated UTF-16 slice into a trimmed `String`.
pub(crate) fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

/// Decode raw UTF-16LE bytes (e.g. from Registry or SetupAPI) into a trimmed `String`.
pub(crate) fn from_wide_bytes(bytes: &[u8]) -> String {
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    from_wide_slice(&u16s)
}

/// Decode raw UTF-16LE MULTI_SZ bytes into a `Vec<String>`.
pub(crate) fn from_wide_multi_sz(bytes: &[u8]) -> Vec<String> {
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, &ch) in u16s.iter().enumerate() {
        if ch == 0 {
            if idx > start {
                out.push(String::from_utf16_lossy(&u16s[start..idx]));
            }
            start = idx + 1;
        }
    }
    out
}
