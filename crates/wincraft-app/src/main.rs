//! `wincraft-app`: WinCraft desktop window binary on the craft-biz-ui suite shell.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

fn main() -> std::process::ExitCode {
    craft_biz_ui::app::main_with(
        wincraft_app::default_state_dir().join("wincraft.state"),
        wincraft_app::open,
        "win_status",
    )
}
