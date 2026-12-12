#![forbid(unsafe_code)]

pub mod export;
pub mod svg;
pub mod verify;

pub use export::{
    copy_png_to_clipboard, render_passport_pdf, render_passport_png, render_reddit_markdown,
};
pub use svg::render_passport_svg;
pub use verify::{
    PASSPORT_PNG_CHUNK_KEYWORD, PASSPORT_SCHEMA_VERSION, build_signed_passport,
    verify_passport_json, verify_passport_png,
};

#[cfg(test)]
mod tests {
    use super::*;
    use hw_model::{
        BuyerVerdict, CpuBenchResult, DiskBenchPreset, DiskBenchResult, DiskBenchRow,
        DoctorFinding, DoctorReport, FormFactor, HealthScoreBreakdown, HealthSeverity,
        PassportAspect, PassportOptions, PassportTheme, mock_snapshot,
    };

    fn sample_doctor() -> DoctorReport {
        DoctorReport {
            health: HealthScoreBreakdown {
                overall: 96,
                storage: 98,
                memory_pcie: 100,
                thermals: 94,
                battery: 91,
                security_firmware: 100,
            },
            verdict: BuyerVerdict::Buy,
            verdict_summary: "All hardware checks passed; verified clean silicon.".into(),
            passed_checks: 12,
            total_checks: 12,
            findings: vec![DoctorFinding {
                code: "OPTIMAL_ALL".into(),
                title: "Hardware Verified".into(),
                category: "Security".into(),
                severity: HealthSeverity::Optimal,
                detail: "UEFI, Secure Boot, TPM 2.0 active; zero MDM enrollment.".into(),
                fix_hint: String::new(),
            }],
        }
    }

    fn sample_cpu_bench() -> CpuBenchResult {
        CpuBenchResult {
            cpu_name: "AMD Ryzen 7 7800X3D".into(),
            threads_used: 16,
            single_core_score: 2145,
            multi_core_score: 17_820,
            mp_ratio: 8.31,
            integer_st: 2200,
            crypto_st: 2100,
            fp_matrix_st: 2150,
            cache_mem_st: 2130,
            elapsed_secs: 6.4,
            peak_temp_c: Some(74.0),
            references: Vec::new(),
        }
    }

    fn sample_disk_bench() -> DiskBenchResult {
        DiskBenchResult {
            target_path: "C:\\".into(),
            drive_model: "Samsung SSD 990 PRO 2TB".into(),
            preset: DiskBenchPreset::Quick,
            test_size_mib: 256,
            passes: 1,
            start_temp_c: Some(38.0),
            peak_temp_c: Some(47.0),
            thermal_warning: false,
            total_written_gb: 0.5,
            rows: vec![DiskBenchRow {
                label: "SEQ1M Q8T1".into(),
                description: "Sequential Peak".into(),
                block_kb: 1024,
                queue_depth: 8,
                threads: 1,
                random: false,
                read_mb_s: 7180.0,
                write_mb_s: 6640.0,
                read_iops: 7180.0,
                write_iops: 6640.0,
                read_avg_us: 110.0,
                write_avg_us: 120.0,
                read_p99_us: 240.0,
                write_p99_us: 260.0,
            }],
        }
    }

    #[test]
    fn all_themes_and_aspects_render_valid_pngs_and_verify() {
        let snap = mock_snapshot();
        let doctor = sample_doctor();
        let themes = [
            PassportTheme::Obsidian,
            PassportTheme::Cyber,
            PassportTheme::LabLight,
            PassportTheme::Receipt,
        ];
        let aspects = [PassportAspect::Landscape, PassportAspect::Portrait];

        for theme in themes {
            for aspect in aspects {
                let opts = PassportOptions {
                    theme,
                    aspect,
                    hide_serials: true,
                    include_benchmarks: true,
                    custom_title: Some("Gaming & Workstation Inspection".into()),
                };
                let signed = build_signed_passport(
                    &snap,
                    &doctor,
                    Some(sample_cpu_bench()),
                    Some(sample_disk_bench()),
                    &opts,
                );

                let png = render_passport_png(&signed, &opts)
                    .expect("PNG render should succeed for all themes and aspects");
                assert!(
                    png.starts_with(b"\x89PNG\r\n\x1a\n"),
                    "PNG signature missing for {theme:?}/{aspect:?}"
                );
                assert!(
                    png.len() > 4096,
                    "PNG unexpectedly small for {theme:?}/{aspect:?}: {} bytes",
                    png.len()
                );

                let verified = verify_passport_png(&png);
                assert!(
                    verified.valid,
                    "Embedded PNG verification failed for {theme:?}/{aspect:?}: {}",
                    verified.summary
                );
                assert_eq!(verified.expected_sha256, signed.sha256_hex);
                assert_eq!(verified.computed_sha256, signed.sha256_hex);
                assert!(verified.payload.is_some());
            }
        }
    }

