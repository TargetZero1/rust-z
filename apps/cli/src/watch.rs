#![forbid(unsafe_code)]

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use hw_decode::WindowsHardwareBackend;
use hw_doctor::evaluate_rig;
use hw_model::HardwareBackend;
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph, Sparkline},
};
use std::collections::VecDeque;
use std::io;
use std::time::{Duration, Instant};

pub fn run_watch_tui(interval_ms: u64) -> hw_model::Result<()> {
    let backend = WindowsHardwareBackend::new();
    let snap = backend.snapshot()?;
    let doctor = evaluate_rig(&snap);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let term_backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(term_backend)?;

    let tick = Duration::from_millis(interval_ms.clamp(250, 5000));
    let mut last_tick = Instant::now()
        .checked_sub(tick)
        .unwrap_or_else(Instant::now);
    let mut cpu_hist: VecDeque<u64> = VecDeque::with_capacity(60);
    let mut gpu_hist: VecDeque<u64> = VecDeque::with_capacity(60);
    let mut latest = backend.sample_live()?;

    let res: hw_model::Result<()> = (|| {
        loop {
            if last_tick.elapsed() >= tick {
                if let Ok(sample) = backend.sample_live() {
                    cpu_hist.push_back(sample.cpu_usage_pct.clamp(0.0, 100.0) as u64);
                    if cpu_hist.len() > 60 {
                        cpu_hist.pop_front();
                    }
                    gpu_hist.push_back(sample.gpu_temp_c.unwrap_or(0.0).clamp(0.0, 110.0) as u64);
                    if gpu_hist.len() > 60 {
                        gpu_hist.pop_front();
                    }
                    latest = sample;
                }
                last_tick = Instant::now();
            }

            terminal.draw(|f| {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .margin(1)
                    .constraints([
                        Constraint::Length(3),
                        Constraint::Length(5),
                        Constraint::Length(6),
                        Constraint::Min(5),
                    ])
                    .split(f.area());

                let header = Paragraph::new(Line::from(vec![
                    Span::styled(
                        " RUST-Z ",
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(format!(
                        " {}  |  Health {}/100 ({:?})  |  Press 'q' to quit",
                        snap.cpu.brand, doctor.health.overall, doctor.verdict
                    )),
                ]))
                .block(Block::default().borders(Borders::ALL).title("Live Monitor"));
                f.render_widget(header, chunks[0]);

                let row = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                    .split(chunks[1]);

                let cpu_gauge = Gauge::default()
                    .block(Block::default().borders(Borders::ALL).title(format!(
                        "CPU {:.0} MHz ({:.1}%)",
                        latest.cpu_clock_mhz, latest.cpu_usage_pct
                    )))
                    .gauge_style(Style::default().fg(Color::Cyan))
                    .percent(latest.cpu_usage_pct.clamp(0.0, 100.0) as u16);
                f.render_widget(cpu_gauge, row[0]);

                let ram_pct = if latest.ram_total_mb > 0 {
                    ((latest.ram_used_mb as f64 / latest.ram_total_mb as f64) * 100.0) as u16
                } else {
                    0
                };
                let ram_gauge = Gauge::default()
                    .block(Block::default().borders(Borders::ALL).title(format!(
                        "RAM {:.1} / {:.1} GB ({} MT/s)",
                        latest.ram_used_mb as f64 / 1024.0,
                        latest.ram_total_mb as f64 / 1024.0,
                        snap.memory.configured_mts
                    )))
                    .gauge_style(Style::default().fg(Color::Yellow))
                    .percent(ram_pct.min(100));
                f.render_widget(ram_gauge, row[1]);

                let cpu_data: Vec<u64> = cpu_hist.iter().copied().collect();
                let spark = Sparkline::default()
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title("CPU Load History"),
                    )
                    .data(&cpu_data)
                    .max(100)
                    .style(Style::default().fg(Color::Cyan));
                f.render_widget(spark, chunks[2]);

                let gpu_line = snap
                    .gpus
                    .first()
                    .map(|g| {
                        format!(
                            "GPU: {} | Temp: {} | Power: {} | Clock: {}",
                            g.name,
                            latest
                                .gpu_temp_c
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| "N/A".into()),
                            latest
                                .gpu_power_w
                                .map(|w| format!("{w:.1} W"))
                                .unwrap_or_else(|| "N/A".into()),
                            latest
                                .gpu_clock_mhz
                                .map(|c| format!("{c} MHz"))
                                .unwrap_or_else(|| "N/A".into()),
                        )
                    })
                    .unwrap_or_else(|| "GPU: N/A".into());

                let ssd_line = snap
                    .drives
                    .first()
                    .map(|d| {
                        format!(
                            "SSD: {} | Health: {} | Temp: {}",
                            d.model,
                            d.health_pct
                                .map(|h| format!("{h}%"))
                                .unwrap_or_else(|| "N/A".into()),
                            latest
                                .primary_ssd_temp_c
                                .map(|t| format!("{t:.0}°C"))
                                .unwrap_or_else(|| "N/A".into())
                        )
                    })
                    .unwrap_or_else(|| "SSD: N/A".into());

                let bat_line = if snap.battery.present {
                    format!(
                        "Battery: Grade {} ({:.1}% health, {:.0}% charge, {})",
                        snap.battery.grade,
                        snap.battery.health_pct,
                        latest.battery_charge_pct.unwrap_or(snap.battery.charge_pct),
                        latest
                            .battery_power_w
                            .map(|w| format!("{w:+.1} W"))
                            .unwrap_or_else(|| "AC".into())
                    )
                } else {
                    format!("Power: Desktop AC ({})", snap.battery.power_plan)
                };

                let details = Paragraph::new(vec![
                    Line::from(gpu_line),
                    Line::from(ssd_line),
                    Line::from(bat_line),
                ])
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Hardware Vitals"),
                );
                f.render_widget(details, chunks[3]);
            })?;

            if event::poll(Duration::from_millis(80))?
                && let Event::Key(k) = event::read()?
                && matches!(k.code, KeyCode::Char('q') | KeyCode::Esc)
            {
                break;
            }
        }
        Ok(())
    })();

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();
    res
}
