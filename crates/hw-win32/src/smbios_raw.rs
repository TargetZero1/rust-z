use crate::handle::{OwnedRegKey, from_wide_bytes, from_wide_slice, to_wide_null};
use hw_model::{HwError, Result};
use std::mem::size_of;
use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::SystemInformation::{
    FIRMWARE_TABLE_PROVIDER, FIRMWARE_TYPE, FirmwareTypeUefi, GetFirmwareType,
    GetSystemFirmwareTable,
};
use windows::core::{PCWSTR, PWSTR};

#[derive(Debug, Clone, Default)]
pub struct SecurityMdmInfo {
    pub uefi_boot: bool,
    pub secure_boot: Option<bool>,
    pub tpm_present: Option<bool>,
    pub mdm_enrolled: bool,
    pub mdm_provider: Option<String>,
}

/// Read the raw SMBIOS firmware table (`RawSMBIOSData`) via `GetSystemFirmwareTable('RSMB', 0)`.
pub fn read_raw_smbios() -> Result<Vec<u8>> {
    // 'RSMB' as big-endian multi-character constant (0x52534D42)
    const RSMB: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));

    unsafe {
        let required = GetSystemFirmwareTable(RSMB, 0, None);
        if required == 0 {
            return Err(HwError::Platform(
                "GetSystemFirmwareTable(RSMB) returned 0 bytes".into(),
            ));
        }
        let mut buf = vec![0u8; required as usize];
        let written = GetSystemFirmwareTable(RSMB, 0, Some(&mut buf));
        if written == 0 {
            return Err(HwError::Platform(
                "GetSystemFirmwareTable(RSMB) read failed".into(),
            ));
        }
        buf.truncate(written as usize);
        Ok(buf)
    }
}

/// Inspect Windows Registry and firmware APIs for UEFI boot, Secure Boot, TPM, and corporate MDM enrollment.
pub fn read_security_mdm_info() -> SecurityMdmInfo {
    let secure_boot = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\SecureBoot\State",
        "UEFISecureBootEnabled",
    )
    .map(|v| v != 0);

    let uefi_boot = {
        let mut fw_type = FIRMWARE_TYPE::default();
        let ok = unsafe { GetFirmwareType(&mut fw_type).is_ok() };
        if ok {
            fw_type == FirmwareTypeUefi
        } else {
            secure_boot.is_some()
        }
    };

    let tpm_present = detect_tpm_present();
    let (mdm_enrolled, mdm_provider) = detect_corporate_mdm();

    SecurityMdmInfo {
        uefi_boot,
        secure_boot,
        tpm_present,
        mdm_enrolled,
        mdm_provider,
    }
}

fn detect_tpm_present() -> Option<bool> {
    // Check HKLM\SYSTEM\CurrentControlSet\Services\TPM
    let start = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Services\TPM",
        "Start",
    );
    // Also check HKLM\SYSTEM\CurrentControlSet\Services\TPM\WMI (created when a TPM device is bound)
    let wmi_key_exists = open_reg_key(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Services\TPM\WMI",
    )
    .is_some();

    if wmi_key_exists {
        Some(true)
    } else {
        // Start == 4 means SERVICE_DISABLED
        start.map(|start_val| start_val != 4)
    }
}

