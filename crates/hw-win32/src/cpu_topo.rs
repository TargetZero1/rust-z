use crate::handle::OwnedRegKey;
use hw_model::{CacheLevelInfo, HwError, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::mem::size_of;
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_BINARY, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::Win32::System::SystemInformation::{
    CACHE_RELATIONSHIP, CacheData, CacheInstruction, CacheUnified, GROUP_AFFINITY,
    GetLogicalProcessorInformationEx, LOGICAL_PROCESSOR_RELATIONSHIP, PROCESSOR_RELATIONSHIP,
    RelationCache, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::core::w;

#[derive(Debug, Clone)]
pub struct CpuCoreTopologyEntry {
    pub physical_index: u32,
    pub efficiency_class: u8,
    pub logical_indices: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct CpuTopologyProbe {
    pub physical_cores: u32,
    pub logical_threads: u32,
    pub p_cores: u32,
    pub e_cores: u32,
    pub lp_e_cores: u32,
    pub core_entries: Vec<CpuCoreTopologyEntry>,
    pub caches: Vec<CacheLevelInfo>,
    pub nominal_base_mhz: f32,
    pub max_mhz: f32,
    pub current_mhz: f32,
    pub registry_mhz: Option<u32>,
    pub registry_name: Option<String>,
    pub microcode: Option<String>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct ProcessorPowerInformation {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

/// Probe physical/logical/P/E/LP-E CPU topology, exact L1/L2/L3 caches, nominal MHz, and microcode.
pub fn probe_cpu_topology() -> Result<CpuTopologyProbe> {
    let core_entries = query_processor_cores()?;
    let caches = query_caches().unwrap_or_default();

    let physical_cores = core_entries.len() as u32;
    let logical_threads: u32 = core_entries
        .iter()
        .map(|c| c.logical_indices.len() as u32)
        .sum::<u32>()
        .max(1);

    let (p_cores, e_cores, lp_e_cores) = classify_efficiency_classes(&core_entries);

    let (mut nominal_base_mhz, mut max_mhz, mut current_mhz) =
        query_power_frequencies(logical_threads);

    let (reg_mhz, reg_name, microcode) = query_registry_cpu0();
    if nominal_base_mhz <= 0.0
        && let Some(mhz) = reg_mhz
    {
        nominal_base_mhz = mhz as f32;
    }
    if max_mhz <= 0.0 {
        max_mhz = nominal_base_mhz;
    }
    if current_mhz <= 0.0 {
        current_mhz = nominal_base_mhz;
    }

    Ok(CpuTopologyProbe {
        physical_cores,
        logical_threads,
        p_cores,
        e_cores,
        lp_e_cores,
        core_entries,
        caches,
        nominal_base_mhz,
        max_mhz,
        current_mhz,
        registry_mhz: reg_mhz,
        registry_name: reg_name,
        microcode,
    })
}

fn classify_efficiency_classes(cores: &[CpuCoreTopologyEntry]) -> (u32, u32, u32) {
    let classes: BTreeSet<u8> = cores.iter().map(|c| c.efficiency_class).collect();
    if classes.len() <= 1 {
        return (cores.len() as u32, 0, 0);
    }
    let ordered: Vec<u8> = classes.into_iter().collect();
    if ordered.len() == 2 {
        let low = ordered[0];
        let high = ordered[1];
        let p = cores.iter().filter(|c| c.efficiency_class == high).count() as u32;
        let e = cores.iter().filter(|c| c.efficiency_class == low).count() as u32;
        (p, e, 0)
    } else {
        let lowest = ordered[0];
        let highest = *ordered.last().unwrap_or(&0);
        let p = cores
            .iter()
            .filter(|c| c.efficiency_class == highest)
            .count() as u32;
        let lp_e = cores
            .iter()
            .filter(|c| c.efficiency_class == lowest)
            .count() as u32;
        let e = cores.len() as u32 - p - lp_e;
        (p, e, lp_e)
    }
}

fn query_logical_info_buffer(relationship: LOGICAL_PROCESSOR_RELATIONSHIP) -> Result<Vec<u8>> {
    unsafe {
        let mut required_len: u32 = 0;
        let res = GetLogicalProcessorInformationEx(relationship, None, &mut required_len);
        if let Err(err) = res
            && err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
        {
            return Err(HwError::Platform(format!(
                "GetLogicalProcessorInformationEx size probe failed: {err}"
            )));
        }
        if required_len == 0 {
            return Ok(Vec::new());
        }
        // Align buffer to 8 bytes via Vec<u64> then reinterpret length in bytes.
        let mut buf = vec![0u8; required_len as usize];
        GetLogicalProcessorInformationEx(
            relationship,
            Some(
                buf.as_mut_ptr()
                    .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(),
            ),
            &mut required_len,
        )
        .map_err(|e| HwError::Platform(format!("GetLogicalProcessorInformationEx failed: {e}")))?;
        buf.truncate(required_len as usize);
        Ok(buf)
    }
}

fn query_processor_cores() -> Result<Vec<CpuCoreTopologyEntry>> {
    let buf = query_logical_info_buffer(RelationProcessorCore)?;
    let mut entries = Vec::new();
    let mut offset = 0usize;
    let mut physical_index = 0u32;
    let payload_off = std::mem::offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);
    let masks_rel_off = std::mem::offset_of!(PROCESSOR_RELATIONSHIP, GroupMask);
    let group_size = size_of::<GROUP_AFFINITY>();

    while offset + payload_off <= buf.len() {
        let rel = LOGICAL_PROCESSOR_RELATIONSHIP(i32::from_le_bytes([
            buf[offset],
            buf[offset + 1],
            buf[offset + 2],
            buf[offset + 3],
        ]));
        let entry_size = u32::from_le_bytes([
            buf[offset + 4],
            buf[offset + 5],
            buf[offset + 6],
            buf[offset + 7],
        ]) as usize;
        if entry_size < payload_off || offset + entry_size > buf.len() {
            break;
        }

        if rel == RelationProcessorCore
            && entry_size >= payload_off + size_of::<PROCESSOR_RELATIONSHIP>()
        {
            let proc_rel = unsafe {
                std::ptr::read_unaligned(
                    buf.as_ptr()
                        .add(offset + payload_off)
                        .cast::<PROCESSOR_RELATIONSHIP>(),
                )
            };
            let eff_class = proc_rel.EfficiencyClass;
            let group_count = proc_rel.GroupCount as usize;
            let mut logical_indices = Vec::new();

            let masks_offset = offset + payload_off + masks_rel_off;
            for g in 0..group_count {
                let g_off = masks_offset + g * group_size;
                if g_off + group_size > offset + entry_size {
                    break;
                }
                let affinity = unsafe {
                    std::ptr::read_unaligned(buf.as_ptr().add(g_off).cast::<GROUP_AFFINITY>())
                };
                let mut mask = affinity.Mask;
                let base_idx = (affinity.Group as u32) * 64;
                while mask != 0 {
                    let bit = mask.trailing_zeros();
                    logical_indices.push(base_idx + bit);
                    mask &= mask - 1;
                }
            }

            entries.push(CpuCoreTopologyEntry {
                physical_index,
                efficiency_class: eff_class,
                logical_indices,
            });
            physical_index += 1;
        }

        offset += entry_size;
    }

    Ok(entries)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct CacheGroupKey {
    level: u8,
    kind_rank: u8,
    kind: &'static str,
    size_kb: u32,
    associativity: Option<u8>,
    line_size_bytes: u16,
}

fn query_caches() -> Result<Vec<CacheLevelInfo>> {
    let buf = query_logical_info_buffer(RelationCache)?;
    let mut grouped: BTreeMap<CacheGroupKey, u32> = BTreeMap::new();
    let mut offset = 0usize;
    let payload_off = std::mem::offset_of!(SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Anonymous);

    while offset + payload_off <= buf.len() {
        let rel = LOGICAL_PROCESSOR_RELATIONSHIP(i32::from_le_bytes([
            buf[offset],
            buf[offset + 1],
            buf[offset + 2],
            buf[offset + 3],
        ]));
        let entry_size = u32::from_le_bytes([
            buf[offset + 4],
            buf[offset + 5],
            buf[offset + 6],
            buf[offset + 7],
        ]) as usize;
        if entry_size < payload_off || offset + entry_size > buf.len() {
            break;
        }

        if rel == RelationCache && entry_size >= payload_off + size_of::<CACHE_RELATIONSHIP>() {
            let cache = unsafe {
                std::ptr::read_unaligned(
                    buf.as_ptr()
                        .add(offset + payload_off)
                        .cast::<CACHE_RELATIONSHIP>(),
                )
            };
            let level = cache.Level;
            let (kind_rank, kind) = match cache.Type {
                x if x == CacheData => (0u8, "Data"),
                x if x == CacheInstruction => (1u8, "Instruction"),
                x if x == CacheUnified => (2u8, "Unified"),
                _ => (3u8, "Trace"),
            };
            let size_kb = cache.CacheSize / 1024;
            let associativity = if cache.Associativity == 0 || cache.Associativity == 0xFF {
                None
            } else {
                Some(cache.Associativity)
            };
            let line_size_bytes = cache.LineSize;
            if level > 0 && size_kb > 0 {
                *grouped
                    .entry(CacheGroupKey {
                        level,
                        kind_rank,
                        kind,
                        size_kb,
                        associativity,
                        line_size_bytes,
                    })
                    .or_insert(0) += 1;
            }
        }

        offset += entry_size;
    }

    let caches = grouped
        .into_iter()
        .map(|(k, instance_count)| CacheLevelInfo {
            level: k.level,
            kind: k.kind.to_string(),
            instance_count,
            size_kb: k.size_kb,
            total_kb: k.size_kb.saturating_mul(instance_count),
            associativity: k.associativity,
            line_size_bytes: k.line_size_bytes,
        })
        .collect();

    Ok(caches)
}

fn query_power_frequencies(logical_threads: u32) -> (f32, f32, f32) {
    let count = logical_threads.max(1) as usize;
    let mut infos = vec![ProcessorPowerInformation::default(); count];
    let byte_len = (infos.len() * size_of::<ProcessorPowerInformation>()) as u32;

    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(infos.as_mut_ptr().cast::<c_void>()),
            byte_len,
        )
    };
    if status.0 != 0 {
        return (0.0, 0.0, 0.0);
    }

    let max_mhz = infos.iter().map(|i| i.max_mhz).max().unwrap_or(0) as f32;
    let cur_sum: u64 = infos.iter().map(|i| i.current_mhz as u64).sum();
    let cur_avg = if infos.is_empty() {
        0.0
    } else {
        (cur_sum as f32) / (infos.len() as f32)
    };
    // Windows ProcessorPowerInformation.MaxMhz is the nominal base clock in MHz.
    (max_mhz, max_mhz, cur_avg)
}

/// Read retail CPU brand name directly from Windows Registry
/// `HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0\ProcessorNameString`
/// (zero admin privileges, never stalls under VBS/Core Isolation).
pub fn read_registry_cpu_name() -> Option<String> {
    query_registry_cpu0().1
}

/// Read base CPU clock directly from Windows Registry
/// `HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0\~MHz` (sanity-guarded `0 < mhz <= 6500`).
pub fn read_registry_cpu_mhz() -> Option<u32> {
    query_registry_cpu0().0
}

fn query_registry_cpu0() -> (Option<u32>, Option<String>, Option<String>) {
    unsafe {
        let mut hkey_raw = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            Some(0),
            KEY_READ,
            &mut hkey_raw,
        )
        .is_err()
        {
            return (None, None, None);
        }
        let hkey = OwnedRegKey::new(hkey_raw);

        // Read ~MHz (strict sanity guard: 0 < mhz <= 6500)
        let mut mhz_val: u32 = 0;
        let mut mhz_len = size_of::<u32>() as u32;
        let mut val_type = REG_VALUE_TYPE::default();
        let mhz = if RegQueryValueExW(
            hkey.as_raw(),
            w!("~MHz"),
            None,
            Some(&mut val_type),
            Some((&mut mhz_val as *mut u32).cast::<u8>()),
            Some(&mut mhz_len),
        )
        .is_ok()
            && val_type == REG_DWORD
            && mhz_val > 0
            && mhz_val <= 6_500
        {
            Some(mhz_val)
        } else {
            None
        };

        // Read ProcessorNameString (REG_SZ UTF-16)
        let mut name_buf = [0u16; 256];
        let mut name_bytes = (name_buf.len() * size_of::<u16>()) as u32;
        let mut name_type = REG_VALUE_TYPE::default();
        let proc_name = if RegQueryValueExW(
            hkey.as_raw(),
            w!("ProcessorNameString"),
            None,
            Some(&mut name_type),
            Some(name_buf.as_mut_ptr().cast::<u8>()),
            Some(&mut name_bytes),
        )
        .is_ok()
            && name_type == REG_SZ
            && name_bytes >= 2
        {
            let count = (name_bytes as usize / 2).min(name_buf.len());
            let end = name_buf[..count]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(count);
            let s = String::from_utf16_lossy(&name_buf[..end])
                .trim()
                .to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };

        // Read Update Revision (REG_BINARY, usually 8 bytes)
        let mut rev_buf = [0u8; 16];
        let mut rev_len = rev_buf.len() as u32;
        let mut rev_type = REG_VALUE_TYPE::default();
        let microcode = if RegQueryValueExW(
            hkey.as_raw(),
            w!("Update Revision"),
            None,
            Some(&mut rev_type),
            Some(rev_buf.as_mut_ptr()),
            Some(&mut rev_len),
        )
        .is_ok()
            && rev_type == REG_BINARY
            && rev_len >= 4
        {
            let slice = &rev_buf[..(rev_len as usize)];
            if slice.len() >= 8 {
                let lo = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
                let hi = u32::from_le_bytes([slice[4], slice[5], slice[6], slice[7]]);
                let rev = if hi != 0 && lo == 0 {
                    hi
                } else if lo != 0 {
                    lo
                } else {
                    hi
                };
                if rev != 0 {
                    Some(format!("0x{rev:X}"))
                } else {
                    None
                }
            } else {
                let lo = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
                if lo != 0 {
                    Some(format!("0x{lo:X}"))
                } else {
                    None
                }
            }
        } else {
            None
        };

        (mhz, proc_name, microcode)
    }
}
