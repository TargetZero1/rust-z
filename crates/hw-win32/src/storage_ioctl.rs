use crate::handle::{
    DEVPKEY_PCI_DEVICE_CURRENT_LINK_SPEED, DEVPKEY_PCI_DEVICE_CURRENT_LINK_WIDTH,
    DEVPKEY_PCI_DEVICE_MAX_LINK_SPEED, DEVPKEY_PCI_DEVICE_MAX_LINK_WIDTH, OwnedDevInfo,
    OwnedHandle, to_wide_null,
};
use hw_model::SmartAccess;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Parent, CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{
    DEVPROPKEY, ERROR_ACCESS_DENIED, GENERIC_READ, GENERIC_WRITE, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    BusTypeAta, BusTypeAtapi, BusTypeNvme, BusTypeRAID, BusTypeSas, BusTypeSata, BusTypeScsi,
    BusTypeUsb, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GetDiskFreeSpaceExW, GetLogicalDrives, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, DEVICE_TRIM_DESCRIPTOR, DISK_GEOMETRY_EX,
    GET_LENGTH_INFORMATION, GUID_DEVINTERFACE_DISK, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_DISK_GET_LENGTH_INFO, IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_PREDICT_FAILURE,
    IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, ProtocolTypeNvme, SENDCMDINPARAMS,
    SENDCMDOUTPARAMS, SMART_RCV_DRIVE_DATA, STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER,
    STORAGE_PREDICT_FAILURE, STORAGE_PROPERTY_ID, STORAGE_PROPERTY_QUERY,
    STORAGE_PROTOCOL_DATA_DESCRIPTOR, STORAGE_PROTOCOL_SPECIFIC_DATA,
    STORAGE_TEMPERATURE_DATA_DESCRIPTOR, StorageAdapterProtocolSpecificProperty,
    StorageDeviceProperty, StorageDeviceProtocolSpecificProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTemperatureProperty, StorageDeviceTrimProperty, VOLUME_DISK_EXTENTS,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub struct RawDiskProbe {
    pub disk_index: u32,
    pub model: String,
    pub firmware: String,
    pub serial_number: String,
    pub bus_type: String,
    pub is_ssd: Option<bool>,
    pub trim_enabled: Option<bool>,
    pub capacity_bytes: u64,
    pub drive_letters: Vec<String>,
    pub basic_temp_c: Option<f32>,
    pub pcie_current_gen: Option<u8>,
    pub pcie_current_width: Option<u8>,
    pub pcie_max_gen: Option<u8>,
    pub pcie_max_width: Option<u8>,
    pub smart_access: SmartAccess,
    pub nvme_smart_raw: Option<[u8; 512]>,
    pub sata_smart_raw: Option<[u8; 512]>,
    pub sata_predict_failure: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default)]
struct DiskPcieLink {
    current_gen: Option<u8>,
    current_width: Option<u8>,
    max_gen: Option<u8>,
    max_width: Option<u8>,
}

