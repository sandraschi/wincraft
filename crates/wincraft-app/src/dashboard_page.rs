//! Dashboard page: friendly hero, live KPIs, structured workstation cards,
//! and an aligned disk snapshot with color-coded usage bars.

use super::{Page, WinCraftApp};
use craft_biz_ui::widgets::{self, Kpi};
use craft_biz_ui::Tone;
use eframe::egui::{self, Color32, RichText, Ui};
use wincraft_core::wiztree;
use wincraft_core::Command;

fn status_pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(color.linear_multiply(0.15))
        .stroke(egui::Stroke::new(1.0, color))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).small().strong());
        });
}

impl WinCraftApp {
    pub(crate) fn render_dashboard_page(&mut self, ui: &mut Ui) {
        let de = self.lang_de;
        let elevated = wiztree::is_elevated();

        // Hero card
        widgets::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(if de {
                        "WinCraft Arbeitsplatz"
                    } else {
                        "WinCraft Workstation"
                    })
                    .size(26.0)
                    .strong(),
                );
                ui.add_space(6.0);
                status_pill(
                    ui,
                    &format!("v{}", env!("CARGO_PKG_VERSION")),
                    Color32::from_rgb(56, 189, 248),
                );
                if self.opts.read_only {
                    status_pill(ui, "READ-ONLY", Color32::from_rgb(251, 191, 36));
                } else if self.arm_confirm {
                    status_pill(ui, "CONFIRM ARMED", Color32::from_rgb(248, 113, 113));
                } else {
                    status_pill(ui, "SAFE MODE", Color32::from_rgb(52, 211, 153));
                }
                if elevated {
                    status_pill(ui, "ADMIN", Color32::from_rgb(52, 211, 153));
                } else {
                    status_pill(ui, "STANDARD USER", Color32::from_rgb(251, 191, 36));
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(if de {
                    "Host-Diagnose, RAM Weeder, Restart-Manager-Sperren, FAR Commander, MFT-Treemap und NSSM-sichere Systemverwaltung in einer nativen Anwendung."
                } else {
                    "Host diagnostics, RAM Weeder, Restart Manager lock inspector, FAR Commander, MFT treemap, and NSSM-safe system administration in one native app."
                })
                .weak(),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if widgets::primary(
                    ui,
                    if de {
                        "Telemetrie aktualisieren"
                    } else {
                        "Refresh telemetry"
                    },
                )
                .clicked()
                {
                    let _ = self.menu_action("cmd_refresh_telemetry");
                }
                if ui.button("FAR Commander").clicked() {
                    self.goto_page(Page::Commander);
                }
                if ui.button("MFT Treemap").clicked() {
                    self.goto_page(Page::DiskTreemap);
                }
                if !elevated
                    && ui
                        .button(if de {
                            "Als Admin starten"
                        } else {
                            "Relaunch as Admin"
                        })
                        .clicked()
                {
                    let _ = self.menu_action("file_relaunch_admin");
                }
                ui.separator();
                self.render_auto_refresh_controls(ui);
            });
        });

        ui.add_space(6.0);

        // Live KPI row
        let (disk_count, peak_pct, procs, weeder, weeder_mb, dead_path, tools) =
            self.dashboard_kpis();
        let disk_tone = if peak_pct >= 95.0 {
            Tone::Danger
        } else if peak_pct >= 85.0 {
            Tone::Warn
        } else {
            Tone::Ok
        };
        let weeder_tone = if weeder > 0 { Tone::Warn } else { Tone::Ok };
        let path_tone = if dead_path > 0 { Tone::Warn } else { Tone::Ok };
        widgets::kpi_row(
            ui,
            &[
                Kpi::new("Volumes", disk_count.to_string())
                    .note(format!("peak {peak_pct:.1}% used"), disk_tone),
                Kpi::new(if de { "Prozesse" } else { "Processes" }, procs.to_string())
                    .note(if de { "laufend" } else { "running" }, Tone::Info),
                Kpi::new("RAM Weeder", weeder.to_string())
                    .note(format!("{weeder_mb:.1} MB reclaimable"), weeder_tone),
                Kpi::new(
                    if de {
                        "Tote PATH-Einträge"
                    } else {
                        "Dead PATH"
                    },
                    dead_path.to_string(),
                )
                .note(
                    if dead_path == 0 {
                        if de {
                            "PATH ist sauber"
                        } else {
                            "PATH is clean"
                        }
                    } else if de {
                        "Doctor öffnen"
                    } else {
                        "Open Doctor"
                    },
                    path_tone,
                ),
                Kpi::new("MCP Tools", tools.to_string()).note("stdio catalog", Tone::Neutral),
            ],
        );

        ui.add_space(6.0);

        // Three structured workstation launch cards (uniform height)
        ui.columns(3, |cols| {
            widgets::card(&mut cols[0], |ui| {
                ui.set_min_height(115.0);
                ui.label(
                    RichText::new(if de {
                        "Host & Diagnose"
                    } else {
                        "Host & Diagnostics"
                    })
                    .size(15.0)
                    .strong(),
                );
                ui.label(
                    RichText::new(if de {
                        "Laufwerke, Prozesse, Ports, Thermik und Speicherbereinigung."
                    } else {
                        "Volumes, processes, ports, thermals, and orphan memory cleanup."
                    })
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    self.dash_jump(ui, de, "Host & Datenträger", "Host & Disks", Page::HostDisks);
                    self.dash_jump(ui, de, "Prozesse", "Processes", Page::Processes);
                    self.dash_jump(ui, de, "Ports", "Ports", Page::Ports);
                    self.dash_jump(ui, de, "CPU & Thermik", "CPU & Thermals", Page::CpuAuditAndThermals);
                    self.dash_jump(ui, de, "RAM Weeder", "RAM Weeder", Page::RamWeeder);
                });
            });

            widgets::card(&mut cols[1], |ui| {
                ui.set_min_height(115.0);
                ui.label(
                    RichText::new(if de {
                        "Dateien & Commander"
                    } else {
                        "Files & Commander"
                    })
                    .size(15.0)
                    .strong(),
                );
                ui.label(
                    RichText::new(if de {
                        "Zweifenster-Manager, MFT-Treemap, Dateisperren, Umbenennen, Sync und Editor."
                    } else {
                        "Dual-pane manager, MFT treemap, file locks, batch rename, sync, and editor."
                    })
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    self.dash_jump(ui, de, "FAR Commander", "FAR Commander", Page::Commander);
                    self.dash_jump(ui, de, "FileOps", "FileOps", Page::FileOps);
                    self.dash_jump(ui, de, "MFT Treemap", "MFT Treemap", Page::DiskTreemap);
                    self.dash_jump(ui, de, "Dateisperren", "File Locks", Page::LockInspector);
                    self.dash_jump(ui, de, "Umbenennen", "Folder Rename", Page::Rename);
                    self.dash_jump(ui, de, "Sync", "Folder Sync", Page::Sync);
                    self.dash_jump(ui, de, "Editor", "Editor & Viewer", Page::EditorViewer);
                });
            });

            widgets::card(&mut cols[2], |ui| {
                ui.set_min_height(115.0);
                ui.label(
                    RichText::new(if de {
                        "System & Sicherheit"
                    } else {
                        "System & Safety"
                    })
                    .size(15.0)
                    .strong(),
                );
                ui.label(
                    RichText::new(if de {
                        "NSSM-Dienste, Autostart, Registry, Shell-Konsole, Doctor und Einstellungen."
                    } else {
                        "NSSM services, startup, HKCU registry, shell console, doctor, and settings."
                    })
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    self.dash_jump(ui, de, "Dienste & NSSM", "Services & NSSM", Page::ServicesNssm);
                    self.dash_jump(ui, de, "Autostart & Reg", "Startup & Registry", Page::StartupAndRegistry);
                    self.dash_jump(ui, de, "Shell-Konsole", "Shell Console", Page::ShellConsole);
                    self.dash_jump(ui, de, "Doctor & Tools", "Doctor & Tools", Page::DoctorAndHelp);
                    self.dash_jump(ui, de, "Einstellungen", "Settings", Page::Settings);
                });
            });
        });

        // Live CPU/RAM Sparklines card (shown whenever samples exist or auto-refresh is active)
        if !self.telemetry.cpu_pct.is_empty()
            || !self.telemetry.ram_pct.is_empty()
            || self.telemetry.interval != super::live_telemetry::AutoRefreshInterval::Off
        {
            ui.add_space(6.0);
            widgets::card(ui, |ui| {
                ui.columns(2, |cols| {
                    super::live_telemetry::render_sparkline(
                        &mut cols[0],
                        "CPU Load",
                        &self.telemetry.cpu_pct,
                        Color32::from_rgb(56, 189, 248),
                        42.0,
                    );
                    super::live_telemetry::render_sparkline(
                        &mut cols[1],
                        "RAM Usage",
                        &self.telemetry.ram_pct,
                        Color32::from_rgb(52, 211, 153),
                        42.0,
                    );
                });
            });
        }

        // Aligned Disk Snapshot card
        if let Some(st) = self.status_json.clone() {
            if let Some(disks) = st.get("disks").and_then(|v| v.as_array()) {
                ui.add_space(6.0);
                widgets::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if de {
                                "Datenträger im Überblick"
                            } else {
                                "Disk snapshot"
                            })
                            .size(15.0)
                            .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button(if de { "Alle Volumes" } else { "All volumes" })
                                .clicked()
                            {
                                self.goto_page(Page::HostDisks);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    egui::Grid::new("dashboard_disk_snapshot_grid")
                        .num_columns(4)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            for disk in disks.iter().take(8) {
                                let mount =
                                    disk.get("mount").and_then(|v| v.as_str()).unwrap_or("?");
                                let used = disk
                                    .get("used_percent")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0);
                                let free =
                                    disk.get("free_gb").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let total =
                                    disk.get("total_gb").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                let frac = ((used / 100.0) as f32).clamp(0.0, 1.0);
                                let bar_color = if used >= 90.0 {
                                    Color32::from_rgb(220, 68, 55)
                                } else if used >= 75.0 {
                                    Color32::from_rgb(230, 162, 60)
                                } else {
                                    Color32::from_rgb(56, 161, 105)
                                };
                                ui.label(RichText::new(mount).monospace().strong());
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .desired_width(220.0)
                                        .fill(bar_color)
                                        .text(format!("{used:.1}%")),
                                );
                                ui.label(
                                    RichText::new(format!("{free:>6.1} GB free / {total:.0} GB"))
                                        .monospace(),
                                );
                                ui.horizontal(|ui| {
                                    if ui.small_button("FileOps").clicked() {
                                        self.goto_page(Page::FileOps);
                                    }
                                    if ui.small_button("Treemap").clicked() {
                                        self.goto_page(Page::DiskTreemap);
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
            }
        }
    }

    fn dash_jump(&mut self, ui: &mut Ui, de: bool, de_label: &str, en_label: &str, page: Page) {
        if ui
            .small_button(if de { de_label } else { en_label })
            .clicked()
        {
            if page == Page::Processes && self.procs_json.is_none() {
                self.procs_json = self
                    .exec(&Command::ProcList {
                        filter: None,
                        limit: 250,
                    })
                    .ok();
            }
            self.goto_page(page);
        }
    }

    fn dashboard_kpis(&self) -> (usize, f64, u64, u64, f64, u64, u64) {
        let Some(st) = self.status_json.as_ref() else {
            return (0, 0.0, 0, 0, 0.0, 0, 0);
        };
        let disks = st.get("disks").and_then(|v| v.as_array());
        let disk_count = disks.map(|a| a.len()).unwrap_or(0);
        let peak_pct = disks
            .map(|arr| {
                arr.iter()
                    .filter_map(|d| d.get("used_percent").and_then(|v| v.as_f64()))
                    .fold(0.0_f64, f64::max)
            })
            .unwrap_or(0.0);
        let procs = st
            .get("running_processes")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let weeder = st
            .get("weeder_candidates")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let weeder_mb = self
            .weeder_json
            .as_ref()
            .and_then(|v| v.get("reclaimable_mb"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let dead_path = st
            .get("dead_path_entries")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let tools = st.get("tool_count").and_then(|v| v.as_u64()).unwrap_or(0);
        (
            disk_count, peak_pct, procs, weeder, weeder_mb, dead_path, tools,
        )
    }
}
