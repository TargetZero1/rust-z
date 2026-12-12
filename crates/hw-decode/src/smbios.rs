use hw_db::decode_jedec_manufacturer;
use hw_model::{FormFactor, HwError, MemorySlotInfo, Result};
use smbioslib::{
    ChassisType, MemoryDeviceType, MemoryFormFactor, MemorySize, MemorySizeExtended, MemorySpeed,
    MemorySpeedExtended, ProcessorSpeed, SMBiosBaseboardInformation, SMBiosData, SMBiosInformation,
    SMBiosMemoryDevice, SMBiosPhysicalMemoryArray, SMBiosProcessorInformation,
    SMBiosSystemChassisInformation, SMBiosSystemInformation, SMBiosVersion,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct DecodedSmbios {
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub system_manufacturer: String,
    pub system_product: String,
    pub board_manufacturer: String,
    pub board_model: String,
    pub board_version: String,
    pub cpu_socket: Option<String>,
    pub cpu_max_mhz: Option<u32>,
    pub cpu_current_mhz: Option<u32>,
    pub chassis_form_factor: Option<FormFactor>,
    pub memory_total_slots: u32,
    pub memory_populated_slots: u32,
    pub memory_total_mb: u64,
    pub memory_type: String,
    pub active_channels: u32,
    pub channel_label: String,
    pub configured_mts: u32,
    pub rated_max_mts: u32,
    pub dram_freq_mhz: f32,
    pub xmp_expo_active: bool,
    pub slots: Vec<MemorySlotInfo>,
}

/// Parse raw Windows SMBIOS bytes (`RawSMBIOSData` from `GetSystemFirmwareTable(RSMB)` or raw SMBIOS table)
/// into structured Type 0, 1, 2, 3, 4, 16, 17 hardware topology.
pub fn decode_smbios(raw: &[u8]) -> Result<DecodedSmbios> {
    if raw.is_empty() {
        return Err(HwError::Decode("empty SMBIOS buffer".into()));
    }

    // Windows GetSystemFirmwareTable('RSMB') prepends an 8-byte RawSMBIOSData header:
    // [0]: Used20CallingMethod, [1]: MajorVersion, [2]: MinorVersion, [3]: DmiRevision, [4..8]: u32 Length
    let smbios = if raw.len() >= 8 {
        let declared_len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
        if declared_len > 0 && 8 + declared_len <= raw.len() {
            let version = SMBiosVersion {
                major: raw[1],
                minor: raw[2],
                revision: raw[3],
            };
            SMBiosData::new(raw[8..8 + declared_len].to_vec().into(), Some(version))
        } else {
            SMBiosData::new(raw.to_vec().into(), None)
        }
    } else {
        SMBiosData::new(raw.to_vec().into(), None)
    };

    let mut bios_vendor = String::new();
    let mut bios_version = String::new();
    let mut bios_date = String::new();

    if let Some(bios) = smbios.find_map(|b: SMBiosInformation<'_>| Some(b)) {
        bios_vendor = clean_smbios_str(bios.vendor().to_utf8_lossy());
        bios_version = clean_smbios_str(bios.version().to_utf8_lossy());
        bios_date = clean_smbios_str(bios.release_date().to_utf8_lossy());
    }

    let mut system_manufacturer = String::new();
    let mut system_product = String::new();
    if let Some(sys) = smbios.find_map(|s: SMBiosSystemInformation<'_>| Some(s)) {
        system_manufacturer = clean_smbios_str(sys.manufacturer().to_utf8_lossy());
        system_product = clean_smbios_str(sys.product_name().to_utf8_lossy());
    }

    let mut board_manufacturer = String::new();
    let mut board_model = String::new();
    let mut board_version = String::new();
    if let Some(board) = smbios.find_map(|b: SMBiosBaseboardInformation<'_>| Some(b)) {
        board_manufacturer = clean_smbios_str(board.manufacturer().to_utf8_lossy());
        board_model = clean_smbios_str(board.product().to_utf8_lossy());
        board_version = clean_smbios_str(board.version().to_utf8_lossy());
    }

    let chassis_form_factor = smbios
        .find_map(|c: SMBiosSystemChassisInformation<'_>| Some(c))
        .and_then(|c| c.chassis_type())
        .map(|ct| match ct.value {
            ChassisType::Portable
            | ChassisType::Laptop
            | ChassisType::Notebook
            | ChassisType::HandHeld
            | ChassisType::SubNotebook
            | ChassisType::Convertible
            | ChassisType::Detachable => FormFactor::Laptop,
            ChassisType::Desktop
            | ChassisType::LowProfileDesktop
            | ChassisType::MiniTower
            | ChassisType::Tower
            | ChassisType::AllInOne
            | ChassisType::MiniPC => FormFactor::Desktop,
            ChassisType::MainServerChassis | ChassisType::RackMountChassis | ChassisType::Blade => {
                FormFactor::Workstation
            }
            _ => FormFactor::Unknown,
        })
        .filter(|&ff| ff != FormFactor::Unknown);

    let mut cpu_socket = None;
    let mut cpu_max_mhz = None;
    let mut cpu_current_mhz = None;
    if let Some(proc_info) = smbios.find_map(|p: SMBiosProcessorInformation<'_>| Some(p)) {
        let sock = clean_smbios_str(proc_info.socket_designation().to_utf8_lossy());
        if !sock.is_empty() {
            cpu_socket = Some(sock);
        }
        // Strict sanity guard (0 < mhz <= 6500) rejects OEM dummy SMBIOS Type 4 placeholders
        // such as Lenovo InsydeH2O's 8300/8500 MHz values.
        if let Some(ProcessorSpeed::MHz(max_s)) = proc_info.max_speed()
            && max_s > 0
            && max_s <= 6_500
        {
            cpu_max_mhz = Some(u32::from(max_s));
        }
        if let Some(ProcessorSpeed::MHz(cur_s)) = proc_info.current_speed()
            && cur_s > 0
            && cur_s <= 6_500
        {
            cpu_current_mhz = Some(u32::from(cur_s));
        }
    }

    let declared_array_slots: u32 = smbios
        .collect::<SMBiosPhysicalMemoryArray<'_>>()
        .into_iter()
        .filter_map(|arr| arr.number_of_memory_devices().map(u32::from))
        .sum();

    let mut slots = Vec::new();
    for (idx, dev) in smbios
        .collect::<SMBiosMemoryDevice<'_>>()
        .into_iter()
        .enumerate()
    {
        let size_mb = extract_memory_size_mb(&dev);
        let populated = size_mb > 0;
        let locator = clean_smbios_str(dev.device_locator().to_utf8_lossy());
        let bank_locator = clean_smbios_str(dev.bank_locator().to_utf8_lossy());
        let mem_type = dev
            .memory_type()
            .map(|t| format_memory_type(t.value))
            .unwrap_or_else(|| "Unknown".into());
        let form_factor = dev
            .form_factor()
            .map(|f| format_form_factor(f.value))
            .unwrap_or_else(|| "DIMM".into());

        let rated_mts = extract_speed_mts(dev.speed(), dev.extended_speed());
        let configured_mts = extract_speed_mts(
            dev.configured_memory_speed(),
            dev.extended_configured_memory_speed(),
        );
        let voltage_mv = dev.configured_voltage().filter(|&v| v > 0 && v < 5000);

        let raw_mfr = clean_smbios_str(dev.manufacturer().to_utf8_lossy());
        let manufacturer = if populated {
            decode_jedec_manufacturer(&raw_mfr)
        } else {
            String::new()
        };
        let part_number = if populated {
            clean_smbios_str(dev.part_number().to_utf8_lossy())
        } else {
            String::new()
        };
        let serial_number = if populated {
            clean_smbios_str(dev.serial_number().to_utf8_lossy())
        } else {
            String::new()
        };
        let ranks = dev.attributes().map(|a| a & 0x0F).filter(|&r| r > 0);

        slots.push(MemorySlotInfo {
            slot_index: idx as u32,
            locator: if locator.is_empty() {
                format!("Slot {idx}")
            } else {
                locator
            },
            bank_locator,
            populated,
            size_mb,
            mem_type,
            form_factor,
            rated_mts: if populated { rated_mts } else { 0 },
            configured_mts: if populated {
                if configured_mts > 0 {
                    configured_mts
                } else {
                    rated_mts
                }
            } else {
                0
            },
            voltage_mv: if populated { voltage_mv } else { None },
            manufacturer,
            part_number,
            serial_number,
            ranks: if populated { ranks } else { None },
        });
    }

    let populated: Vec<&MemorySlotInfo> = slots.iter().filter(|s| s.populated).collect();
    let memory_populated_slots = populated.len() as u32;
    let memory_total_slots = (slots.len() as u32).max(declared_array_slots);
    let memory_total_mb: u64 = populated.iter().map(|s| s.size_mb).sum();

    let memory_type = populated
        .iter()
        .find(|s| s.mem_type != "Unknown")
        .map(|s| s.mem_type.clone())
        .unwrap_or_else(|| "Unknown".into());

    let rated_max_mts = populated.iter().map(|s| s.rated_mts).max().unwrap_or(0);
    let configured_mts = populated
        .iter()
        .map(|s| s.configured_mts)
        .filter(|&v| v > 0)
        .max()
        .unwrap_or(rated_max_mts);
    let rated_max_mts = rated_max_mts.max(configured_mts);
    let dram_freq_mhz = configured_mts as f32 / 2.0;

    let active_channels = compute_active_channels(&populated, &memory_type);
    let channel_label = match active_channels {
        0 => "Unknown".into(),
        1 => "Single Channel".into(),
        2 => "Dual Channel".into(),
        3 => "Triple Channel".into(),
        4 => "Quad Channel".into(),
        n => format!("{n}-Channel"),
    };

    let max_voltage_mv = populated.iter().filter_map(|s| s.voltage_mv).max();
    let xmp_expo_active =
        detect_xmp_expo(&memory_type, configured_mts, rated_max_mts, max_voltage_mv);

    Ok(DecodedSmbios {
        bios_vendor,
        bios_version,
        bios_date,
        system_manufacturer,
        system_product,
        board_manufacturer,
        board_model,
        board_version,
        cpu_socket,
        cpu_max_mhz,
        cpu_current_mhz,
        chassis_form_factor,
        memory_total_slots,
        memory_populated_slots,
        memory_total_mb,
        memory_type,
        active_channels,
        channel_label,
        configured_mts,
        rated_max_mts,
        dram_freq_mhz,
        xmp_expo_active,
        slots,
    })
}

fn extract_memory_size_mb(dev: &SMBiosMemoryDevice<'_>) -> u64 {
    match dev.size() {
        Some(MemorySize::Megabytes(mb)) => u64::from(mb),
        Some(MemorySize::Kilobytes(kb)) => u64::from(kb) / 1024,
        Some(MemorySize::SeeExtendedSize) => dev
            .extended_size()
            .map(|es| match es {
                MemorySizeExtended::Megabytes(mb) => u64::from(mb),
                MemorySizeExtended::SeeSize => 0,
            })
            .unwrap_or(0),
        _ => 0,
    }
}

fn extract_speed_mts(speed: Option<MemorySpeed>, ext: Option<MemorySpeedExtended>) -> u32 {
    let ext_val = match ext {
        Some(MemorySpeedExtended::MTs(v)) => v,
        _ => 0,
    };
    match speed {
        Some(MemorySpeed::MTs(v)) => u32::from(v),
        Some(MemorySpeed::SeeExtendedSpeed) => ext_val,
        _ => ext_val,
    }
}

fn format_memory_type(mt: MemoryDeviceType) -> String {
    match mt {
        MemoryDeviceType::Ddr5 => "DDR5",
        MemoryDeviceType::Ddr4 => "DDR4",
        MemoryDeviceType::Ddr3 => "DDR3",
        MemoryDeviceType::Ddr2 => "DDR2",
        MemoryDeviceType::Ddr => "DDR",
        MemoryDeviceType::Lpddr5 => "LPDDR5",
        MemoryDeviceType::Lpddr4 => "LPDDR4",
        MemoryDeviceType::Lpddr3 => "LPDDR3",
        MemoryDeviceType::Lpddr2 => "LPDDR2",
        MemoryDeviceType::Lpddr => "LPDDR",
        _ => "Unknown",
    }
    .to_string()
}

fn format_form_factor(ff: MemoryFormFactor) -> String {
    match ff {
        MemoryFormFactor::Dimm => "DIMM",
        MemoryFormFactor::Sodimm => "SODIMM",
        MemoryFormFactor::RowOfChips => "Soldered (Row of Chips)",
        MemoryFormFactor::Chip => "Soldered",
        MemoryFormFactor::Rimm => "RIMM",
        _ => "DIMM",
    }
    .to_string()
}

/// Extract a canonical channel token from a populated slot's `bank_locator` / `locator`.
fn extract_channel_token(slot: &MemorySlotInfo) -> Option<String> {
    let bank = slot.bank_locator.to_ascii_uppercase();
    let loc = slot.locator.to_ascii_uppercase();

    // Common patterns:
    // "P0 CHANNEL A", "CHANNEL B", "Controller0-ChannelA", "Controller1-ChannelA-DIMM0"
    // "DIMM_A2", "DIMM_B2", "ChannelA-DIMM1", "A1", "B1"
    for text in [&bank, &loc] {
        if let Some(pos) = text.find("CHANNEL") {
            let after = text[pos + 7..].trim_start_matches([' ', '_', '-']);
            if let Some(ch) = after.chars().next()
                && ch.is_ascii_alphanumeric()
            {
                // Include controller index if present (e.g., Controller0-ChannelA vs Controller1-ChannelA)
                let ctrl = text.find("CONTROLLER").and_then(|cpos| {
                    text[cpos + 10..]
                        .trim_start_matches([' ', '_', '-'])
                        .chars()
                        .next()
                });
                return Some(match ctrl {
                    Some(c) => format!("C{c}-CH{ch}"),
                    None => format!("CH{ch}"),
                });
            }
        }
    }

    // Check locator patterns like "DIMM_A1", "DIMM B2", "CHA_DIMM0", "A1", "B2"
    for token in loc.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.len() == 2 {
            let bytes = token.as_bytes();
            if matches!(bytes[0], b'A'..=b'H') && bytes[1].is_ascii_digit() {
                return Some(format!("CH{}", bytes[0] as char));
            }
        }
        if let Some(rest) = token.strip_prefix("CH")
            && let Some(ch) = rest.chars().next()
            && ch.is_ascii_alphanumeric()
        {
            return Some(format!("CH{ch}"));
        }
    }

    // Fallback: distinct non-empty bank locators like "BANK 0" vs "BANK 2"
    if !bank.is_empty() && bank != "UNKNOWN" && bank != "NONE" && bank != "NOT SPECIFIED" {
        return Some(bank);
    }

    None
}

fn compute_active_channels(populated: &[&MemorySlotInfo], mem_type: &str) -> u32 {
    if populated.is_empty() {
        return 0;
    }

    let mut tokens: BTreeSet<String> = BTreeSet::new();
    for slot in populated {
        if let Some(tok) = extract_channel_token(slot) {
            tokens.insert(tok);
        }
    }

    if !tokens.is_empty() {
        return (tokens.len() as u32).min(8);
    }

    // Fallback if SMBIOS strings are blank/generic:
    if mem_type.starts_with("LPDDR") {
        // Modern LPDDR4X/LPDDR5 packages are at least dual-channel
        (populated.len() as u32).clamp(2, 4)
    } else if populated.len() == 1 {
        1
    } else {
        (populated.len() as u32).min(4)
    }
}

fn detect_xmp_expo(
    mem_type: &str,
    configured_mts: u32,
    rated_max_mts: u32,
    max_voltage_mv: Option<u16>,
) -> bool {
    if configured_mts == 0 || mem_type.starts_with("LPDDR") {
        return false;
    }
    match mem_type {
        "DDR5" => {
            // DDR5 JEDEC stock is 4800 (1.10V) or 5600 (1.10V); XMP/EXPO pushes > 5600 or >= 5200 with >= 1.20V
            configured_mts > 5600
                || (configured_mts >= 5200 && max_voltage_mv.is_some_and(|v| v >= 1200))
                || (configured_mts >= 5600
                    && configured_mts >= rated_max_mts
                    && max_voltage_mv.is_none())
        }
        "DDR4" => {
            // DDR4 JEDEC stock is 2133/2400/2666/3200 at 1.20V; XMP is > 3200 or >= 2933 at >= 1.30V
            configured_mts > 3200
                || (configured_mts >= 2933 && max_voltage_mv.is_some_and(|v| v >= 1300))
        }
        "DDR3" => configured_mts > 1600,
        _ => false,
    }
}

fn clean_smbios_str(opt: Option<String>) -> String {
    let Some(s) = opt else {
        return String::new();
    };
    let trimmed = s.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("to be filled by o.e.m.")
        || trimmed.eq_ignore_ascii_case("default string")
        || trimmed.eq_ignore_ascii_case("not specified")
        || trimmed.eq_ignore_ascii_case("no dimm")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("unknown")
    {
        String::new()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Type17Spec<'a> {
        handle: u16,
        size_mb: u16,
        form_factor: u8,
        mem_type: u8,
        speed_mts: u16,
        configured_mts: u16,
        voltage_mv: u16,
        locator: &'a str,
        bank: &'a str,
        mfr: &'a str,
        serial: &'a str,
        part: &'a str,
    }

    /// Build a synthetic SMBIOS Type 17 structure + string section + double-NUL terminator.
    fn make_type17<'a>(spec: &Type17Spec<'a>) -> Vec<u8> {
        // SMBIOS 3.2+ Type 17 fixed length = 0x54 (84 bytes); minimal v2.8 with voltage = 0x28 (40 bytes).
        let mut s = vec![0u8; 40];
        let mut strings: Vec<&'a str> = Vec::new();
        let mut push_s = |val: &'a str| -> u8 {
            if val.is_empty() {
                0
            } else {
                strings.push(val);
                strings.len() as u8
            }
        };

        s[0] = 17; // Type 17
        s[1] = 40; // Fixed struct length
        s[2..4].copy_from_slice(&spec.handle.to_le_bytes());
        s[12..14].copy_from_slice(&spec.size_mb.to_le_bytes()); // Size (MB)
        s[14] = spec.form_factor; // 0x09 = DIMM
        s[16] = push_s(spec.locator);
        s[17] = push_s(spec.bank);
        s[18] = spec.mem_type; // 0x22 = DDR5, 0x1A = DDR4
        s[21..23].copy_from_slice(&spec.speed_mts.to_le_bytes());
        s[23] = push_s(spec.mfr);
        s[24] = push_s(spec.serial);
        s[26] = push_s(spec.part);
        s[27] = 1; // Attributes: 1 rank
        s[32..34].copy_from_slice(&spec.configured_mts.to_le_bytes());
        s[38..40].copy_from_slice(&spec.voltage_mv.to_le_bytes());

        if strings.is_empty() {
            s.push(0);
            s.push(0);
        } else {
            for st in strings {
                s.extend_from_slice(st.as_bytes());
                s.push(0);
            }
            s.push(0); // end of string set
        }
        s
    }

    fn wrap_raw_smbios(table: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + table.len() + 6);
        out.push(0); // Used20CallingMethod
        out.push(3); // Major
        out.push(5); // Minor
        out.push(0); // Revision
        let mut full_table = table.to_vec();
        // Append Type 127 End-of-Table
        full_table.extend_from_slice(&[127, 4, 0xFE, 0xFF, 0, 0]);
        out.extend_from_slice(&(full_table.len() as u32).to_le_bytes());
        out.extend_from_slice(&full_table);
        out
    }

    #[test]
    fn decodes_dual_channel_ddr5_xmp_smbios() {
        let mut table = Vec::new();
        table.extend(make_type17(&Type17Spec {
            handle: 1,
            size_mb: 0,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 0,
            configured_mts: 0,
            voltage_mv: 0,
            locator: "DIMM_A1",
            bank: "P0 CHANNEL A",
            mfr: "",
            serial: "",
            part: "",
        }));
        table.extend(make_type17(&Type17Spec {
            handle: 2,
            size_mb: 16_384,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 6000,
            configured_mts: 6000,
            voltage_mv: 1350,
            locator: "DIMM_A2",
            bank: "P0 CHANNEL A",
            mfr: "80AD",
            serial: "SN0001",
            part: "F5-6000J3038F16G",
        }));
        table.extend(make_type17(&Type17Spec {
            handle: 3,
            size_mb: 0,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 0,
            configured_mts: 0,
            voltage_mv: 0,
            locator: "DIMM_B1",
            bank: "P0 CHANNEL B",
            mfr: "",
            serial: "",
            part: "",
        }));
        table.extend(make_type17(&Type17Spec {
            handle: 4,
            size_mb: 16_384,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 6000,
            configured_mts: 6000,
            voltage_mv: 1350,
            locator: "DIMM_B2",
            bank: "P0 CHANNEL B",
            mfr: "80AD",
            serial: "SN0002",
            part: "F5-6000J3038F16G",
        }));

        let raw = wrap_raw_smbios(&table);
        let decoded = decode_smbios(&raw).expect("decode synthetic SMBIOS");

        assert_eq!(decoded.memory_total_slots, 4);
        assert_eq!(decoded.memory_populated_slots, 2);
        assert_eq!(decoded.memory_total_mb, 32_768);
        assert_eq!(decoded.memory_type, "DDR5");
        assert_eq!(decoded.active_channels, 2);
        assert_eq!(decoded.channel_label, "Dual Channel");
        assert_eq!(decoded.configured_mts, 6000);
        assert_eq!(decoded.rated_max_mts, 6000);
        assert_eq!(decoded.dram_freq_mhz, 3000.0);
        assert!(decoded.xmp_expo_active);
        assert_eq!(decoded.slots[1].manufacturer, "SK Hynix");
    }

    #[test]
    fn detects_single_channel_misplaced_dimms_and_inactive_xmp() {
        let mut table = Vec::new();
        table.extend(make_type17(&Type17Spec {
            handle: 1,
            size_mb: 16_384,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 6000,
            configured_mts: 4800,
            voltage_mv: 1100,
            locator: "DIMM_A1",
            bank: "P0 CHANNEL A",
            mfr: "80CE",
            serial: "SN1",
            part: "M323R2GA3BB0",
        }));
        table.extend(make_type17(&Type17Spec {
            handle: 2,
            size_mb: 16_384,
            form_factor: 0x09,
            mem_type: 0x22,
            speed_mts: 6000,
            configured_mts: 4800,
            voltage_mv: 1100,
            locator: "DIMM_A2",
            bank: "P0 CHANNEL A",
            mfr: "80CE",
            serial: "SN2",
            part: "M323R2GA3BB0",
        }));

        let raw = wrap_raw_smbios(&table);
        let decoded = decode_smbios(&raw).expect("decode synthetic SMBIOS");

        assert_eq!(decoded.active_channels, 1);
        assert_eq!(decoded.channel_label, "Single Channel");
        assert_eq!(decoded.configured_mts, 4800);
        assert_eq!(decoded.rated_max_mts, 6000);
        assert!(!decoded.xmp_expo_active);
        assert_eq!(decoded.slots[0].manufacturer, "Samsung");
    }
}