/// Enumerate physical disks (`\\.\PhysicalDrive0..15`), drive letters, properties,
/// PCIe parent link speeds, and NVMe/SATA SMART payloads.
pub fn probe_storage_drives() -> Vec<RawDiskProbe> {
    let letter_map = map_drive_letters_to_disks();
    let pcie_map = map_disk_pcie_links();
    let mut drives = Vec::new();

    for disk_index in 0..16u32 {
        let path = format!(r"\\.\PhysicalDrive{disk_index}");
        let Some(handle) = open_device(&path, 0) else {
            continue;
        };

        let (model, firmware, serial_number, bus_type) = query_device_descriptor(handle.as_raw())
            .unwrap_or_else(|| {
                (
                    format!("Physical Drive {disk_index}"),
                    String::new(),
                    String::new(),
                    "Unknown".into(),
                )
            });

        let drive_letters = letter_map.get(&disk_index).cloned().unwrap_or_default();
        let is_ssd = query_seek_penalty(handle.as_raw()).map(|penalty| !penalty);
        let trim_enabled = query_trim_enabled(handle.as_raw());
        let capacity_bytes = query_disk_length(handle.as_raw(), &path, &drive_letters).unwrap_or(0);
        let basic_temp_c = query_storage_temperature(handle.as_raw());

        // Skip phantom empty card readers with 0 capacity and no model.
        if capacity_bytes == 0 && model.starts_with("Physical Drive") {
            continue;
        }

        let mut nvme_smart_raw = None;
        let mut sata_smart_raw = None;
        let mut sata_predict_failure = None;
        let mut smart_access = SmartAccess::Unsupported;

        if bus_type == "NVMe" {
            match query_nvme_smart_log(handle.as_raw(), &path) {
                NvmeSmartOutcome::Data(raw) => {
                    nvme_smart_raw = Some(*raw);
                    smart_access = SmartAccess::Full;
                }
                NvmeSmartOutcome::AccessDenied => {
                    smart_access = SmartAccess::ElevationRequired;
                }
                NvmeSmartOutcome::Unsupported => {
                    smart_access = if basic_temp_c.is_some() {
                        SmartAccess::BasicOnly
                    } else {
                        SmartAccess::Unsupported
                    };
                }
            }
        } else if matches!(bus_type.as_str(), "SATA" | "ATA" | "RAID" | "SCSI" | "USB") {
            match query_sata_smart(&path) {
                SataSmartOutcome::Full {
                    raw,
                    predict_failure,
                } => {
                    sata_smart_raw = Some(*raw);
                    sata_predict_failure = predict_failure;
                    smart_access = SmartAccess::Full;
                }
                SataSmartOutcome::AccessDenied => {
                    smart_access = SmartAccess::ElevationRequired;
                }
                SataSmartOutcome::Unsupported => {
                    smart_access = if basic_temp_c.is_some() {
                        SmartAccess::BasicOnly
                    } else {
                        SmartAccess::Unsupported
                    };
                }
            }
        }

        let pcie = pcie_map.get(&disk_index).copied().unwrap_or_default();

        drives.push(RawDiskProbe {
            disk_index,
            model,
            firmware,
            serial_number,
            bus_type,
            is_ssd,
            trim_enabled,
            capacity_bytes,
            drive_letters,
            basic_temp_c,
            pcie_current_gen: pcie.current_gen,
            pcie_current_width: pcie.current_width,
            pcie_max_gen: pcie.max_gen,
            pcie_max_width: pcie.max_width,
            smart_access,
            nvme_smart_raw,
            sata_smart_raw,
            sata_predict_failure,
        });
    }

    drives
}

/// Fast single-IOCTL temperature probe for a specific physical disk (used by `sample_live`).
pub fn probe_disk_temperature_c(disk_index: u32) -> Option<f32> {
    let path = format!(r"\\.\PhysicalDrive{disk_index}");
    let handle = open_device(&path, 0)?;
    if let Some(t) = query_storage_temperature(handle.as_raw()) {
        return Some(t);
    }
    // Fallback to NVMe SMART composite temperature if basic property is unavailable.
    if let NvmeSmartOutcome::Data(raw) = query_nvme_smart_log(handle.as_raw(), &path) {
        let k = u16::from_le_bytes([raw[1], raw[2]]);
        if k > 200 && k < 450 {
            return Some(k as f32 - 273.15);
        }
    }
    None
}

fn open_device(path: &str, access: u32) -> Option<OwnedHandle> {
    let wide = to_wide_null(path);
    unsafe {
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .ok()?;
        OwnedHandle::new(handle)
    }
}

fn open_device_with_err(
    path: &str,
    access: u32,
) -> std::result::Result<OwnedHandle, windows::core::Error> {
    let wide = to_wide_null(path);
    unsafe {
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?;
        OwnedHandle::new(handle).ok_or_else(windows::core::Error::from_thread)
    }
}