/// Detect genuine corporate MDM enrollment (Intune, Workspace ONE, Jamf, etc.)
/// while carefully ignoring Windows' built-in personal/internal Enrollment entries.
fn detect_corporate_mdm() -> (bool, Option<String>) {
    let Some(root) = open_reg_key(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Enrollments") else {
        return (false, None);
    };

    let mut idx = 0u32;
    let mut name_buf = [0u16; 256];

    loop {
        let mut name_len = name_buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                root.as_raw(),
                idx,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                None,
                None,
                None,
            )
        };
        if res == ERROR_NO_MORE_ITEMS {
            break;
        }
        idx += 1;
        if res.is_err() {
            continue;
        }

        let subkey_name = from_wide_slice(&name_buf[..name_len as usize]);
        // Only inspect GUID enrollment entries (ignore Context, Status, ValidNodePaths, Ownership, etc.)
        if !looks_like_guid(&subkey_name) {
            continue;
        }

        let full_subpath = format!(r"SOFTWARE\Microsoft\Enrollments\{subkey_name}");

        // Require EnrollmentState == 1 (actively enrolled).
        let state = read_reg_dword(HKEY_LOCAL_MACHINE, &full_subpath, "EnrollmentState");
        if state != Some(1) {
            continue;
        }

        // EnrollmentType: 0 = Device MDM, 6 = MDM (Intune/3rd-party), 13 = Entra ID / Azure AD MDM.
        // Ignore internal types (e.g., 1=MAM, 4=MSA, 5=Provisioning, 18=MDE/Defender, 20/26=Local/WUfB).
        let enroll_type = read_reg_dword(HKEY_LOCAL_MACHINE, &full_subpath, "EnrollmentType");
        if let Some(et) = enroll_type
            && !matches!(et, 0 | 6 | 13)
        {
            continue;
        }

        let provider = read_reg_string(HKEY_LOCAL_MACHINE, &full_subpath, "ProviderID")
            .unwrap_or_default()
            .trim()
            .to_string();
        let upn = read_reg_string(HKEY_LOCAL_MACHINE, &full_subpath, "UPN")
            .unwrap_or_default()
            .trim()
            .to_string();
        let discovery_url =
            read_reg_string(HKEY_LOCAL_MACHINE, &full_subpath, "DiscoveryServiceFullURL")
                .unwrap_or_default()
                .trim()
                .to_string();

        // Filter out empty or known non-corporate/local internal providers.
        let prov_lower = provider.to_ascii_lowercase();
        let is_internal_provider = provider.is_empty()
            || prov_lower.contains("local_management")
            || prov_lower == "local"
            || prov_lower == "wmi"
            || prov_lower.contains("defender");

        if is_internal_provider {
            continue;
        }

        // Require an actual UPN (email/work account) OR an explicit MDM Discovery URL alongside ProviderID
        // so stray personal Windows keys never trigger a false positive.
        let has_work_upn = upn.contains('@') && !upn.to_ascii_lowercase().ends_with("@local");
        let has_mdm_url =
            discovery_url.starts_with("http://") || discovery_url.starts_with("https://");

        if has_work_upn || has_mdm_url {
            let label = if provider.eq_ignore_ascii_case("MS DM Server") {
                "Microsoft Intune (MS DM Server)".to_string()
            } else {
                provider
            };
            return (true, Some(label));
        }
    }

    (false, None)
}

fn looks_like_guid(s: &str) -> bool {
    let trimmed = s.trim_matches(|c| c == '{' || c == '}');
    if trimmed.len() != 36 {
        return false;
    }
    let bytes = trimmed.as_bytes();
    bytes[8] == b'-'
        && bytes[13] == b'-'
        && bytes[18] == b'-'
        && bytes[23] == b'-'
        && trimmed
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 8 | 13 | 18 | 23) || b.is_ascii_hexdigit())
}

pub(crate) fn open_reg_key(root: HKEY, subpath: &str) -> Option<OwnedRegKey> {
    let sub_w = to_wide_null(subpath);
    unsafe {
        let mut hkey_raw = HKEY::default();
        if RegOpenKeyExW(
            root,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey_raw,
        )
        .is_ok()
        {
            Some(OwnedRegKey::new(hkey_raw))
        } else {
            None
        }
    }
}

pub(crate) fn read_reg_dword(root: HKEY, subpath: &str, value_name: &str) -> Option<u32> {
    let key = open_reg_key(root, subpath)?;
    let val_w = to_wide_null(value_name);
    let mut out: u32 = 0;
    let mut len = size_of::<u32>() as u32;
    let mut rtype = REG_VALUE_TYPE::default();
    unsafe {
        if RegQueryValueExW(
            key.as_raw(),
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut rtype),
            Some((&mut out as *mut u32).cast::<u8>()),
            Some(&mut len),
        )
        .is_ok()
            && rtype == REG_DWORD
        {
            Some(out)
        } else {
            None
        }
    }
}

pub(crate) fn read_reg_string(root: HKEY, subpath: &str, value_name: &str) -> Option<String> {
    let key = open_reg_key(root, subpath)?;
    let val_w = to_wide_null(value_name);
    let mut len: u32 = 0;
    let mut rtype = REG_VALUE_TYPE::default();
    unsafe {
        if RegQueryValueExW(
            key.as_raw(),
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut rtype),
            None,
            Some(&mut len),
        )
        .is_err()
            || len == 0
        {
            return None;
        }
        if rtype != REG_SZ && rtype != REG_EXPAND_SZ {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        if RegQueryValueExW(
            key.as_raw(),
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut rtype),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
        .is_ok()
        {
            buf.truncate(len as usize);
            Some(from_wide_bytes(&buf))
        } else {
            None
        }
    }
}
