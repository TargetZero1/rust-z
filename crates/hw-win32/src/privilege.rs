use crate::handle::{OwnedHandle, to_wide_null};
use hw_model::{HwError, Result};
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// Returns `true` if the current process is running with elevated Administrator privileges.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token_raw = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token_raw).is_err() {
            return false;
        }
        let Some(token) = OwnedHandle::new(token_raw) else {
            return false;
        };

        let mut elevation = TOKEN_ELEVATION::default();
        let mut return_len: u32 = 0;
        let ok = GetTokenInformation(
            token.as_raw(),
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        );

        ok.is_ok() && elevation.TokenIsElevated != 0
    }
}

/// Relaunch the current executable with UAC elevation (`ShellExecuteW("runas")`).
pub fn relaunch_elevated() -> Result<()> {
    let exe_path = std::env::current_exe()
        .map_err(|e| HwError::Platform(format!("failed to locate current executable: {e}")))?;

    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|arg| {
            if arg.contains(' ') || arg.contains('"') {
                format!("\"{}\"", arg.replace('"', "\\\""))
            } else {
                arg
            }
        })
        .collect();
    let args_joined = args.join(" ");

    let exe_w = to_wide_null(&exe_path);
    let args_w = to_wide_null(&args_joined);
    let params_ptr = if args_joined.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(args_w.as_ptr())
    };

    unsafe {
        let hinst = ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(exe_w.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        // ShellExecuteW returns an HINSTANCE > 32 on success.
        let code = hinst.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(HwError::ElevationRequired(format!(
                "UAC elevation declined or failed (ShellExecuteW code {code})"
            )))
        }
    }
}