fn map_drive_letters_to_disks() -> HashMap<u32, Vec<String>> {
    let mut map: HashMap<u32, Vec<String>> = HashMap::new();
    let mask = unsafe { GetLogicalDrives() };
    for bit in 2..26u32 {
        // C: through Z:
        if (mask & (1 << bit)) == 0 {
            continue;
        }
        let letter = (b'A' + bit as u8) as char;
        let vol_path = format!(r"\\.\{letter}:");
        let Some(handle) = open_device(&vol_path, 0) else {
            continue;
        };

        let mut buf = [0u8; 512];
        let mut bytes_ret: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle.as_raw(),
                IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                None,
                0,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                buf.len() as u32,
                Some(&mut bytes_ret),
                None,
            )
        };
        if ok.is_ok() && (bytes_ret as usize) >= size_of::<VOLUME_DISK_EXTENTS>() {
            let extents =
                unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<VOLUME_DISK_EXTENTS>()) };
            let count = extents.NumberOfDiskExtents as usize;
            let extents_off = offset_of!(VOLUME_DISK_EXTENTS, Extents);
            let ext_size = size_of::<windows::Win32::System::Ioctl::DISK_EXTENT>();
            for i in 0..count {
                let off = extents_off + i * ext_size;
                if off + ext_size > bytes_ret as usize {
                    break;
                }
                let ext = unsafe {
                    std::ptr::read_unaligned(
                        buf.as_ptr()
                            .add(off)
                            .cast::<windows::Win32::System::Ioctl::DISK_EXTENT>(),
                    )
                };
                let label = format!("{letter}:");
                let entry = map.entry(ext.DiskNumber).or_default();
                if !entry.contains(&label) {
                    entry.push(label);
                }
            }
        }
    }
    map
}

fn query_device_descriptor(handle: HANDLE) -> Option<(String, String, String, String)> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut buf = vec![0u8; 4096];
    let mut bytes_ret: u32 = 0;

    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast::<c_void>()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }

    if (bytes_ret as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return None;
    }

    let desc =
        unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
    let slice = &buf[..(bytes_ret as usize)];
    let vendor = read_c_string_at(slice, desc.VendorIdOffset);
    let product = read_c_string_at(slice, desc.ProductIdOffset);
    let revision = read_c_string_at(slice, desc.ProductRevisionOffset);
    let serial = read_c_string_at(slice, desc.SerialNumberOffset);

    let model = if vendor.is_empty() {
        product
    } else if product.is_empty() {
        vendor
    } else if product
        .to_ascii_lowercase()
        .starts_with(&vendor.to_ascii_lowercase())
    {
        product
    } else {
        format!("{vendor} {product}")
    };

    let bus_type = match desc.BusType {
        x if x == BusTypeNvme => "NVMe",
        x if x == BusTypeSata => "SATA",
        x if x == BusTypeUsb => "USB",
        x if x == BusTypeRAID => "RAID",
        x if x == BusTypeSas => "SAS",
        x if x == BusTypeScsi => "SCSI",
        x if x == BusTypeAta || x == BusTypeAtapi => "ATA",
        _ => "Unknown",
    }
    .to_string();

    Some((model, revision, serial, bus_type))
}

fn read_c_string_at(buf: &[u8], offset: u32) -> String {
    let off = offset as usize;
    if off == 0 || off >= buf.len() {
        return String::new();
    }
    let slice = &buf[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn query_seek_penalty(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut bytes_ret: u32 = 0;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast::<c_void>()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast::<c_void>()),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }
    Some(desc.IncursSeekPenalty)
}

fn query_trim_enabled(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTrimProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc = DEVICE_TRIM_DESCRIPTOR::default();
    let mut bytes_ret: u32 = 0;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast::<c_void>()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_TRIM_DESCRIPTOR).cast::<c_void>()),
            size_of::<DEVICE_TRIM_DESCRIPTOR>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }
    Some(desc.TrimEnabled)
}

