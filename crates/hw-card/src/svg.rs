use std::fmt::Write as _;

use hw_model::{
    BuyerVerdict, CpuInfo, DoctorReport, FormFactor, GpuInfo, HealthSeverity, PassportAspect,
    PassportOptions, PassportTheme, SignedPassport, StorageDriveInfo, SystemSnapshot,
};

const FONT_SANS: &str = "'Segoe UI', 'Inter', 'Helvetica Neue', Arial, sans-serif";
const FONT_MONO: &str = "'Cascadia Mono', 'Consolas', 'JetBrains Mono', monospace";

struct Palette {
    bg_outer: &'static str,
    bg_frame: &'static str,
    bg_card: &'static str,
    bg_card_alt: &'static str,
    border: &'static str,
    border_strong: &'static str,
    ink_primary: &'static str,
    ink_secondary: &'static str,
    ink_muted: &'static str,
    accent: &'static str,
    accent_alt: &'static str,
    accent_soft: &'static str,
    good: &'static str,
    good_bg: &'static str,
    warn: &'static str,
    warn_bg: &'static str,
    bad: &'static str,
    bad_bg: &'static str,
    track: &'static str,
    is_cyber: bool,
    is_light: bool,
}

fn theme_palette(theme: PassportTheme) -> Palette {
    match theme {
        PassportTheme::Obsidian => Palette {
            bg_outer: "#090B0E",
            bg_frame: "#0D1016",
            bg_card: "#12161D",
            bg_card_alt: "#171D27",
            border: "#222A36",
            border_strong: "#2F3A4B",
            ink_primary: "#F1F5F9",
            ink_secondary: "#CBD5E1",
            ink_muted: "#7E8FA6",
            accent: "#22D3EE",
            accent_alt: "#10B981",
            accent_soft: "#102833",
            good: "#10B981",
            good_bg: "#0D2922",
            warn: "#F59E0B",
            warn_bg: "#2D210B",
            bad: "#EF4444",
            bad_bg: "#2F1215",
            track: "#1F2937",
            is_cyber: false,
            is_light: false,
        },
        PassportTheme::Cyber => Palette {
            bg_outer: "#06080E",
            bg_frame: "#080C15",
            bg_card: "#0D1321",
            bg_card_alt: "#111A2C",
            border: "#1A2942",
            border_strong: "#244061",
            ink_primary: "#F8FAFC",
            ink_secondary: "#CBD5E1",
            ink_muted: "#7D93B2",
            accent: "#22D3EE",
            accent_alt: "#FF6B2C",
            accent_soft: "#0E2634",
            good: "#10B981",
            good_bg: "#0A2820",
            warn: "#FF6B2C",
            warn_bg: "#2F190E",
            bad: "#FB7185",
            bad_bg: "#311019",
            track: "#162238",
            is_cyber: true,
            is_light: false,
        },
        PassportTheme::LabLight => Palette {
            bg_outer: "#EEF2F6",
            bg_frame: "#FFFFFF",
            bg_card: "#F4F6F8",
            bg_card_alt: "#EBF0F5",
            border: "#DCE3EC",
            border_strong: "#CBD5E1",
            ink_primary: "#0F172A",
            ink_secondary: "#334155",
            ink_muted: "#64748B",
            accent: "#0284C7",
            accent_alt: "#059669",
            accent_soft: "#E0F2FE",
            good: "#059669",
            good_bg: "#DCFCE7",
            warn: "#D97706",
            warn_bg: "#FEF3C7",
            bad: "#DC2626",
            bad_bg: "#FEE2E2",
            track: "#CBD5E1",
            is_cyber: false,
            is_light: true,
        },
        PassportTheme::Receipt => Palette {
            bg_outer: "#E9E4D8",
            bg_frame: "#FAF8F2",
            bg_card: "#F3EFE5",
            bg_card_alt: "#ECE7DA",
            border: "#CFC8B8",
            border_strong: "#8C8575",
            ink_primary: "#1C1917",
            ink_secondary: "#44403C",
            ink_muted: "#78716C",
            accent: "#0F766E",
            accent_alt: "#B45309",
            accent_soft: "#E6F2F0",
            good: "#047857",
            good_bg: "#DCFCE7",
            warn: "#B45309",
            warn_bg: "#FEF3C7",
            bad: "#B91C1C",
            bad_bg: "#FEE2E2",
            track: "#D6D1C4",
            is_cyber: false,
            is_light: true,
        },
    }
}

/// Render a museum-grade Verified PC Passport SVG card for any theme and aspect ratio.
pub fn render_passport_svg(signed: &SignedPassport, opts: &PassportOptions) -> String {
    match opts.theme {
        PassportTheme::Receipt => match opts.aspect {
            PassportAspect::Landscape => render_receipt_landscape(signed, opts),
            PassportAspect::Portrait => render_receipt_portrait(signed, opts),
        },
        _ => {
            let palette = theme_palette(opts.theme);
            match opts.aspect {
                PassportAspect::Landscape => render_instrument_landscape(signed, opts, &palette),
                PassportAspect::Portrait => render_instrument_portrait(signed, opts, &palette),
            }
        }
    }
}

pub(crate) fn aspect_dimensions(aspect: PassportAspect) -> (u32, u32) {
    match aspect {
        PassportAspect::Landscape => (1200, 630),
        PassportAspect::Portrait => (1080, 1350),
    }
}

pub(crate) fn theme_bg_rgb(theme: PassportTheme) -> (u8, u8, u8) {
    match theme {
        PassportTheme::Obsidian => (9, 11, 14),
        PassportTheme::Cyber => (6, 8, 14),
        PassportTheme::LabLight => (238, 242, 246),
        PassportTheme::Receipt => (233, 228, 216),
    }
}

