//! Folder Sync page: compare two trees, then preview/apply `win_fs_sync`.

use super::WinCraftApp;
use eframe::egui::{self, RichText, Ui};

impl WinCraftApp {
    pub(crate) fn render_sync_page(&mut self, ui: &mut Ui) {
        let de = self.lang_de;
        ui.heading(if de {
            "Ordner synchronisieren"
        } else {
            "Folder Sync"
        });
        ui.label(if de {
            "Vergleichen, dann Sync-Vorschau. Mirror listet Loeschungen zuerst. Anwenden braucht Confirm."
        } else {
            "Compare, then preview sync. Mirror lists deletions first. Apply needs the Confirm gate armed."
        });
        ui.horizontal(|ui| {
            ui.label(if de { "Links:" } else { "Left:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_left).desired_width(360.0));
            ui.label(if de { "Rechts:" } else { "Right:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_right).desired_width(360.0));
            if ui
                .button(if de {
                    "Commander-Pfade"
                } else {
                    "Commander panes"
                })
                .clicked()
            {
                self.cmd_cmp_left = self.cmd_left.clone();
                self.cmd_cmp_right = self.cmd_right.clone();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Mode:");
            for m in ["size", "mtime", "hash"] {
                if ui.selectable_label(self.cmd_cmp_mode == m, m).clicked() {
                    self.cmd_cmp_mode = m.to_string();
                }
            }
            ui.label("include:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_include).desired_width(90.0));
            ui.label("exclude:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_exclude).desired_width(90.0));
            ui.label("slack:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_slack).desired_width(40.0));
            ui.checkbox(
                &mut self.cmd_cmp_recursive,
                if de { "rekursiv" } else { "recursive" },
            );
        });
        ui.horizontal(|ui| {
            if ui
                .button(if de { "Vergleichen" } else { "Compare" })
                .clicked()
            {
                self.cmd_do_compare();
            }
            ui.label("sync:");
            for m in ["update", "mirror", "two_way"] {
                if ui.selectable_label(self.cmd_sync_mode == m, m).clicked() {
                    self.cmd_sync_mode = m.to_string();
                }
            }
            if ui
                .button(if de { "Sync-Vorschau" } else { "Preview sync" })
                .clicked()
            {
                self.cmd_do_sync(false);
            }
            let armed = self.arm_confirm;
            let apply = ui
                .add_enabled(
                    armed,
                    egui::Button::new(if de { "Sync anwenden" } else { "Apply sync" }),
                )
                .clicked();
            if apply {
                self.cmd_do_sync(true);
            }
            if !armed {
                ui.label(
                    RichText::new(if de {
                        "Confirm ist nicht aktiv."
                    } else {
                        "Confirm gate is not armed."
                    })
                    .weak(),
                );
            }
        });
        if !self.cmd_msg.is_empty() {
            ui.label(&self.cmd_msg);
        }
        if let Some(res) = self.cmd_cmp_result.clone() {
            ui.label(format!(
                "compare {}: identical {}, different {}, newer left {}, newer right {}, only left {}, only right {}",
                res.get("mode").and_then(|x| x.as_str()).unwrap_or("?"),
                res.get("identical").and_then(|x| x.as_u64()).unwrap_or(0),
                res.get("different_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
                res.get("newer_left_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
                res.get("newer_right_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
                res.get("only_in_left_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
                res.get("only_in_right_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
            ));
            egui::ScrollArea::vertical()
                .id_salt("sync_page_compare")
                .max_height(180.0)
                .show(ui, |ui| {
                    for key in ["only_in_left", "only_in_right", "different"] {
                        if let Some(arr) = res.get(key).and_then(|x| x.as_array()) {
                            for item in arr.iter().take(80) {
                                let rel = if let Some(s) = item.as_str() {
                                    s.to_string()
                                } else if let Some(s) = item.get("path").and_then(|x| x.as_str()) {
                                    let newer =
                                        item.get("newer").and_then(|x| x.as_str()).unwrap_or("");
                                    if newer.is_empty() {
                                        s.to_string()
                                    } else {
                                        format!("{s} ({newer})")
                                    }
                                } else {
                                    continue;
                                };
                                ui.label(RichText::new(format!("[{key}] {rel}")).monospace());
                            }
                        }
                    }
                });
        }
        if let Some(plan) = self.cmd_sync_plan.clone() {
            ui.separator();
            ui.label(format!(
                "sync {}: copies {}, deletes {}, skips {}, dry_run {}",
                plan.get("sync_mode")
                    .and_then(|x| x.as_str())
                    .unwrap_or("?"),
                plan.get("copy_count").and_then(|x| x.as_u64()).unwrap_or(0),
                plan.get("delete_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0),
                plan.get("skip_count").and_then(|x| x.as_u64()).unwrap_or(0),
                plan.get("dry_run")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(true),
            ));
            egui::ScrollArea::vertical()
                .id_salt("sync_page_plan")
                .max_height(280.0)
                .show(ui, |ui| {
                    if let Some(arr) = plan.get("plan").and_then(|v| v.as_array()) {
                        for item in arr.iter().take(200) {
                            let action = item.get("action").and_then(|v| v.as_str()).unwrap_or("?");
                            let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                            let reason = item.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                            let dir = item.get("direction").and_then(|v| v.as_str()).unwrap_or("");
                            ui.label(
                                RichText::new(format!("{action} {dir} {path} {reason}"))
                                    .monospace(),
                            );
                        }
                    }
                });
        }
    }
}