fn query_storage_temperature(handle: HANDLE) -> Option<f32> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTemperatureProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut buf = [0u8; 512];
    let mut bytes_ret: u32 = 0;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast::<c_void>()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }
    if (bytes_ret as usize) < size_of::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() {
        return None;
    }
    let desc = unsafe {
        std::ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>())
    };
    if desc.InfoCount == 0 {
        return None;
    }
    let temp = desc.TemperatureInfo[0].Temperature;
    if temp > -40 && temp < 150 && temp != 0 {
        Some(temp as f32)
    } else {
        None
    }
}

fn query_disk_length(handle: HANDLE, path: &str, drive_letters: &[String]) -> Option<u64> {
    // 1. Try IOCTL_DISK_GET_LENGTH_INFO on existing handle
    if let Some(len) = try_ioctl_disk_length(handle) {
        return Some(len);
    }
    // 2. Try IOCTL_DISK_GET_DRIVE_GEOMETRY_EX on access = 0 handle (often succeeds without admin!)
    if let Some(len) = try_ioctl_drive_geometry_ex(handle) {
        return Some(len);
    }
    // 3. Try GENERIC_READ handle if elevated
    if let Some(ro_handle) = open_device(path, GENERIC_READ.0) {
        if let Some(len) = try_ioctl_disk_length(ro_handle.as_raw()) {
            return Some(len);
        }
        if let Some(len) = try_ioctl_drive_geometry_ex(ro_handle.as_raw()) {
            return Some(len);
        }
    }
    // 4. Fallback: sum total bytes of mapped drive letter volumes (always works without admin!)
    let mut sum: u64 = 0;
    for letter in drive_letters {
        let root = format!("{letter}\\");
        let root_w = to_wide_null(&root);
        let mut total_bytes: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(PCWSTR(root_w.as_ptr()), None, Some(&mut total_bytes), None)
        };
        if ok.is_ok() {
            sum = sum.saturating_add(total_bytes);
        }
    }
    if sum > 0 { Some(sum) } else { None }
}

fn try_ioctl_disk_length(handle: HANDLE) -> Option<u64> {
    let mut len_info = GET_LENGTH_INFORMATION::default();
    let mut bytes_ret: u32 = 0;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_GET_LENGTH_INFO,
            None,
            0,
            Some((&mut len_info as *mut GET_LENGTH_INFORMATION).cast::<c_void>()),
            size_of::<GET_LENGTH_INFORMATION>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }
    if len_info.Length > 0 {
        Some(len_info.Length as u64)
    } else {
        None
    }
}

fn try_ioctl_drive_geometry_ex(handle: HANDLE) -> Option<u64> {
    let mut buf = [0u8; 256];
    let mut bytes_ret: u32 = 0;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            None,
            0,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .ok()?;
    }
    if (bytes_ret as usize) >= size_of::<DISK_GEOMETRY_EX>() {
        let geom = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast::<DISK_GEOMETRY_EX>()) };
        if geom.DiskSize > 0 {
            return Some(geom.DiskSize as u64);
        }
    }
    None
}

enum NvmeSmartOutcome {
    Data(Box<[u8; 512]>),
    AccessDenied,
    Unsupported,
}

