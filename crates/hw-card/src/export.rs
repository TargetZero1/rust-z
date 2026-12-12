use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use std::sync::OnceLock;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use hw_model::{BuyerVerdict, HealthSeverity, HwError, PassportOptions, Result, SignedPassport};
use resvg::{tiny_skia, usvg};

use crate::svg::{aspect_dimensions, render_passport_svg, theme_bg_rgb};
use crate::verify::{PASSPORT_PNG_CHUNK_KEYWORD, encode_signed_passport_base64};

const RENDER_SCALE: f32 = 2.0;

fn shared_font_resolver() -> &'static usvg::FontdbResolver {
    static RESOLVER: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    RESOLVER.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            db.set_sans_serif_family("Segoe UI");
            db.set_monospace_family("Consolas");
            db
        })
    })
}

fn rasterize_passport_pixmap(
    signed: &SignedPassport,
    opts: &PassportOptions,
    scale: f32,
) -> Result<tiny_skia::Pixmap> {
    let svg = render_passport_svg(signed, opts);
    let usvg_opts = usvg::Options {
        font_family: "Segoe UI".to_string(),
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        font: shared_font_resolver(),
        ..usvg::Resolvers::default()
    };

    let tree = usvg::Tree::from_str(&svg, &usvg_opts, &resolvers)
        .map_err(|e| HwError::Decode(format!("Failed to parse Passport SVG: {e}")))?;

    let (base_w, base_h) = aspect_dimensions(opts.aspect);
    let px_w = ((base_w as f32) * scale).round().max(1.0) as u32;
    let px_h = ((base_h as f32) * scale).round().max(1.0) as u32;

    let mut pixmap = tiny_skia::Pixmap::new(px_w, px_h).ok_or_else(|| {
        HwError::Decode(format!("Failed to allocate {px_w}x{px_h} raster pixmap"))
    })?;

    let (r, g, b) = theme_bg_rgb(opts.theme);
    pixmap.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));

    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for px in premul.chunks_exact(4) {
        let a = px[3];
        if a == 255 {
            out.extend_from_slice(px);
        } else if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let a_u16 = u16::from(a);
            let r = ((u16::from(px[0]) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            let g = ((u16::from(px[1]) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            let b = ((u16::from(px[2]) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            out.extend_from_slice(&[r, g, b, a]);
        }
    }
    out
}

/// Render a crisp 2x retina PNG of the Verified PC Passport with an embedded
/// `tEXt` metadata chunk (`"RustZPassport"`) for tamper-evident verification.
pub fn render_passport_png(signed: &SignedPassport, opts: &PassportOptions) -> Result<Vec<u8>> {
    let pixmap = rasterize_passport_pixmap(signed, opts, RENDER_SCALE)?;
    let width = pixmap.width();
    let height = pixmap.height();
    let rgba = unpremultiply_rgba(pixmap.data());

    let encoded_passport = encode_signed_passport_base64(signed)?;

    let mut out = Vec::with_capacity((width * height / 4) as usize + encoded_passport.len() + 1024);
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk(PASSPORT_PNG_CHUNK_KEYWORD.to_string(), encoded_passport)
            .map_err(|e| HwError::Decode(format!("Failed to attach PNG passport chunk: {e}")))?;

        let mut writer = encoder
            .write_header()
            .map_err(|e| HwError::Decode(format!("Failed to write PNG header: {e}")))?;
        writer
            .write_image_data(&rgba)
            .map_err(|e| HwError::Decode(format!("Failed to write PNG pixel data: {e}")))?;
        writer
            .finish()
            .map_err(|e| HwError::Decode(format!("Failed to finalize PNG stream: {e}")))?;
    }

    Ok(out)
}

/// Decode a rendered Passport PNG and copy its RGBA pixels directly to the OS clipboard.
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<()> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );

    let mut reader = decoder
        .read_info()
        .map_err(|e| HwError::Decode(format!("Failed to decode PNG for clipboard: {e}")))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| HwError::Decode("PNG image dimensions overflow buffer size".into()))?;
    let mut buf = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| HwError::Decode(format!("Failed to decode PNG frame: {e}")))?;

    let frame = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => frame.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for rgb in frame.chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            out
        }
        other => {
            return Err(HwError::Decode(format!(
                "Unsupported decoded PNG color type for clipboard: {other:?}"
            )));
        }
    };

    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| HwError::Platform(format!("Failed to open system clipboard: {e}")))?;

    clipboard
        .set_image(arboard::ImageData {
            width: info.width as usize,
            height: info.height as usize,
            bytes: Cow::Owned(rgba),
        })
        .map_err(|e| HwError::Platform(format!("Failed to copy image to clipboard: {e}")))?;

    Ok(())
}

