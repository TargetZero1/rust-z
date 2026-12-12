#![forbid(unsafe_code)]

use hw_model::CpuBenchReference;

#[derive(Debug, Clone, Copy)]
pub struct GpuSpecEntry {
    pub vendor_id: u16,
    pub device_id: u16,
    pub name: &'static str,
    pub codename: &'static str,
    pub architecture: &'static str,
    pub process_nm: &'static str,
    pub shaders: u32,
    pub tmus: u32,
    pub rops: u32,
    pub vram_type: &'static str,
    pub bus_width_bits: u32,
    pub bandwidth_gbps: f32,
    pub tdp_watts: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct CpuFamilySpec {
    pub codename: &'static str,
    pub architecture: &'static str,
    pub process_nm: &'static str,
    pub socket: &'static str,
    pub default_tdp: u32,
}

/// Resolve PCI Vendor ID (16-bit) to clean marketing name.
pub fn pci_vendor_name(vendor_id: u16) -> &'static str {
    match vendor_id {
        0x10DE => "NVIDIA",
        0x1002 => "AMD",
        0x8086 => "Intel",
        0x1414 => "Microsoft",
        0x5143 => "Qualcomm",
        _ => "Unknown",
    }
}

/// Resolve PCI Subsystem Vendor ID (board partner / laptop OEM).
pub fn pci_subvendor_name(subsys_id: u32) -> &'static str {
    let subvendor = (subsys_id & 0xFFFF) as u16;
    match subvendor {
        0x1043 => "ASUS",
        0x1462 => "MSI",
        0x1458 => "Gigabyte",
        0x3842 => "EVGA",
        0x19DA => "ZOTAC",
        0x196E => "PNY",
        0x1569 => "Palit",
        0x10B0 => "Gainward",
        0x1DA2 => "Sapphire",
        0x148C => "PowerColor",
        0x1682 => "XFX",
        0x1849 => "ASRock",
        0x10DE => "NVIDIA Founders",
        0x1002 => "AMD Reference",
        0x8086 => "Intel Reference",
        0x17AA => "Lenovo",
        0x1028 => "Dell",
        0x103C => "HP",
        0x1025 => "Acer",
        0x1558 => "Clevo",
        0x1A58 => "Razer",
        0x144D => "Samsung",
        0x1B0A => "Pegatron",
        _ => "OEM / Partner",
    }
}

/// Decode JEDEC JEP106 16-bit SMBIOS manufacturer IDs (continuation count + bank ID) or clean raw strings.
pub fn decode_jedec_manufacturer(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("unknown")
        || trimmed.eq_ignore_ascii_case("undefined")
    {
        return "Unknown".into();
    }
    let upper = trimmed.to_ascii_uppercase();
    // Handle SMBIOS hex manufacturer IDs like "04CB", "80AD", "80CE", "802C", "0198", "029E", "04CD"
    let hex_clean = upper.trim_start_matches("0X");
    match hex_clean {
        "80AD" | "AD00" | "00AD" => return "SK Hynix".into(),
        "80CE" | "CE00" | "00CE" => return "Samsung".into(),
        "802C" | "2C00" | "002C" => return "Micron".into(),
        "0198" | "9801" => return "Kingston".into(),
        "029E" | "9E02" => return "Corsair".into(),
        "04CD" | "CD04" => return "G.Skill".into(),
        "04CB" | "CB04" => return "ADATA".into(),
        "859B" | "059B" => return "Crucial".into(),
        "04EF" | "EF04" => return "Team Group".into(),
        "0502" | "8502" => return "Patriot".into(),
        "014F" => return "Transcend".into(),
        "02FE" => return "Elpida".into(),
        "030B" => return "Nanya".into(),
        "06F1" => return "Klevv".into(),
        "0710" => return "CXMT".into(),
        _ => {}
    }

    if upper.contains("HYNIX") {
        "SK Hynix".into()
    } else if upper.contains("SAMSUNG") {
        "Samsung".into()
    } else if upper.contains("MICRON") {
        "Micron".into()
    } else if upper.contains("CRUCIAL") {
        "Crucial".into()
    } else if upper.contains("KINGSTON") {
        "Kingston".into()
    } else if upper.contains("CORSAIR") {
        "Corsair".into()
    } else if upper.contains("G.SKILL") || upper.contains("GSKILL") {
        "G.Skill".into()
    } else if upper.contains("ADATA") {
        "ADATA".into()
    } else if upper.contains("TEAM") {
        "Team Group".into()
    } else {
        trimmed.to_string()
    }
}

