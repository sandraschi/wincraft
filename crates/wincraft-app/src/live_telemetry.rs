//! Live auto-refresh scheduler and rolling CPU/RAM sparkline widgets for WinCraft.

use super::{Page, WinCraftApp};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use wincraft_core::Command;

pub const SPARKLINE_CAPACITY: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoRefreshInterval {
    #[default]
    Off,
    Sec2,
    Sec5,
}

impl AutoRefreshInterval {
    pub fn duration(self) -> Option<Duration> {
        match self {
            Self::Off => None,
            Self::Sec2 => Some(Duration::from_secs(2)),
            Self::Sec5 => Some(Duration::from_secs(5)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Sec2 => "2s",
            Self::Sec5 => "5s",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelemetryHistory {
    pub cpu_pct: VecDeque<f32>,
    pub ram_pct: VecDeque<f32>,
    pub interval: AutoRefreshInterval,
    pub last_tick: Option<Instant>,
}

impl Default for TelemetryHistory {
    fn default() -> Self {
        Self {
            cpu_pct: VecDeque::with_capacity(SPARKLINE_CAPACITY),
            ram_pct: VecDeque::with_capacity(SPARKLINE_CAPACITY),
            interval: AutoRefreshInterval::Off,
            last_tick: None,
        }
    }
}

impl TelemetryHistory {
    pub fn push_cpu(&mut self, value: f32) {
        let clamped = value.clamp(0.0, 100.0);
        if self.cpu_pct.len() >= SPARKLINE_CAPACITY {
            self.cpu_pct.pop_front();
        }
        self.cpu_pct.push_back(clamped);
    }

    pub fn push_ram(&mut self, value: f32) {
        let clamped = value.clamp(0.0, 100.0);
        if self.ram_pct.len() >= SPARKLINE_CAPACITY {
            self.ram_pct.pop_front();
        }
        self.ram_pct.push_back(clamped);
    }

    pub fn peak(series: &VecDeque<f32>) -> f32 {
        series.iter().copied().fold(0.0_f32, f32::max)
    }

    pub fn latest(series: &VecDeque<f32>) -> Option<f32> {
        series.back().copied()
    }
}

/// Draw a compact, high-contrast rolling sparkline inside a subtle framed box.
pub fn render_sparkline(
    ui: &mut Ui,
    title: &str,
    series: &VecDeque<f32>,
    color: Color32,
    height: f32,
) {
    let latest = TelemetryHistory::latest(series);
    let peak = TelemetryHistory::peak(series);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).small().strong());
            if let Some(v) = latest {
                ui.label(
                    RichText::new(format!("{v:.1}%"))
                        .color(color)
                        .monospace()
                        .small()
                        .strong(),
                );
                ui.label(
                    RichText::new(format!("peak {peak:.1}% ({} pts)", series.len()))
                        .weak()
                        .small(),
                );
            } else {
                ui.label(
                    RichText::new("idle (enable 2s/5s or Refresh)")
                        .weak()
                        .small(),
                );
            }
        });
        let width = ui.available_width().clamp(140.0, 420.0);
        let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, color.linear_multiply(0.08));
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, color.linear_multiply(0.35)),
            egui::StrokeKind::Inside,
        );

        // Subtle 50% horizontal guide line
        let mid_y = rect.center().y;
        painter.line_segment(
            [
                Pos2::new(rect.left() + 2.0, mid_y),
                Pos2::new(rect.right() - 2.0, mid_y),
            ],
            Stroke::new(0.5, color.linear_multiply(0.22)),
        );

        if series.is_empty() {
            return;
        }
        let n = series.len();
        let pad_x = 4.0;
        let pad_y = 4.0;
        let plot_w = (rect.width() - pad_x * 2.0).max(1.0);
        let plot_h = (rect.height() - pad_y * 2.0).max(1.0);

        let points: Vec<Pos2> = series
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = if n == 1 {
                    rect.left() + pad_x + plot_w
                } else {
                    rect.left() + pad_x + (i as f32 / (n - 1) as f32) * plot_w
                };
                let frac = (val / 100.0).clamp(0.0, 1.0);
                let y = rect.bottom() - pad_y - frac * plot_h;
                Pos2::new(x, y)
            })
            .collect();

        if points.len() >= 2 {
            // Subtle vertical fill bars under each segment for crisp readability
            for pair in points.windows(2) {
                let p0 = pair[0];
                let p1 = pair[1];
                let top = p0.y.min(p1.y);
                let bar =
                    Rect::from_min_max(Pos2::new(p0.x, top), Pos2::new(p1.x, rect.bottom() - 2.0));
                painter.rect_filled(bar, 0.0, color.linear_multiply(0.14));
            }
            painter.add(egui::Shape::line(points.clone(), Stroke::new(1.8, color)));
        }
        if let Some(&last) = points.last() {
            painter.circle_filled(last, 2.8, color);
        }
    });
}