// ---------------------------------------------------------------------------
// Formatting & data extraction helpers
// ---------------------------------------------------------------------------

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn truncate(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

fn fmt_commas(n: u64) -> String {
    let s = n.to_string();
    let len = s.len();
    let mut out = String::with_capacity(len + len / 3);
    for (idx, ch) in s.chars().enumerate() {
        if idx > 0 && (len - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn fmt_capacity(bytes: u64) -> String {
    if bytes == 0 {
        return "Unknown".into();
    }
    let tb = bytes as f64 / 1_000_000_000_000.0;
    if tb >= 0.95 {
        format!("{tb:.1} TB")
    } else {
        let gb = bytes as f64 / 1_000_000_000.0;
        format!("{gb:.0} GB")
    }
}

fn fmt_tbw(writes_gb: Option<f64>) -> String {
    match writes_gb {
        Some(gb) if gb >= 1000.0 => format!("{:.1} TBW", gb / 1000.0),
        Some(gb) => format!("{gb:.0} GB"),
        None => "N/A".into(),
    }
}

fn fmt_ram_gb(total_mb: u64) -> String {
    if total_mb >= 1024 {
        let gb = total_mb as f64 / 1024.0;
        if (gb - gb.round()).abs() < 0.05 {
            format!("{:.0} GB", gb.round())
        } else {
            format!("{gb:.1} GB")
        }
    } else {
        format!("{total_mb} MB")
    }
}

fn fmt_vram(vram_mb: u64) -> String {
    if vram_mb >= 1024 {
        let gb = vram_mb as f64 / 1024.0;
        if (gb - gb.round()).abs() < 0.05 {
            format!("{:.0} GB", gb.round())
        } else {
            format!("{gb:.1} GB")
        }
    } else if vram_mb > 0 {
        format!("{vram_mb} MB")
    } else {
        "Shared".into()
    }
}

fn primary_gpu(snap: &SystemSnapshot) -> Option<&GpuInfo> {
    snap.gpus
        .iter()
        .find(|g| !g.is_integrated)
        .or_else(|| snap.gpus.first())
}

fn primary_drive(snap: &SystemSnapshot) -> Option<&StorageDriveInfo> {
    snap.drives
        .iter()
        .find(|d| d.drive_letters.iter().any(|l| l.eq_ignore_ascii_case("C:")))
        .or_else(|| snap.drives.first())
}

fn l3_cache_label(cpu: &CpuInfo) -> String {
    let l3_kb: u32 = cpu
        .caches
        .iter()
        .filter(|c| c.level == 3)
        .map(|c| c.total_kb)
        .sum();
    if l3_kb >= 1024 {
        format!("{} MB L3", l3_kb / 1024)
    } else if l3_kb > 0 {
        format!("{l3_kb} KB L3")
    } else {
        String::new()
    }
}

fn short_hash(sha256: &str) -> &str {
    let end = sha256.len().min(16);
    &sha256[..end]
}

fn score_color(score: u8, p: &Palette) -> &str {
    if score >= 85 {
        p.good
    } else if score >= 65 {
        p.warn
    } else {
        p.bad
    }
}

fn verdict_meta(verdict: BuyerVerdict, p: &Palette) -> (&'static str, &str, &str) {
    match verdict {
        BuyerVerdict::Buy => ("VERIFIED · BUY", p.good, p.good_bg),
        BuyerVerdict::Negotiate => ("CAUTION · NEGOTIATE", p.warn, p.warn_bg),
        BuyerVerdict::WalkAway => ("ALERT · WALK AWAY", p.bad, p.bad_bg),
    }
}

fn form_factor_label(ff: FormFactor) -> &'static str {
    match ff {
        FormFactor::Desktop => "DESKTOP",
        FormFactor::Laptop => "LAPTOP",
        FormFactor::Workstation => "WORKSTATION",
        FormFactor::Unknown => "PC SYSTEM",
    }
}

fn display_title(signed: &SignedPassport, opts: &PassportOptions) -> String {
    opts.custom_title
        .as_deref()
        .or(signed.payload.custom_title.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| truncate(s, 36).to_uppercase())
        .unwrap_or_else(|| "VERIFIED PC PASSPORT".to_string())
}

fn doctor_checks(snap: &SystemSnapshot, doctor: &DoctorReport) -> Vec<(bool, String)> {
    let mut checks = Vec::with_capacity(4);

    let gpu_ok = primary_gpu(snap).is_none_or(|g| {
        !g.fake_gpu_suspected
            && match (g.rops, g.expected_rops) {
                (Some(actual), Some(expected)) => actual >= expected,
                _ => true,
            }
    });
    checks.push((
        gpu_ok,
        if gpu_ok {
            "Real Silicon Verified".into()
        } else {
            "GPU Silicon Anomaly".into()
        },
    ));

    let ram_ok = snap.memory.xmp_expo_active && snap.memory.active_channels >= 2;
    checks.push((
        ram_ok,
        if ram_ok {
            format!("{} · XMP/EXPO Active", snap.memory.channel_label)
        } else if snap.memory.active_channels < 2 {
            "Single-Channel RAM".into()
        } else {
            "XMP/EXPO Inactive".into()
        },
    ));

    let ssd_ok = primary_drive(snap).is_none_or(|d| {
        d.media_errors.unwrap_or(0) == 0
            && d.health_pct.unwrap_or(100) >= 80
            && d.health_status != HealthSeverity::Critical
    });
    checks.push((
        ssd_ok,
        if ssd_ok {
            "SSD SMART Healthy".into()
        } else {
            "SSD Wear / SMART Alert".into()
        },
    ));

    let sec_ok = !snap.motherboard.mdm_enrolled && snap.motherboard.uefi_boot;
    let has_critical = doctor
        .findings
        .iter()
        .any(|f| f.severity == HealthSeverity::Critical);
    checks.push((
        sec_ok && !has_critical,
        if !sec_ok {
            if snap.motherboard.mdm_enrolled {
                "MDM Lock Detected".into()
            } else {
                "Legacy BIOS Boot".into()
            }
        } else if has_critical {
            "Critical Rig Alert".into()
        } else {
            "UEFI · Zero MDM Lock".into()
        },
    ));

    checks
}

fn gpu_pcie_label(gpu: &GpuInfo) -> String {
    match (gpu.pcie_current_gen, gpu.pcie_current_width) {
        (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
        _ => match (gpu.pcie_max_gen, gpu.pcie_max_width) {
            (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
            _ => gpu.vendor.clone(),
        },
    }
}

fn gpu_rop_label(gpu: &GpuInfo) -> (String, bool) {
    if gpu.fake_gpu_suspected {
        return ("FAKE GPU SUSPECTED".into(), false);
    }
    match (gpu.rops, gpu.expected_rops) {
        (Some(actual), Some(expected)) if actual == expected => {
            (format!("{actual}/{expected} ROPs OK"), true)
        }
        (Some(actual), Some(expected)) => (format!("{actual}/{expected} ROPs MISMATCH"), false),
        (Some(actual), None) => (format!("{actual} ROPs"), true),
        _ => ("Silicon OK".into(), true),
    }
}

fn primary_mem_module_summary(snap: &SystemSnapshot) -> String {
    if let Some(slot) = snap.memory.slots.iter().find(|s| s.populated) {
        let mut parts = Vec::new();
        if !slot.manufacturer.trim().is_empty() {
            parts.push(slot.manufacturer.trim().to_string());
        }
        if !slot.part_number.trim().is_empty() {
            parts.push(slot.part_number.trim().to_string());
        }
        if let Some(mv) = slot.voltage_mv {
            parts.push(format!("{:.2}V", mv as f32 / 1000.0));
        }
        if !parts.is_empty() {
            return parts.join(" · ");
        }
    }
    format!(
        "{}/{} DIMMs populated · {:.0} MHz DRAM",
        snap.memory.populated_slots, snap.memory.total_slots, snap.memory.dram_freq_mhz
    )
}

fn safe_hostname(snap: &SystemSnapshot, hide_serials: bool) -> String {
    if hide_serials || snap.os.hostname.eq_ignore_ascii_case("REDACTED") {
        "PRIVACY SHIELD".to_string()
    } else {
        truncate(&snap.os.hostname, 18)
    }
}

// ---------------------------------------------------------------------------
// Shared SVG vector primitives
// ---------------------------------------------------------------------------

fn write_silicon_logo(s: &mut String, x: f32, y: f32, size: f32, accent: &str, ink: &str) {
    let sc = size / 40.0;
    let _ = write!(
        s,
        r#"<g transform="translate({x:.1},{y:.1}) scale({sc:.3})">"#
    );
    // Pins (top, bottom, left, right)
    for i in 0..4 {
        let off = 9.5 + (i as f32) * 7.0;
        let _ = write!(
            s,
            r##"<line x1="{off:.1}" y1="0" x2="{off:.1}" y2="4.5" stroke="{accent}" stroke-width="1.8" stroke-linecap="round"/>"##
        );
        let _ = write!(
            s,
            r##"<line x1="{off:.1}" y1="35.5" x2="{off:.1}" y2="40" stroke="{accent}" stroke-width="1.8" stroke-linecap="round"/>"##
        );
        let _ = write!(
            s,
            r##"<line x1="0" y1="{off:.1}" x2="4.5" y2="{off:.1}" stroke="{accent}" stroke-width="1.8" stroke-linecap="round"/>"##
        );
        let _ = write!(
            s,
            r##"<line x1="35.5" y1="{off:.1}" x2="40" y2="{off:.1}" stroke="{accent}" stroke-width="1.8" stroke-linecap="round"/>"##
        );
    }
    // Outer package + inner silicon die + geometric Z trace
    let _ = write!(
        s,
        r##"<rect x="5.5" y="5.5" width="29" height="29" rx="5" fill="none" stroke="{accent}" stroke-width="2"/>
<rect x="10.5" y="10.5" width="19" height="19" rx="2.5" fill="{accent}" fill-opacity="0.14" stroke="{ink}" stroke-opacity="0.45" stroke-width="1.1"/>
<path d="M14.5 15.5 H25.5 L14.5 24.5 H25.5" fill="none" stroke="{ink}" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/>
<circle cx="14.5" cy="15.5" r="1.4" fill="{accent}"/>
<circle cx="25.5" cy="24.5" r="1.4" fill="{accent}"/>
</g>"##
    );
}

#[allow(clippy::too_many_arguments)]
fn write_pill(
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: &str,
    fg: &str,
    bg: &str,
    border: &str,
    font_size: f32,
) {
    let cx = x + w / 2.0;
    let cy = y + h / 2.0 + font_size * 0.34;
    let rx = h / 2.0;
    let esc = xml_escape(text);
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" fill="{bg}" stroke="{border}" stroke-width="1"/>
<text x="{cx:.1}" y="{cy:.1}" text-anchor="middle" font-family="{FONT_MONO}" font-size="{font_size:.1}" font-weight="700" letter-spacing="0.6" fill="{fg}">{esc}</text>"##
    );
}

#[allow(clippy::too_many_arguments)]
fn write_check_badge(
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    ok: bool,
    label: &str,
    p: &Palette,
) {
    let (fg, bg) = if ok {
        (p.good, p.good_bg)
    } else {
        (p.warn, p.warn_bg)
    };
    let esc = xml_escape(&truncate(label, 24));
    let cy = y + h / 2.0;
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="6" fill="{bg}" stroke="{fg}" stroke-opacity="0.35" stroke-width="1"/>"##
    );
    let ix = x + 13.0;
    let _ = write!(
        s,
        r##"<circle cx="{ix:.1}" cy="{cy:.1}" r="6.5" fill="{fg}" fill-opacity="0.18"/>"##
    );
    if ok {
        let _ = write!(
            s,
            r##"<path d="M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1}" fill="none" stroke="{fg}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##,
            ix - 3.2,
            cy + 0.1,
            ix - 0.8,
            cy + 2.5,
            ix + 3.6,
            cy - 2.6
        );
    } else {
        let _ = write!(
            s,
            r##"<line x1="{ix:.1}" y1="{:.1}" x2="{ix:.1}" y2="{:.1}" stroke="{fg}" stroke-width="1.8" stroke-linecap="round"/>
<circle cx="{ix:.1}" cy="{:.1}" r="1.0" fill="{fg}"/>"##,
            cy - 3.0,
            cy + 0.8,
            cy + 3.0
        );
    }
    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11.5" font-weight="600" fill="{fg}">{esc}</text>"##,
        x + 25.0,
        cy + 4.0
    );
}

fn write_radial_score_ring(
    s: &mut String,
    cx: f32,
    cy: f32,
    r: f32,
    stroke_w: f32,
    score: u8,
    p: &Palette,
) {
    let clamped = score.min(100) as f32;
    let circ = 2.0 * std::f32::consts::PI * r;
    let dash_filled = circ * (clamped / 100.0);
    let dash_gap = circ - dash_filled;
    let col = score_color(score, p);
    let score_font = r * 0.62;
    let sub_font = r * 0.21;

    let _ = write!(
        s,
        r##"<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="none" stroke="{track}" stroke-width="{stroke_w:.1}"/>
<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="none" stroke="{col}" stroke-width="{stroke_w:.1}" stroke-linecap="round" stroke-dasharray="{dash_filled:.2} {dash_gap:.2}" transform="rotate(-90 {cx:.1} {cy:.1})"/>
<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_MONO}" font-size="{score_font:.1}" font-weight="700" fill="{ink}">{score}</text>
<text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_MONO}" font-size="{sub_font:.1}" font-weight="600" letter-spacing="1.0" fill="{muted}">/ 100</text>"##,
        cy + score_font * 0.24,
        cy + score_font * 0.24 + sub_font + 6.0,
        track = p.track,
        ink = p.ink_primary,
        muted = p.ink_muted,
    );
}

fn write_cyber_oscilloscope(s: &mut String, x: f32, y: f32, w: f32, h: f32, p: &Palette) {
    let mid = y + h / 2.0;
    let _ = write!(
        s,
        r##"<line x1="{x:.1}" y1="{mid:.1}" x2="{:.1}" y2="{mid:.1}" stroke="{}" stroke-opacity="0.22" stroke-width="1" stroke-dasharray="3 3"/>"##,
        x + w,
        p.accent
    );
    let step = w / 16.0;
    let amps: [f32; 17] = [
        0.0, 0.0, 0.25, -0.35, 0.9, -0.85, 0.4, 0.0, -0.2, 0.65, -0.6, 0.25, 0.0, 0.35, -0.2, 0.0,
        0.0,
    ];
    let mut path = String::new();
    for (i, amp) in amps.iter().enumerate() {
        let px = x + step * (i as f32);
        let py = mid - amp * (h * 0.44);
        if i == 0 {
            let _ = write!(&mut path, "M{px:.1} {py:.1}");
        } else {
            let _ = write!(&mut path, " L{px:.1} {py:.1}");
        }
    }
    let _ = write!(
        s,
        r##"<path d="{path}" fill="none" stroke="{}" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>"##,
        p.accent
    );
    let _ = write!(
        s,
        r##"<circle cx="{:.1}" cy="{:.1}" r="2.5" fill="{}"/>"##,
        x + step * 4.0,
        mid - amps[4] * (h * 0.44),
        p.accent_alt
    );
}

fn write_corner_reticles(s: &mut String, x: f32, y: f32, w: f32, h: f32, color: &str) {
    let l = 8.0;
    let x2 = x + w;
    let y2 = y + h;
    let _ = write!(
        s,
        r##"<path d="M{x:.1} {:.1} V{y:.1} H{:.1} M{:.1} {y:.1} H{x2:.1} V{:.1} M{x:.1} {:.1} V{y2:.1} H{:.1} M{:.1} {y2:.1} H{x2:.1} V{:.1}" fill="none" stroke="{color}" stroke-width="1.3" stroke-opacity="0.7"/>"##,
        y + l,
        x + l,
        x2 - l,
        y + l,
        y2 - l,
        x + l,
        x2 - l,
        y2 - l
    );
}

fn write_subscore_bar(s: &mut String, x: f32, y: f32, w: f32, label: &str, score: u8, p: &Palette) {
    let col = score_color(score, p);
    let bar_x = x + 84.0;
    let bar_w = (w - 122.0).max(40.0);
    let fill_w = bar_w * (score.min(100) as f32 / 100.0);
    let _ = write!(
        s,
        r##"<text x="{x:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="600" fill="{muted}">{label}</text>
<rect x="{bar_x:.1}" y="{y:.1}" width="{bar_w:.1}" height="7" rx="3.5" fill="{track}"/>
<rect x="{bar_x:.1}" y="{y:.1}" width="{fill_w:.1}" height="7" rx="3.5" fill="{col}"/>
<text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{FONT_MONO}" font-size="11" font-weight="700" fill="{ink}">{score}</text>"##,
        y + 7.5,
        x + w,
        y + 7.5,
        muted = p.ink_muted,
        track = p.track,
        ink = p.ink_primary,
    );
}

fn write_barcode_from_hash(
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sha256: &str,
    color: &str,
) {
    let bars = 48usize;
    let slot_w = w / (bars as f32);
    let bytes = sha256.as_bytes();
    for i in 0..bars {
        let b = bytes.get(i % bytes.len().max(1)).copied().unwrap_or(b'a');
        let nibble = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => 10 + (b - b'a'),
            b'A'..=b'F' => 10 + (b - b'A'),
            _ => 5,
        };
        if (nibble + (i as u8)).is_multiple_of(3) && !i.is_multiple_of(4) {
            continue;
        }
        let bw = if nibble % 2 == 0 {
            slot_w * 0.62
        } else {
            slot_w * 0.34
        };
        let bx = x + (i as f32) * slot_w;
        let _ = write!(
            s,
            r##"<rect x="{bx:.2}" y="{y:.1}" width="{bw:.2}" height="{h:.1}" fill="{color}" fill-opacity="0.78"/>"##
        );
    }
}

// ---------------------------------------------------------------------------
// 1. Instrument Layout — Landscape 1200 x 630 (Obsidian / Cyber / LabLight)
// ---------------------------------------------------------------------------

