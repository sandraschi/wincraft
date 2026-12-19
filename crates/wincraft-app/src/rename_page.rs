//! Folder Rename page: preview-first batch rename through `win_fs_multi_rename`.

use super::WinCraftApp;
use eframe::egui::{self, RichText, Ui};
use std::path::PathBuf;
use wincraft_core::farops::RenameArgs;
use wincraft_core::Command;

impl WinCraftApp {
    pub(crate) fn render_rename_page(&mut self, ui: &mut Ui) {
        let de = self.lang_de;
        ui.heading(if de {
            "Ordner umbenennen"
        } else {
            "Folder Rename"
        });
        ui.label(if de {
            "Stapel-Umbenennung mit Vorschau. Anwenden und Undo brauchen die Confirm-Schranke."
        } else {
            "Batch rename with preview. Apply and Undo need the Confirm gate armed in the top bar."
        });
        ui.horizontal(|ui| {
            ui.label(if de { "Ordner:" } else { "Folder:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_dir).desired_width(520.0));
            if ui
                .button(if de {
                    "Aus linkem Commander-Panel"
                } else {
                    "From Commander left pane"
                })
                .clicked()
            {
                self.cmd_rename_dir = self.cmd_left.clone();
            }
        });
        ui.horizontal(|ui| {
            ui.label(if de { "Suchen:" } else { "Find:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_find).desired_width(160.0));
            ui.label(if de { "Ersetzen:" } else { "Replace:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_replace).desired_width(160.0));
            ui.label("Filter:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_filter).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            ui.label(if de { "Praefix:" } else { "Prefix:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_prefix).desired_width(120.0));
            ui.label("Suffix:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_suffix).desired_width(120.0));
            ui.label("case:");
            for c in ["", "lower", "upper", "title"] {
                let label = if c.is_empty() { "none" } else { c };
                if ui
                    .selectable_label(self.cmd_rename_case == c, label)
                    .clicked()
                {
                    self.cmd_rename_case = c.to_string();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.cmd_rename_regex, "regex");
            ui.checkbox(
                &mut self.cmd_rename_case_sensitive,
                if de { "Gross/Klein" } else { "case sensitive" },
            );
            ui.checkbox(
                &mut self.cmd_rename_recursive,
                if de { "rekursiv" } else { "recursive" },
            );
            ui.checkbox(
                &mut self.cmd_rename_dirs,
                if de { "Ordner" } else { "folders" },
            );
            ui.label("counter:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_counter).desired_width(50.0));
        });
        ui.label(
            RichText::new("Tokens: {n}  {n:03}  {date}  {time}  {parent}")
                .weak()
                .monospace(),
        );
        ui.horizontal(|ui| {
            let preview = ui.button(if de { "Vorschau" } else { "Preview" }).clicked();
            let armed = self.arm_confirm;
            let apply = ui
                .add_enabled(
                    armed,
                    egui::Button::new(if de {
                        "Umbenennen anwenden"
                    } else {
                        "Apply rename"
                    }),
                )
                .clicked();
            let undo = ui
                .add_enabled(
                    armed,
                    egui::Button::new(if de { "Undo letzte" } else { "Undo last" }),
                )
                .clicked();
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
            if undo {
                self.cmd_rename_undo();
            }
            if preview || apply {
                self.cmd_rename_run(apply);
            }
        });
        if !self.cmd_msg.is_empty() {
            ui.label(&self.cmd_msg);
        }
        if let Some(plan) = self.cmd_rename_plan.clone() {
            let count = plan.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
            let conflicts = plan.get("conflicts").and_then(|v| v.as_u64()).unwrap_or(0);
            ui.label(format!(
                "{}: {count}, conflicts: {conflicts}",
                if de { "Vorschau" } else { "Preview" }
            ));
            egui::ScrollArea::vertical()
                .id_salt("rename_page_plan")
                .max_height(420.0)
                .show(ui, |ui| {
                    if let Some(arr) = plan.get("plan").and_then(|v| v.as_array()) {
                        for item in arr.iter().take(200) {
                            let from = item.get("from").and_then(|v| v.as_str()).unwrap_or("");
                            let to = item.get("to").and_then(|v| v.as_str()).unwrap_or("");
                            let conflict = item
                                .get("conflict")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            ui.label(
                                RichText::new(format!(
                                    "{}{from}  ->  {to}",
                                    if conflict { "CONFLICT: " } else { "" }
                                ))
                                .monospace(),
                            );
                        }
                    }
                });
        }
    }

    fn cmd_rename_undo(&mut self) {
        let cmd = Command::FsMultiRename {
            args: RenameArgs {
                path: Some(PathBuf::from(self.cmd_rename_dir.trim())),
                undo: true,
                dry_run: false,
                confirm: self.arm_confirm,
                ..Default::default()
            },
        };
        match self.exec(&cmd) {
            Ok(v) => {
                self.cmd_msg = format!(
                    "undo renamed: {}",
                    v.get("renamed").and_then(|x| x.as_u64()).unwrap_or(0)
                );
                self.cmd_rename_plan = None;
            }
            Err(e) => {
                self.cmd_msg = format!("undo failed: {e}");
            }
        }
    }

    fn cmd_rename_run(&mut self, apply: bool) {
        let filter = self.cmd_rename_filter.trim().to_string();
        let cmd = Command::FsMultiRename {
            args: RenameArgs {
                path: Some(PathBuf::from(self.cmd_rename_dir.trim())),
                renames: Vec::new(),
                find: Some(self.cmd_rename_find.clone()),
                replace: Some(self.cmd_rename_replace.clone()),
                filter: if filter.is_empty() {
                    None
                } else {
                    Some(filter)
                },
                recursive: self.cmd_rename_recursive,
                case_sensitive: self.cmd_rename_case_sensitive,
                regex: self.cmd_rename_regex,
                counter_start: self.cmd_rename_counter.trim().parse::<u64>().unwrap_or(0),
                include_dirs: self.cmd_rename_dirs,
                case: if self.cmd_rename_case.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_rename_case.clone())
                },
                prefix: if self.cmd_rename_prefix.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_rename_prefix.clone())
                },
                suffix: if self.cmd_rename_suffix.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_rename_suffix.clone())
                },
                undo: false,
                dry_run: !apply,
                confirm: self.arm_confirm,
            },
        };
        match self.exec(&cmd) {
            Ok(v) => {
                if apply {
                    self.cmd_msg = format!(
                        "renamed: {}",
                        v.get("renamed").and_then(|x| x.as_u64()).unwrap_or(0)
                    );
                    self.cmd_rename_plan = None;
                } else {
                    self.cmd_rename_plan = Some(v);
                    self.cmd_msg.clear();
                }
            }
            Err(e) => {
                self.cmd_msg = format!("rename failed: {e}");
            }
        }
    }
}
