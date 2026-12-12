use crate::handle::{OwnedDevInfo, OwnedHandle, OwnedLocalMem, from_wide_bytes, from_wide_slice};
use hw_model::BatteryInfo;
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Power::{
    BATTERY_CHARGING, BATTERY_INFORMATION, BATTERY_POWER_ON_LINE, BATTERY_QUERY_INFORMATION,
    BATTERY_STATUS, BATTERY_UNKNOWN_CAPACITY, BATTERY_UNKNOWN_RATE, BATTERY_UNKNOWN_TIME,
    BATTERY_UNKNOWN_VOLTAGE, BATTERY_WAIT_STATUS, BatteryDeviceName, BatteryEstimatedTime,
    BatteryInformation, BatteryManufactureName, BatterySerialNumber, GUID_DEVICE_BATTERY,
    GetSystemPowerStatus, IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_STATUS,
    IOCTL_BATTERY_QUERY_TAG, PowerGetActiveScheme, PowerReadFriendlyName, SYSTEM_POWER_STATUS,
};
use windows::core::{GUID, PCWSTR};

/// Probe laptop battery design/full/current capacity, wear grade, cycle count, live power rate,
/// and active Windows power plan. Gracefully returns `present = false` on desktops.
pub fn probe_battery() -> BatteryInfo {
    let power_plan = read_active_power_plan().unwrap_or_else(|| "Balanced".into());

    let mut sps = SYSTEM_POWER_STATUS::default();
    let has_sps = unsafe { GetSystemPowerStatus(&mut sps).is_ok() };
    let sps_on_ac = has_sps && sps.ACLineStatus == 1;
    let sps_charge_pct = if has_sps && sps.BatteryLifePercent <= 100 {
        Some(sps.BatteryLifePercent as f32)
    } else {
        None
    };
    let sps_charging = has_sps && (sps.BatteryFlag & 8) != 0;
    let sps_est_min = if has_sps && sps.BatteryLifeTime != u32::MAX && sps.BatteryLifeTime > 0 {
        Some(sps.BatteryLifeTime / 60)
    } else {
        None
    };

    if let Some(mut info) = probe_acpi_battery(&power_plan) {
        if info.estimated_minutes.is_none() {
            info.estimated_minutes = sps_est_min;
        }
        return info;
    }

    // Fallback: if no ACPI battery interface found, check GetSystemPowerStatus
    let sps_has_battery = has_sps && (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
    if sps_has_battery {
        return BatteryInfo {
            present: true,
            name: "System Battery".into(),
            manufacturer: "Unknown".into(),
            serial_number: String::new(),
            chemistry: "Li-Ion".into(),
            design_capacity_mwh: 0,
            full_charge_capacity_mwh: 0,
            current_capacity_mwh: 0,
            charge_pct: sps_charge_pct.unwrap_or(0.0),
            health_pct: 100.0,
            wear_pct: 0.0,
            grade: "N/A".into(),
            cycle_count: None,
            voltage_mv: None,
            power_rate_w: None,
            charging: sps_charging,
            on_ac: sps_on_ac,
            estimated_minutes: sps_est_min,
            power_plan,
        };
    }

    BatteryInfo {
        present: false,
        name: String::new(),
        manufacturer: String::new(),
        serial_number: String::new(),
        chemistry: String::new(),
        design_capacity_mwh: 0,
        full_charge_capacity_mwh: 0,
        current_capacity_mwh: 0,
        charge_pct: 0.0,
        health_pct: 0.0,
        wear_pct: 0.0,
        grade: "N/A".into(),
        cycle_count: None,
        voltage_mv: None,
        power_rate_w: None,
        charging: false,
        on_ac: true,
        estimated_minutes: None,
        power_plan,
    }
}

fn probe_acpi_battery(power_plan: &str) -> Option<BatteryInfo> {
    unsafe {
        let hdev_raw = SetupDiGetClassDevsW(
            Some(&GUID_DEVICE_BATTERY),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;
        let hdev = OwnedDevInfo::new(hdev_raw)?;

        let mut idx = 0u32;
        loop {
            let mut iface_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(
                hdev.as_raw(),
                None,
                &GUID_DEVICE_BATTERY,
                idx,
                &mut iface_data,
            )
            .is_err()
            {
                break;
            }
            idx += 1;

            let mut req_size: u32 = 0;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                hdev.as_raw(),
                &iface_data,
                None,
                0,
                Some(&mut req_size),
                None,
            );
            if req_size == 0 {
                continue;
            }
            let mut detail_buf = vec![0u8; req_size as usize];
            let detail_ptr = detail_buf
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail_ptr).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            if SetupDiGetDeviceInterfaceDetailW(
                hdev.as_raw(),
                &iface_data,
                Some(detail_ptr),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail_ptr).DevicePath).cast::<u16>();

            let handle_raw = CreateFileW(
                PCWSTR(path_ptr),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
            .or_else(|_| {
                CreateFileW(
                    PCWSTR(path_ptr),
                    GENERIC_READ.0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            });

            let Ok(handle_raw) = handle_raw else {
                continue;
            };
            let Some(handle) = OwnedHandle::new(handle_raw) else {
                continue;
            };

            let mut wait: u32 = 0;
            let mut tag: u32 = 0;
            let mut bytes_ret: u32 = 0;
            if DeviceIoControl(
                handle.as_raw(),
                IOCTL_BATTERY_QUERY_TAG,
                Some((&mut wait as *mut u32).cast::<c_void>()),
                size_of::<u32>() as u32,
                Some((&mut tag as *mut u32).cast::<c_void>()),
                size_of::<u32>() as u32,
                Some(&mut bytes_ret),
                None,
            )
            .is_err()
                || tag == 0
            {
                continue;
            }

            let mut bqi = BATTERY_QUERY_INFORMATION {
                BatteryTag: tag,
                InformationLevel: BatteryInformation,
                AtRate: 0,
            };
            let mut bi = BATTERY_INFORMATION::default();
            if DeviceIoControl(
                handle.as_raw(),
                IOCTL_BATTERY_QUERY_INFORMATION,
                Some((&mut bqi as *mut BATTERY_QUERY_INFORMATION).cast::<c_void>()),
                size_of::<BATTERY_QUERY_INFORMATION>() as u32,
                Some((&mut bi as *mut BATTERY_INFORMATION).cast::<c_void>()),
                size_of::<BATTERY_INFORMATION>() as u32,
                Some(&mut bytes_ret),
                None,
            )
            .is_err()
            {
                continue;
            }

            let name = query_battery_string(handle.as_raw(), tag, BatteryDeviceName)
                .unwrap_or_else(|| "System Battery".into());
            let manufacturer = query_battery_string(handle.as_raw(), tag, BatteryManufactureName)
                .unwrap_or_else(|| "Unknown".into());
            let serial_number =
                query_battery_string(handle.as_raw(), tag, BatterySerialNumber).unwrap_or_default();

            let mut bws = BATTERY_WAIT_STATUS {
                BatteryTag: tag,
                ..Default::default()
            };
            let mut bs = BATTERY_STATUS::default();
            let has_status = DeviceIoControl(
                handle.as_raw(),
                IOCTL_BATTERY_QUERY_STATUS,
                Some((&mut bws as *mut BATTERY_WAIT_STATUS).cast::<c_void>()),
                size_of::<BATTERY_WAIT_STATUS>() as u32,
                Some((&mut bs as *mut BATTERY_STATUS).cast::<c_void>()),
                size_of::<BATTERY_STATUS>() as u32,
                Some(&mut bytes_ret),
                None,
            )
            .is_ok();

            let est_secs = query_battery_u32(
                handle.as_raw(),
                tag,
                BatteryEstimatedTime,
                if has_status { bs.Rate } else { 0 },
            );
            let estimated_minutes = est_secs.and_then(|s| {
                if s != BATTERY_UNKNOWN_TIME && s > 0 && s < 7 * 86_400 {
                    Some(s / 60)
                } else {
                    None
                }
            });

            let chemistry = String::from_utf8_lossy(&bi.Chemistry)
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_string();

            let design_mwh = bi.DesignedCapacity;
            let full_mwh = bi.FullChargedCapacity;
            let current_mwh = if has_status && bs.Capacity != BATTERY_UNKNOWN_CAPACITY {
                bs.Capacity
            } else {
                0
            };

            let health_pct = if design_mwh > 0 && full_mwh > 0 {
                ((full_mwh as f32 / design_mwh as f32) * 100.0).clamp(0.0, 100.0)
            } else {
                100.0
            };
            let wear_pct = (100.0 - health_pct).clamp(0.0, 100.0);
            let charge_pct = if full_mwh > 0 && current_mwh > 0 {
                ((current_mwh as f32 / full_mwh as f32) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };

            let grade = battery_grade(health_pct).to_string();
            let cycle_count = if bi.CycleCount > 0 {
                Some(bi.CycleCount)
            } else {
                None
            };
            let voltage_mv =
                if has_status && bs.Voltage != BATTERY_UNKNOWN_VOLTAGE && bs.Voltage > 0 {
                    Some(bs.Voltage)
                } else {
                    None
                };
            let power_rate_w = if has_status && bs.Rate != BATTERY_UNKNOWN_RATE as i32 {
                Some(bs.Rate as f32 / 1000.0)
            } else {
                None
            };
            let on_ac = has_status && (bs.PowerState & BATTERY_POWER_ON_LINE) != 0;
            let charging = has_status && (bs.PowerState & BATTERY_CHARGING) != 0;

            return Some(BatteryInfo {
                present: true,
                name,
                manufacturer,
                serial_number,
                chemistry: if chemistry.is_empty() {
                    "Li-Ion".into()
                } else {
                    chemistry
                },
                design_capacity_mwh: design_mwh,
                full_charge_capacity_mwh: full_mwh,
                current_capacity_mwh: current_mwh,
                charge_pct,
                health_pct,
                wear_pct,
                grade,
                cycle_count,
                voltage_mv,
                power_rate_w,
                charging,
                on_ac,
                estimated_minutes,
                power_plan: power_plan.to_string(),
            });
        }
    }
    None
}

fn battery_grade(health_pct: f32) -> &'static str {
    if health_pct >= 95.0 {
        "A+"
    } else if health_pct >= 88.0 {
        "A"
    } else if health_pct >= 80.0 {
        "B"
    } else if health_pct >= 70.0 {
        "C"
    } else if health_pct >= 60.0 {
        "D"
    } else {
        "F"
    }
}

unsafe fn query_battery_string(
    handle: windows::Win32::Foundation::HANDLE,
    tag: u32,
    level: windows::Win32::System::Power::BATTERY_QUERY_INFORMATION_LEVEL,
) -> Option<String> {
    let mut bqi = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: level,
        AtRate: 0,
    };
    let mut buf = [0u16; 128];
    let mut bytes_ret: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_BATTERY_QUERY_INFORMATION,
            Some((&mut bqi as *mut BATTERY_QUERY_INFORMATION).cast::<c_void>()),
            size_of::<BATTERY_QUERY_INFORMATION>() as u32,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            (buf.len() * size_of::<u16>()) as u32,
            Some(&mut bytes_ret),
            None,
        )
    };
    if ok.is_ok() && bytes_ret >= 2 {
        let s = from_wide_slice(&buf[..(bytes_ret as usize / 2)]);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

unsafe fn query_battery_u32(
    handle: windows::Win32::Foundation::HANDLE,
    tag: u32,
    level: windows::Win32::System::Power::BATTERY_QUERY_INFORMATION_LEVEL,
    at_rate: i32,
) -> Option<u32> {
    let mut bqi = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: level,
        AtRate: at_rate as u32,
    };
    let mut out: u32 = 0;
    let mut bytes_ret: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_BATTERY_QUERY_INFORMATION,
            Some((&mut bqi as *mut BATTERY_QUERY_INFORMATION).cast::<c_void>()),
            size_of::<BATTERY_QUERY_INFORMATION>() as u32,
            Some((&mut out as *mut u32).cast::<c_void>()),
            size_of::<u32>() as u32,
            Some(&mut bytes_ret),
            None,
        )
    };
    if ok.is_ok() && bytes_ret >= 4 {
        Some(out)
    } else {
        None
    }
}

/// Read the active Windows Power Plan friendly name via `PowerGetActiveScheme` + `PowerReadFriendlyName`.
pub fn read_active_power_plan() -> Option<String> {
    unsafe {
        let mut guid_ptr: *mut GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut guid_ptr).is_err() || guid_ptr.is_null() {
            return None;
        }
        let _guid_guard = OwnedLocalMem::new(guid_ptr.cast::<c_void>());

        let mut buf_size: u32 = 0;
        let _ = PowerReadFriendlyName(None, Some(guid_ptr), None, None, None, &mut buf_size);
        if buf_size == 0 {
            return None;
        }
        let mut buf = vec![0u8; buf_size as usize];
        if PowerReadFriendlyName(
            None,
            Some(guid_ptr),
            None,
            None,
            Some(buf.as_mut_ptr()),
            &mut buf_size,
        )
        .is_ok()
        {
            buf.truncate(buf_size as usize);
            let name = from_wide_bytes(&buf);
            if !name.is_empty() {
                return Some(name);
            }
        }
        None
    }
}