fn render_instrument_landscape(
    signed: &SignedPassport,
    opts: &PassportOptions,
    p: &Palette,
) -> String {
    let snap = &signed.payload.snapshot;
    let doctor = &signed.payload.doctor;
    let mut s = String::with_capacity(18_000);

    let _ = write!(
        s,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
<defs>
  <linearGradient id="accentGrad" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0%" stop-color="{accent}"/>
    <stop offset="100%" stop-color="{accent_alt}"/>
  </linearGradient>
  <radialGradient id="topGlow" cx="50%" cy="0%" r="70%">
    <stop offset="0%" stop-color="{accent}" stop-opacity="{glow_op}"/>
    <stop offset="100%" stop-color="{accent}" stop-opacity="0"/>
  </radialGradient>
  <pattern id="cyberGrid" width="24" height="24" patternUnits="userSpaceOnUse">
    <path d="M24 0 L0 0 0 24" fill="none" stroke="{accent}" stroke-opacity="0.06" stroke-width="1"/>
  </pattern>
</defs>
<rect width="1200" height="630" fill="{bg_outer}"/>
<rect x="14" y="14" width="1172" height="602" rx="16" fill="{bg_frame}" stroke="{border_strong}" stroke-width="1"/>
<rect x="14" y="14" width="1172" height="220" rx="16" fill="url(#topGlow)"/>"##,
        accent = p.accent,
        accent_alt = p.accent_alt,
        glow_op = if p.is_light { "0.06" } else { "0.13" },
        bg_outer = p.bg_outer,
        bg_frame = p.bg_frame,
        border_strong = p.border_strong,
    );

    if p.is_cyber {
        let _ = write!(
            s,
            r##"<rect x="15" y="15" width="1170" height="600" rx="15" fill="url(#cyberGrid)"/>"##
        );
    }

    // Top accent hairline bar
    let _ = write!(
        s,
        r##"<rect x="34" y="14" width="220" height="2.5" rx="1.2" fill="url(#accentGrad)"/>"##
    );

    // Header
    write_silicon_logo(&mut s, 34.0, 34.0, 42.0, p.accent, p.ink_primary);
    let title = xml_escape(&display_title(signed, opts));
    let _ = write!(
        s,
        r##"<text x="88" y="55" font-family="{FONT_SANS}" font-size="22" font-weight="800" letter-spacing="1.4" fill="{ink}">RUST-Z</text>
<text x="182" y="54" font-family="{FONT_MONO}" font-size="11" font-weight="600" letter-spacing="1.2" fill="{accent}">v{ver}</text>
<text x="88" y="75" font-family="{FONT_MONO}" font-size="10.5" font-weight="600" letter-spacing="1.8" fill="{muted}">{title}</text>"##,
        ink = p.ink_primary,
        accent = p.accent,
        ver = xml_escape(&signed.payload.app_version),
        muted = p.ink_muted,
    );

    if p.is_cyber {
        write_cyber_oscilloscope(&mut s, 455.0, 36.0, 260.0, 38.0, p);
    } else {
        let ff = form_factor_label(snap.form_factor);
        let host = safe_hostname(snap, opts.hide_serials);
        write_pill(
            &mut s,
            470.0,
            42.0,
            106.0,
            24.0,
            ff,
            p.ink_secondary,
            p.bg_card,
            p.border,
            10.0,
        );
        write_pill(
            &mut s,
            584.0,
            42.0,
            154.0,
            24.0,
            &host,
            p.accent,
            p.accent_soft,
            p.border,
            10.0,
        );
    }

    let (v_label, v_fg, v_bg) = verdict_meta(doctor.verdict, p);
    write_pill(
        &mut s, 772.0, 40.0, 212.0, 28.0, v_label, v_fg, v_bg, v_fg, 11.0,
    );
    let checks_label = format!("{}/{} CHECKS", doctor.passed_checks, doctor.total_checks);
    write_pill(
        &mut s,
        994.0,
        40.0,
        172.0,
        28.0,
        &checks_label,
        p.ink_primary,
        p.bg_card_alt,
        p.border_strong,
        11.0,
    );

    // Header divider
    let _ = write!(
        s,
        r##"<line x1="32" y1="92" x2="1168" y2="92" stroke="{border}" stroke-width="1"/>"##,
        border = p.border
    );

    // LEFT COLUMN: Health Ring Card (x=32, y=104, w=282, h=226)
    let _ = write!(
        s,
        r##"<rect x="32" y="104" width="282" height="226" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="50" y="126" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">RIG HEALTH SCORE</text>"##,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );
    if p.is_cyber {
        write_corner_reticles(&mut s, 32.0, 104.0, 282.0, 226.0, p.accent);
    }
    write_radial_score_ring(&mut s, 173.0, 204.0, 56.0, 9.5, doctor.health.overall, p);
    let sub_strip = format!(
        "STO {}  ·  MEM {}  ·  THM {}  ·  SEC {}",
        doctor.health.storage,
        doctor.health.memory_pcie,
        doctor.health.thermals,
        doctor.health.security_firmware
    );
    let _ = write!(
        s,
        r##"<text x="173" y="302" text-anchor="middle" font-family="{FONT_MONO}" font-size="9.5" font-weight="600" fill="{sec}">{sub_strip}</text>
<text x="173" y="318" text-anchor="middle" font-family="{FONT_SANS}" font-size="10.5" fill="{muted}">{summary}</text>"##,
        sec = p.ink_secondary,
        muted = p.ink_muted,
        summary = xml_escape(&truncate(&doctor.verdict_summary, 38)),
    );

    // LEFT COLUMN: Battery OR Desktop AC Card (x=32, y=342, w=282, h=124)
    render_battery_card(&mut s, snap, p, 32.0, 342.0, 282.0, 124.0);

    // RIGHT GRID: 2x2 Hardware Spec Cards
    // 1. CPU (x=328, y=104, w=413, h=110)
    render_cpu_card(&mut s, snap, p, 328.0, 104.0, 413.0, 110.0);
    // 2. GPU (x=755, y=104, w=413, h=110)
    render_gpu_card(&mut s, snap, p, 755.0, 104.0, 413.0, 110.0);
    // 3. RAM (x=328, y=226, w=413, h=110)
    render_ram_card(&mut s, snap, p, 328.0, 226.0, 413.0, 110.0);
    // 4. Motherboard / BIOS / OS (x=755, y=226, w=413, h=110)
    render_board_card(&mut s, snap, p, 755.0, 226.0, 413.0, 110.0);

    // 5. SSD SMART Proof Block (x=328, y=348, w=840, h=118)
    render_ssd_card(&mut s, snap, p, 328.0, 348.0, 840.0, 118.0);

    // BOTTOM STRIP (y=478..564, h=86)
    // Left: Benchmarks OR Sub-Score Breakdown (x=32, y=478, w=562, h=86)
    render_bench_or_subscores(&mut s, signed, p, 32.0, 478.0, 562.0, 86.0);
    // Right: Rig Doctor Verified Checkmarks (x=608, y=478, w=560, h=86)
    render_doctor_checks_strip(&mut s, snap, doctor, p, 608.0, 478.0, 560.0, 86.0);

    // TAMPER-CHECK FOOTER (y=576..608)
    render_footer(&mut s, signed, p, 32.0, 576.0, 1136.0);

    s.push_str("</svg>");
    s
}

// ---------------------------------------------------------------------------
// 2. Instrument Layout — Portrait 1080 x 1350 (Obsidian / Cyber / LabLight)
// ---------------------------------------------------------------------------

fn render_instrument_portrait(
    signed: &SignedPassport,
    opts: &PassportOptions,
    p: &Palette,
) -> String {
    let snap = &signed.payload.snapshot;
    let doctor = &signed.payload.doctor;
    let mut s = String::with_capacity(20_000);

    let _ = write!(
        s,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1350" viewBox="0 0 1080 1350">
<defs>
  <linearGradient id="accentGrad" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0%" stop-color="{accent}"/>
    <stop offset="100%" stop-color="{accent_alt}"/>
  </linearGradient>
  <radialGradient id="topGlow" cx="50%" cy="0%" r="65%">
    <stop offset="0%" stop-color="{accent}" stop-opacity="{glow_op}"/>
    <stop offset="100%" stop-color="{accent}" stop-opacity="0"/>
  </radialGradient>
  <pattern id="cyberGrid" width="24" height="24" patternUnits="userSpaceOnUse">
    <path d="M24 0 L0 0 0 24" fill="none" stroke="{accent}" stroke-opacity="0.06" stroke-width="1"/>
  </pattern>
</defs>
<rect width="1080" height="1350" fill="{bg_outer}"/>
<rect x="18" y="18" width="1044" height="1314" rx="20" fill="{bg_frame}" stroke="{border_strong}" stroke-width="1"/>
<rect x="18" y="18" width="1044" height="300" rx="20" fill="url(#topGlow)"/>"##,
        accent = p.accent,
        accent_alt = p.accent_alt,
        glow_op = if p.is_light { "0.06" } else { "0.14" },
        bg_outer = p.bg_outer,
        bg_frame = p.bg_frame,
        border_strong = p.border_strong,
    );

    if p.is_cyber {
        let _ = write!(
            s,
            r##"<rect x="19" y="19" width="1042" height="1312" rx="19" fill="url(#cyberGrid)"/>"##
        );
    }

    let _ = write!(
        s,
        r##"<rect x="40" y="18" width="240" height="3" rx="1.5" fill="url(#accentGrad)"/>"##
    );

    // Header (y=40..124)
    write_silicon_logo(&mut s, 40.0, 44.0, 48.0, p.accent, p.ink_primary);
    let title = xml_escape(&display_title(signed, opts));
    let _ = write!(
        s,
        r##"<text x="102" y="69" font-family="{FONT_SANS}" font-size="26" font-weight="800" letter-spacing="1.6" fill="{ink}">RUST-Z</text>
<text x="215" y="68" font-family="{FONT_MONO}" font-size="12" font-weight="600" fill="{accent}">v{ver}</text>
<text x="102" y="92" font-family="{FONT_MONO}" font-size="11.5" font-weight="600" letter-spacing="2.0" fill="{muted}">{title}</text>"##,
        ink = p.ink_primary,
        accent = p.accent,
        ver = xml_escape(&signed.payload.app_version),
        muted = p.ink_muted,
    );

    let (v_label, v_fg, v_bg) = verdict_meta(doctor.verdict, p);
    write_pill(
        &mut s, 796.0, 46.0, 244.0, 30.0, v_label, v_fg, v_bg, v_fg, 12.0,
    );
    let ff_host = format!(
        "{} · {}",
        form_factor_label(snap.form_factor),
        safe_hostname(snap, opts.hide_serials)
    );
    let _ = write!(
        s,
        r##"<text x="1040" y="96" text-anchor="end" font-family="{FONT_MONO}" font-size="11" fill="{muted}">{}</text>"##,
        xml_escape(&ff_host),
        muted = p.ink_muted,
    );

    if p.is_cyber {
        write_cyber_oscilloscope(&mut s, 40.0, 106.0, 1000.0, 26.0, p);
    } else {
        let _ = write!(
            s,
            r##"<line x1="40" y1="118" x2="1040" y2="118" stroke="{border}" stroke-width="1"/>"##,
            border = p.border
        );
    }

    // HERO ROW: Health Score + Sub-Scores (left) & Battery / Power (right) (y=138..372, h=234)
    let _ = write!(
        s,
        r##"<rect x="40" y="138" width="540" height="234" rx="14" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="60" y="164" font-family="{FONT_MONO}" font-size="11" font-weight="700" letter-spacing="1.4" fill="{muted}">RIG HEALTH &amp; SUB-SCORES</text>"##,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );
    if p.is_cyber {
        write_corner_reticles(&mut s, 40.0, 138.0, 540.0, 234.0, p.accent);
    }
    write_radial_score_ring(&mut s, 146.0, 262.0, 64.0, 10.5, doctor.health.overall, p);
    write_subscore_bar(
        &mut s,
        246.0,
        196.0,
        314.0,
        "STORAGE",
        doctor.health.storage,
        p,
    );
    write_subscore_bar(
        &mut s,
        246.0,
        224.0,
        314.0,
        "MEM / PCIE",
        doctor.health.memory_pcie,
        p,
    );
    write_subscore_bar(
        &mut s,
        246.0,
        252.0,
        314.0,
        "THERMALS",
        doctor.health.thermals,
        p,
    );
    write_subscore_bar(
        &mut s,
        246.0,
        280.0,
        314.0,
        "BATTERY",
        doctor.health.battery,
        p,
    );
    write_subscore_bar(
        &mut s,
        246.0,
        308.0,
        314.0,
        "FIRMWARE",
        doctor.health.security_firmware,
        p,
    );
    let _ = write!(
        s,
        r##"<text x="246" y="352" font-family="{FONT_SANS}" font-size="11.5" fill="{sec}">{}</text>"##,
        xml_escape(&truncate(&doctor.verdict_summary, 44)),
        sec = p.ink_secondary,
    );

    render_battery_card_portrait(&mut s, snap, p, 596.0, 138.0, 444.0, 234.0);

    // HARDWARE SPEC STACK (4 wide cards: y=390..850)
    render_cpu_card(&mut s, snap, p, 40.0, 390.0, 1000.0, 106.0);
    render_gpu_card(&mut s, snap, p, 40.0, 510.0, 1000.0, 106.0);
    render_ram_card(&mut s, snap, p, 40.0, 630.0, 1000.0, 106.0);
    render_board_card(&mut s, snap, p, 40.0, 750.0, 1000.0, 106.0);

    // SSD SMART PROOF BLOCK (y=872..1016, h=144)
    render_ssd_card(&mut s, snap, p, 40.0, 872.0, 1000.0, 144.0);

    // BENCHMARKS STRIP (y=1032..1142, h=110)
    render_bench_or_subscores(&mut s, signed, p, 40.0, 1032.0, 1000.0, 110.0);

    // RIG DOCTOR VERIFIED CHECKS (y=1158..1262, h=104)
    render_doctor_checks_strip(&mut s, snap, doctor, p, 40.0, 1158.0, 1000.0, 104.0);

    // FOOTER (y=1278..1314)
    render_footer(&mut s, signed, p, 40.0, 1278.0, 1000.0);

    s.push_str("</svg>");
    s
}

// ---------------------------------------------------------------------------
// Reusable Instrument Section Cards
// ---------------------------------------------------------------------------

fn render_cpu_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let cpu = &snap.cpu;
    let max_title = if w > 600.0 { 64 } else { 36 };
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">PROCESSOR</text>"##,
        x + 16.0,
        y + 22.0,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );
    if p.is_cyber {
        write_corner_reticles(s, x, y, w, h, p.accent);
    }

    let badge = if !cpu.socket.is_empty() && !cpu.process_nm.is_empty() {
        format!("{} · {}", cpu.socket, cpu.process_nm)
    } else if !cpu.socket.is_empty() {
        cpu.socket.clone()
    } else {
        cpu.architecture.clone()
    };
    let bw = (badge.len() as f32 * 6.8 + 20.0).clamp(84.0, 180.0);
    write_pill(
        s,
        x + w - bw - 14.0,
        y + 10.0,
        bw,
        20.0,
        &truncate(&badge, 24),
        p.accent,
        p.accent_soft,
        p.border,
        9.5,
    );

    if cpu.has_vcache {
        write_pill(
            s,
            x + w - bw - 114.0,
            y + 10.0,
            92.0,
            20.0,
            "3D V-CACHE",
            p.good,
            p.good_bg,
            p.good,
            9.2,
        );
    }

    let brand = xml_escape(&truncate(&cpu.brand, max_title));
    let l3 = l3_cache_label(cpu);
    let cores_line = if l3.is_empty() {
        format!(
            "{}C / {}T · {:.2} / {:.2} GHz",
            cpu.physical_cores,
            cpu.logical_threads,
            cpu.base_clock_mhz / 1000.0,
            cpu.boost_clock_mhz / 1000.0
        )
    } else {
        format!(
            "{}C / {}T · {:.2} / {:.2} GHz · {l3}",
            cpu.physical_cores,
            cpu.logical_threads,
            cpu.base_clock_mhz / 1000.0,
            cpu.boost_clock_mhz / 1000.0
        )
    };

    let mut foot_parts = Vec::new();
    if !cpu.codename.is_empty() {
        foot_parts.push(format!("{} ({})", cpu.codename, cpu.architecture));
    }
    if let Some(tdp) = cpu.tdp_watts {
        foot_parts.push(format!("{tdp}W TDP"));
    }
    if let Some(temp) = cpu.temp_c {
        foot_parts.push(format!("{temp:.0}°C"));
    }
    let foot = xml_escape(&truncate(&foot_parts.join(" · "), max_title + 8));

    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15.5" font-weight="700" fill="{ink}">{brand}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11.5" font-weight="600" fill="{sec}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11" fill="{muted}">{foot}</text>"##,
        x + 16.0,
        y + 49.0,
        x + 16.0,
        y + 72.0,
        xml_escape(&truncate(&cores_line, max_title + 10)),
        x + 16.0,
        y + 93.0,
        ink = p.ink_primary,
        sec = p.ink_secondary,
        muted = p.ink_muted,
    );
}