/// Generate a clean copy-pasteable Reddit / Discord Markdown summary table from a [`SignedPassport`].
pub fn render_reddit_markdown(signed: &SignedPassport) -> String {
    let snap = &signed.payload.snapshot;
    let doctor = &signed.payload.doctor;
    let verdict = match doctor.verdict {
        BuyerVerdict::Buy => "BUY (Verified Healthy)",
        BuyerVerdict::Negotiate => "NEGOTIATE (Review Findings)",
        BuyerVerdict::WalkAway => "WALK AWAY (Critical Issues)",
    };

    let mut md = String::with_capacity(2048);
    let title = signed
        .payload
        .custom_title
        .as_deref()
        .unwrap_or("Verified PC Passport");

    let _ = writeln!(
        md,
        "### Rust-Z {title} — Rig Health: **{}/100** (`{verdict}`)",
        doctor.health.overall
    );
    let _ = writeln!(md);
    let _ = writeln!(md, "| Component | Verified Telemetry |");
    let _ = writeln!(md, "| :--- | :--- |");

    // CPU
    let cpu = &snap.cpu;
    let vcache = if cpu.has_vcache { " · 3D V-Cache" } else { "" };
    let _ = writeln!(
        md,
        "| **CPU** | {} ({}C/{}T, {:.2}–{:.2} GHz, {}{vcache}) |",
        escape_md(&cpu.brand),
        cpu.physical_cores,
        cpu.logical_threads,
        cpu.base_clock_mhz / 1000.0,
        cpu.boost_clock_mhz / 1000.0,
        escape_md(&cpu.socket),
    );

    // GPU
    if let Some(gpu) = snap
        .gpus
        .iter()
        .find(|g| !g.is_integrated)
        .or_else(|| snap.gpus.first())
    {
        let pcie = match (gpu.pcie_current_gen, gpu.pcie_current_width) {
            (Some(g), Some(w)) => format!("PCIe {g}.0 x{w}"),
            _ => "PCIe N/A".into(),
        };
        let rop_status = if gpu.fake_gpu_suspected {
            "FAKE GPU SUSPECTED".to_string()
        } else if let (Some(a), Some(e)) = (gpu.rops, gpu.expected_rops) {
            format!("{a}/{e} ROPs")
        } else {
            "Silicon Verified".into()
        };
        let vram_gb = gpu.vram_total_mb as f64 / 1024.0;
        let _ = writeln!(
            md,
            "| **GPU** | {} ({:.0} GB {}, {pcie}, {rop_status}, Driver {}) |",
            escape_md(&gpu.name),
            vram_gb,
            escape_md(&gpu.vram_type),
            escape_md(&gpu.driver_version),
        );
    }

    // Memory
    let mem = &snap.memory;
    let xmp = if mem.xmp_expo_active {
        "XMP/EXPO Active"
    } else {
        "JEDEC Base"
    };
    let _ = writeln!(
        md,
        "| **Memory** | {:.0} GB {} @ {} MT/s ({}, {}/{} slots, {xmp}) |",
        mem.total_mb as f64 / 1024.0,
        escape_md(&mem.mem_type),
        mem.configured_mts,
        escape_md(&mem.channel_label),
        mem.populated_slots,
        mem.total_slots,
    );

    // Motherboard / BIOS
    let mb = &snap.motherboard;
    let mdm = if mb.mdm_enrolled {
        "MDM ENROLLED"
    } else {
        "Zero MDM"
    };
    let _ = writeln!(
        md,
        "| **Motherboard** | {} (BIOS {} · {} · {} · {mdm}) |",
        escape_md(&mb.model),
        escape_md(&mb.bios_version),
        if mb.uefi_boot { "UEFI" } else { "Legacy" },
        if mb.tpm_present == Some(true) {
            "TPM 2.0"
        } else {
            "No TPM"
        },
    );

    // Primary Storage + SMART
    if let Some(d) = snap
        .drives
        .iter()
        .find(|d| d.drive_letters.iter().any(|l| l.eq_ignore_ascii_case("C:")))
        .or_else(|| snap.drives.first())
    {
        let cap_tb = d.capacity_bytes as f64 / 1_000_000_000_000.0;
        let health = d
            .health_pct
            .map(|h| format!("{h}%"))
            .unwrap_or_else(|| "N/A".into());
        let poh = d
            .power_on_hours
            .map(|h| format!("{h} hrs"))
            .unwrap_or_else(|| "N/A".into());
        let tbw = d
            .total_writes_gb
            .map(|gb| format!("{:.1} TBW", gb / 1000.0))
            .unwrap_or_else(|| "N/A".into());
        let errs = d.media_errors.unwrap_or(0);
        let _ = writeln!(
            md,
            "| **Storage (SMART)** | {} ({:.1} TB {}, Health {health}, {poh}, {tbw}, {errs} media errors) |",
            escape_md(&d.model),
            cap_tb,
            escape_md(&d.interface),
        );
    }

    // Battery or Desktop AC
    if snap.battery.present {
        let bat = &snap.battery;
        let cycles = bat
            .cycle_count
            .map(|c| format!("{c} cycles"))
            .unwrap_or_else(|| "cycles N/A".into());
        let _ = writeln!(
            md,
            "| **Battery** | Grade **{}** ({:.0}% health, {:.1}% wear, {cycles}, {:.1}/{:.1} Wh) |",
            escape_md(&bat.grade),
            bat.health_pct,
            bat.wear_pct,
            bat.full_charge_capacity_mwh as f32 / 1000.0,
            bat.design_capacity_mwh as f32 / 1000.0,
        );
    } else {
        let _ = writeln!(
            md,
            "| **Power** | Desktop · AC Powered (Power Plan: {}) |",
            escape_md(&snap.battery.power_plan),
        );
    }

    // OS
    let _ = writeln!(
        md,
        "| **OS** | {} {} (Build {}) |",
        escape_md(&snap.os.name),
        escape_md(&snap.os.version),
        escape_md(&snap.os.build),
    );

    // Optional Benchmarks
    if signed.payload.cpu_bench.is_some() || signed.payload.disk_bench.is_some() {
        let _ = writeln!(md);
        let _ = writeln!(md, "**Benchmarks**");
        if let Some(cb) = &signed.payload.cpu_bench {
            let _ = writeln!(
                md,
                "- **CPU**: Single-Core **{}** · Multi-Core **{}** ({:.2}× MP, {} threads)",
                cb.single_core_score, cb.multi_core_score, cb.mp_ratio, cb.threads_used
            );
        }
        if let Some(db) = &signed.payload.disk_bench
            && let Some(seq) = db
                .rows
                .iter()
                .find(|r| !r.random)
                .or_else(|| db.rows.first())
        {
            let _ = writeln!(
                md,
                "- **Disk ({})**: {} — Read **{:.0} MB/s** · Write **{:.0} MB/s**",
                escape_md(&db.drive_model),
                escape_md(&seq.label),
                seq.read_mb_s,
                seq.write_mb_s,
            );
        }
    }

    // Rig Doctor summary
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "**Rig Doctor**: {}/{} checks passed — {}",
        doctor.passed_checks,
        doctor.total_checks,
        escape_md(&doctor.verdict_summary)
    );
    for finding in doctor.findings.iter().filter(|f| {
        matches!(
            f.severity,
            HealthSeverity::Caution | HealthSeverity::Critical
        )
    }) {
        let sev = match finding.severity {
            HealthSeverity::Critical => "CRITICAL",
            HealthSeverity::Caution => "CAUTION",
            _ => "INFO",
        };
        let _ = writeln!(
            md,
            "- `[{sev}]` **{}**: {}",
            escape_md(&finding.title),
            escape_md(&finding.detail)
        );
    }

    let short_sha = &signed.sha256_hex[..signed.sha256_hex.len().min(16)];
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "*Generated by Rust-Z v{} · {} · SHA-256: `{short_sha}`*",
        signed.payload.app_version, signed.payload.generated_at_utc
    );

    md
}

