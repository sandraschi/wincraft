//! Dashboard page: friendly hero, live KPIs, and jump buttons into the workstation.

use super::{Page, WinCraftApp};
use craft_biz_ui::widgets::{self, Kpi};
use craft_biz_ui::Tone;
use eframe::egui::{RichText, Ui};
use wincraft_core::wiztree;
use wincraft_core::Command;

impl WinCraftApp {
    pub(crate) fn render_dashboard_page(&mut self, ui: &mut Ui) {
        let de = self.lang_de;
        widgets::card(ui, |ui| {
            ui.label(
                RichText::new(if de {
                    "Willkommen bei WinCraft"
                } else {
                    "Welcome to WinCraft"
                })
                .size(26.0)
                .strong(),
            );
            ui.add_space(4.0);
            ui.label(if de {
                "Host, Prozesse, Datenträger und Dateiwerkzeuge an einem Ort. Die Kacheln unten sind live. Die Knöpfe öffnen die passende Seite."
            } else {
                "Host, processes, disks, and file tools in one place. The tiles below are live. The buttons open the matching page."
            });
            ui.add_space(8.0);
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
                if ui
                    .button(if de {
                        "Host und Datenträger"
                    } else {
                        "Host and disks"
                    })
                    .clicked()
                {
                    self.goto_page(Page::HostDisks);
                }
                if !wiztree::is_elevated()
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
            });
        });
        ui.add_space(10.0);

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
                Kpi::new("Weeder", weeder.to_string())
                    .note(format!("{weeder_mb:.1} MB reclaimable"), weeder_tone),
                Kpi::new(
                    if de {
                        "Tote PATH-Einträge"
                    } else {
                        "Dead PATH entries"
                    },
                    dead_path.to_string(),
                )
                .note(
                    if dead_path == 0 {
                        if de {
                            "PATH ist sauber"
                        } else {
                            "PATH looks clean"
                        }
                    } else if de {
                        "Doctor öffnen"
                    } else {
                        "Open Doctor"
                    },
                    path_tone,
                ),
                Kpi::new("MCP tools", tools.to_string()).note("catalog", Tone::Neutral),
            ],
        );

        ui.add_space(8.0);
        ui.label(RichText::new(if de { "Schnellstart" } else { "Quick start" }).strong());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            self.dash_jump(
                ui,
                de,
                "Prozesse scannen",
                "Scan processes",
                Page::Processes,
            );
            self.dash_jump(ui, de, "Ports", "Ports", Page::Ports);
            self.dash_jump(
                ui,
                de,
                "CPU und Thermik",
                "CPU and thermals",
                Page::CpuAuditAndThermals,
            );
            self.dash_jump(ui, de, "RAM Weeder", "RAM Weeder", Page::RamWeeder);
            self.dash_jump(ui, de, "FileOps", "FileOps", Page::FileOps);
            self.dash_jump(
                ui,
                de,
                "Wer sperrt die Datei?",
                "Who locks this file?",
                Page::LockInspector,
            );
            self.dash_jump(ui, de, "MFT Treemap", "MFT Treemap", Page::DiskTreemap);
            self.dash_jump(ui, de, "FAR Commander", "FAR Commander", Page::Commander);
            self.dash_jump(ui, de, "Ordner umbenennen", "Folder rename", Page::Rename);
            self.dash_jump(ui, de, "Ordner synchronisieren", "Folder sync", Page::Sync);
            self.dash_jump(ui, de, "Dienste", "Services", Page::ServicesNssm);
            self.dash_jump(ui, de, "Doctor", "Doctor", Page::DoctorAndHelp);
            self.dash_jump(ui, de, "Einstellungen", "Settings", Page::Settings);
        });

        if let Some(st) = self.status_json.clone() {
            if let Some(disks) = st.get("disks").and_then(|v| v.as_array()) {
                ui.add_space(12.0);
                widgets::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if de {
                                "Datenträger im Überblick"
                            } else {
                                "Disk snapshot"
                            })
                            .strong(),
                        );
                        ui.with_layout(
                            eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                            |ui| {
                                if ui
                                    .small_button(if de { "Alle Volumes" } else { "All volumes" })
                                    .clicked()
                                {
                                    self.goto_page(Page::HostDisks);
                                }
                            },
                        );
                    });
                    ui.add_space(6.0);
                    for disk in disks.iter().take(8) {
                        let mount = disk.get("mount").and_then(|v| v.as_str()).unwrap_or("?");
                        let used = disk
                            .get("used_percent")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(0.0);
                        let free = disk.get("free_gb").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let total = disk.get("total_gb").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let frac = ((used / 100.0) as f32).clamp(0.0, 1.0);
                        let bar_color = if used >= 90.0 {
                            eframe::egui::Color32::from_rgb(220, 68, 55)
                        } else if used >= 75.0 {
                            eframe::egui::Color32::from_rgb(230, 162, 60)
                        } else {
                            eframe::egui::Color32::from_rgb(56, 161, 105)
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{mount:<4}")).monospace().strong());
                            ui.add(
                                eframe::egui::ProgressBar::new(frac)
                                    .desired_width(180.0)
                                    .fill(bar_color)
                                    .text(format!("{used:.1}%")),
                            );
                            ui.label(format!("{free:.1} GB free / {total:.0} GB"));
                            if ui.small_button("FileOps").clicked() {
                                self.goto_page(Page::FileOps);
                            }
                            if ui.small_button("Treemap").clicked() {
                                self.goto_page(Page::DiskTreemap);
                            }
                        });
                    }
                });
            }
        }
    }

    fn dash_jump(&mut self, ui: &mut Ui, de: bool, de_label: &str, en_label: &str, page: Page) {
        if ui.button(if de { de_label } else { en_label }).clicked() {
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