fn render_gpu_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let max_title = if w > 600.0 { 64 } else { 36 };
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">GRAPHICS</text>"##,
        x + 16.0,
        y + 22.0,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );
    if p.is_cyber {
        write_corner_reticles(s, x, y, w, h, p.accent);
    }

    let Some(gpu) = primary_gpu(snap) else {
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15" font-weight="700" fill="{muted}">No GPU telemetry available</text>"##,
            x + 16.0,
            y + 58.0,
            muted = p.ink_muted
        );
        return;
    };

    let pcie = gpu_pcie_label(gpu);
    let bw = (pcie.len() as f32 * 6.8 + 20.0).clamp(84.0, 148.0);
    write_pill(
        s,
        x + w - bw - 14.0,
        y + 10.0,
        bw,
        20.0,
        &pcie,
        p.accent,
        p.accent_soft,
        p.border,
        9.5,
    );

    let (rop_txt, rop_ok) = gpu_rop_label(gpu);
    let rw = (rop_txt.len() as f32 * 6.4 + 18.0).clamp(88.0, 165.0);
    let (rfg, rbg) = if rop_ok {
        (p.good, p.good_bg)
    } else {
        (p.bad, p.bad_bg)
    };
    write_pill(
        s,
        x + w - bw - rw - 22.0,
        y + 10.0,
        rw,
        20.0,
        &rop_txt,
        rfg,
        rbg,
        rfg,
        9.2,
    );

    let name = xml_escape(&truncate(&gpu.name, max_title));
    let vram_line = format!(
        "{} {} · {} ({})",
        fmt_vram(gpu.vram_total_mb),
        gpu.vram_type,
        gpu.codename,
        gpu.architecture
    );
    let mut foot_parts = vec![format!("Driver {}", gpu.driver_version)];
    if gpu.rebar_enabled == Some(true) {
        foot_parts.push("ReBAR ON".into());
    }
    if let Some(temp) = gpu.temp_c {
        foot_parts.push(format!("{temp:.0}°C"));
    }
    if let Some(bus) = gpu.bus_width_bits {
        foot_parts.push(format!("{bus}-bit"));
    }
    let foot = xml_escape(&truncate(&foot_parts.join(" · "), max_title + 8));

    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15.5" font-weight="700" fill="{ink}">{name}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11.5" font-weight="600" fill="{sec}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11" fill="{muted}">{foot}</text>"##,
        x + 16.0,
        y + 49.0,
        x + 16.0,
        y + 72.0,
        xml_escape(&truncate(&vram_line, max_title + 10)),
        x + 16.0,
        y + 93.0,
        ink = p.ink_primary,
        sec = p.ink_secondary,
        muted = p.ink_muted,
    );
}

fn render_ram_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let mem = &snap.memory;
    let max_title = if w > 600.0 { 64 } else { 36 };
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">MEMORY</text>"##,
        x + 16.0,
        y + 22.0,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );

    let (xmp_txt, xmp_fg, xmp_bg) = if mem.xmp_expo_active {
        ("XMP/EXPO ON", p.good, p.good_bg)
    } else {
        ("JEDEC BASE", p.warn, p.warn_bg)
    };
    write_pill(
        s,
        x + w - 118.0,
        y + 10.0,
        104.0,
        20.0,
        xmp_txt,
        xmp_fg,
        xmp_bg,
        xmp_fg,
        9.5,
    );

    let headline = format!(
        "{} {} · {} MT/s",
        fmt_ram_gb(mem.total_mb),
        mem.mem_type,
        mem.configured_mts
    );
    let topo = format!(
        "{} · {}/{} Slots · Rated {} MT/s",
        mem.channel_label, mem.populated_slots, mem.total_slots, mem.rated_max_mts
    );
    let mod_line = primary_mem_module_summary(snap);

    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15.5" font-weight="700" fill="{ink}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11.5" font-weight="600" fill="{sec}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11" fill="{muted}">{}</text>"##,
        x + 16.0,
        y + 49.0,
        xml_escape(&truncate(&headline, max_title)),
        x + 16.0,
        y + 72.0,
        xml_escape(&truncate(&topo, max_title + 10)),
        x + 16.0,
        y + 93.0,
        xml_escape(&truncate(&mod_line, max_title + 10)),
        ink = p.ink_primary,
        sec = p.ink_secondary,
        muted = p.ink_muted,
    );
}

fn render_board_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let mb = &snap.motherboard;
    let max_title = if w > 600.0 { 64 } else { 36 };
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">MOTHERBOARD &amp; BIOS</text>"##,
        x + 16.0,
        y + 22.0,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );

    let boot_pill = match (mb.uefi_boot, mb.secure_boot) {
        (true, Some(true)) => ("UEFI · SECURE", p.good, p.good_bg),
        (true, _) => ("UEFI BOOT", p.accent, p.accent_soft),
        (false, _) => ("LEGACY BIOS", p.warn, p.warn_bg),
    };
    write_pill(
        s,
        x + w - 122.0,
        y + 10.0,
        108.0,
        20.0,
        boot_pill.0,
        boot_pill.1,
        boot_pill.2,
        boot_pill.1,
        9.2,
    );

    let board_name = if mb.model.trim().is_empty() {
        format!("{} {}", mb.system_manufacturer, mb.system_product)
    } else {
        mb.model.clone()
    };
    let bios_line = format!(
        "BIOS {} ({}) · {}",
        mb.bios_version,
        mb.bios_date,
        truncate(&mb.manufacturer, 20)
    );
    let tpm = if mb.tpm_present == Some(true) {
        "TPM 2.0"
    } else {
        "No TPM"
    };
    let mdm = if mb.mdm_enrolled {
        "MDM ENROLLED"
    } else {
        "Zero MDM"
    };
    let os_line = format!(
        "{} {} ({}) · {} · {}",
        snap.os.name, snap.os.version, snap.os.build, tpm, mdm
    );

    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15.5" font-weight="700" fill="{ink}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11.5" font-weight="600" fill="{sec}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11" fill="{muted}">{}</text>"##,
        x + 16.0,
        y + 49.0,
        xml_escape(&truncate(&board_name, max_title)),
        x + 16.0,
        y + 72.0,
        xml_escape(&truncate(&bios_line, max_title + 10)),
        x + 16.0,
        y + 93.0,
        xml_escape(&truncate(&os_line, max_title + 10)),
        ink = p.ink_primary,
        sec = p.ink_secondary,
        muted = p.ink_muted,
    );
}