fn query_nvme_smart_log(zero_access_handle: HANDLE, path: &str) -> NvmeSmartOutcome {
    // Attempt 1: non-elevated `access = 0` handle (often works with Windows stornvme.sys!)
    let mut saw_denied = false;
    for &(prop_id, sub_val) in &[
        (StorageAdapterProtocolSpecificProperty, 0u32),
        (StorageDeviceProtocolSpecificProperty, 0u32),
        (StorageDeviceProtocolSpecificProperty, 0xFFFF_FFFFu32),
    ] {
        match try_nvme_smart_ioctl(zero_access_handle, prop_id, sub_val) {
            Ok(raw) => return NvmeSmartOutcome::Data(Box::new(raw)),
            Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                saw_denied = true;
            }
            Err(_) => {}
        }
    }

    // Attempt 2: GENERIC_READ | GENERIC_WRITE (succeeds if elevated Administrator)
    match open_device_with_err(path, GENERIC_READ.0 | GENERIC_WRITE.0) {
        Ok(rw_handle) => {
            for &(prop_id, sub_val) in &[
                (StorageAdapterProtocolSpecificProperty, 0u32),
                (StorageDeviceProtocolSpecificProperty, 0u32),
                (StorageDeviceProtocolSpecificProperty, 0xFFFF_FFFFu32),
            ] {
                if let Ok(raw) = try_nvme_smart_ioctl(rw_handle.as_raw(), prop_id, sub_val) {
                    return NvmeSmartOutcome::Data(Box::new(raw));
                }
            }
            NvmeSmartOutcome::Unsupported
        }
        Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() || saw_denied => {
            NvmeSmartOutcome::AccessDenied
        }
        Err(_) => {
            if saw_denied {
                NvmeSmartOutcome::AccessDenied
            } else {
                NvmeSmartOutcome::Unsupported
            }
        }
    }
}

fn try_nvme_smart_ioctl(
    handle: HANDLE,
    property_id: STORAGE_PROPERTY_ID,
    sub_value: u32,
) -> std::result::Result<[u8; 512], windows::core::Error> {
    const NVME_DATA_TYPE_LOG_PAGE: u32 = 2;
    const NVME_LOG_PAGE_SMART_HEALTH: u32 = 0x02;
    const LOG_LEN: usize = 512;

    let proto_offset = offset_of!(STORAGE_PROPERTY_QUERY, AdditionalParameters);
    let proto_size = size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>();
    let total_size = proto_offset + proto_size + LOG_LEN;
    let mut buf = vec![0u8; total_size];

    unsafe {
        let query_ptr = buf.as_mut_ptr().cast::<STORAGE_PROPERTY_QUERY>();
        (*query_ptr).PropertyId = property_id;
        (*query_ptr).QueryType = PropertyStandardQuery;

        let proto_ptr = buf
            .as_mut_ptr()
            .add(proto_offset)
            .cast::<STORAGE_PROTOCOL_SPECIFIC_DATA>();
        let proto = STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: ProtocolTypeNvme,
            DataType: NVME_DATA_TYPE_LOG_PAGE,
            ProtocolDataRequestValue: NVME_LOG_PAGE_SMART_HEALTH,
            ProtocolDataRequestSubValue: sub_value,
            ProtocolDataOffset: proto_size as u32,
            ProtocolDataLength: LOG_LEN as u32,
            FixedProtocolReturnData: 0,
            ProtocolDataRequestSubValue2: 0,
            ProtocolDataRequestSubValue3: 0,
            ProtocolDataRequestSubValue4: 0,
        };
        std::ptr::write_unaligned(proto_ptr, proto);

        let mut bytes_ret: u32 = 0;
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(buf.as_ptr().cast::<c_void>()),
            total_size as u32,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            total_size as u32,
            Some(&mut bytes_ret),
            None,
        )?;

        if (bytes_ret as usize) < size_of::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>() {
            return Err(windows::core::Error::from_thread());
        }

        let desc =
            std::ptr::read_unaligned(buf.as_ptr().cast::<STORAGE_PROTOCOL_DATA_DESCRIPTOR>());
        let data_len = desc.ProtocolSpecificData.ProtocolDataLength as usize;
        let data_start = offset_of!(STORAGE_PROTOCOL_DATA_DESCRIPTOR, ProtocolSpecificData)
            + desc.ProtocolSpecificData.ProtocolDataOffset as usize;

        if data_len < LOG_LEN || data_start + LOG_LEN > buf.len() {
            return Err(windows::core::Error::from_thread());
        }

        let mut raw = [0u8; 512];
        raw.copy_from_slice(&buf[data_start..data_start + LOG_LEN]);
        Ok(raw)
    }
}