/// Curated offline GPU database (NVIDIA RTX 50/40/30/20/16/10, AMD RX 9000/7000/6000/iGPUs,
/// Intel Arc Battlemage/Alchemist/Xe) — includes exact expected ROPs for RTX 50 defect detection.
static GPU_DB: &[GpuSpecEntry] = &[
    // NVIDIA Blackwell RTX 50 Series
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2B85,
        name: "NVIDIA GeForce RTX 5090",
        codename: "GB202",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 21_760,
        tmus: 680,
        rops: 176,
        vram_type: "GDDR7",
        bus_width_bits: 512,
        bandwidth_gbps: 1792.0,
        tdp_watts: 575,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2B87,
        name: "NVIDIA GeForce RTX 5090 D",
        codename: "GB202",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 21_760,
        tmus: 680,
        rops: 176,
        vram_type: "GDDR7",
        bus_width_bits: 512,
        bandwidth_gbps: 1792.0,
        tdp_watts: 575,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2C02,
        name: "NVIDIA GeForce RTX 5080",
        codename: "GB203",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 10_752,
        tmus: 336,
        rops: 112,
        vram_type: "GDDR7",
        bus_width_bits: 256,
        bandwidth_gbps: 960.0,
        tdp_watts: 360,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2C05,
        name: "NVIDIA GeForce RTX 5070 Ti",
        codename: "GB203",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 8_960,
        tmus: 280,
        rops: 96,
        vram_type: "GDDR7",
        bus_width_bits: 256,
        bandwidth_gbps: 896.0,
        tdp_watts: 300,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2F04,
        name: "NVIDIA GeForce RTX 5070",
        codename: "GB205",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 6_144,
        tmus: 192,
        rops: 80,
        vram_type: "GDDR7",
        bus_width_bits: 192,
        bandwidth_gbps: 672.0,
        tdp_watts: 250,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2D04,
        name: "NVIDIA GeForce RTX 5060 Ti",
        codename: "GB206",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 4_608,
        tmus: 144,
        rops: 48,
        vram_type: "GDDR7",
        bus_width_bits: 128,
        bandwidth_gbps: 448.0,
        tdp_watts: 180,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2D05,
        name: "NVIDIA GeForce RTX 5060",
        codename: "GB206",
        architecture: "Blackwell",
        process_nm: "4 nm TSMC",
        shaders: 3_840,
        tmus: 120,
        rops: 48,
        vram_type: "GDDR7",
        bus_width_bits: 128,
        bandwidth_gbps: 448.0,
        tdp_watts: 145,
    },
    // NVIDIA Ada Lovelace RTX 40 Series (Desktop + Laptop)
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2684,
        name: "NVIDIA GeForce RTX 4090",
        codename: "AD102",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 16_384,
        tmus: 512,
        rops: 176,
        vram_type: "GDDR6X",
        bus_width_bits: 384,
        bandwidth_gbps: 1008.0,
        tdp_watts: 450,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2702,
        name: "NVIDIA GeForce RTX 4080 SUPER",
        codename: "AD103",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 10_240,
        tmus: 320,
        rops: 112,
        vram_type: "GDDR6X",
        bus_width_bits: 256,
        bandwidth_gbps: 736.3,
        tdp_watts: 320,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2704,
        name: "NVIDIA GeForce RTX 4080",
        codename: "AD103",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 9_728,
        tmus: 304,
        rops: 112,
        vram_type: "GDDR6X",
        bus_width_bits: 256,
        bandwidth_gbps: 716.8,
        tdp_watts: 320,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2705,
        name: "NVIDIA GeForce RTX 4070 Ti SUPER",
        codename: "AD103",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 8_448,
        tmus: 264,
        rops: 96,
        vram_type: "GDDR6X",
        bus_width_bits: 256,
        bandwidth_gbps: 672.3,
        tdp_watts: 285,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2782,
        name: "NVIDIA GeForce RTX 4070 Ti",
        codename: "AD104",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 7_680,
        tmus: 240,
        rops: 80,
        vram_type: "GDDR6X",
        bus_width_bits: 192,
        bandwidth_gbps: 504.2,
        tdp_watts: 285,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2783,
        name: "NVIDIA GeForce RTX 4070 SUPER",
        codename: "AD104",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 7_168,
        tmus: 224,
        rops: 80,
        vram_type: "GDDR6X",
        bus_width_bits: 192,
        bandwidth_gbps: 504.2,
        tdp_watts: 220,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2786,
        name: "NVIDIA GeForce RTX 4070",
        codename: "AD104",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 5_888,
        tmus: 184,
        rops: 64,
        vram_type: "GDDR6X",
        bus_width_bits: 192,
        bandwidth_gbps: 504.2,
        tdp_watts: 200,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2803,
        name: "NVIDIA GeForce RTX 4060 Ti",
        codename: "AD106",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 4_352,
        tmus: 136,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 288.0,
        tdp_watts: 160,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2882,
        name: "NVIDIA GeForce RTX 4060",
        codename: "AD107",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 3_072,
        tmus: 96,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 272.0,
        tdp_watts: 115,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x28E0,
        name: "NVIDIA GeForce RTX 4060 Laptop GPU",
        codename: "AD107",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 3_072,
        tmus: 96,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 256.0,
        tdp_watts: 115,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x28A0,
        name: "NVIDIA GeForce RTX 4060 Laptop GPU",
        codename: "AD107",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 3_072,
        tmus: 96,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 256.0,
        tdp_watts: 115,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x28A1,
        name: "NVIDIA GeForce RTX 4050 Laptop GPU",
        codename: "AD107",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 2_560,
        tmus: 80,
        rops: 32,
        vram_type: "GDDR6",
        bus_width_bits: 96,
        bandwidth_gbps: 192.0,
        tdp_watts: 75,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x28E1,
        name: "NVIDIA GeForce RTX 4050 Laptop GPU",
        codename: "AD107",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 2_560,
        tmus: 80,
        rops: 32,
        vram_type: "GDDR6",
        bus_width_bits: 96,
        bandwidth_gbps: 192.0,
        tdp_watts: 75,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2820,
        name: "NVIDIA GeForce RTX 4070 Laptop GPU",
        codename: "AD106",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 4_608,
        tmus: 144,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 256.0,
        tdp_watts: 115,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x27E0,
        name: "NVIDIA GeForce RTX 4080 Laptop GPU",
        codename: "AD104",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 7_424,
        tmus: 232,
        rops: 80,
        vram_type: "GDDR6",
        bus_width_bits: 192,
        bandwidth_gbps: 432.0,
        tdp_watts: 150,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2757,
        name: "NVIDIA GeForce RTX 4090 Laptop GPU",
        codename: "AD103",
        architecture: "Ada Lovelace",
        process_nm: "4 nm TSMC",
        shaders: 9_728,
        tmus: 304,
        rops: 112,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 576.0,
        tdp_watts: 150,
    },
    // NVIDIA Ampere RTX 30 Series (Desktop + Laptop)
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2204,
        name: "NVIDIA GeForce RTX 3090",
        codename: "GA102",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 10_496,
        tmus: 328,
        rops: 112,
        vram_type: "GDDR6X",
        bus_width_bits: 384,
        bandwidth_gbps: 936.2,
        tdp_watts: 350,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2206,
        name: "NVIDIA GeForce RTX 3080",
        codename: "GA102",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 8_704,
        tmus: 272,
        rops: 96,
        vram_type: "GDDR6X",
        bus_width_bits: 320,
        bandwidth_gbps: 760.3,
        tdp_watts: 320,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2484,
        name: "NVIDIA GeForce RTX 3070",
        codename: "GA104",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 5_888,
        tmus: 184,
        rops: 96,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 448.0,
        tdp_watts: 220,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2489,
        name: "NVIDIA GeForce RTX 3060 Ti",
        codename: "GA104",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 4_864,
        tmus: 152,
        rops: 80,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 448.0,
        tdp_watts: 200,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2504,
        name: "NVIDIA GeForce RTX 3060",
        codename: "GA106",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 3_584,
        tmus: 112,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 192,
        bandwidth_gbps: 360.0,
        tdp_watts: 170,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x2520,
        name: "NVIDIA GeForce RTX 3060 Laptop GPU",
        codename: "GA106",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 3_840,
        tmus: 120,
        rops: 48,
        vram_type: "GDDR6",
        bus_width_bits: 192,
        bandwidth_gbps: 336.0,
        tdp_watts: 115,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x25A2,
        name: "NVIDIA GeForce RTX 3050 Laptop GPU",
        codename: "GA107",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 2_048,
        tmus: 64,
        rops: 32,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 192.0,
        tdp_watts: 75,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x25A0,
        name: "NVIDIA GeForce RTX 3050 Ti Laptop GPU",
        codename: "GA107",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 2_560,
        tmus: 80,
        rops: 32,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 192.0,
        tdp_watts: 80,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x25E2,
        name: "NVIDIA GeForce RTX 3050 6GB Laptop GPU",
        codename: "GA107",
        architecture: "Ampere",
        process_nm: "8 nm Samsung",
        shaders: 2_560,
        tmus: 80,
        rops: 32,
        vram_type: "GDDR6",
        bus_width_bits: 96,
        bandwidth_gbps: 168.0,
        tdp_watts: 75,
    },
    // NVIDIA Legacy Fake-GPU Fingerprints (commonly flashed to claim GTX 1050 Ti / RTX 2060 / 3060)
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x0DC4,
        name: "NVIDIA GeForce GTS 450 (Fermi)",
        codename: "GF106",
        architecture: "Fermi",
        process_nm: "40 nm TSMC",
        shaders: 192,
        tmus: 32,
        rops: 16,
        vram_type: "GDDR5",
        bus_width_bits: 128,
        bandwidth_gbps: 57.7,
        tdp_watts: 106,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x1245,
        name: "NVIDIA GeForce GTS 450 Rev. 2 (Fermi)",
        codename: "GF116",
        architecture: "Fermi",
        process_nm: "40 nm TSMC",
        shaders: 192,
        tmus: 32,
        rops: 16,
        vram_type: "GDDR5",
        bus_width_bits: 128,
        bandwidth_gbps: 57.7,
        tdp_watts: 106,
    },
    GpuSpecEntry {
        vendor_id: 0x10DE,
        device_id: 0x1287,
        name: "NVIDIA GeForce GT 730 (Kepler)",
        codename: "GK208",
        architecture: "Kepler",
        process_nm: "28 nm TSMC",
        shaders: 384,
        tmus: 32,
        rops: 8,
        vram_type: "DDR3",
        bus_width_bits: 64,
        bandwidth_gbps: 14.4,
        tdp_watts: 25,
    },
    // AMD RDNA 4 / RDNA 3 / RDNA 2
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x7550,
        name: "AMD Radeon RX 9070 XT",
        codename: "Navi 48",
        architecture: "RDNA 4",
        process_nm: "4 nm TSMC",
        shaders: 4_096,
        tmus: 256,
        rops: 128,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 640.0,
        tdp_watts: 304,
    },
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x744C,
        name: "AMD Radeon RX 7900 XTX",
        codename: "Navi 31",
        architecture: "RDNA 3",
        process_nm: "5 nm TSMC",
        shaders: 6_144,
        tmus: 384,
        rops: 192,
        vram_type: "GDDR6",
        bus_width_bits: 384,
        bandwidth_gbps: 960.0,
        tdp_watts: 355,
    },
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x747E,
        name: "AMD Radeon RX 7800 XT",
        codename: "Navi 32",
        architecture: "RDNA 3",
        process_nm: "5 nm TSMC",
        shaders: 3_840,
        tmus: 240,
        rops: 96,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 624.1,
        tdp_watts: 263,
    },
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x7480,
        name: "AMD Radeon RX 7600",
        codename: "Navi 33",
        architecture: "RDNA 3",
        process_nm: "6 nm TSMC",
        shaders: 2_048,
        tmus: 128,
        rops: 64,
        vram_type: "GDDR6",
        bus_width_bits: 128,
        bandwidth_gbps: 288.0,
        tdp_watts: 165,
    },
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x15BF,
        name: "AMD Radeon 780M Graphics",
        codename: "Phoenix",
        architecture: "RDNA 3",
        process_nm: "4 nm TSMC",
        shaders: 768,
        tmus: 48,
        rops: 32,
        vram_type: "System DDR5",
        bus_width_bits: 128,
        bandwidth_gbps: 96.0,
        tdp_watts: 35,
    },
    GpuSpecEntry {
        vendor_id: 0x1002,
        device_id: 0x150E,
        name: "AMD Radeon 890M Graphics",
        codename: "Strix Point",
        architecture: "RDNA 3.5",
        process_nm: "4 nm TSMC",
        shaders: 1_024,
        tmus: 64,
        rops: 32,
        vram_type: "System LPDDR5X",
        bus_width_bits: 128,
        bandwidth_gbps: 120.0,
        tdp_watts: 35,
    },
    // Intel Arc Battlemage / Alchemist / Core Ultra Xe
    GpuSpecEntry {
        vendor_id: 0x8086,
        device_id: 0xE20B,
        name: "Intel Arc B580",
        codename: "BMG-G21",
        architecture: "Battlemage",
        process_nm: "5 nm TSMC",
        shaders: 2_560,
        tmus: 160,
        rops: 80,
        vram_type: "GDDR6",
        bus_width_bits: 192,
        bandwidth_gbps: 456.0,
        tdp_watts: 190,
    },
    GpuSpecEntry {
        vendor_id: 0x8086,
        device_id: 0x56A0,
        name: "Intel Arc A770",
        codename: "DG2-512",
        architecture: "Alchemist",
        process_nm: "6 nm TSMC",
        shaders: 4_096,
        tmus: 256,
        rops: 128,
        vram_type: "GDDR6",
        bus_width_bits: 256,
        bandwidth_gbps: 560.0,
        tdp_watts: 225,
    },
    GpuSpecEntry {
        vendor_id: 0x8086,
        device_id: 0x7D55,
        name: "Intel Arc Graphics (Meteor Lake)",
        codename: "MTL-Xe",
        architecture: "Xe-LPG",
        process_nm: "Intel 4",
        shaders: 1_024,
        tmus: 64,
        rops: 32,
        vram_type: "System LPDDR5X",
        bus_width_bits: 128,
        bandwidth_gbps: 118.0,
        tdp_watts: 28,
    },
    GpuSpecEntry {
        vendor_id: 0x8086,
        device_id: 0x64A0,
        name: "Intel Arc 140V Graphics",
        codename: "LNL-Xe2",
        architecture: "Xe2-LPG",
        process_nm: "3 nm TSMC",
        shaders: 1_024,
        tmus: 64,
        rops: 32,
        vram_type: "System LPDDR5X",
        bus_width_bits: 128,
        bandwidth_gbps: 136.0,
        tdp_watts: 30,
    },
];

