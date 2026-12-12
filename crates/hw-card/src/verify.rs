use std::io::Cursor;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::{SecondsFormat, Utc};
use hw_model::{
    CpuBenchResult, DiskBenchResult, DoctorReport, HwError, PassportOptions, PassportPayload,
    PassportVerifyResult, Result, SignedPassport, SystemSnapshot, redact_snapshot,
};
use sha2::{Digest, Sha256};

/// PNG `tEXt` chunk keyword storing the embedded signed PC Passport payload.
pub const PASSPORT_PNG_CHUNK_KEYWORD: &str = "RustZPassport";

/// Current canonical Passport payload schema version.
pub const PASSPORT_SCHEMA_VERSION: &str = "1.0.0";

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Compute lowercase hex-encoded SHA-256 digest of a byte slice.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

/// Produce canonical compact JSON for a `PassportPayload`.
pub(crate) fn canonical_payload_json(payload: &PassportPayload) -> Result<String> {
    serde_json::to_string(payload)
        .map_err(|e| HwError::Decode(format!("Failed to serialize passport payload: {e}")))
}

/// Encode a `SignedPassport` as ASCII Base64 of its UTF-8 JSON for PNG `tEXt` embedding.
pub(crate) fn encode_signed_passport_base64(signed: &SignedPassport) -> Result<String> {
    let json = serde_json::to_string(signed)
        .map_err(|e| HwError::Decode(format!("Failed to serialize signed passport: {e}")))?;
    Ok(BASE64_STANDARD.encode(json.as_bytes()))
}

/// Build a tamper-evident [`SignedPassport`] from hardware telemetry, doctor findings,
/// optional benchmarks, and export options.
///
/// When `opts.hide_serials` is `true`, hostname and drive/RAM/battery serials are
/// scrubbed via [`hw_model::redact_snapshot`] before hashing.
pub fn build_signed_passport(
    snap: &SystemSnapshot,
    doctor: &DoctorReport,
    cpu_bench: Option<CpuBenchResult>,
    disk_bench: Option<DiskBenchResult>,
    opts: &PassportOptions,
) -> SignedPassport {
    let snapshot = if opts.hide_serials {
        redact_snapshot(snap.clone())
    } else {
        snap.clone()
    };

    let (cpu_bench, disk_bench) = if opts.include_benchmarks {
        (cpu_bench, disk_bench)
    } else {
        (None, None)
    };

    let app_version = if snapshot.app_version.trim().is_empty() {
        env!("CARGO_PKG_VERSION").to_string()
    } else {
        snapshot.app_version.clone()
    };

    let generated_at_utc = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);

    let payload = PassportPayload {
        schema_version: PASSPORT_SCHEMA_VERSION.to_string(),
        app_version,
        generated_at_utc,
        custom_title: opts
            .custom_title
            .as_ref()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty()),
        snapshot,
        doctor: doctor.clone(),
        cpu_bench,
        disk_bench,
    };

    let canonical = canonical_payload_json(&payload).unwrap_or_default();
    let digest = sha256_hex(canonical.as_bytes());

    SignedPassport {
        payload,
        sha256_hex: digest,
    }
}

/// Verify a serialized [`SignedPassport`] JSON document by recomputing the SHA-256
/// digest of its canonical [`PassportPayload`] and checking for an exact match.
pub fn verify_passport_json(json_str: &str) -> PassportVerifyResult {
    let signed: SignedPassport = match serde_json::from_str(json_str) {
        Ok(s) => s,
        Err(err) => {
            return PassportVerifyResult {
                valid: false,
                expected_sha256: String::new(),
                computed_sha256: String::new(),
                summary: format!("Invalid passport JSON: {err}"),
                payload: None,
            };
        }
    };

    let canonical = match canonical_payload_json(&signed.payload) {
        Ok(c) => c,
        Err(err) => {
            return PassportVerifyResult {
                valid: false,
                expected_sha256: signed.sha256_hex,
                computed_sha256: String::new(),
                summary: format!("Failed to canonicalize payload: {err}"),
                payload: None,
            };
        }
    };

    let computed = sha256_hex(canonical.as_bytes());
    let valid = signed.sha256_hex.len() == 64 && computed == signed.sha256_hex;

    if valid {
        let score = signed.payload.doctor.health.overall;
        let summary = format!(
            "VERIFIED — SHA-256 ({}…) intact · Health {score}/100 · {}",
            &computed[..16],
            signed.payload.generated_at_utc
        );
        PassportVerifyResult {
            valid: true,
            expected_sha256: signed.sha256_hex,
            computed_sha256: computed,
            summary,
            payload: Some(signed.payload),
        }
    } else {
        PassportVerifyResult {
            valid: false,
            expected_sha256: signed.sha256_hex,
            computed_sha256: computed,
            summary:
                "TAMPERED — SHA-256 digest mismatch; passport payload was modified after signing."
                    .to_string(),
            payload: None,
        }
    }
}

