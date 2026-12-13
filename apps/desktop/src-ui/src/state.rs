use crate::tauri_api::{
    self, CpuBenchResult, DiskBenchResult, DoctorReport, LiveTelemetrySample, MemoryBenchResult,
    SystemSnapshot,
};
use leptos::prelude::*;
use std::collections::VecDeque;

pub const MAX_HISTORY: usize = 180;

#[derive(Debug, Clone, PartialEq)]
pub struct BenchHistoryEntry {
    pub kind: String,
    pub label: String,
    pub primary_metric: String,
    pub secondary_metric: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Overview,
    CpuBoard,
    Memory,
    Graphics,
    Storage,
    BatteryPower,
    Sensors,
    Benchmarks,
    Passport,
}

impl NavTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::CpuBoard => "CPU & Board",
            Self::Memory => "Memory",
            Self::Graphics => "Graphics",
            Self::Storage => "Storage",
            Self::BatteryPower => "Battery & Power",
            Self::Sensors => "Sensors Matrix",
            Self::Benchmarks => "Bench & Stress",
            Self::Passport => "PC Passport",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            Self::Overview => "1",
            Self::CpuBoard => "2",
            Self::Memory => "3",
            Self::Graphics => "4",
            Self::Storage => "5",
            Self::BatteryPower => "6",
            Self::Sensors => "7",
            Self::Benchmarks => "8",
            Self::Passport => "9",
        }
    }

    pub fn from_digit(key: &str) -> Option<Self> {
        match key {
            "1" => Some(Self::Overview),
            "2" => Some(Self::CpuBoard),
            "3" => Some(Self::Memory),
            "4" => Some(Self::Graphics),
            "5" => Some(Self::Storage),
            "6" => Some(Self::BatteryPower),
            "7" => Some(Self::Sensors),
            "8" => Some(Self::Benchmarks),
            "9" => Some(Self::Passport),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTheme {
    Obsidian,
    Lab,
}

impl UiTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Lab => "lab",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Obsidian => Self::Lab,
            Self::Lab => Self::Obsidian,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TelemetryHistory {
    pub cpu_load: VecDeque<f32>,
    pub cpu_temp: VecDeque<f32>,
    pub cpu_clock_ghz: VecDeque<f32>,
    pub ram_pct: VecDeque<f32>,
    pub gpu_temp: VecDeque<f32>,
    pub gpu_hotspot: VecDeque<f32>,
    pub gpu_clock_mhz: VecDeque<f32>,
    pub gpu_power_w: VecDeque<f32>,
    pub gpu_fan_pct: VecDeque<f32>,
    pub gpu_load_pct: VecDeque<f32>,
    pub gpu_vram_gb: VecDeque<f32>,
    pub ssd_temp: VecDeque<f32>,
    pub battery_power_w: VecDeque<f32>,
}

fn push_ring(q: &mut VecDeque<f32>, v: f32) {
    if q.len() >= MAX_HISTORY {
        q.pop_front();
    }
    q.push_back(v);
}

impl TelemetryHistory {
    pub fn push_sample(&mut self, s: &LiveTelemetrySample) {
        push_ring(&mut self.cpu_load, s.cpu_usage_pct);
        if let Some(t) = s.cpu_temp_c {
            push_ring(&mut self.cpu_temp, t);
        }
        push_ring(&mut self.cpu_clock_ghz, s.cpu_clock_mhz / 1000.0);
        let ram_pct = if s.ram_total_mb > 0 {
            (s.ram_used_mb as f32 / s.ram_total_mb as f32) * 100.0
        } else {
            0.0
        };
        push_ring(&mut self.ram_pct, ram_pct);
        if let Some(t) = s.gpu_temp_c {
            push_ring(&mut self.gpu_temp, t);
        }
        if let Some(t) = s.gpu_hotspot_c {
            push_ring(&mut self.gpu_hotspot, t);
        }
        if let Some(c) = s.gpu_clock_mhz {
            push_ring(&mut self.gpu_clock_mhz, c as f32);
        }
        if let Some(w) = s.gpu_power_w {
            push_ring(&mut self.gpu_power_w, w);
        }
        if let Some(f) = s.gpu_fan_pct {
            push_ring(&mut self.gpu_fan_pct, f as f32);
        }
        if let Some(l) = s.gpu_load_pct {
            push_ring(&mut self.gpu_load_pct, l);
        }
        if let Some(v) = s.gpu_vram_used_mb {
            push_ring(&mut self.gpu_vram_gb, v as f32 / 1024.0);
        }
        if let Some(t) = s.primary_ssd_temp_c {
            push_ring(&mut self.ssd_temp, t);
        }
        if let Some(w) = s.battery_power_w {
            push_ring(&mut self.battery_power_w, w);
        }
    }

    pub fn seed_from_snapshot(&mut self, snap: &SystemSnapshot) {
        if self.cpu_load.is_empty() {
            push_ring(&mut self.cpu_load, snap.cpu.usage_pct);
            push_ring(&mut self.cpu_clock_ghz, snap.cpu.live_clock_mhz / 1000.0);
            if let Some(t) = snap.cpu.temp_c {
                push_ring(&mut self.cpu_temp, t);
            }
            if snap.memory.total_mb > 0 {
                push_ring(
                    &mut self.ram_pct,
                    (snap.memory.used_mb as f32 / snap.memory.total_mb as f32) * 100.0,
                );
            }
            if let Some(gpu) = snap.gpus.first() {
                if let Some(t) = gpu.temp_c {
                    push_ring(&mut self.gpu_temp, t);
                }
                if let Some(t) = gpu.hotspot_temp_c {
                    push_ring(&mut self.gpu_hotspot, t);
                }
                if let Some(c) = gpu.core_clock_mhz {
                    push_ring(&mut self.gpu_clock_mhz, c as f32);
                }
                if let Some(w) = gpu.power_draw_w {
                    push_ring(&mut self.gpu_power_w, w);
                }
                if let Some(f) = gpu.fan_speed_pct {
                    push_ring(&mut self.gpu_fan_pct, f as f32);
                }
                if let Some(l) = gpu.load_pct {
                    push_ring(&mut self.gpu_load_pct, l);
                }
                if let Some(v) = gpu.vram_used_mb {
                    push_ring(&mut self.gpu_vram_gb, v as f32 / 1024.0);
                }
            }
            if let Some(d) = snap.drives.first()
                && let Some(t) = d.temp_c
            {
                push_ring(&mut self.ssd_temp, t);
            }
            if let Some(w) = snap.battery.power_rate_w {
                push_ring(&mut self.battery_power_w, w);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub active_tab: RwSignal<NavTab>,
    pub theme: RwSignal<UiTheme>,
    pub poll_ms: RwSignal<u32>,
    pub rail_collapsed: RwSignal<bool>,
    pub snapshot: RwSignal<Option<SystemSnapshot>>,
    pub doctor: RwSignal<Option<DoctorReport>>,
    pub live_sample: RwSignal<Option<LiveTelemetrySample>>,
    pub history: RwSignal<TelemetryHistory>,
    pub loading: RwSignal<bool>,
    pub error_banner: RwSignal<Option<String>>,
    pub toast: RwSignal<Option<(String, bool)>>,
    pub cpu_bench_result: RwSignal<Option<CpuBenchResult>>,
    pub disk_bench_result: RwSignal<Option<DiskBenchResult>>,
    pub mem_bench_result: RwSignal<Option<MemoryBenchResult>>,
    pub disk_running: RwSignal<bool>,
    pub cpu_running: RwSignal<bool>,
    pub mem_running: RwSignal<bool>,
    pub bench_history: RwSignal<Vec<BenchHistoryEntry>>,
    pub mini_hud_open: RwSignal<bool>,
    pub pin_cpu_bench: RwSignal<bool>,
    pub pin_disk_bench: RwSignal<bool>,
    pub selected_gpu_idx: RwSignal<usize>,
    pub selected_drive_idx: RwSignal<usize>,
    pub selected_dimm_idx: RwSignal<Option<usize>>,
    pub mask_serials_ui: RwSignal<bool>,
    gpu_auto_selected: RwSignal<bool>,
    drive_auto_selected: RwSignal<bool>,
}

const KEY_THEME: &str = "rustz_theme";
const KEY_POLL_MS: &str = "rustz_poll_ms";

impl AppState {
    pub fn init() -> Self {
        let initial_theme = match tauri_api::storage_get(KEY_THEME).as_deref() {
            Some("lab") => UiTheme::Lab,
            _ => UiTheme::Obsidian,
        };
        tauri_api::set_document_theme(initial_theme.as_str());
        let initial_dark = initial_theme == UiTheme::Obsidian;
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::set_window_theme(initial_dark).await;
        });

        let initial_poll = tauri_api::storage_get(KEY_POLL_MS)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&v| v == 0 || v == 1000 || v == 2000)
            .unwrap_or(1000);

        Self {
            active_tab: RwSignal::new(NavTab::Overview),
            theme: RwSignal::new(initial_theme),
            poll_ms: RwSignal::new(initial_poll),
            rail_collapsed: RwSignal::new(false),
            snapshot: RwSignal::new(None),
            doctor: RwSignal::new(None),
            live_sample: RwSignal::new(None),
            history: RwSignal::new(TelemetryHistory::default()),
            loading: RwSignal::new(true),
            error_banner: RwSignal::new(None),
            toast: RwSignal::new(None),
            cpu_bench_result: RwSignal::new(None),
            disk_bench_result: RwSignal::new(None),
            mem_bench_result: RwSignal::new(None),
            disk_running: RwSignal::new(false),
            cpu_running: RwSignal::new(false),
            mem_running: RwSignal::new(false),
            bench_history: RwSignal::new(Vec::new()),
            mini_hud_open: RwSignal::new(false),
            pin_cpu_bench: RwSignal::new(true),
            pin_disk_bench: RwSignal::new(true),
            selected_gpu_idx: RwSignal::new(0),
            selected_drive_idx: RwSignal::new(0),
            selected_dimm_idx: RwSignal::new(None),
            mask_serials_ui: RwSignal::new(true),
            gpu_auto_selected: RwSignal::new(false),
            drive_auto_selected: RwSignal::new(false),
        }
    }

    pub fn toggle_theme(&self) {
        let next = self.theme.get_untracked().toggle();
        self.theme.set(next);
        tauri_api::set_document_theme(next.as_str());
        tauri_api::storage_set(KEY_THEME, next.as_str());
        let dark = next == UiTheme::Obsidian;
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::set_window_theme(dark).await;
        });
    }

    pub fn set_poll(&self, ms: u32) {
        self.poll_ms.set(ms);
        tauri_api::storage_set(KEY_POLL_MS, &ms.to_string());
    }

    pub fn push_toast(&self, msg: impl Into<String>, is_error: bool) {
        let text = msg.into();
        self.toast.set(Some((text.clone(), is_error)));
        let toast_sig = self.toast;
        let expected = text;
        let _ = set_timeout_with_handle(
            move || {
                if let Some((cur, _)) = toast_sig.get_untracked()
                    && cur == expected
                {
                    toast_sig.set(None);
                }
            },
            std::time::Duration::from_millis(3600),
        );
    }

    pub fn refresh_all(&self) {
        let state = *self;
        state.loading.set(true);
        state.error_banner.set(None);
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::get_snapshot().await {
                Ok(snap) => {
                    // Auto-select first populated DIMM slot if none chosen yet
                    if state.selected_dimm_idx.get_untracked().is_none() {
                        let first_pop = snap
                            .memory
                            .slots
                            .iter()
                            .position(|s| s.populated)
                            .or_else(|| (!snap.memory.slots.is_empty()).then_some(0));
                        state.selected_dimm_idx.set(first_pop);
                    }
                    // Auto-select primary discrete GPU (matches backend live telemetry target)
                    if !state.gpu_auto_selected.get_untracked() && !snap.gpus.is_empty() {
                        let dgpu = snap
                            .gpus
                            .iter()
                            .position(|g| !g.is_integrated)
                            .unwrap_or(0);
                        state.selected_gpu_idx.set(dgpu);
                        state.gpu_auto_selected.set(true);
                    }
                    // Auto-select primary OS drive (C:) to match backend live SSD temp
                    if !state.drive_auto_selected.get_untracked() && !snap.drives.is_empty() {
                        let os_drive = snap
                            .drives
                            .iter()
                            .position(|d| {
                                d.drive_letters
                                    .iter()
                                    .any(|l| l.eq_ignore_ascii_case("C:"))
                            })
                            .unwrap_or(0);
                        state.selected_drive_idx.set(os_drive);
                        state.drive_auto_selected.set(true);
                    }
                    state.history.update(|h| h.seed_from_snapshot(&snap));
                    state.snapshot.set(Some(snap));
                }
                Err(e) => {
                    state
                        .error_banner
                        .set(Some(format!("Hardware probe failed: {e}")));
                }
            }
            match tauri_api::get_doctor_report().await {
                Ok(report) => state.doctor.set(Some(report)),
                Err(e) => {
                    if state.error_banner.get_untracked().is_none() {
                        state
                            .error_banner
                            .set(Some(format!("Rig Doctor unavailable: {e}")));
                    }
                }
            }
            state.loading.set(false);
        });
    }

    pub fn poll_once(&self) {
        let state = *self;
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(sample) = tauri_api::sample_live().await {
                state.history.update(|h| h.push_sample(&sample));
                state.live_sample.set(Some(sample));
            }
            if let Ok(hud_open) = tauri_api::is_mini_hud_open().await
                && state.mini_hud_open.get_untracked() != hud_open
            {
                state.mini_hud_open.set(hud_open);
            }
        });
    }

    pub fn reset_history(&self) {
        let latest = self.live_sample.get_untracked();
        self.history.update(|h| {
            *h = TelemetryHistory::default();
            if let Some(s) = latest.as_ref() {
                h.push_sample(s);
            }
        });
        self.push_toast("Telemetry min/max history cleared.", false);
    }

    pub fn record_bench_history(&self, entry: BenchHistoryEntry) {
        self.bench_history.update(|list| {
            list.insert(0, entry);
            if list.len() > 12 {
                list.truncate(12);
            }
        });
    }
}