enum SataSmartOutcome {
    Full {
        raw: Box<[u8; 512]>,
        predict_failure: Option<bool>,
    },
    AccessDenied,
    Unsupported,
}

fn query_sata_smart(path: &str) -> SataSmartOutcome {
    let rw_handle = match open_device_with_err(path, GENERIC_READ.0 | GENERIC_WRITE.0) {
        Ok(h) => h,
        Err(err) => {
            if err.code() == ERROR_ACCESS_DENIED.to_hresult() {
                return SataSmartOutcome::AccessDenied;
            }
            return SataSmartOutcome::Unsupported;
        }
    };

    // Method 1: IOCTL_STORAGE_PREDICT_FAILURE (often returns 512-byte SMART attributes in VendorSpecific)
    let mut predict = STORAGE_PREDICT_FAILURE::default();
    let mut bytes_ret: u32 = 0;
    let predict_ok = unsafe {
        DeviceIoControl(
            rw_handle.as_raw(),
            IOCTL_STORAGE_PREDICT_FAILURE,
            None,
            0,
            Some((&mut predict as *mut STORAGE_PREDICT_FAILURE).cast::<c_void>()),
            size_of::<STORAGE_PREDICT_FAILURE>() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .is_ok()
    };
    let predict_flag = if predict_ok {
        Some(predict.PredictFailure != 0)
    } else {
        None
    };

    // Method 2: SMART_RCV_DRIVE_DATA (ATA SMART READ DATA = 0xD0)
    if let Some(raw) = try_smart_rcv_drive_data(rw_handle.as_raw()) {
        return SataSmartOutcome::Full {
            raw: Box::new(raw),
            predict_failure: predict_flag,
        };
    }

    if predict_ok && predict.VendorSpecific.iter().any(|&b| b != 0) {
        return SataSmartOutcome::Full {
            raw: Box::new(predict.VendorSpecific),
            predict_failure: predict_flag,
        };
    }

    SataSmartOutcome::Unsupported
}

fn try_smart_rcv_drive_data(handle: HANDLE) -> Option<[u8; 512]> {
    let mut in_params = SENDCMDINPARAMS {
        cBufferSize: 512,
        bDriveNumber: 0,
        ..Default::default()
    };
    in_params.irDriveRegs.bFeaturesReg = 0xD0; // READ_ATTRIBUTES
    in_params.irDriveRegs.bSectorCountReg = 1;
    in_params.irDriveRegs.bSectorNumberReg = 1;
    in_params.irDriveRegs.bCylLowReg = 0x4F;
    in_params.irDriveRegs.bCylHighReg = 0xC2;
    in_params.irDriveRegs.bCommandReg = 0xB0; // SMART_CMD

    let out_header = offset_of!(SENDCMDOUTPARAMS, bBuffer);
    let mut out_buf = vec![0u8; out_header + 512];
    let mut bytes_ret: u32 = 0;

    let ok = unsafe {
        DeviceIoControl(
            handle,
            SMART_RCV_DRIVE_DATA,
            Some((&in_params as *const SENDCMDINPARAMS).cast::<c_void>()),
            size_of::<SENDCMDINPARAMS>() as u32,
            Some(out_buf.as_mut_ptr().cast::<c_void>()),
            out_buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .is_ok()
    };

    if ok && (bytes_ret as usize) >= out_header + 512 {
        let mut raw = [0u8; 512];
        raw.copy_from_slice(&out_buf[out_header..out_header + 512]);
        Some(raw)
    } else {
        None
    }
}

/// Walk each disk device interface -> `IOCTL_STORAGE_GET_DEVICE_NUMBER` -> `CM_Get_Parent` chain
/// to extract the parent NVMe controller's PCIe Current/Max Link Speed & Width.
fn map_disk_pcie_links() -> HashMap<u32, DiskPcieLink> {
    let mut map = HashMap::new();
    unsafe {
        let Ok(hdev_raw) = SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_DISK),
            None,
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return map;
        };
        let Some(hdev) = OwnedDevInfo::new(hdev_raw) else {
            return map;
        };

        let mut idx = 0u32;
        loop {
            let mut iface_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(
                hdev.as_raw(),
                None,
                &GUID_DEVINTERFACE_DISK,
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

            let mut dev_info = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiGetDeviceInterfaceDetailW(
                hdev.as_raw(),
                &iface_data,
                Some(detail_ptr),
                req_size,
                None,
                Some(&mut dev_info),
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail_ptr).DevicePath).cast::<u16>();
            let Ok(h_raw) = CreateFileW(
                PCWSTR(path_ptr),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) else {
                continue;
            };
            let Some(h) = OwnedHandle::new(h_raw) else {
                continue;
            };

            let mut dev_num = STORAGE_DEVICE_NUMBER::default();
            let mut bytes_ret: u32 = 0;
            if DeviceIoControl(
                h.as_raw(),
                IOCTL_STORAGE_GET_DEVICE_NUMBER,
                None,
                0,
                Some((&mut dev_num as *mut STORAGE_DEVICE_NUMBER).cast::<c_void>()),
                size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                Some(&mut bytes_ret),
                None,
            )
            .is_err()
            {
                continue;
            }

            // Walk parent devnodes (Disk -> NVMe Controller -> PCIe Root Port) looking for PCIe link properties.
            let mut cur_dev = dev_info.DevInst;
            for _ in 0..4 {
                if let Some(link) = query_devnode_pcie_link(cur_dev) {
                    map.insert(dev_num.DeviceNumber, link);
                    break;
                }
                let mut parent: u32 = 0;
                if CM_Get_Parent(&mut parent, cur_dev, 0) != CR_SUCCESS || parent == 0 {
                    break;
                }
                cur_dev = parent;
            }
        }
    }
    map
}

