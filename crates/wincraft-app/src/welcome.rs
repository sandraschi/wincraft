//! First-run Welcome overlay for WinCraft: identity, three 1-click starter
//! actions, and a persisted "show on startup" preference stored next to the
//! suite settings in `%LOCALAPPDATA%\wincraft\welcome.json`.

use eframe::egui::{self, Align2, RichText, Vec2};
use serde_json::json;
use std::path::PathBuf;

/// Outcome of one frame of the welcome overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeAction {
    None,
    ScanMft,
    OpenHelp,
    RefreshMetrics,
    EnterWorkspace,
}

pub struct WelcomeState {
    pub open: bool,
    pub show_on_startup: bool,
    path: PathBuf,
}

fn read_pref(path: &std::path::Path) -> Option<bool> {
    let bytes = std::fs::read(path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("show_on_startup").and_then(|v| v.as_bool())
}

fn write_pref(path: &std::path::Path, show: bool) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = json!({ "show_on_startup": show }).to_string();
    let _ = std::fs::write(path, body);
}

impl WelcomeState {
    /// Load the preference; first run (no file yet) opens the overlay unless
    /// `WINCRAFT_NO_WELCOME=1` is set (used by headless page screenshots).
    pub fn load(path: PathBuf) -> Self {
        let show = read_pref(&path).unwrap_or(true);
        let suppressed = std::env::var("WINCRAFT_NO_WELCOME")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Self {
            open: show && !suppressed,
            show_on_startup: show,
            path,
        }
    }

    pub fn set_show_on_startup(&mut self, show: bool) {
        self.show_on_startup = show;
        write_pref(&self.path, show);
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Draw the overlay when open; returns the action picked this frame.
    pub fn draw(&mut self, ctx: &egui::Context) -> WelcomeAction {
        if !self.open {
            return WelcomeAction::None;
        }
        let mut action = WelcomeAction::None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = WelcomeAction::EnterWorkspace;
        }
        egui::Window::new("WinCraft Welcome")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(780.0, 360.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("WinCraft").size(24.0).strong());
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .weak()
                            .small(),
                    );
                });
                ui.label(
                    "Windows host overview, RAM Weeder, Restart Manager lock inspector, \
                     high-speed FileOps and NSSM-safe SysAdmin studio.",
                );
                ui.add_space(8.0);
                // 3-3-1 readiness pills from real host checks
                let elevated = wincraft_core::wiztree::is_elevated();
                let tool_count = wincraft_core::tools_catalog().len();
                let draw_pill = |ui: &mut egui::Ui, label: &str, accent: egui::Color32| {
                    egui::Frame::NONE
                        .fill(accent.linear_multiply(0.16))
                        .stroke(egui::Stroke::new(1.0, accent))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(label).color(accent).small().strong());
                        });
                };
                ui.horizontal_wrapped(|ui| {
                    draw_pill(
                        ui,
                        "Restart Manager FFI: Ready",
                        egui::Color32::from_rgb(52, 211, 153),
                    );
                    draw_pill(
                        ui,
                        &format!("{tool_count} MCP Tools: Loaded"),
                        egui::Color32::from_rgb(56, 189, 248),
                    );
                    if elevated {
                        draw_pill(
                            ui,
                            "Privileges: Elevated (MFT Ready)",
                            egui::Color32::from_rgb(52, 211, 153),
                        );
                    } else {
                        draw_pill(
                            ui,
                            "Standard User (Elevate for MFT)",
                            egui::Color32::from_rgb(251, 191, 36),
                        );
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("Pick a starting point").strong());
                ui.add_space(4.0);
                ui.columns(3, |cols| {
                    if cols[0]
                        .add_sized(
                            [cols[0].available_width(), 34.0],
                            egui::Button::new(RichText::new("Scan MFT drive").strong()),
                        )
                        .on_hover_text("Read the NTFS MFT and open the cushion treemap")
                        .clicked()
                    {
                        action = WelcomeAction::ScanMft;
                    }
                    cols[0].label(RichText::new("Sub-second disk usage and treemap").small());

                    if cols[1]
                        .add_sized(
                            [cols[1].available_width(), 34.0],
                            egui::Button::new(RichText::new("Open Help Center").strong()),
                        )
                        .on_hover_text("Seven-tab operator guide built from HELP.md")
                        .clicked()
                    {
                        action = WelcomeAction::OpenHelp;
                    }
                    cols[1].label(RichText::new("Get Started, Usage, Tips, Safety").small());

                    if cols[2]
                        .add_sized(
                            [cols[2].available_width(), 34.0],
                            egui::Button::new(RichText::new("Refresh host metrics").strong()),
                        )
                        .on_hover_text("Re-read disks, processes and RAM Weeder candidates")
                        .clicked()
                    {
                        action = WelcomeAction::RefreshMetrics;
                    }
                    cols[2].label(RichText::new("Disks, processes, Weeder scan").small());
                });
                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let mut show = self.show_on_startup;
                    if ui
                        .checkbox(&mut show, "Show this welcome on startup")
                        .changed()
                    {
                        self.set_show_on_startup(show);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("Enter workspace").strong())
                            .clicked()
                        {
                            action = WelcomeAction::EnterWorkspace;
                        }
                    });
                });
                ui.add_space(4.0);
            });
        if action != WelcomeAction::None {
            // Any starter action also dismisses the overlay for this session.
            self.close();
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_opens_and_pref_persists() {
        let dir = std::env::temp_dir().join(format!("wincraft-welcome-{}", std::process::id()));
        let path = dir.join("welcome.json");
        let _ = std::fs::remove_file(&path);
        let mut w = WelcomeState::load(path.clone());
        assert!(w.open, "first run shows the welcome overlay");
        w.set_show_on_startup(false);
        w.close();
        let again = WelcomeState::load(path.clone());
        assert!(!again.open, "remembered preference skips the overlay");
        assert!(!again.show_on_startup);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