fn render_ssd_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">STORAGE &amp; SMART PROOF</text>"##,
        x + 16.0,
        y + 22.0,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
    );
    if p.is_cyber {
        write_corner_reticles(s, x, y, w, h, p.accent_alt);
    }

    let Some(drive) = primary_drive(snap) else {
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="14" fill="{muted}">No storage drives reported</text>"##,
            x + 16.0,
            y + 62.0,
            muted = p.ink_muted
        );
        return;
    };

    let errors = drive.media_errors.unwrap_or(0);
    let (err_txt, err_fg, err_bg) = if errors == 0 {
        ("0 MEDIA ERRORS".to_string(), p.good, p.good_bg)
    } else {
        (format!("{errors} MEDIA ERRORS"), p.bad, p.bad_bg)
    };
    write_pill(
        s,
        x + w - 134.0,
        y + 10.0,
        120.0,
        20.0,
        &err_txt,
        err_fg,
        err_bg,
        err_fg,
        9.2,
    );

    let iface_tag = format!(
        "{} · {}",
        drive.interface,
        fmt_capacity(drive.capacity_bytes)
    );
    let iw = (iface_tag.len() as f32 * 6.8 + 20.0).clamp(90.0, 160.0);
    write_pill(
        s,
        x + w - 142.0 - iw,
        y + 10.0,
        iw,
        20.0,
        &iface_tag,
        p.accent,
        p.accent_soft,
        p.border,
        9.2,
    );

    let extra_drives = if snap.drives.len() > 1 {
        format!("  (+{} more)", snap.drives.len() - 1)
    } else {
        String::new()
    };
    let model_line = format!(
        "{}  ·  FW {}{}",
        truncate(&drive.model, 42),
        truncate(&drive.firmware, 14),
        extra_drives
    );
    let _ = write!(
        s,
        r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="15" font-weight="700" fill="{ink}">{}</text>"##,
        x + 16.0,
        y + 47.0,
        xml_escape(&model_line),
        ink = p.ink_primary,
    );

    // 5 crisp metric boxes along the bottom of the SSD card
    let health_pct = drive.health_pct.unwrap_or(100);
    let health_str = drive
        .health_pct
        .map(|v| format!("{v}%"))
        .unwrap_or_else(|| "N/A".into());
    let poh_str = drive
        .power_on_hours
        .map(|h| format!("{} hrs", fmt_commas(h)))
        .unwrap_or_else(|| "N/A".into());
    let tbw_str = fmt_tbw(drive.total_writes_gb);
    let temp_str = drive
        .temp_c
        .map(|t| format!("{t:.0}°C"))
        .unwrap_or_else(|| "N/A".into());
    let spare_str = match (drive.available_spare_pct, drive.power_cycles) {
        (Some(sp), Some(cyc)) => format!("{sp}% · {} cyc", fmt_commas(cyc)),
        (Some(sp), None) => format!("{sp}% Spare"),
        (None, Some(cyc)) => format!("{} Cycles", fmt_commas(cyc)),
        (None, None) => "N/A".into(),
    };

    let cols: [(&str, String, &str); 5] = [
        ("HEALTH", health_str, score_color(health_pct, p)),
        ("POWER-ON HOURS", poh_str, p.ink_primary),
        ("TOTAL WRITES", tbw_str, p.ink_primary),
        ("TEMPERATURE", temp_str, p.ink_primary),
        ("SPARE / CYCLES", spare_str, p.ink_secondary),
    ];

    let inner_w = w - 32.0;
    let gap = 10.0;
    let box_w = (inner_w - gap * 4.0) / 5.0;
    let box_y = y + 58.0;
    let box_h = (h - 68.0).clamp(44.0, 74.0);

    for (i, (lbl, val, val_col)) in cols.iter().enumerate() {
        let bx = x + 16.0 + (i as f32) * (box_w + gap);
        let _ = write!(
            s,
            r##"<rect x="{bx:.1}" y="{box_y:.1}" width="{box_w:.1}" height="{box_h:.1}" rx="8" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="9.2" font-weight="600" letter-spacing="0.8" fill="{muted}">{lbl}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="14" font-weight="700" fill="{val_col}">{}</text>"##,
            bx + 10.0,
            box_y + 17.0,
            bx + 10.0,
            box_y + 38.0,
            xml_escape(val),
            alt = p.bg_card_alt,
            border = p.border,
            muted = p.ink_muted,
        );
        if i == 0 && box_h >= 56.0 {
            let bar_w = box_w - 20.0;
            let fill_w = bar_w * (health_pct.min(100) as f32 / 100.0);
            let _ = write!(
                s,
                r##"<rect x="{:.1}" y="{:.1}" width="{bar_w:.1}" height="5" rx="2.5" fill="{track}"/>
<rect x="{:.1}" y="{:.1}" width="{fill_w:.1}" height="5" rx="2.5" fill="{val_col}"/>"##,
                bx + 10.0,
                box_y + box_h - 12.0,
                bx + 10.0,
                box_y + box_h - 12.0,
                track = p.track,
            );
        }
    }
}

fn render_battery_card(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let bat = &snap.battery;
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>"##,
        card = p.bg_card,
        border = p.border,
    );

    if bat.present {
        let grade_col = score_color(bat.health_pct.round().clamp(0.0, 100.0) as u8, p);
        let grade_bg = if bat.health_pct >= 85.0 {
            p.good_bg
        } else if bat.health_pct >= 65.0 {
            p.warn_bg
        } else {
            p.bad_bg
        };
        let cycles = bat
            .cycle_count
            .map(|c| format!("{} cyc", fmt_commas(c as u64)))
            .unwrap_or_else(|| "N/A cyc".into());
        let cap_wh = format!(
            "{:.1} / {:.1} Wh",
            bat.full_charge_capacity_mwh as f32 / 1000.0,
            bat.design_capacity_mwh as f32 / 1000.0
        );

        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">BATTERY GRADE</text>
<rect x="{:.1}" y="{:.1}" width="60" height="60" rx="10" fill="{grade_bg}" stroke="{grade_col}" stroke-width="1.4"/>
<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_MONO}" font-size="27" font-weight="800" fill="{grade_col}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="14" font-weight="700" fill="{ink}">{:.0}% Health</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11" font-weight="600" fill="{sec}">{:.1}% Wear · {cycles}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="10.5" fill="{muted}">{cap_wh} · {}</text>"##,
            x + 16.0,
            y + 22.0,
            x + 16.0,
            y + 34.0,
            x + 46.0,
            y + 73.0,
            xml_escape(&bat.grade),
            x + 88.0,
            y + 52.0,
            bat.health_pct,
            x + 88.0,
            y + 71.0,
            bat.wear_pct,
            x + 88.0,
            y + 89.0,
            xml_escape(&bat.chemistry),
            muted = p.ink_muted,
            ink = p.ink_primary,
            sec = p.ink_secondary,
        );

        let bar_w = w - 32.0;
        let fill_w = bar_w * (bat.health_pct.clamp(0.0, 100.0) / 100.0);
        let _ = write!(
            s,
            r##"<rect x="{:.1}" y="{:.1}" width="{bar_w:.1}" height="6" rx="3" fill="{track}"/>
<rect x="{:.1}" y="{:.1}" width="{fill_w:.1}" height="6" rx="3" fill="{grade_col}"/>"##,
            x + 16.0,
            y + h - 16.0,
            x + 16.0,
            y + h - 16.0,
            track = p.track,
        );
    } else {
        // Desktop AC Power Badge
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">POWER ARCHITECTURE</text>
<rect x="{:.1}" y="{:.1}" width="52" height="52" rx="10" fill="{accent_soft}" stroke="{accent}" stroke-width="1.2"/>
<path d="M{:.1} {:.1} L{:.1} {:.1} H{:.1} L{:.1} {:.1} L{:.1} {:.1} H{:.1} Z" fill="{accent}"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="14.5" font-weight="700" fill="{ink}">DESKTOP · AC POWER</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11" fill="{sec}">Plan: {}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="10.5" fill="{muted}">No internal battery wear</text>"##,
            x + 16.0,
            y + 22.0,
            x + 16.0,
            y + 40.0,
            x + 44.0,
            y + 50.0,
            x + 33.0,
            y + 68.0,
            x + 41.0,
            x + 39.0,
            y + 82.0,
            x + 51.0,
            y + 63.0,
            x + 43.0,
            x + 80.0,
            y + 57.0,
            x + 80.0,
            y + 76.0,
            xml_escape(&truncate(&bat.power_plan, 18)),
            x + 80.0,
            y + 94.0,
            muted = p.ink_muted,
            accent_soft = p.accent_soft,
            accent = p.accent,
            ink = p.ink_primary,
            sec = p.ink_secondary,
        );
    }
}

fn render_battery_card_portrait(
    s: &mut String,
    snap: &SystemSnapshot,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let bat = &snap.battery;
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="14" fill="{card}" stroke="{border}" stroke-width="1"/>"##,
        card = p.bg_card,
        border = p.border,
    );
    if p.is_cyber {
        write_corner_reticles(s, x, y, w, h, p.accent_alt);
    }

    if bat.present {
        let grade_col = score_color(bat.health_pct.round().clamp(0.0, 100.0) as u8, p);
        let grade_bg = if bat.health_pct >= 85.0 {
            p.good_bg
        } else if bat.health_pct >= 65.0 {
            p.warn_bg
        } else {
            p.bad_bg
        };
        let cycles = bat
            .cycle_count
            .map(|c| format!("{} cycles", fmt_commas(c as u64)))
            .unwrap_or_else(|| "N/A".into());
        let cap_wh = format!(
            "{:.1} / {:.1} Wh",
            bat.full_charge_capacity_mwh as f32 / 1000.0,
            bat.design_capacity_mwh as f32 / 1000.0
        );

        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11" font-weight="700" letter-spacing="1.4" fill="{muted}">LAPTOP BATTERY PROOF</text>
<rect x="{:.1}" y="{:.1}" width="84" height="84" rx="14" fill="{grade_bg}" stroke="{grade_col}" stroke-width="1.6"/>
<text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{FONT_MONO}" font-size="38" font-weight="800" fill="{grade_col}">{}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="22" font-weight="700" fill="{ink}">{:.0}% Health</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="13" font-weight="600" fill="{sec}">Wear: {:.1}%  ·  {cycles}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="12" fill="{muted}">Capacity: {cap_wh} ({})</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="11.5" fill="{muted}">Power Plan: {}</text>"##,
            x + 20.0,
            y + 26.0,
            x + 20.0,
            y + 46.0,
            x + 62.0,
            y + 101.0,
            xml_escape(&bat.grade),
            x + 122.0,
            y + 72.0,
            bat.health_pct,
            x + 122.0,
            y + 98.0,
            bat.wear_pct,
            x + 122.0,
            y + 122.0,
            xml_escape(&bat.chemistry),
            x + 20.0,
            y + 162.0,
            xml_escape(&bat.power_plan),
            muted = p.ink_muted,
            ink = p.ink_primary,
            sec = p.ink_secondary,
        );
        let bar_w = w - 40.0;
        let fill_w = bar_w * (bat.health_pct.clamp(0.0, 100.0) / 100.0);
        let _ = write!(
            s,
            r##"<rect x="{:.1}" y="{:.1}" width="{bar_w:.1}" height="9" rx="4.5" fill="{track}"/>
<rect x="{:.1}" y="{:.1}" width="{fill_w:.1}" height="9" rx="4.5" fill="{grade_col}"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" fill="{muted}">CHARGE {:.0}% · {}</text>"##,
            x + 20.0,
            y + 184.0,
            x + 20.0,
            y + 184.0,
            x + 20.0,
            y + 214.0,
            bat.charge_pct,
            if bat.on_ac { "ON AC" } else { "ON BATTERY" },
            track = p.track,
            muted = p.ink_muted,
        );
    } else {
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11" font-weight="700" letter-spacing="1.4" fill="{muted}">POWER ARCHITECTURE</text>
<rect x="{:.1}" y="{:.1}" width="72" height="72" rx="14" fill="{accent_soft}" stroke="{accent}" stroke-width="1.5"/>
<path d="M{:.1} {:.1} L{:.1} {:.1} H{:.1} L{:.1} {:.1} L{:.1} {:.1} H{:.1} Z" fill="{accent}"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="20" font-weight="700" fill="{ink}">DESKTOP · AC POWER</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="12.5" fill="{sec}">Power Plan: {}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_SANS}" font-size="12" fill="{muted}">Wall-powered workstation — zero battery wear</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11.5" fill="{sec}">OS: {} {} (Build {})</text>"##,
            x + 20.0,
            y + 26.0,
            x + 20.0,
            y + 52.0,
            x + 59.0,
            y + 66.0,
            x + 43.0,
            y + 92.0,
            x + 55.0,
            x + 52.0,
            y + 112.0,
            x + 69.0,
            y + 85.0,
            x + 57.0,
            x + 108.0,
            y + 82.0,
            x + 108.0,
            y + 108.0,
            xml_escape(&bat.power_plan),
            x + 20.0,
            y + 158.0,
            x + 20.0,
            y + 196.0,
            xml_escape(&snap.os.name),
            xml_escape(&snap.os.version),
            xml_escape(&snap.os.build),
            muted = p.ink_muted,
            accent_soft = p.accent_soft,
            accent = p.accent,
            ink = p.ink_primary,
            sec = p.ink_secondary,
        );
    }
}