fn query_devnode_pcie_link(dev_inst: u32) -> Option<DiskPcieLink> {
    let cur_gen = cm_read_u32(dev_inst, &DEVPKEY_PCI_DEVICE_CURRENT_LINK_SPEED)
        .filter(|&v| v > 0 && v <= 8)
        .map(|v| v as u8);
    let cur_width = cm_read_u32(dev_inst, &DEVPKEY_PCI_DEVICE_CURRENT_LINK_WIDTH)
        .filter(|&v| v > 0 && v <= 32)
        .map(|v| v as u8);
    let max_gen = cm_read_u32(dev_inst, &DEVPKEY_PCI_DEVICE_MAX_LINK_SPEED)
        .filter(|&v| v > 0 && v <= 8)
        .map(|v| v as u8);
    let max_width = cm_read_u32(dev_inst, &DEVPKEY_PCI_DEVICE_MAX_LINK_WIDTH)
        .filter(|&v| v > 0 && v <= 32)
        .map(|v| v as u8);

    if cur_gen.is_some() || cur_width.is_some() || max_gen.is_some() || max_width.is_some() {
        Some(DiskPcieLink {
            current_gen: cur_gen,
            current_width: cur_width,
            max_gen,
            max_width,
        })
    } else {
        None
    }
}

fn cm_read_u32(dev_inst: u32, key: &DEVPROPKEY) -> Option<u32> {
    let mut prop_type = DEVPROPTYPE::default();
    let mut val: u32 = 0;
    let mut buf_size = size_of::<u32>() as u32;
    let cr = unsafe {
        CM_Get_DevNode_PropertyW(
            dev_inst,
            key,
            &mut prop_type,
            Some((&mut val as *mut u32).cast::<u8>()),
            &mut buf_size,
            0,
        )
    };
    if cr == CR_SUCCESS && buf_size >= 4 {
        Some(val)
    } else {
        None
    }
}
