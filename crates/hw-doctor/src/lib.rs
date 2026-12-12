#![forbid(unsafe_code)]

use hw_model::{
    BuyerVerdict, DoctorFinding, DoctorReport, HealthScoreBreakdown, HealthSeverity, SystemSnapshot,
};

/// Evaluate a complete [`SystemSnapshot`] against all 14 automated Rig Doctor diagnostic rules,
/// compute a transparent weighted [`HealthScoreBreakdown`], and return a [`BuyerVerdict`].
pub fn evaluate_rig(snap: &SystemSnapshot) -> DoctorReport {
    let mut findings: Vec<DoctorFinding> = Vec::new();
    let mut total_checks: u32 = 0;
    let mut passed_checks: u32 = 0;

    let mut storage_score: i32 = 100;
    let mut memory_pcie_score: i32 = 100;
    let mut thermals_score: i32 = 100;
    let mut security_score: i32 = 100;

    // -------------------------------------------------------------------------
    // Rule 1: FAKE_GPU (Critical)
    // -------------------------------------------------------------------------
    if !snap.gpus.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for gpu in &snap.gpus {
            let db_reason = hw_db::detect_fake_gpu(&gpu.name, gpu.vendor_id, gpu.device_id);
            if gpu.fake_gpu_suspected || db_reason.is_some() {
                flagged = true;
                let reason = gpu
                    .fake_gpu_reason
                    .clone()
                    .or(db_reason)
                    .unwrap_or_else(|| {
                        format!(
                            "PCI ID {:04X}:{:04X} does not match claimed GPU '{}'",
                            gpu.vendor_id, gpu.device_id, gpu.name
                        )
                    });
                findings.push(DoctorFinding {
                    code: "FAKE_GPU".into(),
                    title: format!("Suspected Counterfeit / Flashed GPU ({})", gpu.name),
                    category: "GPU".into(),
                    severity: HealthSeverity::Critical,
                    detail: format!(
                        "{} (PCI {:04X}:{:04X}): {}.",
                        gpu.name, gpu.vendor_id, gpu.device_id, reason
                    ),
                    fix_hint: "Do NOT buy or keep this GPU. The VBIOS appears flashed onto an older silicon die; return or reject immediately.".into(),
                });
                memory_pcie_score -= 90;
                security_score -= 60;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 2: GPU_MISSING_ROPS (Critical)
    // -------------------------------------------------------------------------
    if !snap.gpus.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for gpu in &snap.gpus {
            let expected = gpu
                .expected_rops
                .or_else(|| hw_db::lookup_gpu(gpu.vendor_id, gpu.device_id).map(|e| e.rops));
            if let (Some(actual), Some(exp)) = (gpu.rops, expected)
                && actual < exp
            {
                flagged = true;
                let missing = exp - actual;
                findings.push(DoctorFinding {
                    code: "GPU_MISSING_ROPS".into(),
                    title: format!("Missing GPU ROPs Detected ({actual}/{exp})"),
                    category: "GPU".into(),
                    severity: HealthSeverity::Critical,
                    detail: format!(
                        "{} reports only {actual} active ROPs instead of the expected {exp} ROPs ({missing} missing — matches defective silicon / RTX 50-series RMA issue).",
                        gpu.name
                    ),
                    fix_hint: "Initiate a manufacturer/retailer warranty RMA replacement immediately, or walk away from a used purchase.".into(),
                });
                memory_pcie_score -= 70;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 3: SSD_CRITICAL_SMART (Critical)
    // -------------------------------------------------------------------------
    if !snap.drives.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        let mut worst_wear_penalty: i32 = 0;

        for drive in &snap.drives {
            let mut reasons = Vec::new();
            if drive.critical_warning_bits != 0 {
                reasons.push(format!(
                    "critical warning bits 0x{:02X}",
                    drive.critical_warning_bits
                ));
                storage_score -= 75;
            }
            if let Some(errors) = drive.media_errors
                && errors > 0
            {
                reasons.push(format!("{errors} uncorrectable media/integrity errors"));
                storage_score -= 65;
            }
            if let Some(health) = drive.health_pct {
                if health < 15 {
                    reasons.push(format!("remaining endurance critically low ({health}%)"));
                    storage_score -= 85;
                } else if health < 50 {
                    worst_wear_penalty = worst_wear_penalty.max((100 - i32::from(health)) / 2);
                } else if health < 80 {
                    worst_wear_penalty = worst_wear_penalty.max((85 - i32::from(health)) / 2);
                } else if health < 95 {
                    worst_wear_penalty = worst_wear_penalty.max((100 - i32::from(health)) / 5);
                }
            }

            if !reasons.is_empty() {
                flagged = true;
                findings.push(DoctorFinding {
                    code: "SSD_CRITICAL_SMART".into(),
                    title: format!("Critical Storage SMART Failure ({})", drive.model),
                    category: "Storage".into(),
                    severity: HealthSeverity::Critical,
                    detail: format!(
                        "Drive #{} '{}' ({}) reported critical SMART faults: {}.",
                        drive.disk_index,
                        drive.model,
                        drive.interface,
                        reasons.join(", ")
                    ),
                    fix_hint: "Back up all data immediately and replace this drive; imminent data loss or read-only lockdown is likely.".into(),
                });
            }
        }

        storage_score -= worst_wear_penalty;
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 4: GPU_THERMAL_THROTTLING (Critical / Caution)
    // -------------------------------------------------------------------------
    if !snap.gpus.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for gpu in &snap.gpus {
            let thrm_cap = gpu.perf_cap_reason.as_deref().is_some_and(|r| {
                let lower = r.to_ascii_lowercase();
                lower == "thrm" || lower.contains("thrm") || lower.contains("thermal")
            });
            let hotspot_delta = match (gpu.temp_c, gpu.hotspot_temp_c) {
                (Some(t), Some(h)) => Some(h - t),
                _ => None,
            };
            let high_delta = hotspot_delta.is_some_and(|d| d > 25.0);
            let high_temp = gpu.temp_c.is_some_and(|t| t >= 85.0);

            if thrm_cap || high_delta || high_temp {
                flagged = true;
                let severe = thrm_cap
                    || gpu.temp_c.is_some_and(|t| t >= 90.0)
                    || hotspot_delta.is_some_and(|d| d > 30.0)
                    || (high_temp && high_delta);
                let severity = if severe {
                    thermals_score -= 60;
                    HealthSeverity::Critical
                } else {
                    thermals_score -= 25;
                    HealthSeverity::Caution
                };

                let mut causes = Vec::new();
                if thrm_cap {
                    causes.push(format!(
                        "active thermal perf cap ('{}')",
                        gpu.perf_cap_reason.as_deref().unwrap_or("Thrm")
                    ));
                }
                if let Some(t) = gpu.temp_c
                    && t >= 85.0
                {
                    causes.push(format!("core temperature {t:.1}°C (>= 85°C)"));
                }
                if let Some(delta) = hotspot_delta
                    && delta > 25.0
                {
                    causes.push(format!(
                        "hotspot delta {delta:.1}°C (> 25°C, indicates dried paste or poor cooler contact)"
                    ));
                }

                findings.push(DoctorFinding {
                    code: "GPU_THERMAL_THROTTLING".into(),
                    title: if severe {
                        format!("Severe GPU Thermal Throttling ({})", gpu.name)
                    } else {
                        format!("Elevated GPU Temperatures / Hotspot Delta ({})", gpu.name)
                    },
                    category: "Thermal".into(),
                    severity,
                    detail: format!("{}: {}.", gpu.name, causes.join("; ")),
                    fix_hint: "Clean fans/heatsink, check case airflow, and repaste GPU die/thermal pads (especially if hotspot delta exceeds 25°C).".into(),
                });
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // Also account for elevated live CPU temperature in thermal score.
    if let Some(cpu_temp) = snap.cpu.temp_c {
        if cpu_temp >= 90.0 {
            thermals_score -= 25;
        } else if cpu_temp >= 80.0 {
            thermals_score -= 10;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 5: CORPORATE_MDM_ENROLLED (Critical)
    // -------------------------------------------------------------------------
    total_checks += 1;
    if snap.motherboard.mdm_enrolled {
        let provider = snap
            .motherboard
            .mdm_provider
            .as_deref()
            .unwrap_or("Unknown Enterprise MDM");
        findings.push(DoctorFinding {
            code: "CORPORATE_MDM_ENROLLED".into(),
            title: "Corporate MDM / Autopilot Enrollment Detected".into(),
            category: "Security".into(),
            severity: HealthSeverity::Critical,
            detail: format!(
                "System reports active enterprise MDM enrollment (provider: {provider}). Device may belong to an organization and remain remotely lockable or Autopilot-bound after Windows reset."
            ),
            fix_hint: "Walk away unless the seller provides proof that IT has permanently deregistered the hardware hash from Intune/Autopilot/MDM.".into(),
        });
        security_score -= 90;
    } else {
        passed_checks += 1;
    }

    // -------------------------------------------------------------------------
    // Rule 6: RAM_XMP_EXPO_DISABLED (Caution)
    // -------------------------------------------------------------------------
    total_checks += 1;
    if snap.memory.configured_mts > 0
        && snap.memory.rated_max_mts > snap.memory.configured_mts.saturating_add(200)
    {
        findings.push(DoctorFinding {
            code: "RAM_XMP_EXPO_DISABLED".into(),
            title: format!(
                "RAM Running Below Rated Speed ({} vs {} MT/s)",
                snap.memory.configured_mts, snap.memory.rated_max_mts
            ),
            category: "Memory".into(),
            severity: HealthSeverity::Caution,
            detail: format!(
                "{} memory is configured at {} MT/s while modules are rated for {} MT/s (XMP/EXPO/DOCP profile appears disabled).",
                snap.memory.mem_type, snap.memory.configured_mts, snap.memory.rated_max_mts
            ),
            fix_hint: "Enter UEFI/BIOS and enable XMP (Intel) or EXPO/DOCP (AMD) to restore full rated memory speed.".into(),
        });
        memory_pcie_score -= 20;
    } else {
        passed_checks += 1;
    }

    // -------------------------------------------------------------------------
    // Rule 7: RAM_SINGLE_CHANNEL (Caution)
    // -------------------------------------------------------------------------
    total_checks += 1;
    let misplaced_dimms = snap.memory.populated_slots >= 2 && snap.memory.active_channels <= 1;
    let lone_stick_in_multi_slot = snap.memory.populated_slots == 1 && snap.memory.total_slots >= 2;
    if misplaced_dimms || lone_stick_in_multi_slot {
        let detail = if misplaced_dimms {
            format!(
                "{} DIMMs are installed across {} slots, but only {} active memory channel is detected (sticks are likely placed in the same channel, e.g. A1+A2).",
                snap.memory.populated_slots, snap.memory.total_slots, snap.memory.active_channels
            )
        } else {
            format!(
                "Only 1 DIMM is populated out of {} slots, running in single-channel mode and cutting memory bandwidth in half.",
                snap.memory.total_slots
            )
        };
        findings.push(DoctorFinding {
            code: "RAM_SINGLE_CHANNEL".into(),
            title: "Memory Running in Single-Channel Mode".into(),
            category: "Memory".into(),
            severity: HealthSeverity::Caution,
            detail,
            fix_hint: if misplaced_dimms {
                "Move DIMMs into alternating dual-channel slots (typically A2 and B2 per motherboard manual).".into()
            } else {
                "Install a matching second memory module to unlock dual-channel bandwidth.".into()
            },
        });
        memory_pcie_score -= 25;
    } else {
        passed_checks += 1;
    }

    // -------------------------------------------------------------------------
    // Rule 8: GPU_PCIE_DOWNGRADE (Caution)
    // -------------------------------------------------------------------------
    let discrete_gpus: Vec<_> = snap.gpus.iter().filter(|g| !g.is_integrated).collect();
    if !discrete_gpus.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for gpu in &discrete_gpus {
            if let (Some(cur_w), Some(max_w)) = (gpu.pcie_current_width, gpu.pcie_max_width)
                && cur_w > 0
                && cur_w < max_w
            {
                flagged = true;
                findings.push(DoctorFinding {
                    code: "GPU_PCIE_DOWNGRADE".into(),
                    title: format!("GPU PCIe Link Width Downgraded (x{cur_w} vs x{max_w})"),
                    category: "GPU".into(),
                    severity: HealthSeverity::Caution,
                    detail: format!(
                        "{} is negotiating PCIe x{cur_w} instead of its maximum x{max_w} link width (current Gen {:?} / max Gen {:?}).",
                        gpu.name, gpu.pcie_current_gen, gpu.pcie_max_gen
                    ),
                    fix_hint: "Ensure the GPU is in the primary top x16 slot, reseat the card, and check BIOS PCIe bifurcation or M.2 lane-sharing rules.".into(),
                });
                memory_pcie_score -= 20;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 9: NVME_PCIE_DOWNGRADE (Caution)
    // -------------------------------------------------------------------------
    let nvme_drives: Vec<_> = snap
        .drives
        .iter()
        .filter(|d| d.interface.eq_ignore_ascii_case("NVMe"))
        .collect();
    if !nvme_drives.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for drive in &nvme_drives {
            let gen_down = match (drive.pcie_current_gen, drive.pcie_max_gen) {
                (Some(cur), Some(max)) => cur > 0 && cur < max,
                _ => false,
            };
            let width_down = match (drive.pcie_current_width, drive.pcie_max_width) {
                (Some(cur), Some(max)) => cur > 0 && cur < max,
                _ => false,
            };
            if gen_down || width_down {
                flagged = true;
                findings.push(DoctorFinding {
                    code: "NVME_PCIE_DOWNGRADE".into(),
                    title: format!("NVMe SSD PCIe Link Downgraded ({})", drive.model),
                    category: "Storage".into(),
                    severity: HealthSeverity::Caution,
                    detail: format!(
                        "{} is running at PCIe {}.0 x{} instead of its rated PCIe {}.0 x{}.",
                        drive.model,
                        drive.pcie_current_gen.unwrap_or(0),
                        drive.pcie_current_width.unwrap_or(0),
                        drive.pcie_max_gen.unwrap_or(0),
                        drive.pcie_max_width.unwrap_or(0),
                    ),
                    fix_hint: "Move the NVMe SSD into a primary CPU-attached M.2 slot or check BIOS M.2 PCIe generation/lane sharing settings.".into(),
                });
                storage_score -= 10;
                memory_pcie_score -= 15;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 10: REBAR_DISABLED (Info)
    // -------------------------------------------------------------------------
    if !discrete_gpus.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for gpu in &discrete_gpus {
            if gpu.rebar_enabled == Some(false) {
                flagged = true;
                findings.push(DoctorFinding {
                    code: "REBAR_DISABLED".into(),
                    title: format!("Resizable BAR Disabled ({})", gpu.name),
                    category: "GPU".into(),
                    severity: HealthSeverity::Info,
                    detail: format!(
                        "Resizable BAR / Smart Access Memory is disabled on {}, leaving 3–10% gaming performance on the table in modern titles.",
                        gpu.name
                    ),
                    fix_hint: "Enable 'Above 4G Decoding' and 'Resizable BAR Support' in UEFI BIOS (requires UEFI boot with CSM disabled).".into(),
                });
                memory_pcie_score -= 5;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 11: BATTERY_DEGRADED (Caution / Critical)
    // -------------------------------------------------------------------------
    let battery_score: u8 = if snap.battery.present {
        total_checks += 1;
        let wear = snap.battery.wear_pct;
        let cycles = snap.battery.cycle_count;
        let high_cycles = cycles.is_some_and(|c| c >= 400);

        let mut score = snap.battery.health_pct.clamp(0.0, 100.0).round() as i32;

        if wear >= 40.0 {
            score -= 15;
            if high_cycles {
                score -= 10;
            }
            findings.push(DoctorFinding {
                code: "BATTERY_DEGRADED".into(),
                title: format!("Battery Severely Degraded ({wear:.1}% Wear)"),
                category: "Battery".into(),
                severity: HealthSeverity::Critical,
                detail: format!(
                    "Battery '{}' has lost {wear:.1}% of design capacity ({} / {} mWh, cycles: {}).",
                    snap.battery.name,
                    snap.battery.full_charge_capacity_mwh,
                    snap.battery.design_capacity_mwh,
                    cycles.map_or_else(|| "N/A".to_string(), |c| c.to_string())
                ),
                fix_hint: "Factor in immediate battery replacement cost ($60–$150) or walk away if battery life matters.".into(),
            });
        } else if wear >= 20.0 || high_cycles {
            if wear >= 20.0 {
                score -= 10;
            }
            if high_cycles {
                score -= 10;
            }
            findings.push(DoctorFinding {
                code: "BATTERY_DEGRADED".into(),
                title: format!("Battery Wear Elevated ({wear:.1}% Wear)"),
                category: "Battery".into(),
                severity: HealthSeverity::Caution,
                detail: format!(
                    "Battery '{}' shows noticeable aging: {wear:.1}% wear ({} / {} mWh), cycle count {}.",
                    snap.battery.name,
                    snap.battery.full_charge_capacity_mwh,
                    snap.battery.design_capacity_mwh,
                    cycles.map_or_else(|| "N/A".to_string(), |c| c.to_string())
                ),
                fix_hint: "Negotiate a discount for future battery replacement and enable 80% charge limiting in OEM utility.".into(),
            });
        } else {
            passed_checks += 1;
        }

        score.clamp(0, 100) as u8
    } else {
        100
    };

    // -------------------------------------------------------------------------
    // Rule 12: SSD_TBW_HOURS_ANOMALY (Caution)
    // -------------------------------------------------------------------------
    if !nvme_drives.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for drive in &nvme_drives {
            let daily_gb = match (drive.total_writes_gb, drive.power_on_hours) {
                (Some(writes_gb), Some(hours)) if hours >= 48 => {
                    let days = hours as f64 / 24.0;
                    Some(writes_gb / days)
                }
                _ => None,
            };
            let high_rate = daily_gb.is_some_and(|rate| rate > 500.0);
            let high_unsafe = drive.unsafe_shutdowns.is_some_and(|u| u > 100);

            if high_rate || high_unsafe {
                flagged = true;
                let mut reasons = Vec::new();
                if let Some(rate) = daily_gb
                    && rate > 500.0
                {
                    reasons.push(format!(
                        "abnormal write rate of {rate:.0} GB/day ({:.0} GB across {} power-on hours — possible Chia/plotting or heavy scratch workload)",
                        drive.total_writes_gb.unwrap_or(0.0),
                        drive.power_on_hours.unwrap_or(0)
                    ));
                }
                if let Some(unsafe_cnt) = drive.unsafe_shutdowns
                    && unsafe_cnt > 100
                {
                    reasons.push(format!(
                        "{unsafe_cnt} unsafe shutdowns (> 100, suggests frequent hard power-offs or system instability)"
                    ));
                }

                findings.push(DoctorFinding {
                    code: "SSD_TBW_HOURS_ANOMALY".into(),
                    title: format!("NVMe Endurance / Power-Loss Anomaly ({})", drive.model),
                    category: "Storage".into(),
                    severity: HealthSeverity::Caution,
                    detail: format!("{}: {}.", drive.model, reasons.join("; ")),
                    fix_hint: "Inspect SMART wear level closely, verify system stability/PSU health, and negotiate price if the SSD saw extreme write workloads.".into(),
                });
                storage_score -= 25;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 13: SSD_THERMAL_HISTORY (Caution)
    // -------------------------------------------------------------------------
    if !snap.drives.is_empty() {
        total_checks += 1;
        let mut flagged = false;
        for drive in &snap.drives {
            let warn_mins = drive.warning_temp_minutes.unwrap_or(0);
            let hot_now = drive.temp_c.is_some_and(|t| t >= 70.0);
            if warn_mins > 0 || hot_now {
                flagged = true;
                let mut reasons = Vec::new();
                if warn_mins > 0 {
                    reasons.push(format!(
                        "{warn_mins} cumulative minutes spent above warning composite temperature"
                    ));
                }
                if let Some(t) = drive.temp_c
                    && t >= 70.0
                {
                    reasons.push(format!("current temperature {t:.1}°C (>= 70°C)"));
                }
                findings.push(DoctorFinding {
                    code: "SSD_THERMAL_HISTORY".into(),
                    title: format!("SSD Overheating / Thermal Warning History ({})", drive.model),
                    category: "Thermal".into(),
                    severity: HealthSeverity::Caution,
                    detail: format!("{}: {}.", drive.model, reasons.join("; ")),
                    fix_hint: "Install an M.2 heatsink or thermal pad and verify airflow across the NVMe slot to prevent controller throttling.".into(),
                });
                thermals_score -= 20;
                storage_score -= 10;
            }
        }
        if !flagged {
            passed_checks += 1;
        }
    }

    // -------------------------------------------------------------------------
    // Rule 14a: WINDOWS_POWER_SAVER (Caution)
    // -------------------------------------------------------------------------
    total_checks += 1;
    let plan_lower = snap.battery.power_plan.to_ascii_lowercase();
    if plan_lower.contains("power saver") || plan_lower.contains("battery saver") {
        findings.push(DoctorFinding {
            code: "WINDOWS_POWER_SAVER".into(),
            title: "Windows Power Saver Plan Active".into(),
            category: "CPU".into(),
            severity: HealthSeverity::Caution,
            detail: format!(
                "Active Windows power plan is '{}', which restricts CPU turbo boost clocks and degrades benchmark and real-world responsiveness.",
                snap.battery.power_plan
            ),
            fix_hint: "Switch the Windows power plan to 'Balanced' or 'High Performance' before benchmarking or gaming.".into(),
        });
        memory_pcie_score -= 10;
    } else {
        passed_checks += 1;
    }

    // -------------------------------------------------------------------------
    // Rule 14b: SECURITY_POSTURE (Info)
    // -------------------------------------------------------------------------
    total_checks += 1;
    let mut sec_gaps = Vec::new();
    if snap.motherboard.secure_boot == Some(false) {
        sec_gaps.push("Secure Boot is disabled");
        security_score -= 10;
    }
    if snap.motherboard.tpm_present == Some(false) {
        sec_gaps.push("TPM 2.0 is disabled or absent");
        security_score -= 10;
    }
    if !snap.motherboard.uefi_boot {
        security_score -= 5;
    }

    if !sec_gaps.is_empty() {
        findings.push(DoctorFinding {
            code: "SECURITY_POSTURE".into(),
            title: "Platform Security Feature(s) Disabled".into(),
            category: "Security".into(),
            severity: HealthSeverity::Info,
            detail: format!(
                "{}. Modern games (e.g. Vanguard/FACEIT) and Windows 11 security features rely on Secure Boot and TPM 2.0.",
                sec_gaps.join("; ")
            ),
            fix_hint: "Enable UEFI Secure Boot and fTPM/PTT (TPM 2.0) in motherboard firmware settings.".into(),
        });
    } else {
        passed_checks += 1;
    }

    // -------------------------------------------------------------------------
    // Sort findings: Critical -> Caution -> Info -> Optimal
    // -------------------------------------------------------------------------
    findings.sort_by_key(|f| match f.severity {
        HealthSeverity::Critical => 0,
        HealthSeverity::Caution => 1,
        HealthSeverity::Info => 2,
        HealthSeverity::Optimal => 3,
    });

    // -------------------------------------------------------------------------
    // Weighted Health Score Breakdown (auto-reweighted when desktop has no battery)
    // -------------------------------------------------------------------------
    let storage = storage_score.clamp(0, 100) as u8;
    let memory_pcie = memory_pcie_score.clamp(0, 100) as u8;
    let thermals = thermals_score.clamp(0, 100) as u8;
    let security_firmware = security_score.clamp(0, 100) as u8;

    let raw_overall = if snap.battery.present {
        0.25 * f64::from(storage)
            + 0.25 * f64::from(memory_pcie)
            + 0.20 * f64::from(thermals)
            + 0.15 * f64::from(battery_score)
            + 0.15 * f64::from(security_firmware)
    } else {
        // Re-weight across the 4 non-battery pillars (base sum = 0.85 -> normalized to 1.00)
        (0.25 * f64::from(storage)
            + 0.25 * f64::from(memory_pcie)
            + 0.20 * f64::from(thermals)
            + 0.15 * f64::from(security_firmware))
            / 0.85
    };

    let critical_count = findings
        .iter()
        .filter(|f| f.severity == HealthSeverity::Critical)
        .count();
    let caution_count = findings
        .iter()
        .filter(|f| f.severity == HealthSeverity::Caution)
        .count();

    let mut overall = raw_overall.round().clamp(0.0, 100.0) as u8;
    if critical_count > 0 {
        overall = overall.min(49);
    }

    let health = HealthScoreBreakdown {
        overall,
        storage,
        memory_pcie,
        thermals,
        battery: battery_score,
        security_firmware,
    };

    // -------------------------------------------------------------------------
    // Buyer Verdict
    // -------------------------------------------------------------------------
    let (verdict, verdict_summary) = if critical_count > 0 {
        let critical_titles: Vec<&str> = findings
            .iter()
            .filter(|f| f.severity == HealthSeverity::Critical)
            .map(|f| f.title.as_str())
            .take(3)
            .collect();
        (
            BuyerVerdict::WalkAway,
            format!(
                "WALK AWAY — {} critical defect(s) found ({}). Score {}/100.",
                critical_count,
                critical_titles.join("; "),
                overall
            ),
        )
    } else if overall < 80 || caution_count >= 2 {
        let caution_titles: Vec<&str> = findings
            .iter()
            .filter(|f| f.severity == HealthSeverity::Caution)
            .map(|f| f.title.as_str())
            .take(3)
            .collect();
        let detail = if caution_titles.is_empty() {
            "overall health score below 80".to_string()
        } else {
            caution_titles.join("; ")
        };
        (
            BuyerVerdict::Negotiate,
            format!(
                "NEGOTIATE — {caution_count} caution item(s) ({detail}). Health score {overall}/100."
            ),
        )
    } else {
        (
            BuyerVerdict::Buy,
            format!(
                "BUY — Clean hardware bill of health ({passed_checks}/{total_checks} checks passed, score {overall}/100)."
            ),
        )
    };

    DoctorReport {
        health,
        verdict,
        verdict_summary,
        passed_checks,
        total_checks,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hw_model::mock_snapshot;

    #[test]
    fn healthy_rig_scores_buy_above_95() {
        let snap = mock_snapshot();
        let report = evaluate_rig(&snap);

        assert_eq!(report.verdict, BuyerVerdict::Buy);
        assert!(
            report.health.overall >= 95,
            "expected overall >= 95, got {}",
            report.health.overall
        );
        assert!(
            report.findings.is_empty(),
            "expected no findings: {:?}",
            report.findings
        );
        assert_eq!(report.passed_checks, report.total_checks);
    }

    #[test]
    fn desktop_without_battery_reweights_cleanly() {
        let mut snap = mock_snapshot();
        snap.battery.present = false;
        snap.battery.wear_pct = 90.0; // Should be ignored when not present
        snap.battery.health_pct = 10.0;

        let report = evaluate_rig(&snap);
        assert_eq!(report.verdict, BuyerVerdict::Buy);
        assert_eq!(report.health.overall, 100);
        assert_eq!(report.health.battery, 100);
        assert!(report.findings.is_empty());
    }

    #[test]
    fn xmp_off_single_channel_degraded_battery_is_negotiate() {
        let mut snap = mock_snapshot();
        // XMP/EXPO disabled (4800 vs rated 6000)
        snap.memory.configured_mts = 4800;
        snap.memory.rated_max_mts = 6000;
        // Single channel (2 populated slots in 1 active channel)
        snap.memory.populated_slots = 2;
        snap.memory.active_channels = 1;
        // Degraded battery (caution tier: 26% wear, 450 cycles)
        snap.battery.wear_pct = 26.0;
        snap.battery.health_pct = 74.0;
        snap.battery.cycle_count = Some(450);

        let report = evaluate_rig(&snap);

        assert_eq!(report.verdict, BuyerVerdict::Negotiate);
        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"RAM_XMP_EXPO_DISABLED"));
        assert!(codes.contains(&"RAM_SINGLE_CHANNEL"));
        assert!(codes.contains(&"BATTERY_DEGRADED"));
        assert!(report.health.memory_pcie < 70);
        assert!(report.health.battery < 70);
    }

    #[test]
    fn fake_gpu_missing_rops_and_mdm_is_walk_away() {
        let mut snap = mock_snapshot();
        snap.gpus[0].fake_gpu_suspected = true;
        snap.gpus[0].fake_gpu_reason = Some("GF106 Fermi die flashed as RTX 4080".into());
        snap.gpus[0].rops = Some(104);
        snap.gpus[0].expected_rops = Some(112);
        snap.motherboard.mdm_enrolled = true;
        snap.motherboard.mdm_provider = Some("Microsoft Intune".into());

        let report = evaluate_rig(&snap);

        assert_eq!(report.verdict, BuyerVerdict::WalkAway);
        assert!(report.health.overall <= 49);
        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"FAKE_GPU"));
        assert!(codes.contains(&"GPU_MISSING_ROPS"));
        assert!(codes.contains(&"CORPORATE_MDM_ENROLLED"));
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.severity == HealthSeverity::Critical)
        );
    }

    #[test]
    fn remaining_rules_trigger_accurately() {
        let mut snap = mock_snapshot();
        // Rule 3: SSD critical SMART
        snap.drives[0].critical_warning_bits = 0x04;
        snap.drives[0].media_errors = Some(3);
        snap.drives[0].health_pct = Some(10);
        // Rule 4: GPU thermal throttling
        snap.gpus[0].perf_cap_reason = Some("Thrm".into());
        snap.gpus[0].temp_c = Some(88.0);
        snap.gpus[0].hotspot_temp_c = Some(116.0);
        // Rule 8: GPU PCIe downgrade
        snap.gpus[0].pcie_current_width = Some(8);
        snap.gpus[0].pcie_max_width = Some(16);
        // Rule 9: NVMe PCIe downgrade
        snap.drives[0].pcie_current_gen = Some(3);
        snap.drives[0].pcie_max_gen = Some(4);
        // Rule 10: ReBAR disabled
        snap.gpus[0].rebar_enabled = Some(false);
        // Rule 12: SSD TBW / unsafe shutdowns anomaly
        snap.drives[0].total_writes_gb = Some(60_000.0);
        snap.drives[0].power_on_hours = Some(240); // 6000 GB/day
        snap.drives[0].unsafe_shutdowns = Some(150);
        // Rule 13: SSD thermal history
        snap.drives[0].warning_temp_minutes = Some(12);
        snap.drives[0].temp_c = Some(74.0);
        // Rule 14a & 14b: Power saver & Security posture
        snap.battery.power_plan = "Power Saver".into();
        snap.motherboard.secure_boot = Some(false);
        snap.motherboard.tpm_present = Some(false);

        let report = evaluate_rig(&snap);
        assert_eq!(report.verdict, BuyerVerdict::WalkAway);

        let codes: Vec<&str> = report.findings.iter().map(|f| f.code.as_str()).collect();
        for expected in [
            "SSD_CRITICAL_SMART",
            "GPU_THERMAL_THROTTLING",
            "GPU_PCIE_DOWNGRADE",
            "NVME_PCIE_DOWNGRADE",
            "REBAR_DISABLED",
            "SSD_TBW_HOURS_ANOMALY",
            "SSD_THERMAL_HISTORY",
            "WINDOWS_POWER_SAVER",
            "SECURITY_POSTURE",
        ] {
            assert!(
                codes.contains(&expected),
                "missing rule {expected} in {codes:?}"
            );
        }

        // Verify findings are sorted Critical -> Caution -> Info
        let severities: Vec<u8> = report
            .findings
            .iter()
            .map(|f| match f.severity {
                HealthSeverity::Critical => 0,
                HealthSeverity::Caution => 1,
                HealthSeverity::Info => 2,
                HealthSeverity::Optimal => 3,
            })
            .collect();
        assert!(severities.windows(2).all(|w| w[0] <= w[1]));
    }
}