fn render_bench_or_subscores(
    s: &mut String,
    signed: &SignedPassport,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>"##,
        card = p.bg_card,
        border = p.border,
    );

    let cpu_b = signed.payload.cpu_bench.as_ref();
    let disk_b = signed.payload.disk_bench.as_ref();

    if cpu_b.is_some() || disk_b.is_some() {
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{accent}">VERIFIED BENCHMARKS</text>"##,
            x + 16.0,
            y + 22.0,
            accent = p.accent,
        );

        let mut col_x = x + 16.0;
        let half_w = (w - 44.0) / 2.0;

        if let Some(cb) = cpu_b {
            let _ = write!(
                s,
                r##"<rect x="{col_x:.1}" y="{:.1}" width="{half_w:.1}" height="{:.1}" rx="8" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="9.5" font-weight="700" fill="{muted}">CPU BENCH ({}T · {:.1}x MP)</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="14" font-weight="700" fill="{ink}">ST {}  ·  MT {}</text>"##,
                y + 30.0,
                h - 40.0,
                col_x + 12.0,
                y + 47.0,
                cb.threads_used,
                cb.mp_ratio,
                col_x + 12.0,
                y + 68.0,
                fmt_commas(cb.single_core_score as u64),
                fmt_commas(cb.multi_core_score as u64),
                alt = p.bg_card_alt,
                border = p.border,
                muted = p.ink_muted,
                ink = p.ink_primary,
            );
            col_x += half_w + 12.0;
        }

        if let Some(db) = disk_b {
            let seq = db
                .rows
                .iter()
                .find(|r| !r.random)
                .or_else(|| db.rows.first());
            let disk_metrics = if let Some(row) = seq {
                format!(
                    "R {:.0} · W {:.0} MB/s ({})",
                    row.read_mb_s, row.write_mb_s, row.label
                )
            } else {
                format!("{:.2} GB written", db.total_written_gb)
            };
            let box_w = if cpu_b.is_some() { half_w } else { w - 32.0 };
            let _ = write!(
                s,
                r##"<rect x="{col_x:.1}" y="{:.1}" width="{box_w:.1}" height="{:.1}" rx="8" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="9.5" font-weight="700" fill="{muted}">DISK BENCH ({})</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="13.5" font-weight="700" fill="{ink}">{}</text>"##,
                y + 30.0,
                h - 40.0,
                col_x + 12.0,
                y + 47.0,
                xml_escape(&truncate(&db.drive_model, 24)),
                col_x + 12.0,
                y + 68.0,
                xml_escape(&truncate(&disk_metrics, 34)),
                alt = p.bg_card_alt,
                border = p.border,
                muted = p.ink_muted,
                ink = p.ink_primary,
            );
        }
    } else {
        // Show clean diagnostic breakdown strip when benchmarks were not attached
        let h_bk = &signed.payload.doctor.health;
        let _ = write!(
            s,
            r##"<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">DIAGNOSTIC SUB-SCORES</text>"##,
            x + 16.0,
            y + 22.0,
            muted = p.ink_muted,
        );
        let items = [
            ("STORAGE", h_bk.storage),
            ("MEM/PCIE", h_bk.memory_pcie),
            ("THERMALS", h_bk.thermals),
            ("BATTERY", h_bk.battery),
            ("SECURITY", h_bk.security_firmware),
        ];
        let gap = 8.0;
        let item_w = (w - 32.0 - gap * 4.0) / 5.0;
        for (i, (lbl, sc)) in items.iter().enumerate() {
            let ix = x + 16.0 + (i as f32) * (item_w + gap);
            let col = score_color(*sc, p);
            let _ = write!(
                s,
                r##"<rect x="{ix:.1}" y="{:.1}" width="{item_w:.1}" height="{:.1}" rx="7" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="9" font-weight="600" fill="{muted}">{lbl}</text>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="15" font-weight="700" fill="{col}">{sc}</text>"##,
                y + 30.0,
                h - 40.0,
                ix + 10.0,
                y + 46.0,
                ix + 10.0,
                y + 68.0,
                alt = p.bg_card_alt,
                border = p.border,
                muted = p.ink_muted,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_doctor_checks_strip(
    s: &mut String,
    snap: &SystemSnapshot,
    doctor: &DoctorReport,
    p: &Palette,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let _ = write!(
        s,
        r##"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="{card}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.4" fill="{muted}">RIG DOCTOR VERIFICATION</text>
<text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" fill="{good}">{}/{} PASSED</text>"##,
        x + 16.0,
        y + 21.0,
        x + w - 16.0,
        y + 21.0,
        doctor.passed_checks,
        doctor.total_checks,
        card = p.bg_card,
        border = p.border,
        muted = p.ink_muted,
        good = p.good,
    );

    let checks = doctor_checks(snap, doctor);
    let cols = 2usize;
    let gap_x = 10.0;
    let gap_y = 6.0;
    let badge_w = (w - 32.0 - gap_x) / (cols as f32);
    let badge_h = ((h - 36.0 - gap_y) / 2.0).clamp(22.0, 30.0);

    for (idx, (ok, label)) in checks.iter().take(4).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let bx = x + 16.0 + (col as f32) * (badge_w + gap_x);
        let by = y + 29.0 + (row as f32) * (badge_h + gap_y);
        write_check_badge(s, bx, by, badge_w, badge_h, *ok, label, p);
    }
}

fn render_footer(s: &mut String, signed: &SignedPassport, p: &Palette, x: f32, y: f32, w: f32) {
    let footer_left = format!(
        "RUST-Z v{}  ·  {}  ·  SHA-256: {}",
        signed.payload.app_version,
        signed.payload.generated_at_utc,
        short_hash(&signed.sha256_hex)
    );
    let _ = write!(
        s,
        r##"<line x1="{x:.1}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{border}" stroke-width="1"/>
<text x="{:.1}" y="{:.1}" font-family="{FONT_MONO}" font-size="11" font-weight="600" fill="{sec}">{}</text>
<text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{FONT_MONO}" font-size="10.5" font-weight="700" letter-spacing="1.0" fill="{accent}">EMBEDDED PROOF · TAMPER-EVIDENT</text>"##,
        x + w,
        x + 2.0,
        y + 22.0,
        xml_escape(&footer_left),
        x + w - 2.0,
        y + 22.0,
        border = p.border,
        sec = p.ink_secondary,
        accent = p.accent,
    );
}

// ---------------------------------------------------------------------------
// 3. Receipt Theme — Iconic Verified Thermal Buyer Inspection Slip
// ---------------------------------------------------------------------------

fn receipt_serrated_top(x: f32, y: f32, w: f32, teeth: usize) -> String {
    let step = w / (teeth as f32);
    let mut d = format!("M{x:.1} {:.1}", y + 8.0);
    for i in 0..teeth {
        let mid = x + (i as f32 + 0.5) * step;
        let end = x + (i as f32 + 1.0) * step;
        let _ = write!(&mut d, " L{mid:.1} {y:.1} L{end:.1} {:.1}", y + 8.0);
    }
    d
}

fn receipt_serrated_bottom(x: f32, y: f32, w: f32, teeth: usize) -> String {
    let step = w / (teeth as f32);
    let mut d = format!("M{x:.1} {:.1}", y - 8.0);
    for i in 0..teeth {
        let mid = x + (i as f32 + 0.5) * step;
        let end = x + (i as f32 + 1.0) * step;
        let _ = write!(&mut d, " L{mid:.1} {y:.1} L{end:.1} {:.1}", y - 8.0);
    }
    d
}

fn write_receipt_stamp(s: &mut String, cx: f32, cy: f32, verdict: BuyerVerdict, p: &Palette) {
    let (line1, line2, col) = match verdict {
        BuyerVerdict::Buy => ("VERIFIED BUYER", "INSPECTION · PASS", p.good),
        BuyerVerdict::Negotiate => ("BUYER INSPECTION", "NEGOTIATE · REVIEW", p.warn),
        BuyerVerdict::WalkAway => ("INSPECTION ALERT", "WALK AWAY · FAULT", p.bad),
    };
    let _ = write!(
        s,
        r##"<g transform="translate({cx:.1},{cy:.1}) rotate(-6)">
  <rect x="-112" y="-26" width="224" height="52" rx="6" fill="{col}" fill-opacity="0.07" stroke="{col}" stroke-width="2.4"/>
  <rect x="-106" y="-20" width="212" height="40" rx="3" fill="none" stroke="{col}" stroke-width="1" stroke-dasharray="4 2"/>
  <text x="0" y="-3" text-anchor="middle" font-family="{FONT_MONO}" font-size="13" font-weight="800" letter-spacing="1.4" fill="{col}">{line1}</text>
  <text x="0" y="14" text-anchor="middle" font-family="{FONT_MONO}" font-size="11" font-weight="700" letter-spacing="1.2" fill="{col}">{line2}</text>
</g>"##
    );
}

fn write_dashed_rule(s: &mut String, x1: f32, x2: f32, y: f32, p: &Palette) {
    let _ = write!(
        s,
        r##"<line x1="{x1:.1}" y1="{y:.1}" x2="{x2:.1}" y2="{y:.1}" stroke="{}" stroke-width="1.3" stroke-dasharray="6 4"/>"##,
        p.border_strong
    );
}

#[allow(clippy::too_many_arguments)]
fn write_receipt_kv(
    s: &mut String,
    x: f32,
    y: f32,
    w: f32,
    key: &str,
    val: &str,
    val_col: &str,
    p: &Palette,
) {
    let _ = write!(
        s,
        r##"<text x="{x:.1}" y="{y:.1}" font-family="{FONT_MONO}" font-size="12" font-weight="700" fill="{muted}">{}</text>
<text x="{:.1}" y="{y:.1}" text-anchor="end" font-family="{FONT_MONO}" font-size="12.5" font-weight="700" fill="{val_col}">{}</text>"##,
        xml_escape(key),
        x + w,
        xml_escape(val),
        muted = p.ink_muted,
    );
}

fn render_receipt_landscape(signed: &SignedPassport, opts: &PassportOptions) -> String {
    let p = theme_palette(PassportTheme::Receipt);
    let snap = &signed.payload.snapshot;
    let doctor = &signed.payload.doctor;
    let mut s = String::with_capacity(16_000);

    let top_edge = receipt_serrated_top(26.0, 16.0, 1148.0, 56);
    let bot_edge = receipt_serrated_bottom(26.0, 614.0, 1148.0, 56);

    let _ = write!(
        s,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630">
<rect width="1200" height="630" fill="{outer}"/>
<rect x="26" y="24" width="1148" height="582" fill="{paper}" stroke="{border}" stroke-width="1"/>
<path d="{top_edge} L1174 26 L26 26 Z" fill="{paper}"/>
<path d="{top_edge}" fill="none" stroke="{border}" stroke-width="1"/>
<path d="{bot_edge} L1174 604 L26 604 Z" fill="{paper}"/>
<path d="{bot_edge}" fill="none" stroke="{border}" stroke-width="1"/>"##,
        outer = p.bg_outer,
        paper = p.bg_frame,
        border = p.border,
    );

    // Header
    write_silicon_logo(&mut s, 50.0, 40.0, 42.0, p.accent, p.ink_primary);
    let title = xml_escape(&display_title(signed, opts));
    let _ = write!(
        s,
        r##"<text x="104" y="60" font-family="{FONT_MONO}" font-size="22" font-weight="800" letter-spacing="1.6" fill="{ink}">RUST-Z INSPECTION SLIP</text>
<text x="104" y="80" font-family="{FONT_MONO}" font-size="11" font-weight="600" letter-spacing="1.4" fill="{muted}">{title} · {} · {}</text>"##,
        form_factor_label(snap.form_factor),
        xml_escape(&safe_hostname(snap, opts.hide_serials)),
        ink = p.ink_primary,
        muted = p.ink_muted,
    );

    write_receipt_stamp(&mut s, 1028.0, 66.0, doctor.verdict, &p);
    write_dashed_rule(&mut s, 48.0, 1152.0, 102.0, &p);

    // Column 1 (x=48..410, w=362): BUYER PROOF METRICS (Health, SSD POH/TBW, Battery Wear/Cycles)
    let _ = write!(
        s,
        r##"<text x="48" y="126" font-family="{FONT_MONO}" font-size="11.5" font-weight="800" letter-spacing="1.4" fill="{ink}">[01] USED-PC BUYER PROOF</text>"##,
        ink = p.ink_primary
    );
    write_radial_score_ring(&mut s, 108.0, 194.0, 46.0, 8.0, doctor.health.overall, &p);
    let (v_lbl, v_fg, _) = verdict_meta(doctor.verdict, &p);
    let _ = write!(
        s,
        r##"<text x="172" y="176" font-family="{FONT_MONO}" font-size="14" font-weight="800" fill="{v_fg}">{v_lbl}</text>
<text x="172" y="198" font-family="{FONT_MONO}" font-size="11.5" font-weight="700" fill="{ink}">CHECKS: {}/{} PASSED</text>
<text x="172" y="218" font-family="{FONT_MONO}" font-size="10.5" fill="{sec}">{}</text>"##,
        doctor.passed_checks,
        doctor.total_checks,
        xml_escape(&truncate(&doctor.verdict_summary, 28)),
        ink = p.ink_primary,
        sec = p.ink_secondary,
    );
    write_dashed_rule(&mut s, 48.0, 412.0, 256.0, &p);

    // SSD Proof block
    let _ = write!(
        s,
        r##"<text x="48" y="278" font-family="{FONT_MONO}" font-size="11" font-weight="800" fill="{accent}">SSD SMART AUDIT</text>"##,
        accent = p.accent
    );
    if let Some(d) = primary_drive(snap) {
        let h_pct = d.health_pct.unwrap_or(100);
        let h_str = d
            .health_pct
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "N/A".into());
        let poh = d
            .power_on_hours
            .map(|h| format!("{} HRS", fmt_commas(h)))
            .unwrap_or_else(|| "N/A".into());
        let tbw = fmt_tbw(d.total_writes_gb);
        let errs = d.media_errors.unwrap_or(0);
        let err_col = if errs == 0 { p.good } else { p.bad };

        write_receipt_kv(
            &mut s,
            48.0,
            300.0,
            364.0,
            "DRIVE",
            &truncate(&d.model, 25),
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            322.0,
            364.0,
            "SSD HEALTH",
            &h_str,
            score_color(h_pct, &p),
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            344.0,
            364.0,
            "POWER-ON HOURS",
            &poh,
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            366.0,
            364.0,
            "TOTAL WRITES",
            &tbw,
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            388.0,
            364.0,
            "MEDIA ERRORS",
            &format!("{errs} ERRORS"),
            err_col,
            &p,
        );
    }

    write_dashed_rule(&mut s, 48.0, 412.0, 404.0, &p);

    // Battery Proof block
    let _ = write!(
        s,
        r##"<text x="48" y="426" font-family="{FONT_MONO}" font-size="11" font-weight="800" fill="{accent}">BATTERY &amp; POWER AUDIT</text>"##,
        accent = p.accent
    );
    if snap.battery.present {
        let bat = &snap.battery;
        let bcol = score_color(bat.health_pct.round().clamp(0.0, 100.0) as u8, &p);
        let cyc = bat
            .cycle_count
            .map(|c| format!("{} CYCLES", fmt_commas(c as u64)))
            .unwrap_or_else(|| "N/A".into());
        write_receipt_kv(
            &mut s,
            48.0,
            448.0,
            364.0,
            "BATTERY GRADE",
            &format!("{} ({:.0}% HEALTH)", bat.grade, bat.health_pct),
            bcol,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            470.0,
            364.0,
            "WEAR LEVEL",
            &format!("{:.1}% WEAR", bat.wear_pct),
            bcol,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            492.0,
            364.0,
            "CHARGE CYCLES",
            &cyc,
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            514.0,
            364.0,
            "CAPACITY",
            &format!(
                "{:.1} / {:.1} Wh",
                bat.full_charge_capacity_mwh as f32 / 1000.0,
                bat.design_capacity_mwh as f32 / 1000.0
            ),
            p.ink_secondary,
            &p,
        );
    } else {
        write_receipt_kv(
            &mut s,
            48.0,
            452.0,
            364.0,
            "POWER SOURCE",
            "DESKTOP AC",
            p.good,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            476.0,
            364.0,
            "BATTERY WEAR",
            "N/A (NO BATTERY)",
            p.ink_secondary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            48.0,
            500.0,
            364.0,
            "POWER PLAN",
            &truncate(&snap.battery.power_plan, 22),
            p.ink_primary,
            &p,
        );
    }

    // Vertical dashed divider
    let _ = write!(
        s,
        r##"<line x1="436" y1="112" x2="436" y2="526" stroke="{}" stroke-width="1.3" stroke-dasharray="6 4"/>"##,
        p.border_strong
    );

    // Column 2 (x=460..1152, w=692): HARDWARE INVENTORY + REAL SILICON CHECKS + BENCHMARKS
    let _ = write!(
        s,
        r##"<text x="460" y="126" font-family="{FONT_MONO}" font-size="11.5" font-weight="800" letter-spacing="1.4" fill="{ink}">[02] VERIFIED HARDWARE INVENTORY</text>"##,
        ink = p.ink_primary
    );

    let cpu_val = format!(
        "{} ({}C/{}T)",
        truncate(&snap.cpu.brand, 34),
        snap.cpu.physical_cores,
        snap.cpu.logical_threads
    );
    write_receipt_kv(
        &mut s,
        460.0,
        154.0,
        692.0,
        "CPU",
        &cpu_val,
        p.ink_primary,
        &p,
    );

    if let Some(gpu) = primary_gpu(snap) {
        let (rop_txt, rop_ok) = gpu_rop_label(gpu);
        let gpu_val = format!(
            "{} · {} {}",
            truncate(&gpu.name, 30),
            fmt_vram(gpu.vram_total_mb),
            gpu.vram_type
        );
        write_receipt_kv(
            &mut s,
            460.0,
            180.0,
            692.0,
            "GPU",
            &gpu_val,
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            460.0,
            204.0,
            692.0,
            "REAL SILICON CHECK",
            &format!("{} · {}", gpu_pcie_label(gpu), rop_txt),
            if rop_ok { p.good } else { p.bad },
            &p,
        );
    }

    let ram_val = format!(
        "{} {} · {} MT/s · {} ({})",
        fmt_ram_gb(snap.memory.total_mb),
        snap.memory.mem_type,
        snap.memory.configured_mts,
        snap.memory.channel_label,
        if snap.memory.xmp_expo_active {
            "XMP/EXPO ON"
        } else {
            "JEDEC"
        }
    );
    write_receipt_kv(
        &mut s,
        460.0,
        230.0,
        692.0,
        "MEMORY",
        &ram_val,
        p.ink_primary,
        &p,
    );

    let board_val = format!(
        "{} · BIOS {}",
        truncate(&snap.motherboard.model, 32),
        snap.motherboard.bios_version
    );
    write_receipt_kv(
        &mut s,
        460.0,
        256.0,
        692.0,
        "MOTHERBOARD",
        &board_val,
        p.ink_primary,
        &p,
    );

    let sec_val = format!(
        "{} · {} · {}",
        if snap.motherboard.uefi_boot {
            "UEFI"
        } else {
            "LEGACY"
        },
        if snap.motherboard.tpm_present == Some(true) {
            "TPM 2.0"
        } else {
            "NO TPM"
        },
        if snap.motherboard.mdm_enrolled {
            "MDM LOCKED!"
        } else {
            "ZERO MDM"
        }
    );
    write_receipt_kv(
        &mut s,
        460.0,
        282.0,
        692.0,
        "FIRMWARE / MDM",
        &sec_val,
        if snap.motherboard.mdm_enrolled {
            p.bad
        } else {
            p.good
        },
        &p,
    );

    write_dashed_rule(&mut s, 460.0, 1152.0, 300.0, &p);

    // [03] CHECKLIST
    let _ = write!(
        s,
        r##"<text x="460" y="324" font-family="{FONT_MONO}" font-size="11.5" font-weight="800" letter-spacing="1.4" fill="{ink}">[03] RIG DOCTOR AUDIT CHECKLIST</text>"##,
        ink = p.ink_primary
    );
    let checks = doctor_checks(snap, doctor);
    for (idx, (ok, lbl)) in checks.iter().take(4).enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let bx = 460.0 + (col as f32) * 352.0;
        let by = 336.0 + (row as f32) * 34.0;
        write_check_badge(&mut s, bx, by, 340.0, 28.0, *ok, lbl, &p);
    }

    write_dashed_rule(&mut s, 460.0, 1152.0, 414.0, &p);

    // [04] BENCHMARKS OR SUB-SCORES
    let _ = write!(
        s,
        r##"<text x="460" y="438" font-family="{FONT_MONO}" font-size="11.5" font-weight="800" letter-spacing="1.4" fill="{ink}">[04] PERFORMANCE &amp; SUB-SCORES</text>"##,
        ink = p.ink_primary
    );
    if signed.payload.cpu_bench.is_some() || signed.payload.disk_bench.is_some() {
        let mut by = 464.0;
        if let Some(cb) = &signed.payload.cpu_bench {
            write_receipt_kv(
                &mut s,
                460.0,
                by,
                692.0,
                "CPU BENCHMARK",
                &format!(
                    "ST {} · MT {} ({:.1}x MP)",
                    fmt_commas(cb.single_core_score as u64),
                    fmt_commas(cb.multi_core_score as u64),
                    cb.mp_ratio
                ),
                p.ink_primary,
                &p,
            );
            by += 26.0;
        }
        if let Some(db) = &signed.payload.disk_bench
            && let Some(row) = db
                .rows
                .iter()
                .find(|r| !r.random)
                .or_else(|| db.rows.first())
        {
            write_receipt_kv(
                &mut s,
                460.0,
                by,
                692.0,
                "DISK BENCHMARK",
                &format!(
                    "READ {:.0} MB/s · WRITE {:.0} MB/s ({})",
                    row.read_mb_s, row.write_mb_s, row.label
                ),
                p.ink_primary,
                &p,
            );
        }
    } else {
        let hb = &doctor.health;
        let line = format!(
            "STORAGE {}  ·  MEM/PCIE {}  ·  THERMALS {}  ·  BATTERY {}  ·  SECURITY {}",
            hb.storage, hb.memory_pcie, hb.thermals, hb.battery, hb.security_firmware
        );
        let _ = write!(
            s,
            r##"<rect x="460" y="452" width="692" height="52" rx="6" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="806" y="483" text-anchor="middle" font-family="{FONT_MONO}" font-size="12" font-weight="700" fill="{ink}">{line}</text>"##,
            alt = p.bg_card,
            border = p.border,
            ink = p.ink_primary,
        );
    }

    // Bottom Barcode + Tamper-Check Footer
    write_dashed_rule(&mut s, 48.0, 1152.0, 534.0, &p);
    write_barcode_from_hash(
        &mut s,
        48.0,
        544.0,
        290.0,
        26.0,
        &signed.sha256_hex,
        p.ink_primary,
    );
    let footer_txt = format!(
        "RUST-Z v{} · {} · SHA-256: {}",
        signed.payload.app_version,
        signed.payload.generated_at_utc,
        short_hash(&signed.sha256_hex)
    );
    let _ = write!(
        s,
        r##"<text x="48" y="590" font-family="{FONT_MONO}" font-size="11" font-weight="700" fill="{sec}">{}</text>
<text x="1152" y="562" text-anchor="end" font-family="{FONT_MONO}" font-size="11.5" font-weight="800" fill="{accent}">TAMPER-EVIDENT CRYPTOGRAPHIC SLIP</text>
<text x="1152" y="586" text-anchor="end" font-family="{FONT_MONO}" font-size="10.5" fill="{muted}">VERIFY THIS PNG DIRECTLY IN RUST-Z</text>"##,
        xml_escape(&footer_txt),
        sec = p.ink_secondary,
        accent = p.accent,
        muted = p.ink_muted,
    );

    s.push_str("</svg>");
    s
}