pub fn lookup_gpu(vendor_id: u16, device_id: u16) -> Option<&'static GpuSpecEntry> {
    GPU_DB
        .iter()
        .find(|g| g.vendor_id == vendor_id && g.device_id == device_id)
}

/// Detect mismatched / flashed fake GPU (e.g., Fermi/Kepler die claiming to be RTX/GTX 1000+).
pub fn detect_fake_gpu(marketing_name: &str, vendor_id: u16, device_id: u16) -> Option<String> {
    let lower = marketing_name.to_ascii_lowercase();
    if let Some(entry) = lookup_gpu(vendor_id, device_id) {
        let is_legacy_die = matches!(entry.architecture, "Fermi" | "Kepler");
        let claims_modern = lower.contains("rtx ")
            || lower.contains("gtx 10")
            || lower.contains("gtx 16")
            || lower.contains("rx 6")
            || lower.contains("rx 7")
            || lower.contains("rx 9");
        if is_legacy_die && claims_modern {
            return Some(format!(
                "PCI ID {vendor_id:04X}:{device_id:04X} resolves to legacy {} ({}), contradicting claimed '{}'",
                entry.name, entry.codename, marketing_name
            ));
        }
    }
    None
}

/// Lookup CPU codename / architecture / process node from vendor + brand + CPUID family/model.
pub fn lookup_cpu_spec(vendor: &str, brand: &str, family: u16, model: u16) -> CpuFamilySpec {
    let b = brand.to_ascii_lowercase();
    if vendor.contains("AMD") || b.contains("ryzen") || b.contains("epyc") {
        if b.contains("9950")
            || b.contains("9900")
            || b.contains("9800")
            || b.contains("9700")
            || b.contains("9600")
        {
            return CpuFamilySpec {
                codename: "Granite Ridge",
                architecture: "Zen 5",
                process_nm: "4 nm TSMC",
                socket: "AM5",
                default_tdp: 120,
            };
        }
        if b.contains("ai 9") || b.contains("ai 7") || b.contains("hx 370") || b.contains("365") {
            return CpuFamilySpec {
                codename: "Strix Point",
                architecture: "Zen 5 / 5c",
                process_nm: "4 nm TSMC",
                socket: "FP8",
                default_tdp: 28,
            };
        }
        if b.contains("8845")
            || b.contains("8945")
            || b.contains("8645")
            || b.contains("7840")
            || b.contains("7940")
        {
            return CpuFamilySpec {
                codename: "Hawk Point / Phoenix",
                architecture: "Zen 4",
                process_nm: "4 nm TSMC",
                socket: "FP7/FP8",
                default_tdp: 45,
            };
        }
        if b.contains("7950")
            || b.contains("7900")
            || b.contains("7800")
            || b.contains("7700")
            || b.contains("7600")
        {
            return CpuFamilySpec {
                codename: "Raphael",
                architecture: "Zen 4",
                process_nm: "5 nm TSMC",
                socket: "AM5",
                default_tdp: 120,
            };
        }
        if b.contains("6800") || b.contains("6900") || b.contains("6600") {
            return CpuFamilySpec {
                codename: "Rembrandt",
                architecture: "Zen 3+",
                process_nm: "6 nm TSMC",
                socket: "FP7",
                default_tdp: 45,
            };
        }
        if b.contains("5950")
            || b.contains("5900")
            || b.contains("5800")
            || b.contains("5700")
            || b.contains("5600")
            || b.contains("5500")
        {
            return CpuFamilySpec {
                codename: "Vermeer / Cezanne",
                architecture: "Zen 3",
                process_nm: "7 nm TSMC",
                socket: "AM4 / FP6",
                default_tdp: 65,
            };
        }
        if family == 26 {
            return CpuFamilySpec {
                codename: "Zen 5",
                architecture: "Zen 5",
                process_nm: "4 nm TSMC",
                socket: "AM5 / FP8",
                default_tdp: 65,
            };
        }
        if family == 25 {
            return CpuFamilySpec {
                codename: "Zen 3/4",
                architecture: "Zen 3/4",
                process_nm: "5–7 nm TSMC",
                socket: "AM4 / AM5",
                default_tdp: 65,
            };
        }
        return CpuFamilySpec {
            codename: "AMD x86_64",
            architecture: "Zen",
            process_nm: "7 nm",
            socket: "AMD",
            default_tdp: 65,
        };
    }

    if vendor.contains("Intel") || b.contains("intel") || b.contains("core") {
        if b.contains("ultra 9 2") || b.contains("ultra 7 2") || b.contains("ultra 5 2") {
            if b.contains("v") {
                return CpuFamilySpec {
                    codename: "Lunar Lake",
                    architecture: "Lion Cove / Skymont",
                    process_nm: "3 nm TSMC",
                    socket: "BGA2833",
                    default_tdp: 17,
                };
            }
            return CpuFamilySpec {
                codename: "Arrow Lake",
                architecture: "Lion Cove / Skymont",
                process_nm: "3 nm TSMC",
                socket: "LGA1851 / BGA",
                default_tdp: 125,
            };
        }
        if b.contains("ultra 9 1") || b.contains("ultra 7 1") || b.contains("ultra 5 1") {
            return CpuFamilySpec {
                codename: "Meteor Lake",
                architecture: "Redwood / Crestmont",
                process_nm: "Intel 4",
                socket: "BGA2049",
                default_tdp: 28,
            };
        }
        if b.contains("14900")
            || b.contains("14700")
            || b.contains("14600")
            || b.contains("14500")
            || b.contains("14400")
        {
            return CpuFamilySpec {
                codename: "Raptor Lake Refresh",
                architecture: "Raptor Cove / Gracemont",
                process_nm: "Intel 7",
                socket: "LGA1700",
                default_tdp: 125,
            };
        }
        if b.contains("13900")
            || b.contains("13700")
            || b.contains("13600")
            || b.contains("13500")
            || b.contains("13400")
            || b.contains("13620")
            || b.contains("13420")
        {
            return CpuFamilySpec {
                codename: "Raptor Lake",
                architecture: "Raptor Cove / Gracemont",
                process_nm: "Intel 7",
                socket: "LGA1700 / BGA",
                default_tdp: 65,
            };
        }
        if b.contains("12900")
            || b.contains("12700")
            || b.contains("12600")
            || b.contains("12500")
            || b.contains("12400")
            || b.contains("12450")
        {
            return CpuFamilySpec {
                codename: "Alder Lake",
                architecture: "Golden Cove / Gracemont",
                process_nm: "Intel 7",
                socket: "LGA1700 / BGA",
                default_tdp: 65,
            };
        }
        if b.contains("11")
            && (b.contains("11800")
                || b.contains("11700")
                || b.contains("11600")
                || b.contains("11400")
                || b.contains("1135"))
        {
            return CpuFamilySpec {
                codename: "Tiger / Rocket Lake",
                architecture: "Willow / Cypress Cove",
                process_nm: "10 nm SuperFin",
                socket: "LGA1200 / BGA",
                default_tdp: 45,
            };
        }
        if family == 6 && matches!(model, 0xB7 | 0xBA | 0xBF) {
            return CpuFamilySpec {
                codename: "Raptor Lake",
                architecture: "Raptor Cove / Gracemont",
                process_nm: "Intel 7",
                socket: "LGA1700 / BGA",
                default_tdp: 65,
            };
        }
        if family == 6 && matches!(model, 0x97 | 0x9A) {
            return CpuFamilySpec {
                codename: "Alder Lake",
                architecture: "Golden Cove / Gracemont",
                process_nm: "Intel 7",
                socket: "LGA1700 / BGA",
                default_tdp: 65,
            };
        }
        if family == 6 && matches!(model, 0xAA | 0xAC) {
            return CpuFamilySpec {
                codename: "Meteor Lake",
                architecture: "Redwood / Crestmont",
                process_nm: "Intel 4",
                socket: "BGA2049",
                default_tdp: 28,
            };
        }
        if family == 6 && matches!(model, 0xC6 | 0xC5 | 0xBD) {
            return CpuFamilySpec {
                codename: "Arrow / Lunar Lake",
                architecture: "Lion Cove / Skymont",
                process_nm: "3 nm TSMC",
                socket: "LGA1851 / BGA",
                default_tdp: 65,
            };
        }
        return CpuFamilySpec {
            codename: "Intel Core",
            architecture: "x86_64",
            process_nm: "10 nm",
            socket: "Intel",
            default_tdp: 45,
        };
    }

    CpuFamilySpec {
        codename: "Unknown",
        architecture: "x86_64",
        process_nm: "Unknown",
        socket: "Unknown",
        default_tdp: 45,
    }
}

