use hw_model::{HealthSeverity, SmartAttributeRow};

#[derive(Debug, Clone)]
pub struct DecodedSmart {
    pub health_pct: Option<u8>,
    pub health_status: HealthSeverity,
    pub temp_c: Option<f32>,
    pub critical_warning_bits: u8,
    pub available_spare_pct: Option<u8>,
    pub available_spare_threshold_pct: Option<u8>,
    pub total_reads_gb: Option<f64>,
    pub total_writes_gb: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub media_errors: Option<u64>,
    pub warning_temp_minutes: Option<u32>,
    pub attributes: Vec<SmartAttributeRow>,
}

/// Decode an NVMe SMART / Health Information Log Page (`0x02`, 512 bytes) per NVMe 1.4/2.0 spec.
pub fn decode_nvme_smart_log(raw: &[u8; 512]) -> DecodedSmart {
    let critical_warning = raw[0];
    let composite_temp_k = u16::from_le_bytes([raw[1], raw[2]]);
    let temp_c = if composite_temp_k > 150 && composite_temp_k < 500 {
        Some((composite_temp_k as f32 - 273.15).round())
    } else {
        None
    };

    let available_spare = raw[3].min(100);
    let available_spare_threshold = raw[4].min(100);
    let percentage_used = raw[5];
    let health_pct = 100u8.saturating_sub(percentage_used);

    let data_units_read = read_u128_le(raw, 32);
    let data_units_written = read_u128_le(raw, 48);
    // NVMe spec: 1 data unit = 1000 * 512 bytes = 512,000 bytes.
    let bytes_read = (data_units_read as f64) * 512_000.0;
    let bytes_written = (data_units_written as f64) * 512_000.0;
    let total_reads_gb = bytes_read / 1_000_000_000.0;
    let total_writes_gb = bytes_written / 1_000_000_000.0;

    let power_cycles = read_u128_le(raw, 112).min(u64::MAX as u128) as u64;
    let power_on_hours = read_u128_le(raw, 128).min(u64::MAX as u128) as u64;
    let unsafe_shutdowns = read_u128_le(raw, 144).min(u64::MAX as u128) as u64;
    let media_errors = read_u128_le(raw, 160).min(u64::MAX as u128) as u64;
    let warning_temp_minutes = u32::from_le_bytes([raw[192], raw[193], raw[194], raw[195]]);
    let critical_temp_minutes = u32::from_le_bytes([raw[196], raw[197], raw[198], raw[199]]);

    let health_status = if critical_warning != 0
        || media_errors > 0
        || health_pct < 20
        || (available_spare_threshold > 0 && available_spare < available_spare_threshold)
        || critical_temp_minutes > 0
    {
        HealthSeverity::Critical
    } else if health_pct < 70 || warning_temp_minutes > 0 || temp_c.is_some_and(|t| t >= 70.0) {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };

    let mut attributes = Vec::with_capacity(11);

    // 0x00 Critical Warning
    let crit_sev = if critical_warning != 0 {
        HealthSeverity::Critical
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x00".into(),
        name: "Critical Warning".into(),
        human_value: describe_nvme_critical_warning(critical_warning),
        raw_hex: format!("0x{critical_warning:02X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: crit_sev,
        assessment: if critical_warning == 0 {
            "No critical controller or media warnings".into()
        } else {
            "Controller raised critical reliability/thermal flag — back up data immediately".into()
        },
    });

    // 0x01 Composite Temperature
    if let Some(t) = temp_c {
        let t_sev = if t >= 75.0 {
            HealthSeverity::Critical
        } else if t >= 65.0 {
            HealthSeverity::Caution
        } else {
            HealthSeverity::Optimal
        };
        attributes.push(SmartAttributeRow {
            id_hex: "0x01".into(),
            name: "Composite Temperature".into(),
            human_value: format!("{t:.0} °C ({composite_temp_k} K)"),
            raw_hex: format!("0x{composite_temp_k:04X}"),
            current: None,
            worst: None,
            threshold: None,
            severity: t_sev,
            assessment: if t >= 70.0 {
                "Elevated SSD controller temperature — check heatsink/airflow".into()
            } else {
                "Operating within normal thermal range".into()
            },
        });
    }

    // 0x03 Available Spare
    let spare_sev = if available_spare_threshold > 0 && available_spare < available_spare_threshold
    {
        HealthSeverity::Critical
    } else if available_spare < 50 {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x03".into(),
        name: "Available Spare".into(),
        human_value: format!("{available_spare}%"),
        raw_hex: format!("0x{available_spare:02X}"),
        current: Some(available_spare),
        worst: None,
        threshold: Some(available_spare_threshold),
        severity: spare_sev,
        assessment: format!(
            "{available_spare}% spare flash blocks intact (threshold {available_spare_threshold}%)"
        ),
    });

    // 0x05 Percentage Used
    let wear_sev = if health_pct < 20 {
        HealthSeverity::Critical
    } else if health_pct < 70 {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x05".into(),
        name: "Percentage Used".into(),
        human_value: format!("{percentage_used}% ({health_pct}% Health)"),
        raw_hex: format!("0x{percentage_used:02X}"),
        current: Some(health_pct),
        worst: None,
        threshold: None,
        severity: wear_sev,
        assessment: if percentage_used <= 10 {
            "Minimal NAND flash wear — remaining endurance high".into()
        } else if percentage_used <= 50 {
            "Moderate flash wear — healthy remaining lifespan".into()
        } else {
            "High flash wear — monitor TBW endurance".into()
        },
    });

    // 0x06 Data Units Read
    attributes.push(SmartAttributeRow {
        id_hex: "0x06".into(),
        name: "Data Units Read".into(),
        human_value: format_gb_tb(total_reads_gb),
        raw_hex: format!("0x{data_units_read:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: HealthSeverity::Info,
        assessment: "Lifetime host data read".into(),
    });

    // 0x07 Data Units Written
    attributes.push(SmartAttributeRow {
        id_hex: "0x07".into(),
        name: "Data Units Written".into(),
        human_value: format_gb_tb(total_writes_gb),
        raw_hex: format!("0x{data_units_written:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: HealthSeverity::Info,
        assessment: "Lifetime host data written (TBW)".into(),
    });

    // 0x0B Power Cycles
    attributes.push(SmartAttributeRow {
        id_hex: "0x0B".into(),
        name: "Power Cycles".into(),
        human_value: format!("{power_cycles}"),
        raw_hex: format!("0x{power_cycles:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: HealthSeverity::Info,
        assessment: "Total drive power-on/off cycles".into(),
    });

    // 0x0C Power-On Hours
    attributes.push(SmartAttributeRow {
        id_hex: "0x0C".into(),
        name: "Power-On Hours".into(),
        human_value: format!(
            "{power_on_hours} h ({:.1} days)",
            power_on_hours as f64 / 24.0
        ),
        raw_hex: format!("0x{power_on_hours:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: HealthSeverity::Info,
        assessment: "Cumulative drive operating hours".into(),
    });

    // 0x0D Unsafe Shutdowns
    let unsafe_sev = if unsafe_shutdowns > 100 {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x0D".into(),
        name: "Unsafe Shutdowns".into(),
        human_value: format!("{unsafe_shutdowns}"),
        raw_hex: format!("0x{unsafe_shutdowns:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: unsafe_sev,
        assessment: if unsafe_shutdowns > 50 {
            "Frequent unexpected power-loss events detected".into()
        } else {
            "Normal power-loss count".into()
        },
    });

    // 0x0E Media and Data Integrity Errors
    let media_sev = if media_errors > 0 {
        HealthSeverity::Critical
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x0E".into(),
        name: "Media & Data Integrity Errors".into(),
        human_value: format!("{media_errors}"),
        raw_hex: format!("0x{media_errors:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: media_sev,
        assessment: if media_errors == 0 {
            "Zero unrecovered read/write media errors".into()
        } else {
            "Unrecovered NAND/ECC errors detected — drive may be failing".into()
        },
    });

    // 0x10 Warning Composite Temperature Time
    let warn_t_sev = if critical_temp_minutes > 0 {
        HealthSeverity::Critical
    } else if warning_temp_minutes > 0 {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };
    attributes.push(SmartAttributeRow {
        id_hex: "0x10".into(),
        name: "Warning Temp Time".into(),
        human_value: format!("{warning_temp_minutes} min"),
        raw_hex: format!("0x{warning_temp_minutes:X}"),
        current: None,
        worst: None,
        threshold: None,
        severity: warn_t_sev,
        assessment: if warning_temp_minutes == 0 && critical_temp_minutes == 0 {
            "Never thermally throttled".into()
        } else {
            format!("Spent {warning_temp_minutes} min at warning temp, {critical_temp_minutes} min critical")
        },
    });

    DecodedSmart {
        health_pct: Some(health_pct),
        health_status,
        temp_c,
        critical_warning_bits: critical_warning,
        available_spare_pct: Some(available_spare),
        available_spare_threshold_pct: Some(available_spare_threshold),
        total_reads_gb: Some(total_reads_gb),
        total_writes_gb: Some(total_writes_gb),
        power_on_hours: Some(power_on_hours),
        power_cycles: Some(power_cycles),
        unsafe_shutdowns: Some(unsafe_shutdowns),
        media_errors: Some(media_errors),
        warning_temp_minutes: Some(warning_temp_minutes),
        attributes,
    }
}

/// Decode a raw 512-byte ATA/SATA SMART attributes table (30 x 12-byte entries starting at byte 2).
pub fn decode_sata_smart_raw(raw: &[u8; 512]) -> DecodedSmart {
    let mut temp_c: Option<f32> = None;
    let mut health_pct: Option<u8> = None;
    let mut power_on_hours: Option<u64> = None;
    let mut power_cycles: Option<u64> = None;
    let mut total_reads_gb: Option<f64> = None;
    let mut total_writes_gb: Option<f64> = None;
    let mut media_errors: u64 = 0;
    let mut any_media_attr = false;
    let mut crc_errors: u64 = 0;
    let mut attributes = Vec::new();

    for slot in 0..30 {
        let base = 2 + slot * 12;
        let id = raw[base];
        if id == 0 {
            continue;
        }
        let current = raw[base + 3];
        let worst = raw[base + 4];
        let raw_val = read_u48_le(&raw[base + 5..base + 11]);
        let raw_hex = format!("0x{raw_val:012X}");

        let (name, human_value, severity, assessment) = match id {
            0x05 => {
                any_media_attr = true;
                media_errors = media_errors.saturating_add(raw_val);
                let sev = if raw_val > 0 {
                    HealthSeverity::Critical
                } else {
                    HealthSeverity::Optimal
                };
                (
                    "Reallocated Sector Count",
                    format!("{raw_val}"),
                    sev,
                    if raw_val == 0 {
                        "No remapped bad sectors".into()
                    } else {
                        format!("{raw_val} bad sectors remapped — back up drive")
                    },
                )
            }
            0x09 => {
                let hrs = raw_val & 0xFFFF_FFFF;
                power_on_hours = Some(hrs);
                (
                    "Power-On Hours",
                    format!("{hrs} h ({:.1} days)", hrs as f64 / 24.0),
                    HealthSeverity::Info,
                    "Cumulative operating hours".into(),
                )
            }
            0x0C => {
                let cycles = raw_val & 0xFFFF_FFFF;
                power_cycles = Some(cycles);
                (
                    "Power Cycle Count",
                    format!("{cycles}"),
                    HealthSeverity::Info,
                    "Total drive power cycles".into(),
                )
            }
            0xC2 => {
                let c = (raw_val & 0xFF) as u8;
                let t = if c > 0 && c < 120 {
                    Some(c as f32)
                } else {
                    None
                };
                if t.is_some() {
                    temp_c = t;
                }
                let sev = match t {
                    Some(v) if v >= 60.0 => HealthSeverity::Critical,
                    Some(v) if v >= 50.0 => HealthSeverity::Caution,
                    _ => HealthSeverity::Optimal,
                };
                (
                    "Temperature",
                    t.map_or_else(|| format!("{c} °C"), |v| format!("{v:.0} °C")),
                    sev,
                    if t.is_some_and(|v| v >= 55.0) {
                        "Warm drive temperature — verify airflow".into()
                    } else {
                        "Normal drive temperature".into()
                    },
                )
            }
            0xC5 => {
                any_media_attr = true;
                media_errors = media_errors.saturating_add(raw_val);
                let sev = if raw_val > 0 {
                    HealthSeverity::Critical
                } else {
                    HealthSeverity::Optimal
                };
                (
                    "Current Pending Sector Count",
                    format!("{raw_val}"),
                    sev,
                    if raw_val == 0 {
                        "No unstable pending sectors".into()
                    } else {
                        format!("{raw_val} unstable sectors awaiting reallocation")
                    },
                )
            }
            0xC6 => {
                any_media_attr = true;
                media_errors = media_errors.saturating_add(raw_val);
                let sev = if raw_val > 0 {
                    HealthSeverity::Critical
                } else {
                    HealthSeverity::Optimal
                };
                (
                    "Offline Uncorrectable Sectors",
                    format!("{raw_val}"),
                    sev,
                    if raw_val == 0 {
                        "Zero uncorrectable sector errors".into()
                    } else {
                        format!("{raw_val} uncorrectable sectors — imminent failure risk")
                    },
                )
            }
            0xC7 => {
                crc_errors = raw_val;
                let sev = if raw_val > 0 {
                    HealthSeverity::Caution
                } else {
                    HealthSeverity::Optimal
                };
                (
                    "UltraDMA CRC Error Count",
                    format!("{raw_val}"),
                    sev,
                    if raw_val == 0 {
                        "Clean SATA link — zero CRC errors".into()
                    } else {
                        "Interface CRC errors — check or replace SATA data cable".into()
                    },
                )
            }
            0xE7 => {
                let life = current.min(100);
                health_pct = Some(life);
                let sev = if life < 20 {
                    HealthSeverity::Critical
                } else if life < 70 {
                    HealthSeverity::Caution
                } else {
                    HealthSeverity::Optimal
                };
                (
                    "SSD Life Left",
                    format!("{life}%"),
                    sev,
                    format!("{life}% remaining SSD flash endurance"),
                )
            }
            0xF1 => {
                let gb = (raw_val as f64) * 512.0 / 1_000_000_000.0;
                total_writes_gb = Some(gb);
                (
                    "Total LBAs Written",
                    format_gb_tb(gb),
                    HealthSeverity::Info,
                    "Lifetime logical blocks written".into(),
                )
            }
            0xF2 => {
                let gb = (raw_val as f64) * 512.0 / 1_000_000_000.0;
                total_reads_gb = Some(gb);
                (
                    "Total LBAs Read",
                    format_gb_tb(gb),
                    HealthSeverity::Info,
                    "Lifetime logical blocks read".into(),
                )
            }
            _ => continue,
        };

        attributes.push(SmartAttributeRow {
            id_hex: format!("0x{id:02X}"),
            name: name.into(),
            human_value,
            raw_hex,
            current: Some(current),
            worst: Some(worst),
            threshold: None,
            severity,
            assessment,
        });
    }

    let health_status = if media_errors > 0 || health_pct.is_some_and(|h| h < 20) {
        HealthSeverity::Critical
    } else if crc_errors > 0 || health_pct.is_some_and(|h| h < 70) {
        HealthSeverity::Caution
    } else {
        HealthSeverity::Optimal
    };

    DecodedSmart {
        health_pct,
        health_status,
        temp_c,
        critical_warning_bits: 0,
        available_spare_pct: None,
        available_spare_threshold_pct: None,
        total_reads_gb,
        total_writes_gb,
        power_on_hours,
        power_cycles,
        unsafe_shutdowns: None,
        media_errors: if any_media_attr {
            Some(media_errors)
        } else {
            None
        },
        warning_temp_minutes: None,
        attributes,
    }
}

fn read_u128_le(raw: &[u8; 512], offset: usize) -> u128 {
    let mut buf = [0u8; 16];
    buf.copy_from_slice(&raw[offset..offset + 16]);
    u128::from_le_bytes(buf)
}

fn read_u48_le(slice: &[u8]) -> u64 {
    let mut buf = [0u8; 8];
    buf[..6].copy_from_slice(&slice[..6]);
    u64::from_le_bytes(buf)
}

fn describe_nvme_critical_warning(bits: u8) -> String {
    if bits == 0 {
        return "None".into();
    }
    let mut flags = Vec::new();
    if bits & 0x01 != 0 {
        flags.push("Spare Below Threshold");
    }
    if bits & 0x02 != 0 {
        flags.push("Temperature Threshold");
    }
    if bits & 0x04 != 0 {
        flags.push("Reliability Degraded");
    }
    if bits & 0x08 != 0 {
        flags.push("Media Read-Only");
    }
    if bits & 0x10 != 0 {
        flags.push("Volatile Backup Failed");
    }
    flags.join(", ")
}

fn format_gb_tb(gb: f64) -> String {
    if gb >= 1000.0 {
        format!("{:.2} TB ({:.0} GB)", gb / 1000.0, gb)
    } else {
        format!("{gb:.1} GB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_nvme_smart_log_accurately() {
        let mut raw = [0u8; 512];
        raw[0] = 0x00; // Critical Warning: None
        let temp_k: u16 = 313; // ~40 C
        raw[1..3].copy_from_slice(&temp_k.to_le_bytes());
        raw[3] = 100; // Available Spare 100%
        raw[4] = 10; // Spare threshold 10%
        raw[5] = 4; // Percentage Used 4% -> 96% health

        // 20,000,000 data units read = 20,000,000 * 512,000 = 10.24 TB = 10,240 GB
        raw[32..48].copy_from_slice(&20_000_000u128.to_le_bytes());
        // 30,000,000 data units written = 15,360 GB
        raw[48..64].copy_from_slice(&30_000_000u128.to_le_bytes());
        raw[112..128].copy_from_slice(&250u128.to_le_bytes()); // power cycles
        raw[128..144].copy_from_slice(&1_500u128.to_le_bytes()); // power-on hours
        raw[144..160].copy_from_slice(&7u128.to_le_bytes()); // unsafe shutdowns
        raw[160..176].copy_from_slice(&0u128.to_le_bytes()); // media errors
        raw[192..196].copy_from_slice(&0u32.to_le_bytes()); // warning temp minutes

        let decoded = decode_nvme_smart_log(&raw);
        assert_eq!(decoded.health_pct, Some(96));
        assert_eq!(decoded.health_status, HealthSeverity::Optimal);
        assert_eq!(decoded.temp_c, Some(40.0));
        assert_eq!(decoded.available_spare_pct, Some(100));
        assert_eq!(decoded.available_spare_threshold_pct, Some(10));
        assert!((decoded.total_reads_gb.unwrap() - 10_240.0).abs() < 0.01);
        assert!((decoded.total_writes_gb.unwrap() - 15_360.0).abs() < 0.01);
        assert_eq!(decoded.power_cycles, Some(250));
        assert_eq!(decoded.power_on_hours, Some(1_500));
        assert_eq!(decoded.unsafe_shutdowns, Some(7));
        assert_eq!(decoded.media_errors, Some(0));
        assert_eq!(decoded.warning_temp_minutes, Some(0));
        assert!(decoded.attributes.len() >= 10);
    }

    #[test]
    fn nvme_critical_warning_and_media_errors_trigger_critical() {
        let mut raw = [0u8; 512];
        raw[0] = 0x05; // Spare low + Reliability degraded
        raw[1..3].copy_from_slice(&348u16.to_le_bytes()); // 75 C
        raw[3] = 5;
        raw[4] = 10;
        raw[5] = 90;
        raw[160..176].copy_from_slice(&3u128.to_le_bytes());

        let decoded = decode_nvme_smart_log(&raw);
        assert_eq!(decoded.health_pct, Some(10));
        assert_eq!(decoded.health_status, HealthSeverity::Critical);
        assert_eq!(decoded.media_errors, Some(3));
        assert!(
            decoded.attributes[0]
                .human_value
                .contains("Reliability Degraded")
        );
    }

    #[test]
    fn decodes_sata_smart_attributes_accurately() {
        let mut raw = [0u8; 512];
        let mut write_attr = |slot: usize, id: u8, cur: u8, worst: u8, val: u64| {
            let base = 2 + slot * 12;
            raw[base] = id;
            raw[base + 3] = cur;
            raw[base + 4] = worst;
            let bytes = val.to_le_bytes();
            raw[base + 5..base + 11].copy_from_slice(&bytes[..6]);
        };

        write_attr(0, 0x05, 100, 100, 0); // Reallocated
        write_attr(1, 0x09, 98, 98, 2400); // POH
        write_attr(2, 0x0C, 99, 99, 410); // Power cycles
        write_attr(3, 0xC2, 62, 55, 38); // Temp 38 C
        write_attr(4, 0xC5, 100, 100, 2); // Pending sectors = 2!
        write_attr(5, 0xC6, 100, 100, 0); // Uncorrectable
        write_attr(6, 0xC7, 200, 200, 1); // CRC error
        write_attr(7, 0xE7, 94, 94, 6); // SSD life left 94%
        write_attr(8, 0xF1, 100, 100, 2_000_000_000); // ~1024 GB written
        write_attr(9, 0xF2, 100, 100, 1_000_000_000); // ~512 GB read

        let decoded = decode_sata_smart_raw(&raw);
        assert_eq!(decoded.power_on_hours, Some(2400));
        assert_eq!(decoded.power_cycles, Some(410));
        assert_eq!(decoded.temp_c, Some(38.0));
        assert_eq!(decoded.health_pct, Some(94));
        assert_eq!(decoded.media_errors, Some(2));
        assert_eq!(decoded.health_status, HealthSeverity::Critical);
        assert!((decoded.total_writes_gb.unwrap() - 1024.0).abs() < 0.1);
        assert!((decoded.total_reads_gb.unwrap() - 512.0).abs() < 0.1);
        assert_eq!(decoded.attributes.len(), 10);
    }
}