fn render_receipt_portrait(signed: &SignedPassport, opts: &PassportOptions) -> String {
    let p = theme_palette(PassportTheme::Receipt);
    let snap = &signed.payload.snapshot;
    let doctor = &signed.payload.doctor;
    let mut s = String::with_capacity(18_000);

    let top_edge = receipt_serrated_top(48.0, 20.0, 984.0, 48);
    let bot_edge = receipt_serrated_bottom(48.0, 1330.0, 984.0, 48);

    let _ = write!(
        s,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1350" viewBox="0 0 1080 1350">
<rect width="1080" height="1350" fill="{outer}"/>
<rect x="48" y="28" width="984" height="1294" fill="{paper}" stroke="{border}" stroke-width="1"/>
<path d="{top_edge} L1032 30 L48 30 Z" fill="{paper}"/>
<path d="{top_edge}" fill="none" stroke="{border}" stroke-width="1"/>
<path d="{bot_edge} L1032 1320 L48 1320 Z" fill="{paper}"/>
<path d="{bot_edge}" fill="none" stroke="{border}" stroke-width="1"/>"##,
        outer = p.bg_outer,
        paper = p.bg_frame,
        border = p.border,
    );

    // Receipt Header
    write_silicon_logo(&mut s, 82.0, 56.0, 48.0, p.accent, p.ink_primary);
    let title = xml_escape(&display_title(signed, opts));
    let _ = write!(
        s,
        r##"<text x="146" y="80" font-family="{FONT_MONO}" font-size="25" font-weight="800" letter-spacing="1.6" fill="{ink}">RUST-Z BUYER RECEIPT</text>
<text x="146" y="104" font-family="{FONT_MONO}" font-size="12" font-weight="600" letter-spacing="1.4" fill="{muted}">{title} · {} · {}</text>"##,
        form_factor_label(snap.form_factor),
        xml_escape(&safe_hostname(snap, opts.hide_serials)),
        ink = p.ink_primary,
        muted = p.ink_muted,
    );
    write_receipt_stamp(&mut s, 880.0, 86.0, doctor.verdict, &p);
    write_dashed_rule(&mut s, 80.0, 1000.0, 134.0, &p);

    // Health Score Banner
    write_radial_score_ring(&mut s, 168.0, 224.0, 58.0, 9.5, doctor.health.overall, &p);
    let (v_lbl, v_fg, _) = verdict_meta(doctor.verdict, &p);
    let _ = write!(
        s,
        r##"<text x="256" y="192" font-family="{FONT_MONO}" font-size="18" font-weight="800" fill="{v_fg}">{v_lbl}</text>
<text x="256" y="220" font-family="{FONT_MONO}" font-size="13.5" font-weight="700" fill="{ink}">DIAGNOSTIC CHECKS: {}/{} PASSED</text>
<text x="256" y="246" font-family="{FONT_SANS}" font-size="13" fill="{sec}">{}</text>
<text x="256" y="272" font-family="{FONT_MONO}" font-size="11.5" fill="{muted}">STO {} · MEM {} · THM {} · BAT {} · SEC {}</text>"##,
        doctor.passed_checks,
        doctor.total_checks,
        xml_escape(&truncate(&doctor.verdict_summary, 58)),
        doctor.health.storage,
        doctor.health.memory_pcie,
        doctor.health.thermals,
        doctor.health.battery,
        doctor.health.security_firmware,
        ink = p.ink_primary,
        sec = p.ink_secondary,
        muted = p.ink_muted,
    );

    write_dashed_rule(&mut s, 80.0, 1000.0, 306.0, &p);

    // SECTION 1: USED-PC WEAR PROOF (SSD POH/TBW + BATTERY WEAR/CYCLES)
    let _ = write!(
        s,
        r##"<text x="80" y="336" font-family="{FONT_MONO}" font-size="13" font-weight="800" letter-spacing="1.4" fill="{accent}">[01] SSD &amp; BATTERY WEAR PROOF</text>"##,
        accent = p.accent
    );
    let mut y = 368.0;
    if let Some(d) = primary_drive(snap) {
        let hp = d.health_pct.unwrap_or(100);
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "PRIMARY STORAGE",
            &format!(
                "{} ({})",
                truncate(&d.model, 36),
                fmt_capacity(d.capacity_bytes)
            ),
            p.ink_primary,
            &p,
        );
        y += 30.0;
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "SSD HEALTH / SMART",
            &d.health_pct
                .map(|v| format!("{v}% REMAINING"))
                .unwrap_or_else(|| "N/A".into()),
            score_color(hp, &p),
            &p,
        );
        y += 30.0;
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "SSD POWER-ON HOURS",
            &d.power_on_hours
                .map(|h| format!("{} HOURS", fmt_commas(h)))
                .unwrap_or_else(|| "N/A".into()),
            p.ink_primary,
            &p,
        );
        y += 30.0;
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "SSD TOTAL WRITES (TBW)",
            &fmt_tbw(d.total_writes_gb),
            p.ink_primary,
            &p,
        );
        y += 30.0;
        let errs = d.media_errors.unwrap_or(0);
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "SSD MEDIA ERRORS",
            &format!("{errs} ERRORS"),
            if errs == 0 { p.good } else { p.bad },
            &p,
        );
        y += 38.0;
    }

    if snap.battery.present {
        let b = &snap.battery;
        let bcol = score_color(b.health_pct.round().clamp(0.0, 100.0) as u8, &p);
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "BATTERY GRADE & HEALTH",
            &format!("GRADE {} · {:.0}% HEALTH", b.grade, b.health_pct),
            bcol,
            &p,
        );
        y += 30.0;
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "BATTERY WEAR & CYCLES",
            &format!(
                "{:.1}% WEAR · {} CYCLES",
                b.wear_pct,
                b.cycle_count
                    .map(|c| fmt_commas(c as u64))
                    .unwrap_or_else(|| "N/A".into())
            ),
            bcol,
            &p,
        );
        y += 30.0;
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "BATTERY CAPACITY",
            &format!(
                "{:.1} / {:.1} Wh ({})",
                b.full_charge_capacity_mwh as f32 / 1000.0,
                b.design_capacity_mwh as f32 / 1000.0,
                b.chemistry
            ),
            p.ink_secondary,
            &p,
        );
    } else {
        write_receipt_kv(
            &mut s,
            80.0,
            y,
            920.0,
            "POWER ARCHITECTURE",
            "DESKTOP · AC POWERED (NO BATTERY WEAR)",
            p.good,
            &p,
        );
    }

    write_dashed_rule(&mut s, 80.0, 1000.0, 628.0, &p);

    // SECTION 2: HARDWARE & REAL SILICON CHECK
    let _ = write!(
        s,
        r##"<text x="80" y="658" font-family="{FONT_MONO}" font-size="13" font-weight="800" letter-spacing="1.4" fill="{accent}">[02] REAL SILICON &amp; HARDWARE INVENTORY</text>"##,
        accent = p.accent
    );
    write_receipt_kv(
        &mut s,
        80.0,
        692.0,
        920.0,
        "PROCESSOR",
        &format!(
            "{} · {}C/{}T",
            truncate(&snap.cpu.brand, 38),
            snap.cpu.physical_cores,
            snap.cpu.logical_threads
        ),
        p.ink_primary,
        &p,
    );
    if let Some(gpu) = primary_gpu(snap) {
        let (rop_txt, rop_ok) = gpu_rop_label(gpu);
        write_receipt_kv(
            &mut s,
            80.0,
            724.0,
            920.0,
            "GRAPHICS",
            &format!(
                "{} · {} {}",
                truncate(&gpu.name, 34),
                fmt_vram(gpu.vram_total_mb),
                gpu.vram_type
            ),
            p.ink_primary,
            &p,
        );
        write_receipt_kv(
            &mut s,
            80.0,
            756.0,
            920.0,
            "REAL SILICON / PCIE",
            &format!("{} · {}", gpu_pcie_label(gpu), rop_txt),
            if rop_ok { p.good } else { p.bad },
            &p,
        );
    }
    write_receipt_kv(
        &mut s,
        80.0,
        788.0,
        920.0,
        "MEMORY",
        &format!(
            "{} {} · {} MT/s · {} ({})",
            fmt_ram_gb(snap.memory.total_mb),
            snap.memory.mem_type,
            snap.memory.configured_mts,
            snap.memory.channel_label,
            if snap.memory.xmp_expo_active {
                "XMP/EXPO"
            } else {
                "JEDEC"
            }
        ),
        p.ink_primary,
        &p,
    );
    write_receipt_kv(
        &mut s,
        80.0,
        820.0,
        920.0,
        "MOTHERBOARD & BIOS",
        &format!(
            "{} · BIOS {}",
            truncate(&snap.motherboard.model, 36),
            snap.motherboard.bios_version
        ),
        p.ink_primary,
        &p,
    );
    write_receipt_kv(
        &mut s,
        80.0,
        852.0,
        920.0,
        "FIRMWARE / MDM STATUS",
        &format!(
            "{} · {} · {}",
            if snap.motherboard.uefi_boot {
                "UEFI"
            } else {
                "LEGACY"
            },
            if snap.motherboard.tpm_present == Some(true) {
                "TPM 2.0"
            } else {
                "NO TPM"
            },
            if snap.motherboard.mdm_enrolled {
                "MDM ENROLLED!"
            } else {
                "ZERO MDM LOCK"
            }
        ),
        if snap.motherboard.mdm_enrolled {
            p.bad
        } else {
            p.good
        },
        &p,
    );

    write_dashed_rule(&mut s, 80.0, 1000.0, 882.0, &p);

    // SECTION 3: RIG DOCTOR CHECKMARKS
    let _ = write!(
        s,
        r##"<text x="80" y="912" font-family="{FONT_MONO}" font-size="13" font-weight="800" letter-spacing="1.4" fill="{accent}">[03] VERIFIED INSPECTION CHECKS</text>"##,
        accent = p.accent
    );
    let checks = doctor_checks(snap, doctor);
    for (idx, (ok, lbl)) in checks.iter().take(4).enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let bx = 80.0 + (col as f32) * 468.0;
        let by = 930.0 + (row as f32) * 44.0;
        write_check_badge(&mut s, bx, by, 452.0, 36.0, *ok, lbl, &p);
    }

    write_dashed_rule(&mut s, 80.0, 1000.0, 1034.0, &p);

    // SECTION 4: BENCHMARKS (when present) OR BUYER SUMMARY
    let _ = write!(
        s,
        r##"<text x="80" y="1064" font-family="{FONT_MONO}" font-size="13" font-weight="800" letter-spacing="1.4" fill="{accent}">[04] BENCHMARK &amp; INTEGRITY SEAL</text>"##,
        accent = p.accent
    );
    if signed.payload.cpu_bench.is_some() || signed.payload.disk_bench.is_some() {
        let mut by = 1096.0;
        if let Some(cb) = &signed.payload.cpu_bench {
            write_receipt_kv(
                &mut s,
                80.0,
                by,
                920.0,
                "CPU BENCHMARK",
                &format!(
                    "ST {} · MT {} ({:.1}x MP)",
                    fmt_commas(cb.single_core_score as u64),
                    fmt_commas(cb.multi_core_score as u64),
                    cb.mp_ratio
                ),
                p.ink_primary,
                &p,
            );
            by += 32.0;
        }
        if let Some(db) = &signed.payload.disk_bench
            && let Some(row) = db
                .rows
                .iter()
                .find(|r| !r.random)
                .or_else(|| db.rows.first())
        {
            write_receipt_kv(
                &mut s,
                80.0,
                by,
                920.0,
                "DISK BENCHMARK",
                &format!(
                    "R {:.0} MB/s · W {:.0} MB/s ({})",
                    row.read_mb_s, row.write_mb_s, row.label
                ),
                p.ink_primary,
                &p,
            );
        }
    } else {
        let _ = write!(
            s,
            r##"<rect x="80" y="1082" width="920" height="62" rx="8" fill="{alt}" stroke="{border}" stroke-width="1"/>
<text x="540" y="1110" text-anchor="middle" font-family="{FONT_MONO}" font-size="13" font-weight="700" fill="{ink}">ALL HARDWARE SENSORS CAPTURED DIRECTLY FROM OS &amp; FIRMWARE</text>
<text x="540" y="1132" text-anchor="middle" font-family="{FONT_MONO}" font-size="11.5" fill="{muted}">ZERO EDITED SCREENSHOTS · EMBEDDED SHA-256 PROOF IN PNG METADATA</text>"##,
            alt = p.bg_card,
            border = p.border,
            ink = p.ink_primary,
            muted = p.ink_muted,
        );
    }

    // Barcode & Tamper-Check Footer
    write_dashed_rule(&mut s, 80.0, 1000.0, 1172.0, &p);
    write_barcode_from_hash(
        &mut s,
        240.0,
        1190.0,
        600.0,
        46.0,
        &signed.sha256_hex,
        p.ink_primary,
    );
    let footer_txt = format!(
        "RUST-Z v{}  ·  {}  ·  SHA-256: {}",
        signed.payload.app_version,
        signed.payload.generated_at_utc,
        short_hash(&signed.sha256_hex)
    );
    let _ = write!(
        s,
        r##"<text x="540" y="1264" text-anchor="middle" font-family="{FONT_MONO}" font-size="12.5" font-weight="700" fill="{ink}">{}</text>
<text x="540" y="1290" text-anchor="middle" font-family="{FONT_MONO}" font-size="11" font-weight="700" letter-spacing="1.2" fill="{accent}">TAMPER-EVIDENT PC PASSPORT · VERIFY DIRECTLY IN RUST-Z</text>"##,
        xml_escape(&footer_txt),
        ink = p.ink_primary,
        accent = p.accent,
    );

    s.push_str("</svg>");
    s
}