/// Curated offline CPU benchmark reference table (normalized to `1000 ST` = Core i5-12400F class).
pub fn cpu_bench_references() -> Vec<CpuBenchReference> {
    vec![
        CpuBenchReference {
            name: "AMD Ryzen 9 9950X".into(),
            cores_label: "16C / 32T".into(),
            single_core: 1460,
            multi_core: 21_400,
        },
        CpuBenchReference {
            name: "Intel Core Ultra 9 285K".into(),
            cores_label: "24C / 24T".into(),
            single_core: 1430,
            multi_core: 20_800,
        },
        CpuBenchReference {
            name: "Intel Core i9-14900K".into(),
            cores_label: "24C / 32T".into(),
            single_core: 1380,
            multi_core: 19_200,
        },
        CpuBenchReference {
            name: "AMD Ryzen 7 9800X3D".into(),
            cores_label: "8C / 16T".into(),
            single_core: 1390,
            multi_core: 11_600,
        },
        CpuBenchReference {
            name: "Intel Core i7-14700K".into(),
            cores_label: "20C / 28T".into(),
            single_core: 1330,
            multi_core: 16_400,
        },
        CpuBenchReference {
            name: "Apple M3 Max".into(),
            cores_label: "16C / 16T".into(),
            single_core: 1360,
            multi_core: 14_800,
        },
        CpuBenchReference {
            name: "AMD Ryzen 7 7800X3D".into(),
            cores_label: "8C / 16T".into(),
            single_core: 1210,
            multi_core: 10_200,
        },
        CpuBenchReference {
            name: "Intel Core Ultra 7 155H".into(),
            cores_label: "16C / 22T".into(),
            single_core: 1090,
            multi_core: 9_800,
        },
        CpuBenchReference {
            name: "AMD Ryzen 7 8845HS".into(),
            cores_label: "8C / 16T".into(),
            single_core: 1140,
            multi_core: 9_600,
        },
        CpuBenchReference {
            name: "Intel Core i5-12400F".into(),
            cores_label: "6C / 12T".into(),
            single_core: 1000,
            multi_core: 6_200,
        },
        CpuBenchReference {
            name: "AMD Ryzen 5 5600X".into(),
            cores_label: "6C / 12T".into(),
            single_core: 940,
            multi_core: 5_800,
        },
        CpuBenchReference {
            name: "Steam Deck APU (Zen 2)".into(),
            cores_label: "4C / 8T".into(),
            single_core: 560,
            multi_core: 2_350,
        },
    ]
}