fn escape_md(s: &str) -> String {
    s.replace('|', "\\|").replace(['\r', '\n'], " ")
}

/// Emit a pure-Rust, standards-compliant PDF 1.4 document embedding the crisp 2x
/// Flate-compressed RGB Verified PC Passport card on an aspect-matched page.
pub fn render_passport_pdf(signed: &SignedPassport, opts: &PassportOptions) -> Result<Vec<u8>> {
    let pixmap = rasterize_passport_pixmap(signed, opts, RENDER_SCALE)?;
    let img_w = pixmap.width();
    let img_h = pixmap.height();
    let (bg_r, bg_g, bg_b) = theme_bg_rgb(opts.theme);

    // Composite premultiplied RGBA over opaque background into packed RGB24.
    let mut rgb = Vec::with_capacity((img_w * img_h * 3) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let a = u16::from(px[3]);
        if a == 255 {
            rgb.push(px[0]);
            rgb.push(px[1]);
            rgb.push(px[2]);
        } else {
            let inv = 255 - a;
            let r = (u16::from(px[0]) + (u16::from(bg_r) * inv + 127) / 255).min(255) as u8;
            let g = (u16::from(px[1]) + (u16::from(bg_g) * inv + 127) / 255).min(255) as u8;
            let b = (u16::from(px[2]) + (u16::from(bg_b) * inv + 127) / 255).min(255) as u8;
            rgb.push(r);
            rgb.push(g);
            rgb.push(b);
        }
    }

    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(&rgb)?;
    let compressed_img = zlib.finish()?;

    // Page size in PDF points (0.5 pt per logical SVG px => crisp 288 DPI at 2x raster).
    let (base_w, base_h) = aspect_dimensions(opts.aspect);
    let page_w = (base_w as f32) * 0.5;
    let page_h = (base_h as f32) * 0.5;

    let content_stream = format!("q\n{page_w:.2} 0 0 {page_h:.2} 0 0 cm\n/Im0 Do\nQ\n");
    let short_sha = &signed.sha256_hex[..signed.sha256_hex.len().min(16)];
    let pdf_title = pdf_escape_string(
        signed
            .payload
            .custom_title
            .as_deref()
            .unwrap_or("Rust-Z Verified PC Passport"),
    );
    let pdf_subject = pdf_escape_string(&format!(
        "SHA-256: {short_sha} | Generated {}",
        signed.payload.generated_at_utc
    ));

    let mut pdf = Vec::with_capacity(compressed_img.len() + 2048);
    // PDF 1.4 header + 4-byte high-bit binary comment
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = Vec::with_capacity(7);
    offsets.push(0); // Object 0 (free head)

    // 1 0 obj: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // 2 0 obj: Pages
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // 3 0 obj: Page
    offsets.push(pdf.len());
    let page_obj = format!(
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
    );
    pdf.extend_from_slice(page_obj.as_bytes());

    // 4 0 obj: Image XObject (FlateDecode RGB24)
    offsets.push(pdf.len());
    let img_header = format!(
        "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {img_w} /Height {img_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        compressed_img.len()
    );
    pdf.extend_from_slice(img_header.as_bytes());
    pdf.extend_from_slice(&compressed_img);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    // 5 0 obj: Page Content Stream
    offsets.push(pdf.len());
    let content_obj = format!(
        "5 0 obj\n<< /Length {} >>\nstream\n{content_stream}endstream\nendobj\n",
        content_stream.len()
    );
    pdf.extend_from_slice(content_obj.as_bytes());

    // 6 0 obj: Info Dictionary
    offsets.push(pdf.len());
    let info_obj = format!(
        "6 0 obj\n<< /Title ({pdf_title}) /Creator (Rust-Z v{}) /Subject ({pdf_subject}) >>\nendobj\n",
        pdf_escape_string(&signed.payload.app_version)
    );
    pdf.extend_from_slice(info_obj.as_bytes());

    // Cross-reference table
    let xref_offset = pdf.len();
    let obj_count = offsets.len();
    let mut xref = String::with_capacity(256);
    let _ = writeln!(xref, "xref");
    let _ = writeln!(xref, "0 {obj_count}");
    let _ = writeln!(xref, "0000000000 65535 f ");
    for off in &offsets[1..] {
        let _ = writeln!(xref, "{off:010} 00000 n ");
    }
    let _ = writeln!(xref, "trailer");
    let _ = writeln!(xref, "<< /Size {obj_count} /Root 1 0 R /Info 6 0 R >>");
    let _ = writeln!(xref, "startxref");
    let _ = writeln!(xref, "{xref_offset}");
    let _ = writeln!(xref, "%%EOF");
    pdf.extend_from_slice(xref.as_bytes());

    Ok(pdf)
}

fn pdf_escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}