impl WinCraftApp {
    /// Render the compact `Live: Off | 2s | 5s` auto-refresh selector.
    pub(crate) fn render_auto_refresh_controls(&mut self, ui: &mut Ui) {
        let de = self.lang_de;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if de { "Auto-Aktualisierung:" } else { "Live:" })
                    .small()
                    .weak(),
            );
            for opt in [
                AutoRefreshInterval::Off,
                AutoRefreshInterval::Sec2,
                AutoRefreshInterval::Sec5,
            ] {
                let selected = self.telemetry.interval == opt;
                if ui.selectable_label(selected, opt.label()).clicked() {
                    self.telemetry.interval = opt;
                    if opt != AutoRefreshInterval::Off {
                        self.sample_live_telemetry();
                        self.telemetry.last_tick = Some(Instant::now());
                    }
                }
            }
        });
    }

    /// Tick auto-refresh if enabled on a live-telemetry page.
    pub(crate) fn tick_auto_refresh(&mut self, ctx: &egui::Context) {
        let Some(dur) = self.telemetry.interval.duration() else {
            return;
        };
        let is_live_page = matches!(
            self.page,
            Page::Dashboard
                | Page::HostDisks
                | Page::Processes
                | Page::Ports
                | Page::CpuAuditAndThermals
        );
        if !is_live_page {
            return;
        }
        let due = match self.telemetry.last_tick {
            None => true,
            Some(prev) => prev.elapsed() >= dur,
        };
        if due {
            self.sample_live_telemetry();
            self.telemetry.last_tick = Some(Instant::now());
        }
        ctx.request_repaint_after(dur);
    }

    /// Capture one lightweight CPU/RAM telemetry sample and refresh active page data.
    pub(crate) fn sample_live_telemetry(&mut self) {
        if let Ok(st) = self.exec(&Command::Status) {
            // Derive RAM % if memory_used_percent is present, else use peak disk or mem query
            if let Some(mem_pct) = st
                .get("memory_used_percent")
                .or_else(|| st.pointer("/memory/used_percent"))
                .and_then(|v| v.as_f64())
            {
                self.telemetry.push_ram(mem_pct as f32);
            }
            self.status_json = Some(st);
        }

        // Sample RAM % from win_sys_query memory if Status didn't include it
        if self.telemetry.ram_pct.is_empty()
            || self.telemetry.ram_pct.len() <= self.telemetry.cpu_pct.len()
        {
            if let Ok(mem) = self.exec(&Command::WinAdmin {
                area: "sys_query".to_string(),
                args: Box::new(wincraft_core::winadmin::WinAdminArgs {
                    operation: "memory".to_string(),
                    ..Default::default()
                }),
            }) {
                if let Some(pct) = mem
                    .get("used_percent")
                    .or_else(|| mem.get("percent_used"))
                    .or_else(|| mem.pointer("/memory/used_percent"))
                    .and_then(|v| v.as_f64())
                {
                    self.telemetry.push_ram(pct as f32);
                } else if let (Some(total), Some(avail)) = (
                    mem.get("total_mb").and_then(|v| v.as_f64()),
                    mem.get("available_mb").and_then(|v| v.as_f64()),
                ) {
                    if total > 0.0 {
                        let pct = ((total - avail) / total * 100.0) as f32;
                        self.telemetry.push_ram(pct);
                    }
                }
            }
        }

        // Sample CPU load from CpuAudit
        if let Ok(cpu) = self.exec(&Command::CpuAudit {
            filter: None,
            min_cpu_seconds: Some(0.0),
            min_cpu_percent: Some(0.0),
        }) {
            let cpu_val = cpu
                .get("host_cpu_percent")
                .or_else(|| cpu.get("total_cpu_percent"))
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| {
                    cpu.get("processes")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|p| p.get("cpu_percent").and_then(|v| v.as_f64()))
                                .sum::<f64>()
                                .clamp(0.0, 100.0)
                        })
                        .unwrap_or(0.0)
                });
            self.telemetry.push_cpu(cpu_val as f32);
            if self.page == Page::CpuAuditAndThermals {
                self.cpu_audit_json = Some(cpu);
            }
        }

        if self.page == Page::Processes {
            let filter = if self.proc_filter.trim().is_empty() {
                None
            } else {
                Some(self.proc_filter.trim().to_string())
            };
            if let Ok(p) = self.exec(&Command::ProcList { filter, limit: 250 }) {
                self.procs_json = Some(p);
            }
        } else if self.page == Page::Ports {
            let port = self.port_filter.trim().parse::<u16>().ok();
            if let Ok(p) = self.exec(&Command::PortMap {
                port,
                listening_only: true,
            }) {
                self.ports_json = Some(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_history_caps_at_60_and_tracks_peak() {
        let mut h = TelemetryHistory::default();
        for i in 0..80 {
            h.push_cpu(i as f32);
            h.push_ram((i % 50) as f32);
        }
        assert_eq!(h.cpu_pct.len(), SPARKLINE_CAPACITY);
        assert_eq!(h.ram_pct.len(), SPARKLINE_CAPACITY);
        assert_eq!(TelemetryHistory::latest(&h.cpu_pct), Some(79.0));
        assert_eq!(TelemetryHistory::peak(&h.cpu_pct), 79.0);
        assert_eq!(TelemetryHistory::peak(&h.ram_pct), 49.0);
    }

    #[test]
    fn auto_refresh_interval_durations() {
        assert!(AutoRefreshInterval::Off.duration().is_none());
        assert_eq!(
            AutoRefreshInterval::Sec2.duration(),
            Some(Duration::from_secs(2))
        );
        assert_eq!(
            AutoRefreshInterval::Sec5.duration(),
            Some(Duration::from_secs(5))
        );
    }
}
