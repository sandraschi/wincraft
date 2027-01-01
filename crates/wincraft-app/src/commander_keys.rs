//! FAR Commander keyboard navigation, classic F-keys (F3-F8), drive switcher
//! (Alt+F1 / Alt+F2 + clickable drive pills), and inline F7 New Folder bar.

use super::{Page, WinCraftApp};
use eframe::egui::{self, Color32, Key, RichText, Ui};
use std::path::{Path, PathBuf};
use wincraft_core::Command;

/// Step selection index in a list of entry paths by `delta` (+1 / -1).
pub fn step_selection(paths: &[String], current: Option<&str>, delta: isize) -> Option<String> {
    if paths.is_empty() {
        return None;
    }
    let idx = current
        .and_then(|cur| paths.iter().position(|p| p == cur))
        .map(|i| {
            let next = i as isize + delta;
            next.clamp(0, (paths.len() - 1) as isize) as usize
        })
        .unwrap_or(0);
    paths.get(idx).cloned()
}

impl WinCraftApp {
    /// Available Windows drive roots from live `status_json["disks"]`.
    pub(crate) fn available_drives(&self) -> Vec<String> {
        self.status_json
            .as_ref()
            .and_then(|st| st.get("disks"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|d| d.get("mount").and_then(|v| v.as_str()))
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Compact drive-switcher pill strip for a Commander pane.
    pub(crate) fn render_commander_drive_bar(&mut self, ui: &mut Ui, left: bool) {
        let drives = self.available_drives();
        if drives.is_empty() {
            return;
        }
        let cur = if left {
            self.cmd_left.to_uppercase()
        } else {
            self.cmd_right.to_uppercase()
        };
        let mut pick: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if left { "Alt+F1:" } else { "Alt+F2:" })
                    .small()
                    .weak(),
            );
            for d in &drives {
                let active = cur.starts_with(&d.to_uppercase());
                let label = d.trim_end_matches('\\');
                if ui.selectable_label(active, label).clicked() {
                    pick = Some(d.clone());
                }
            }
        });
        if let Some(drive) = pick {
            self.commander_switch_drive(left, &drive);
        }
    }

    /// Switch a pane to the given drive root and reload it.
    pub(crate) fn commander_switch_drive(&mut self, left: bool, drive: &str) {
        self.cmd_active_left = left;
        if left {
            self.cmd_left = drive.to_string();
            if let Some(slot) = self.cmd_left_tabs.get_mut(self.cmd_left_tab) {
                *slot = drive.to_string();
            }
        } else {
            self.cmd_right = drive.to_string();
            if let Some(slot) = self.cmd_right_tabs.get_mut(self.cmd_right_tab) {
                *slot = drive.to_string();
            }
        }
        self.commander_load(left);
    }

    /// Cycle to the next drive on `Alt+F1` (left) or `Alt+F2` (right).
    fn commander_cycle_drive(&mut self, left: bool) {
        let drives = self.available_drives();
        if drives.is_empty() {
            return;
        }
        let cur = if left {
            self.cmd_left.to_uppercase()
        } else {
            self.cmd_right.to_uppercase()
        };
        let idx = drives
            .iter()
            .position(|d| cur.starts_with(&d.to_uppercase()))
            .map(|i| (i + 1) % drives.len())
            .unwrap_or(0);
        if let Some(next_drive) = drives.get(idx).cloned() {
            self.commander_switch_drive(left, &next_drive);
            self.cmd_msg = format!(
                "{} pane -> {next_drive}",
                if left { "Left" } else { "Right" }
            );
        }
    }

    /// Handle FAR Commander keyboard shortcuts when no text box has focus.
    pub(crate) fn handle_commander_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let (
            tab,
            down,
            up,
            enter,
            backspace,
            space_or_ins,
            f3,
            f4,
            f5,
            f6,
            f7,
            f8,
            f11,
            alt_f1,
            alt_f2,
        ) = ctx.input(|i| {
            let alt = i.modifiers.alt;
            (
                i.key_pressed(Key::Tab),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Space) || i.key_pressed(Key::Insert),
                !alt && i.key_pressed(Key::F3),
                !alt && i.key_pressed(Key::F4),
                !alt && i.key_pressed(Key::F5),
                !alt && i.key_pressed(Key::F6),
                !alt && i.key_pressed(Key::F7),
                !alt && i.key_pressed(Key::F8),
                !alt && i.key_pressed(Key::F11),
                alt && i.key_pressed(Key::F1),
                alt && i.key_pressed(Key::F2),
            )
        });

        if f11 {
            self.cmd_maximize = !self.cmd_maximize;
            return;
        }

        if alt_f1 {
            self.commander_cycle_drive(true);
            return;
        }
        if alt_f2 {
            self.commander_cycle_drive(false);
            return;
        }
        if tab {
            self.cmd_active_left = !self.cmd_active_left;
            return;
        }
        if down {
            self.commander_step_cursor(1);
            return;
        }
        if up {
            self.commander_step_cursor(-1);
            return;
        }
        if backspace {
            let left = self.cmd_active_left;
            self.commander_go_up(left);
            return;
        }
        if space_or_ins {
            self.commander_toggle_mark_selected();
            self.commander_step_cursor(1);
            return;
        }
        if enter {
            self.commander_activate_selected();
            return;
        }
        if f3 {
            self.commander_open_in_editor(true);
            return;
        }
        if f4 {
            self.commander_open_in_editor(false);
            return;
        }
        if f5 {
            self.commander_copy_or_move(false);
            return;
        }
        if f6 {
            self.commander_copy_or_move(true);
            return;
        }
        if f7 {
            self.cmd_mkdir_open = true;
            return;
        }
        if f8 {
            self.commander_delete_selected();
        }
    }

    fn active_pane_paths(&self) -> Vec<String> {
        let entries = if self.cmd_active_left {
            &self.cmd_left_entries
        } else {
            &self.cmd_right_entries
        };
        entries.iter().map(|e| e.path.clone()).collect()
    }

    fn active_selected(&self) -> Option<String> {
        if self.cmd_active_left {
            self.cmd_left_sel.clone()
        } else {
            self.cmd_right_sel.clone()
        }
    }

    fn commander_step_cursor(&mut self, delta: isize) {
        let paths = self.active_pane_paths();
        let cur = self.active_selected();
        let next = step_selection(&paths, cur.as_deref(), delta);
        if self.cmd_active_left {
            self.cmd_left_sel = next;
        } else {
            self.cmd_right_sel = next;
        }
    }

    fn commander_toggle_mark_selected(&mut self) {
        let Some(sel) = self.active_selected() else {
            return;
        };
        let marks = if self.cmd_active_left {
            &mut self.cmd_left_marks
        } else {
            &mut self.cmd_right_marks
        };
        if !marks.remove(&sel) {
            marks.insert(sel);
        }
    }

    fn commander_activate_selected(&mut self) {
        let Some(sel) = self.active_selected() else {
            return;
        };
        let p = PathBuf::from(&sel);
        if p.is_dir() {
            let left = self.cmd_active_left;
            if left {
                self.cmd_left = sel.clone();
                if let Some(slot) = self.cmd_left_tabs.get_mut(self.cmd_left_tab) {
                    *slot = sel;
                }
            } else {
                self.cmd_right = sel.clone();
                if let Some(slot) = self.cmd_right_tabs.get_mut(self.cmd_right_tab) {
                    *slot = sel;
                }
            }
            self.commander_load(left);
        } else {
            self.commander_open_in_editor(true);
        }
    }

    pub(crate) fn commander_open_in_editor(&mut self, viewer_mode: bool) {
        let Some(sel) = self.active_selected() else {
            self.cmd_msg = "Select a file first (F3 View / F4 Edit)".to_string();
            return;
        };
        if Path::new(&sel).is_dir() {
            self.cmd_msg = format!("Cannot view/edit directory: {sel}");
            return;
        }
        self.cmd_edit_path = sel;
        self.cmd_edit_viewer = viewer_mode;
        self.cmd_edit_hex = false;
        self.cmd_edit_loaded = false;
        self.goto_page(Page::EditorViewer);
    }

    /// F5 Copy or F6 Move marked (or selected) items to the opposite pane.
    pub(crate) fn commander_copy_or_move(&mut self, is_move: bool) {
        let verb = if is_move { "move" } else { "copy" };
        if !self.arm_confirm {
            self.cmd_msg = format!(
                "F{} {verb} requires Confirm gate armed in the top bar (Alt+A)",
                if is_move { 6 } else { 5 }
            );
            return;
        }
        let left = self.cmd_active_left;
        let dest_dir = if left {
            self.cmd_right.clone()
        } else {
            self.cmd_left.clone()
        };
        let marks: Vec<String> = if left {
            self.cmd_left_marks.iter().cloned().collect()
        } else {
            self.cmd_right_marks.iter().cloned().collect()
        };
        let targets = if !marks.is_empty() {
            marks
        } else if let Some(s) = self.active_selected() {
            vec![s]
        } else {
            self.cmd_msg = format!("Select or mark item(s) to {verb}");
            return;
        };

        let mut ok_count = 0usize;
        let mut last_err = String::new();
        for src in &targets {
            let src_path = PathBuf::from(src);
            let Some(fname) = src_path.file_name() else {
                continue;
            };
            let dst_path = PathBuf::from(&dest_dir).join(fname);
            let cmd = if src_path.is_dir() {
                Command::FsDir {
                    args: wincraft_core::dirapi::DirOpArgs {
                        operation: if is_move {
                            "move_directory".to_string()
                        } else {
                            "copy_tree".to_string()
                        },
                        path: Some(src_path),
                        destination_path: Some(dst_path),
                        overwrite: true,
                        confirm: true,
                        ..Default::default()
                    },
                }
            } else {
                Command::FsFile {
                    args: wincraft_core::fileapi::FileOpArgs {
                        operation: if is_move {
                            "move_file".to_string()
                        } else {
                            "copy_file".to_string()
                        },
                        path: Some(src_path),
                        destination_path: Some(dst_path),
                        overwrite: true,
                        create_parents: true,
                        confirm: true,
                        ..Default::default()
                    },
                }
            };
            match self.exec(&cmd) {
                Ok(_) => ok_count += 1,
                Err(e) => last_err = e.to_string(),
            }
        }
        if left {
            self.cmd_left_marks.clear();
        } else {
            self.cmd_right_marks.clear();
        }
        self.commander_load(true);
        self.commander_load(false);
        self.cmd_msg = if last_err.is_empty() {
            format!(
                "F{}: {verb}d {ok_count} item(s) -> {dest_dir}",
                if is_move { 6 } else { 5 }
            )
        } else {
            format!(
                "F{}: {ok_count} ok, error: {last_err}",
                if is_move { 6 } else { 5 }
            )
        };
    }

    /// F8 Delete marked (or selected) items (confirm-gated).
    pub(crate) fn commander_delete_selected(&mut self) {
        if !self.arm_confirm {
            self.cmd_msg =
                "F8 delete requires Confirm gate armed in the top bar (Alt+A)".to_string();
            return;
        }
        let left = self.cmd_active_left;
        let marks: Vec<String> = if left {
            self.cmd_left_marks.iter().cloned().collect()
        } else {
            self.cmd_right_marks.iter().cloned().collect()
        };
        let targets = if !marks.is_empty() {
            marks
        } else if let Some(s) = self.active_selected() {
            vec![s]
        } else {
            self.cmd_msg = "Select or mark item(s) to delete".to_string();
            return;
        };
        let mut ok_count = 0usize;
        let mut last_err = String::new();
        for src in &targets {
            let src_path = PathBuf::from(src);
            let cmd = if src_path.is_dir() {
                Command::FsDir {
                    args: wincraft_core::dirapi::DirOpArgs {
                        operation: "remove_directory".to_string(),
                        path: Some(src_path),
                        recursive: true,
                        confirm: true,
                        ..Default::default()
                    },
                }
            } else {
                Command::FsFile {
                    args: wincraft_core::fileapi::FileOpArgs {
                        operation: "delete_file".to_string(),
                        path: Some(src_path),
                        confirm: true,
                        ..Default::default()
                    },
                }
            };
            match self.exec(&cmd) {
                Ok(_) => ok_count += 1,
                Err(e) => last_err = e.to_string(),
            }
        }
        if left {
            self.cmd_left_marks.clear();
        } else {
            self.cmd_right_marks.clear();
        }
        self.commander_load(left);
        self.cmd_msg = if last_err.is_empty() {
            format!("F8: deleted {ok_count} item(s)")
        } else {
            format!("F8: {ok_count} deleted, error: {last_err}")
        };
    }

    /// Inline F7 New Folder prompt bar.
    pub(crate) fn render_commander_mkdir_bar(&mut self, ui: &mut Ui) {
        if !self.cmd_mkdir_open {
            return;
        }
        let left = self.cmd_active_left;
        let base_dir = if left {
            self.cmd_left.clone()
        } else {
            self.cmd_right.clone()
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("F7 New Folder in {base_dir}:"))
                    .strong()
                    .color(Color32::from_rgb(56, 189, 248)),
            );
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.cmd_mkdir_name)
                    .desired_width(220.0)
                    .hint_text("folder-name"),
            );
            let create = ui.button("Create").clicked()
                || (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if create {
                let name = self.cmd_mkdir_name.trim().to_string();
                if name.is_empty() {
                    self.cmd_msg = "F7: folder name is empty".to_string();
                } else if !self.arm_confirm {
                    self.cmd_msg =
                        "F7 mkdir requires Confirm gate armed in the top bar (Alt+A)".to_string();
                } else {
                    let target = PathBuf::from(&base_dir).join(&name);
                    let cmd = Command::FsDir {
                        args: wincraft_core::dirapi::DirOpArgs {
                            operation: "create_directory".to_string(),
                            path: Some(target.clone()),
                            confirm: true,
                            ..Default::default()
                        },
                    };
                    self.cmd_msg = match self.exec(&cmd) {
                        Ok(_) => {
                            self.cmd_mkdir_name.clear();
                            self.cmd_mkdir_open = false;
                            self.commander_load(left);
                            format!("F7: created {}", target.display())
                        }
                        Err(e) => format!("F7 failed: {e}"),
                    };
                }
            }
            if ui.button("Cancel").clicked() {
                self.cmd_mkdir_open = false;
            }
        });
    }

    /// Classic clickable FAR bottom function-key bar.
    pub(crate) fn render_far_fkey_bar(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let active_label = if self.cmd_active_left {
                "LEFT"
            } else {
                "RIGHT"
            };
            ui.label(
                RichText::new(format!("Active: {active_label}"))
                    .small()
                    .strong()
                    .color(Color32::from_rgb(56, 189, 248)),
            );
            if ui.small_button("Tab Pane").clicked() {
                self.cmd_active_left = !self.cmd_active_left;
            }
            if ui.small_button("F3 View").clicked() {
                self.commander_open_in_editor(true);
            }
            if ui.small_button("F4 Edit").clicked() {
                self.commander_open_in_editor(false);
            }
            if ui.small_button("F5 Copy").clicked() {
                self.commander_copy_or_move(false);
            }
            if ui.small_button("F6 Move").clicked() {
                self.commander_copy_or_move(true);
            }
            if ui.small_button("F7 Mkdir").clicked() {
                self.cmd_mkdir_open = !self.cmd_mkdir_open;
            }
            if ui.small_button("F8 Delete").clicked() {
                self.commander_delete_selected();
            }
            if ui.small_button("Alt+F1 Drive L").clicked() {
                self.commander_cycle_drive(true);
            }
            if ui.small_button("Alt+F2 Drive R").clicked() {
                self.commander_cycle_drive(false);
            }
            let max_label = if self.cmd_maximize {
                "Restore (F11)"
            } else {
                "Maximize (F11)"
            };
            if ui
                .selectable_label(self.cmd_maximize, max_label)
                .on_hover_text("Toggle full-screen classic FAR dual-pane layout (F11)")
                .clicked()
            {
                self.cmd_maximize = !self.cmd_maximize;
            }
        });
    }

    /// Render the Left and Right FAR Commander panes side-by-side inside
    /// optically separated bordered frames with a draggable vertical divider
    /// (double-click resets to 50/50).
    pub(crate) fn render_commander_dual_panes(&mut self, ui: &mut Ui) {
        let total_w = ui.available_width().max(360.0);
        let divider_w = 12.0;
        let content_w = (total_w - divider_w).max(240.0);
        let min_pane = 180.0_f32.min(content_w * 0.4);
        let left_w = (content_w * self.cmd_pane_split).clamp(min_pane, content_w - min_pane);
        let right_w = (content_w - left_w).max(min_pane);

        let active_border = Color32::from_rgb(56, 189, 248);
        let idle_border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        let pane_bg = ui.visuals().extreme_bg_color.linear_multiply(0.45);

        let mut split_delta_x: Option<f32> = None;
        let mut reset_split = false;

        let divider_rect_cell = ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // Left pane frame
                let left_stroke = if self.cmd_active_left {
                    egui::Stroke::new(1.5, active_border)
                } else {
                    egui::Stroke::new(1.0, idle_border)
                };
                let left_resp = egui::Frame::NONE
                    .fill(pane_bg)
                    .stroke(left_stroke)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((left_w - 16.0).max(120.0));
                            ui.set_max_width((left_w - 16.0).max(120.0));
                            self.render_commander_pane(ui, true);
                        });
                    })
                    .response;

                // Allocate draggable divider spanning the pane height
                let pane_h = left_resp.rect.height().max(320.0);
                let (div_rect, div_resp) = ui.allocate_exact_size(
                    egui::Vec2::new(divider_w, pane_h),
                    egui::Sense::click_and_drag(),
                );
                let div_resp = div_resp
                    .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                    .on_hover_text("Drag to resize panes (double-click to reset 50/50)");

                if div_resp.dragged() {
                    split_delta_x = Some(div_resp.drag_delta().x);
                }
                if div_resp.double_clicked() {
                    reset_split = true;
                }

                // Right pane frame
                let right_stroke = if !self.cmd_active_left {
                    egui::Stroke::new(1.5, active_border)
                } else {
                    egui::Stroke::new(1.0, idle_border)
                };
                let right_resp = egui::Frame::NONE
                    .fill(pane_bg)
                    .stroke(right_stroke)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width((right_w - 16.0).max(120.0));
                            ui.set_max_width((right_w - 16.0).max(120.0));
                            self.render_commander_pane(ui, false);
                        });
                    })
                    .response;

                let full_h = left_resp.rect.height().max(right_resp.rect.height());
                let full_div =
                    egui::Rect::from_min_size(div_rect.min, egui::Vec2::new(divider_w, full_h));
                (full_div, div_resp.hovered() || div_resp.dragged())
            })
            .inner;

        // Paint crisp vertical separator line + centered grip handle
        let (div_rect, highlighted) = divider_rect_cell;
        let line_color = if highlighted {
            active_border
        } else {
            idle_border
        };
        let cx = div_rect.center().x;
        ui.painter().line_segment(
            [
                egui::Pos2::new(cx, div_rect.top() + 4.0),
                egui::Pos2::new(cx, div_rect.bottom() - 4.0),
            ],
            egui::Stroke::new(if highlighted { 2.5 } else { 1.5 }, line_color),
        );
        // Subtle 3-dot grip in the vertical center of the divider
        let cy = div_rect.center().y;
        for dy in [-8.0_f32, 0.0, 8.0] {
            ui.painter()
                .circle_filled(egui::Pos2::new(cx, cy + dy), 2.0, line_color);
        }

        if reset_split {
            self.cmd_pane_split = 0.5;
        } else if let Some(dx) = split_delta_x {
            let new_ratio = (left_w + dx) / content_w;
            self.cmd_pane_split = new_ratio.clamp(0.25, 0.75);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_selection_clamps_and_steps() {
        let items = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(step_selection(&items, None, 1).as_deref(), Some("a"));
        assert_eq!(step_selection(&items, Some("a"), 1).as_deref(), Some("b"));
        assert_eq!(step_selection(&items, Some("c"), 1).as_deref(), Some("c"));
        assert_eq!(step_selection(&items, Some("b"), -1).as_deref(), Some("a"));
        assert_eq!(step_selection(&items, Some("a"), -1).as_deref(), Some("a"));
        assert!(step_selection(&[], None, 1).is_none());
    }
}