    #[test]
    fn verify_catches_raw_byte_tamper_and_reencoded_payload_tamper() {
        let snap = mock_snapshot();
        let doctor = sample_doctor();
        let opts = PassportOptions::default();
        let signed = build_signed_passport(&snap, &doctor, None, None, &opts);

        // 1. Valid JSON verifies cleanly
        let json = serde_json::to_string(&signed).expect("serialize signed passport");
        let ok_res = verify_passport_json(&json);
        assert!(ok_res.valid);

        // 2. Tampered JSON payload fails SHA-256 verification
        let mut tampered = signed.clone();
        tampered.payload.doctor.health.overall = 100;
        let tampered_json = serde_json::to_string(&tampered).expect("serialize tampered passport");
        let bad_json_res = verify_passport_json(&tampered_json);
        assert!(!bad_json_res.valid);
        assert_ne!(bad_json_res.expected_sha256, bad_json_res.computed_sha256);

        // 3. Valid PNG verifies cleanly
        let png = render_passport_png(&signed, &opts).expect("render png");
        assert!(verify_passport_png(&png).valid);

        // 4. 1-byte tamper in raw PNG bytes fails cleanly
        let mut raw_tampered_png = png.clone();
        let mid = raw_tampered_png.len() / 2;
        raw_tampered_png[mid] ^= 0x01;
        let raw_bad = verify_passport_png(&raw_tampered_png);
        assert!(!raw_bad.valid, "1-byte PNG tamper must fail verification");

        // 5. Re-encoded PNG with valid PNG CRCs but tampered embedded JSON payload fails SHA-256
        let reencoded_tampered_png =
            render_passport_png(&tampered, &opts).expect("render tampered png");
        let payload_bad = verify_passport_png(&reencoded_tampered_png);
        assert!(
            !payload_bad.valid,
            "Re-encoded PNG with tampered payload must fail SHA-256 verification"
        );
        assert_ne!(payload_bad.expected_sha256, payload_bad.computed_sha256);
    }

    #[test]
    fn hide_serials_strips_hostname_and_serials_from_json_and_svg() {
        let snap = mock_snapshot();
        let raw_hostname = snap.os.hostname.clone();
        let raw_drive_serial = snap.drives[0].serial_number.clone();
        let raw_ram_serial = snap.memory.slots[1].serial_number.clone();
        let raw_battery_serial = snap.battery.serial_number.clone();

        assert!(!raw_hostname.is_empty());
        assert!(!raw_drive_serial.is_empty());
        assert!(!raw_ram_serial.is_empty());
        assert!(!raw_battery_serial.is_empty());

        let doctor = sample_doctor();
        let opts = PassportOptions {
            theme: PassportTheme::Receipt,
            aspect: PassportAspect::Portrait,
            hide_serials: true,
            include_benchmarks: false,
            custom_title: None,
        };

        let signed = build_signed_passport(&snap, &doctor, None, None, &opts);
        let json = serde_json::to_string(&signed).expect("serialize");
        let svg = render_passport_svg(&signed, &opts);

        for secret in [
            &raw_hostname,
            &raw_drive_serial,
            &raw_ram_serial,
            &raw_battery_serial,
        ] {
            assert!(
                !json.contains(secret.as_str()),
                "Redacted JSON leaked sensitive value: {secret}"
            );
            assert!(
                !svg.contains(secret.as_str()),
                "Redacted SVG leaked sensitive value: {secret}"
            );
        }

        // Also verify Obsidian Landscape SVG
        let obs_opts = PassportOptions {
            theme: PassportTheme::Obsidian,
            aspect: PassportAspect::Landscape,
            hide_serials: true,
            include_benchmarks: false,
            custom_title: None,
        };
        let obs_svg = render_passport_svg(&signed, &obs_opts);
        assert!(!obs_svg.contains(&raw_hostname));
        assert!(!obs_svg.contains(&raw_drive_serial));
    }

    #[test]
    fn desktop_mode_pdf_and_reddit_markdown_work() {
        let mut snap = mock_snapshot();
        snap.form_factor = FormFactor::Desktop;
        snap.battery.present = false;

        let doctor = sample_doctor();
        let opts = PassportOptions {
            theme: PassportTheme::Obsidian,
            aspect: PassportAspect::Landscape,
            hide_serials: true,
            include_benchmarks: true,
            custom_title: Some("Custom AM5 Build".into()),
        };

        let signed = build_signed_passport(
            &snap,
            &doctor,
            Some(sample_cpu_bench()),
            Some(sample_disk_bench()),
            &opts,
        );

        let svg = render_passport_svg(&signed, &opts);
        assert!(svg.contains("DESKTOP"));
        assert!(svg.contains("AC POWER"));

        let pdf = render_passport_pdf(&signed, &opts).expect("PDF render should succeed");
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        assert!(pdf.len() > 2048);

        let md = render_reddit_markdown(&signed);
        assert!(md.contains("AMD Ryzen 7 7800X3D"));
        assert!(md.contains("RTX 4080 SUPER"));
        assert!(md.contains("Samsung SSD 990 PRO 2TB"));
        assert!(md.contains("Desktop · AC Powered"));
        assert!(md.contains("SHA-256:"));
        assert!(md.contains(&signed.sha256_hex[..16]));
    }
}