/// Verify an exported Rust-Z Passport PNG by checking PNG integrity and validating
/// the embedded `tEXt` chunk `"RustZPassport"` (supports both Base64 and raw JSON).
pub fn verify_passport_png(png_bytes: &[u8]) -> PassportVerifyResult {
    if png_bytes.len() < PNG_SIGNATURE.len() || png_bytes[..8] != PNG_SIGNATURE {
        return PassportVerifyResult {
            valid: false,
            expected_sha256: String::new(),
            computed_sha256: String::new(),
            summary: "Invalid PNG file: missing PNG header signature.".to_string(),
            payload: None,
        };
    }

    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let mut reader = match decoder.read_info() {
        Ok(r) => r,
        Err(err) => {
            return PassportVerifyResult {
                valid: false,
                expected_sha256: String::new(),
                computed_sha256: String::new(),
                summary: format!("Corrupted or tampered PNG metadata: {err}"),
                payload: None,
            };
        }
    };

    // Decode the full image frame and finish reading trailing chunks so any 1-byte
    // tamper in IDAT, tEXt, or chunk CRCs is caught reliably.
    let buf_size = match reader.output_buffer_size() {
        Some(n) => n,
        None => {
            return PassportVerifyResult {
                valid: false,
                expected_sha256: String::new(),
                computed_sha256: String::new(),
                summary: "Invalid PNG dimensions: output buffer size overflow.".to_string(),
                payload: None,
            };
        }
    };

    let mut frame_buf = vec![0u8; buf_size];
    if let Err(err) = reader.next_frame(&mut frame_buf) {
        return PassportVerifyResult {
            valid: false,
            expected_sha256: String::new(),
            computed_sha256: String::new(),
            summary: format!("Corrupted or tampered PNG image data: {err}"),
            payload: None,
        };
    }

    if let Err(err) = reader.finish() {
        return PassportVerifyResult {
            valid: false,
            expected_sha256: String::new(),
            computed_sha256: String::new(),
            summary: format!("Corrupted or tampered PNG trailing chunks: {err}"),
            payload: None,
        };
    }

    let info = reader.info();
    let raw_text = extract_passport_chunk_text(info);

    let Some(chunk_value) = raw_text else {
        return PassportVerifyResult {
            valid: false,
            expected_sha256: String::new(),
            computed_sha256: String::new(),
            summary: format!(
                "No embedded '{PASSPORT_PNG_CHUNK_KEYWORD}' proof chunk found in PNG."
            ),
            payload: None,
        };
    };

    let trimmed = chunk_value.trim();
    let json_str = if trimmed.starts_with('{') {
        trimmed.to_string()
    } else {
        let decoded = match BASE64_STANDARD.decode(trimmed) {
            Ok(bytes) => bytes,
            Err(err) => {
                return PassportVerifyResult {
                    valid: false,
                    expected_sha256: String::new(),
                    computed_sha256: String::new(),
                    summary: format!("Tampered or invalid Base64 passport chunk: {err}"),
                    payload: None,
                };
            }
        };
        match String::from_utf8(decoded) {
            Ok(s) => s,
            Err(err) => {
                return PassportVerifyResult {
                    valid: false,
                    expected_sha256: String::new(),
                    computed_sha256: String::new(),
                    summary: format!("Tampered passport chunk is not valid UTF-8: {err}"),
                    payload: None,
                };
            }
        }
    };

    verify_passport_json(&json_str)
}

fn extract_passport_chunk_text(info: &png::Info<'_>) -> Option<String> {
    for chunk in &info.uncompressed_latin1_text {
        if chunk.keyword == PASSPORT_PNG_CHUNK_KEYWORD {
            return Some(chunk.text.clone());
        }
    }
    for chunk in &info.compressed_latin1_text {
        if chunk.keyword == PASSPORT_PNG_CHUNK_KEYWORD
            && let Ok(text) = chunk.get_text()
        {
            return Some(text);
        }
    }
    for chunk in &info.utf8_text {
        if chunk.keyword == PASSPORT_PNG_CHUNK_KEYWORD
            && let Ok(text) = chunk.get_text()
        {
            return Some(text);
        }
    }
    None
}
