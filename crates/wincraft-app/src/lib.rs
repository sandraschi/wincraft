//! `wincraft-app`: L3 native `egui` desktop workstation for WinCraft on the shared
//! `craft-biz-ui` suite shell (`craft_biz_ui::app::Shell`).
//! Every change goes through `wincraft_core::dispatch` in-process (zero network/port
//! overhead); the shell supplies skins, i18n chrome, menu bar, Help Center, command
//! palette, chat dock, zoom and settings persistence.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use craft_biz::bus::Bus;
use craft_biz_ui::app::{AppMenus, Frame, NavEntry, SuiteApp, Wiring};
use craft_biz_ui::help::{AppInfo, Doc};
use craft_biz_ui::menu::{Item, Menu};
use craft_biz_ui::Tone;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Ui, Vec2};

mod commander_keys;
mod dashboard_page;
mod live_telemetry;
mod rename_page;
mod sync_page;
mod welcome;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;
use std::time::{SystemTime, UNIX_EPOCH};
use welcome::{WelcomeAction, WelcomeState};
use wincraft_core::wiztree::{
    self, compute_hierarchical_treemap, DiskUsageSummary, LayoutRect, TreeNode, TreemapTile,
};
use wincraft_core::{
    dispatch, filter_sort_paginate, payload_to_tabular, render_tabular, tools_catalog, Command,
    ExecOptions, OutputFormat,
};

/// Default settings anchor for the suite shell: `%LOCALAPPDATA%\wincraft\`.
pub fn default_state_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("wincraft")
}

/// Open the app (the suite shell passes the settings anchor path).
pub fn open(_db: &std::path::Path) -> Result<WinCraftApp, String> {
    Ok(WinCraftApp::default())
}

fn find_node_by_path<'a>(node: &'a TreeNode, target: &str) -> Option<&'a TreeNode> {
    if node.path.eq_ignore_ascii_case(target)
        || node
            .path
            .trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(target.trim_end_matches(['\\', '/']))
    {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_by_path(child, target) {
            return Some(found);
        }
    }
    None
}

/// Highlight-rule palette names to colours.
fn palette_color(name: &str) -> Color32 {
    match name.trim().to_ascii_lowercase().as_str() {
        "green" => Color32::from_rgb(16, 185, 129),
        "red" => Color32::from_rgb(248, 113, 113),
        "blue" => Color32::from_rgb(96, 165, 250),
        "violet" => Color32::from_rgb(196, 181, 253),
        "cyan" => Color32::from_rgb(103, 232, 249),
        _ => Color32::from_rgb(245, 158, 11),
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
struct CommanderState {
    left_quick: String,
    right_quick: String,
    left_view: String,
    right_view: String,
    hl_rules: String,
    pins: Vec<String>,
}

fn commander_state_path() -> PathBuf {
    default_state_dir().join("commander.json")
}

/// Simple syntax colouring for the viewer: comments, strings, numbers, keywords.
fn syntax_job(line: &str, dark: bool) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    use egui::FontId;
    let text_col = if dark {
        Color32::from_rgb(226, 232, 240)
    } else {
        Color32::from_rgb(15, 23, 42)
    };
    let comment_col = Color32::from_rgb(100, 160, 110);
    let string_col = Color32::from_rgb(230, 160, 80);
    let keyword_col = Color32::from_rgb(120, 170, 255);
    let number_col = Color32::from_rgb(90, 200, 220);
    let mut job = LayoutJob::default();
    let fmt = |c: Color32| TextFormat {
        font_id: FontId::monospace(12.0),
        color: c,
        ..Default::default()
    };
    const KEYWORDS: [&str; 16] = [
        "fn", "pub", "struct", "enum", "impl", "let", "mut", "use", "mod", "def", "class", "if",
        "else", "for", "while", "return",
    ];
    // Split code and trailing comment (// or # at line start / after space).
    let (code, comment) = if let Some(pos) = line.find("//") {
        (&line[..pos], Some(&line[pos..]))
    } else if line.trim_start().starts_with('#') {
        ("", Some(line))
    } else {
        (line, None)
    };
    let bytes: Vec<char> = code.chars().collect();
    let mut i = 0usize;
    let mut word = String::new();
    let flush_word = |job: &mut LayoutJob, word: &mut String| {
        if word.is_empty() {
            return;
        }
        let c = if KEYWORDS.contains(&word.as_str()) {
            keyword_col
        } else {
            text_col
        };
        job.append(word, 0.0, fmt(c));
        word.clear();
    };
    while i < bytes.len() {
        let c = bytes[i];
        if c == '"' || c == '\'' {
            flush_word(&mut job, &mut word);
            let quote = c;
            let mut s = String::new();
            s.push(c);
            i += 1;
            while i < bytes.len() {
                s.push(bytes[i]);
                if bytes[i] == quote && bytes[i - 1] != '\\' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            job.append(&s, 0.0, fmt(string_col));
        } else if c.is_alphanumeric() || c == '_' {
            word.push(c);
            i += 1;
        } else {
            flush_word(&mut job, &mut word);
            if c.is_ascii_digit() {
                job.append(&c.to_string(), 0.0, fmt(number_col));
            } else {
                job.append(&c.to_string(), 0.0, fmt(text_col));
            }
            i += 1;
        }
    }
    flush_word(&mut job, &mut word);
    if let Some(comment) = comment {
        job.append(comment, 0.0, fmt(comment_col));
    }
    job
}

/// Parse a human size for the splitter: plain bytes or suffixes K/M/G (e.g. 700M).
fn parse_human_size(raw: &str) -> u64 {
    let t = raw.trim().to_ascii_uppercase();
    if t.is_empty() {
        return 0;
    }
    let (num, mult): (&str, u64) =
        if let Some(n) = t.strip_suffix("GB").or_else(|| t.strip_suffix('G')) {
            (n, 1024 * 1024 * 1024)
        } else if let Some(n) = t.strip_suffix("MB").or_else(|| t.strip_suffix('M')) {
            (n, 1024 * 1024)
        } else if let Some(n) = t.strip_suffix("KB").or_else(|| t.strip_suffix('K')) {
            (n, 1024)
        } else {
            (t.as_str(), 1)
        };
    num.trim().parse::<u64>().unwrap_or(0).saturating_mul(mult)
}

fn format_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    HostDisks,
    Processes,
    Ports,
    CpuAuditAndThermals,
    RamWeeder,
    FileOps,
    LockInspector,
    ServicesNssm,
    StartupAndRegistry,
    DoctorAndHelp,
    DiskTreemap,
    ShellConsole,
    Settings,
    Commander,
    Rename,
    Sync,
    EditorViewer,
}

impl Page {
    pub const fn all() -> [Page; 18] {
        [
            Page::Dashboard,
            Page::HostDisks,
            Page::Processes,
            Page::Ports,
            Page::CpuAuditAndThermals,
            Page::RamWeeder,
            Page::FileOps,
            Page::LockInspector,
            Page::ServicesNssm,
            Page::StartupAndRegistry,
            Page::DoctorAndHelp,
            Page::DiskTreemap,
            Page::ShellConsole,
            Page::Settings,
            Page::Commander,
            Page::Rename,
            Page::Sync,
            Page::EditorViewer,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::HostDisks => "Host & Disks",
            Page::Processes => "Processes",
            Page::Ports => "Ports",
            Page::CpuAuditAndThermals => "CPU Audit & Thermals",
            Page::RamWeeder => "RAM Weeder",
            Page::FileOps => "High-Speed FileOps",
            Page::LockInspector => "Who Locks This File?",
            Page::ServicesNssm => "Services & NSSM",
            Page::StartupAndRegistry => "Startup & Registry",
            Page::DoctorAndHelp => "Doctor, Tools & Brochure",
            Page::DiskTreemap => "MFT Cushion Treemap",
            Page::ShellConsole => "Shell Console",
            Page::Settings => "Settings",
            Page::Commander => "FAR Commander",
            Page::Rename => "Folder Rename",
            Page::Sync => "Folder Sync",
            Page::EditorViewer => "Editor & Viewer",
        }
    }

    fn label_de(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::HostDisks => "Host & Datenträger",
            Page::Processes => "Prozesse",
            Page::Ports => "Ports",
            Page::CpuAuditAndThermals => "CPU-Audit & Thermik",
            Page::RamWeeder => "RAM-Weeder",
            Page::FileOps => "High-Speed FileOps",
            Page::LockInspector => "Wer sperrt diese Datei?",
            Page::ServicesNssm => "Dienste & NSSM",
            Page::StartupAndRegistry => "Autostart & Registry",
            Page::DoctorAndHelp => "Doctor, Tools & Broschüre",
            Page::DiskTreemap => "MFT-Cushion-Treemap",
            Page::ShellConsole => "Shell-Konsole",
            Page::Settings => "Einstellungen",
            Page::Commander => "FAR-Commander",
            Page::Rename => "Ordner umbenennen",
            Page::Sync => "Ordner synchronisieren",
            Page::EditorViewer => "Editor & Betrachter",
        }
    }

    /// Navigation rail glyph (monochrome-safe set drawn by the suite fonts).
    fn icon(self) -> &'static str {
        match self {
            Page::Dashboard => "\u{25C9}",
            Page::HostDisks => "\u{25A3}",
            Page::Processes => "\u{25A6}",
            Page::Ports => "\u{25CB}",
            Page::CpuAuditAndThermals => "\u{25B2}",
            Page::RamWeeder => "\u{2630}",
            Page::FileOps => "\u{25A3}",
            Page::LockInspector => "\u{2699}",
            Page::ServicesNssm => "\u{2699}",
            Page::StartupAndRegistry => "\u{21BB}",
            Page::DoctorAndHelp => "\u{2709}",
            Page::DiskTreemap => "\u{25A6}",
            Page::ShellConsole => "\u{25B6}",
            Page::Settings => "\u{2699}",
            Page::Commander => "\u{25A6}",
            Page::Rename => "\u{25A4}",
            Page::Sync => "\u{21BB}",
            Page::EditorViewer => "\u{25A4}",
        }
    }

    /// View index in `Page::all()`.
    fn index(self) -> usize {
        Page::all().iter().position(|p| *p == self).unwrap_or(0)
    }

    fn from_index(i: usize) -> Page {
        Page::all().get(i).copied().unwrap_or(Page::Dashboard)
    }

    /// Sidebar group caption. `None` keeps the entry ungrouped.
    fn nav_group(self, de: bool) -> Option<&'static str> {
        match self {
            Page::Dashboard => Some(if de { "Übersicht" } else { "Overview" }),
            Page::HostDisks
            | Page::Processes
            | Page::Ports
            | Page::CpuAuditAndThermals
            | Page::RamWeeder => Some("Host"),
            Page::FileOps
            | Page::LockInspector
            | Page::DiskTreemap
            | Page::Commander
            | Page::Rename
            | Page::Sync
            | Page::EditorViewer => Some(if de { "Dateien" } else { "Files" }),
            Page::ServicesNssm | Page::StartupAndRegistry | Page::ShellConsole => Some("System"),
            Page::DoctorAndHelp | Page::Settings => {
                Some(if de { "Arbeitsplatz" } else { "Workstation" })
            }
        }
    }
}

pub static MENU_CATALOG: &[(&str, &str, &str)] = &[
    // File
    ("file_scan_mft", "Scan MFT Drive...", "Ctrl+M"),
    ("file_export_csv", "Export Current View (CSV)", "Ctrl+E"),
    ("file_export_md", "Export Current View (Markdown)", ""),
    ("file_export_txt", "Export Current View (Text)", ""),
    ("file_export_json", "Export Current View (JSON)", ""),
    ("file_open_backups", "Open Backups Folder", ""),
    ("file_pdf_brochure", "Open PDF Brochure", ""),
    ("file_epub_brochure", "Open EPUB Brochure", ""),
    ("file_html_brochure", "Open HTML Brochure", ""),
    ("file_relaunch_admin", "Relaunch as Admin (UAC)", ""),
    ("file_quit", "Quit", "Ctrl+Q"),
    // Edit
    ("edit_filter", "Filter Table / Cards...", "Ctrl+F"),
    ("edit_clear_filter", "Clear Filters", "Esc"),
    ("edit_toggle_readonly", "Toggle Read-Only Guard", ""),
    ("edit_toggle_confirm", "Toggle Arm Confirm Gate", ""),
    ("edit_preferences", "Preferences...", "Ctrl+,"),
    // View
    ("view_mode_cards", "View: Cards (Default)", ""),
    ("view_mode_table", "View: List / Table", ""),
    ("view_mode_json", "View: Raw JSON", ""),
    ("view_page_1", "1. Dashboard", ""),
    ("view_page_2", "2. Processes & Ports", ""),
    ("view_page_3", "3. CPU Audit & Thermals", ""),
    ("view_page_4", "4. RAM Weeder", ""),
    ("view_page_5", "5. High-Speed FileOps", ""),
    ("view_page_6", "6. Lock Inspector", ""),
    ("view_page_7", "7. Services & NSSM", ""),
    ("view_page_8", "8. Startup & Registry", ""),
    ("view_page_9", "9. Doctor & Tools", ""),
    ("view_page_10", "10. MFT Cushion Treemap", ""),
    ("view_zoom_in", "Zoom In", "Ctrl+="),
    ("view_zoom_out", "Zoom Out", "Ctrl+-"),
    ("view_zoom_reset", "Reset Zoom (100%)", "Ctrl+1"),
    ("view_theme_dark", "Theme: Dark (Slate-950)", ""),
    ("view_theme_light", "Theme: Light", ""),
    // Commands / SysAdmin
    ("cmd_refresh_telemetry", "Refresh Telemetry & Metrics", "F5"),
    ("cmd_scan_procs", "Scan Running Processes", ""),
    ("cmd_scan_ports", "Scan Active Listening Ports", ""),
    ("cmd_scan_weeder", "Scan RAM Working Sets", ""),
    ("cmd_run_cpu_audit", "Run CPU Thermals & Audit", ""),
    ("cmd_run_doctor", "Verify Restart Manager Doctor", ""),
    ("cmd_scan_mft", "Scan Drive MFT Records", ""),
    ("cmd_open_rename", "Open Folder Rename", ""),
    ("cmd_open_sync", "Open Folder Sync", ""),
    (
        "cmd_treemap_browser",
        "Open Interactive D3 Treemap in Browser",
        "",
    ),
    // Window
    ("win_reset_layout", "Reset Panel Layout", ""),
    ("win_toggle_kpi", "Toggle Host KPI Ribbon", ""),
    ("win_toggle_safety", "Safety & Invariants Info...", ""),
    // Help
    ("help_palette", "Command Palette...", "Ctrl+K"),
    ("help_shortcuts", "Keyboard Shortcuts...", "F1"),
    ("help_getting_started", "Getting Started...", ""),
    ("help_usage", "Usage (GUI, CLI & MCP)...", ""),
    ("help_tips", "Tips & Tricks...", ""),
    ("help_pitfalls", "Common Pitfalls & Safety...", ""),
    ("help_planned", "Planned Extensions...", ""),
    ("help_catalog", "31 MCP Tools Reference...", ""),
    ("help_docs", "Project Files & Docs...", ""),
    ("help_licenses", "Licenses & Notices...", ""),
    ("help_about", "About WinCraft", ""),
];

/// Every MCP tool and where the window performs it (checked by a test via
/// `craft_biz_ui::coverage::check`). Tools without a dedicated control are
/// still reachable through the suite Ctrl+K command palette forms.
pub const COVERAGE: &[(&str, &str)] = &[
    ("win_status", "Dashboard KPI ribbon; Refresh"),
    ("win_doctor", "Doctor, Tools & Brochure page; Refresh"),
    ("win_disk_list", "Dashboard disks cards"),
    ("win_env_audit", "Dashboard KPI ribbon"),
    ("win_proc_list", "Processes page"),
    ("win_port_map", "Ports page"),
    ("win_weeder_scan", "RAM Weeder page; Refresh"),
    (
        "win_weeder_reap",
        "RAM Weeder card action Reap PID (confirm gate)",
    ),
    (
        "win_lock_inspect",
        "Who Locks This File? page; treemap inspector",
    ),
    (
        "win_fs_list",
        "High-Speed FileOps List Directory; disk card Browse",
    ),
    ("win_fs_du", "High-Speed FileOps Disk Usage"),
    (
        "win_fs_large",
        "High-Speed FileOps Find Largest Files; disk card Large Files",
    ),
    (
        "win_fs_dups",
        "High-Speed FileOps Find Duplicates; disk card Duplicates",
    ),
    (
        "win_fs_hash",
        "FileOps/gauge quick action (SHA-256); Ctrl+K palette",
    ),
    ("win_fs_grep", "High-Speed FileOps Search Text"),
    (
        "win_fs_backup_write",
        "Ctrl+K command palette form (confirm gate)",
    ),
    ("win_fs_undo_backup", "Ctrl+K command palette form"),
    ("win_fs_archive_inspect", "Ctrl+K command palette form"),
    ("win_fs_archive_create", "Ctrl+K command palette form"),
    ("win_svc_list", "Services & NSSM page"),
    (
        "win_svc_control",
        "Services card actions start/stop/restart (confirm gate)",
    ),
    (
        "win_startup_list",
        "Startup & Registry List Startup Autoruns",
    ),
    ("win_task_list", "Ctrl+K command palette form"),
    ("win_reg_read", "Startup & Registry Read Key"),
    (
        "win_reg_write",
        "Ctrl+K command palette form (confirm gate)",
    ),
    ("win_event_tail", "Startup & Registry Tail System Event Log"),
    ("win_cpu_audit", "CPU Audit & Thermals page"),
    ("win_thermal_status", "CPU Audit & Thermals page"),
    (
        "win_mft_search",
        "MFT Cushion Treemap drive scan; Ctrl+K palette",
    ),
    ("win_disk_usage", "Ctrl+K command palette form"),
    (
        "win_treemap",
        "MFT Cushion Treemap (Open Treemap in Browser)",
    ),
    ("win_shell_powershell", "Shell Console page (confirm gate)"),
    ("win_shell_cmd", "Shell Console page (confirm gate)"),
    (
        "win_fs_get_attributes",
        "FAR Commander page (attributes of selection)",
    ),
    (
        "win_fs_set_attributes",
        "FAR Commander page or Ctrl+K command palette form (confirm gate)",
    ),
    (
        "win_fs_get_dates",
        "FAR Commander page (dates of selection)",
    ),
    (
        "win_fs_set_dates",
        "FAR Commander page or Ctrl+K command palette form (confirm gate)",
    ),
    (
        "win_fs_file",
        "Ctrl+K command palette form; FileOps page for scans",
    ),
    (
        "win_fs_dir",
        "Ctrl+K command palette form; FAR Commander panes; FileOps page for scans",
    ),
    (
        "win_fs_search",
        "Ctrl+K command palette form; FileOps page for text search",
    ),
    (
        "win_fs_link",
        "FAR Commander page link dialog (Alt+F6); panes show link columns",
    ),
    (
        "win_fs_multi_rename",
        "Folder Rename page (preview then Apply, confirm gate); FAR Commander multi-rename section",
    ),
    ("win_fs_split", "Ctrl+K command palette form (confirm gate)"),
    (
        "win_fs_hex",
        "Editor & Viewer page (Hex mode: paging, byte find, copy); FAR Commander hex section",
    ),
    (
        "win_fs_compare_trees",
        "Folder Sync page compare; FAR Commander compare folders section",
    ),
    (
        "win_fs_sync",
        "Folder Sync page (update / mirror / two-way, dry-run then Apply)",
    ),
    (
        "win_fs_archive_extract",
        "Ctrl+K command palette form (confirm gate); FileOps archive inspect/create on the page",
    ),
    (
        "win_fs_compress",
        "Ctrl+K command palette form (confirm gate)",
    ),
    (
        "win_json",
        "Ctrl+K command palette form (write/patch confirm gate)",
    ),
    (
        "win_sys_query",
        "Dashboard/Diagnostics via Ctrl+K command palette form",
    ),
    (
        "win_proc_mgmt",
        "RAM Weeder page (kill via Reap PID); Ctrl+K command palette form",
    ),
    (
        "win_env_vars",
        "Ctrl+K command palette form (set/delete confirm gate)",
    ),
    (
        "win_firewall",
        "Ctrl+K command palette form (add/delete confirm gate)",
    ),
    (
        "win_acl",
        "Ctrl+K command palette form (grant/revoke/inheritance confirm gate)",
    ),
    (
        "win_task_admin",
        "Ctrl+K command palette form (confirm gate)",
    ),
    (
        "win_reg_admin",
        "Ctrl+K command palette form (confirm gate)",
    ),
    (
        "win_event_admin",
        "Ctrl+K command palette form (export/clear confirm gate)",
    ),
    (
        "win_apps",
        "Ctrl+K command palette form (uninstall confirm gate)",
    ),
    (
        "win_accounts",
        "Ctrl+K command palette form (mutations confirm gate)",
    ),
    ("win_fs_archive_list", "FAR Commander page Archive browser"),
];

#[derive(Debug, Clone)]
enum PendingAction {
    BrowseMount(String),
    LargeFilesMount(String),
    DupsMount(String),
    InspectLockPath(String),
    HashFilePath(String),
    FilterProcessPid(String),
    ReapPid(u32),
    ServiceControl { name: String, action: String },
}

pub struct WinCraftApp {
    opts: ExecOptions,
    page: Page,
    /// View the shell should switch to after this frame (set by quick actions).
    goto: Option<usize>,
    bus: Bus,
    lang_de: bool,
    welcome: WelcomeState,
    shell_kind: String,
    shell_command: String,
    shell_cwd: String,
    shell_timeout: u64,
    shell_output: Option<Value>,
    cmd_left: String,
    cmd_right: String,
    cmd_left_entries: Vec<wincraft_core::fileops::FileEntry>,
    cmd_right_entries: Vec<wincraft_core::fileops::FileEntry>,
    cmd_left_sel: Option<String>,
    cmd_right_sel: Option<String>,
    cmd_msg: String,
    cmd_link_target: String,
    cmd_link_new: String,
    cmd_link_type: String,
    cmd_meta: Option<String>,
    cmd_rename_dir: String,
    cmd_rename_find: String,
    cmd_rename_replace: String,
    cmd_rename_filter: String,
    cmd_rename_prefix: String,
    cmd_rename_suffix: String,
    cmd_rename_case: String,
    cmd_rename_dirs: bool,
    cmd_rename_recursive: bool,
    cmd_rename_case_sensitive: bool,
    cmd_rename_plan: Option<Value>,
    cmd_hex_path: String,
    cmd_hex_offset: String,
    cmd_hex_length: String,
    cmd_hex_find: String,
    cmd_hex_last_match: Option<u64>,
    cmd_hex_meta: String,
    cmd_hex_out: Option<String>,
    cmd_cmp_left: String,
    cmd_cmp_right: String,
    cmd_cmp_mode: String,
    cmd_cmp_include: String,
    cmd_cmp_exclude: String,
    cmd_cmp_slack: String,
    cmd_sync_mode: String,
    cmd_cmp_recursive: bool,
    cmd_sync_plan: Option<Value>,
    cmd_highlight_links: bool,
    cmd_loaded: bool,
    cmd_left_tabs: Vec<String>,
    cmd_left_tab: usize,
    cmd_right_tabs: Vec<String>,
    cmd_right_tab: usize,
    cmd_left_sort: String,
    cmd_left_sort_asc: bool,
    cmd_right_sort: String,
    cmd_right_sort_asc: bool,
    cmd_left_marks: BTreeSet<String>,
    cmd_right_marks: BTreeSet<String>,
    cmd_attrs: BTreeMap<String, bool>,
    cmd_date_created: String,
    cmd_date_modified: String,
    cmd_date_accessed: String,
    cmd_split_path: String,
    cmd_split_part: String,
    cmd_split_dest: String,
    cmd_split_overwrite: bool,
    cmd_cmp_result: Option<Value>,
    cmd_edit_path: String,
    cmd_edit_content: String,
    cmd_edit_find: String,
    cmd_edit_replace: String,
    cmd_edit_msg: String,
    cmd_edit_viewer: bool,
    cmd_edit_hex: bool,
    cmd_edit_loaded: bool,
    cmd_edit_encoding: String,
    cmd_edit_regex: bool,
    cmd_edit_history: Vec<String>,
    cmd_left_quick: String,
    cmd_right_quick: String,
    cmd_left_view: String,
    cmd_right_view: String,
    cmd_hl_rules: String,
    cmd_archive_entries: String,
    cmd_state_saved: String,
    cmd_queue: Vec<(String, String, String)>,
    cmd_pins: BTreeSet<String>,
    cmd_rename_regex: bool,
    cmd_rename_counter: String,
    cmd_cli: String,
    cmd_cli_history: Vec<String>,
    cmd_cli_out: Option<String>,
    cmd_archive_path: String,
    cmd_archive_dest: String,
    cmd_archive_out: Option<Value>,
    cmd_active_left: bool,
    cmd_pane_split: f32,
    cmd_maximize: bool,
    cmd_mkdir_open: bool,
    cmd_mkdir_name: String,
    telemetry: live_telemetry::TelemetryHistory,
    view_mode: OutputFormat,
    table_filter: String,
    sort_col: usize,
    sort_asc: bool,
    page_num: usize,
    page_size: usize,
    arm_confirm: bool,
    export_dir: PathBuf,
    brochure_dir: PathBuf,
    status_json: Option<Value>,
    doctor_json: Option<Value>,
    procs_json: Option<Value>,
    ports_json: Option<Value>,
    weeder_json: Option<Value>,
    fileops_json: Option<Value>,
    lock_json: Option<Value>,
    services_json: Option<Value>,
    startup_json: Option<Value>,
    reg_json: Option<Value>,
    events_json: Option<Value>,
    cpu_audit_json: Option<Value>,
    thermal_json: Option<Value>,
    proc_filter: String,
    port_filter: String,
    cpu_filter: String,
    min_cpu_sec: f64,
    min_cpu_pct: f64,
    target_path: String,
    grep_query: String,
    grep_regex: bool,
    lock_path: String,
    svc_filter: String,
    reg_key: String,
    last_message: String,
    treemap_drive: String,
    treemap_summary: Option<DiskUsageSummary>,
    treemap_zoom_path: Option<String>,
    treemap_selected_tile: Option<TreemapTile>,
    show_kpi_ribbon: bool,
    quit_requested: bool,
}

impl Default for WinCraftApp {
    fn default() -> Self {
        let start_dir = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let cs: CommanderState = std::fs::read_to_string(commander_state_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let opts = ExecOptions::default();
        let status_json = dispatch(&Command::Status, &opts).ok();
        let doctor_json = dispatch(&Command::Doctor, &opts).ok();
        let procs_json = dispatch(
            &Command::ProcList {
                filter: None,
                limit: 100,
            },
            &opts,
        )
        .ok();
        let weeder_json = dispatch(&Command::WeederScan, &opts).ok();
        Self {
            opts,
            page: Page::Dashboard,
            goto: None,
            bus: Bus::new(Bus::default_root()),
            lang_de: false,
            welcome: WelcomeState::load(default_state_dir().join("welcome.json")),
            shell_kind: "powershell".to_string(),
            shell_command: "Get-Date -Format o".to_string(),
            shell_cwd: std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            shell_timeout: 30,
            shell_output: None,
            cmd_left: start_dir.clone(),
            cmd_right: start_dir.clone(),
            cmd_left_entries: Vec::new(),
            cmd_right_entries: Vec::new(),
            cmd_left_sel: None,
            cmd_right_sel: None,
            cmd_msg: String::new(),
            cmd_link_target: String::new(),
            cmd_link_new: String::new(),
            cmd_link_type: "hard".to_string(),
            cmd_meta: None,
            cmd_rename_dir: start_dir.clone(),
            cmd_rename_find: String::new(),
            cmd_rename_replace: String::new(),
            cmd_rename_filter: String::new(),
            cmd_rename_prefix: String::new(),
            cmd_rename_suffix: String::new(),
            cmd_rename_case: String::new(),
            cmd_rename_dirs: false,
            cmd_rename_recursive: false,
            cmd_rename_case_sensitive: false,
            cmd_rename_plan: None,
            cmd_hex_path: String::new(),
            cmd_hex_offset: "0".to_string(),
            cmd_hex_length: "256".to_string(),
            cmd_hex_find: String::new(),
            cmd_hex_last_match: None,
            cmd_hex_meta: String::new(),
            cmd_hex_out: None,
            cmd_cmp_left: start_dir.clone(),
            cmd_cmp_right: String::new(),
            cmd_cmp_mode: "size".to_string(),
            cmd_cmp_include: String::new(),
            cmd_cmp_exclude: String::new(),
            cmd_cmp_slack: "0".to_string(),
            cmd_sync_mode: "update".to_string(),
            cmd_cmp_recursive: true,
            cmd_sync_plan: None,
            cmd_highlight_links: true,
            cmd_loaded: false,
            cmd_left_tabs: vec![start_dir.clone()],
            cmd_left_tab: 0,
            cmd_right_tabs: vec![start_dir.clone()],
            cmd_right_tab: 0,
            cmd_left_sort: "name".to_string(),
            cmd_left_sort_asc: true,
            cmd_right_sort: "name".to_string(),
            cmd_right_sort_asc: true,
            cmd_left_marks: BTreeSet::new(),
            cmd_right_marks: BTreeSet::new(),
            cmd_attrs: BTreeMap::new(),
            cmd_date_created: String::new(),
            cmd_date_modified: String::new(),
            cmd_date_accessed: String::new(),
            cmd_split_path: String::new(),
            cmd_split_part: "1048576".to_string(),
            cmd_split_dest: String::new(),
            cmd_split_overwrite: false,
            cmd_cmp_result: None,
            cmd_edit_path: String::new(),
            cmd_edit_content: String::new(),
            cmd_edit_find: String::new(),
            cmd_edit_replace: String::new(),
            cmd_edit_msg: String::new(),
            cmd_edit_viewer: true,
            cmd_edit_hex: false,
            cmd_edit_loaded: false,
            cmd_edit_encoding: "utf-8".to_string(),
            cmd_edit_regex: false,
            cmd_edit_history: Vec::new(),
            cmd_left_quick: cs.left_quick.clone(),
            cmd_right_quick: cs.right_quick.clone(),
            cmd_left_view: if cs.left_view.is_empty() { "full".to_string() } else { cs.left_view.clone() },
            cmd_right_view: if cs.right_view.is_empty() { "full".to_string() } else { cs.right_view.clone() },
            cmd_hl_rules: cs.hl_rules.clone(),
            cmd_archive_entries: String::new(),
            cmd_state_saved: String::new(),
            cmd_queue: Vec::new(),
            cmd_pins: cs.pins.iter().cloned().collect(),
            cmd_rename_regex: false,
            cmd_rename_counter: String::new(),
            cmd_cli: String::new(),
            cmd_cli_history: std::fs::read_to_string(
                default_state_dir().join("cmd_history.json"),
            )
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default(),
            cmd_cli_out: None,
            cmd_archive_path: String::new(),
            cmd_archive_dest: String::new(),
            cmd_archive_out: None,
            cmd_active_left: true,
            cmd_pane_split: 0.5,
            cmd_maximize: false,
            cmd_mkdir_open: false,
            cmd_mkdir_name: String::new(),
            telemetry: live_telemetry::TelemetryHistory::default(),
            view_mode: OutputFormat::Cards,
            table_filter: String::new(),
            sort_col: 0,
            sort_asc: true,
            page_num: 1,
            page_size: 25,
            arm_confirm: false,
            export_dir: std::env::var_os("LOCALAPPDATA")
                .map_or_else(std::env::temp_dir, PathBuf::from)
                .join("wincraft")
                .join("exports"),
            brochure_dir: std::env::var_os("LOCALAPPDATA")
                .map_or_else(std::env::temp_dir, PathBuf::from)
                .join("wincraft")
                .join("brochure"),
            status_json,
            doctor_json,
            procs_json,
            ports_json: None,
            weeder_json,
            fileops_json: None,
            lock_json: None,
            services_json: None,
            startup_json: None,
            reg_json: None,
            events_json: None,
            cpu_audit_json: None,
            thermal_json: None,
            proc_filter: String::new(),
            port_filter: String::new(),
            cpu_filter: String::new(),
            min_cpu_sec: 30.0,
            min_cpu_pct: 5.0,
            target_path: std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            grep_query: "WinCraft".to_string(),
            grep_regex: false,
            lock_path: std::env::current_dir()
                .map(|p| p.join("Cargo.toml").display().to_string())
                .unwrap_or_default(),
            svc_filter: String::new(),
            reg_key: r"HKCU\Environment".to_string(),
            last_message:
                "Ready -- Cards view active (switchable to List/JSON, sortable, filterable, paginated, exportable)."
                    .to_string(),
            treemap_drive: "C:\\".to_string(),
            treemap_summary: None,
            treemap_zoom_path: None,
            treemap_selected_tile: None,
            show_kpi_ribbon: true,
            quit_requested: false,
        }
    }
}

/// High-contrast card palette that follows the active suite theme (light or dark).
struct CardColors {
    title: Color32,
    label: Color32,
    value: Color32,
    muted: Color32,
}

fn card_colors(ui: &egui::Ui) -> CardColors {
    if ui.visuals().dark_mode {
        CardColors {
            title: Color32::from_rgb(240, 246, 252),
            label: Color32::from_rgb(148, 163, 184),
            value: Color32::from_rgb(226, 232, 240),
            muted: Color32::from_rgb(148, 163, 184),
        }
    } else {
        CardColors {
            title: Color32::from_rgb(15, 23, 42),
            label: Color32::from_rgb(71, 85, 105),
            value: Color32::from_rgb(15, 23, 42),
            muted: Color32::from_rgb(71, 85, 105),
        }
    }
}

fn badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).small().strong());
        });
}

impl WinCraftApp {
    pub fn exec(&mut self, cmd: &Command) -> Result<Value, String> {
        match dispatch(cmd, &self.opts) {
            Ok(v) => {
                self.page_num = 1;
                self.last_message = format!("OK: {cmd:?}");
                Ok(v)
            }
            Err(e) => {
                let msg = e.to_string();
                self.last_message = format!("ERR: {msg}");
                Err(msg)
            }
        }
    }

    /// Switch workspace page and ask the suite shell to show it next frame.
    fn goto_page(&mut self, page: Page) {
        self.page = page;
        self.goto = Some(page.index());
    }

    fn open_external_file(&mut self, path: &std::path::Path) {
        if !path.exists() {
            self.last_message = format!("File not found: {}", path.display());
            return;
        }
        let res = ProcessCommand::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn();
        match res {
            Ok(_) => {
                self.last_message = format!("Opened {}", path.display());
            }
            Err(e) => {
                self.last_message = format!("Failed to open {}: {e}", path.display());
            }
        }
    }

    pub fn menu_action(&mut self, id: &str) -> Result<Value, String> {
        match id {
            "file_scan_mft" => {
                let drive = self.treemap_drive.clone();
                self.goto_page(Page::DiskTreemap);
                match wiztree::scan_drive_usage(&drive, 5000) {
                    Ok(records) => {
                        let summary = wiztree::analyze_disk_records(&drive, &records, 50);
                        self.last_message = format!(
                            "MFT scan complete for {drive}: {} files ({:.2} GB)",
                            summary.total_files,
                            summary.total_size_bytes as f64 / 1_073_741_824.0
                        );
                        self.treemap_summary = Some(summary);
                        self.treemap_zoom_path = None;
                        self.treemap_selected_tile = None;
                        Ok(json!({ "scanned_drive": drive }))
                    }
                    Err(e) => {
                        let err = format!("MFT scan failed for {drive}: {e}");
                        self.last_message = err.clone();
                        Err(err)
                    }
                }
            }
            "file_export_csv" => {
                self.export_current_view(OutputFormat::Csv);
                Ok(json!({ "exported": "csv" }))
            }
            "file_export_md" => {
                self.export_current_view(OutputFormat::Md);
                Ok(json!({ "exported": "md" }))
            }
            "file_export_txt" => {
                self.export_current_view(OutputFormat::Txt);
                Ok(json!({ "exported": "txt" }))
            }
            "file_export_json" => {
                self.export_current_view(OutputFormat::Json);
                Ok(json!({ "exported": "json" }))
            }
            "file_open_backups" => {
                let _ = std::fs::create_dir_all(&self.export_dir);
                let dir = self.export_dir.clone();
                self.open_external_file(&dir);
                Ok(json!({ "opened": dir.display().to_string() }))
            }
            "file_pdf_brochure" => {
                let p = self.brochure_dir.join("wincraft-brochure.pdf");
                self.open_external_file(&p);
                Ok(json!({ "brochure": "pdf" }))
            }
            "file_epub_brochure" => {
                let p = self.brochure_dir.join("wincraft-brochure.epub");
                self.open_external_file(&p);
                Ok(json!({ "brochure": "epub" }))
            }
            "file_html_brochure" => {
                let p = self.brochure_dir.join("wincraft-brochure.html");
                self.open_external_file(&p);
                Ok(json!({ "brochure": "html" }))
            }
            "file_relaunch_admin" => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = ProcessCommand::new("powershell")
                        .args([
                            "-Command",
                            &format!("Start-Process '{}' -Verb RunAs", exe.display()),
                        ])
                        .spawn();
                    self.quit_requested = true;
                    Ok(json!({ "relaunch_admin": true }))
                } else {
                    Err("Failed to determine current executable path".to_string())
                }
            }
            "file_quit" => {
                self.quit_requested = true;
                Ok(json!({ "quit": true }))
            }
            "edit_filter" => {
                self.last_message = "Filter active. Type query in search field.".to_string();
                Ok(json!({ "filter": true }))
            }
            "edit_clear_filter" => {
                self.table_filter.clear();
                self.page_num = 1;
                Ok(json!({ "clear_filter": true }))
            }
            "edit_toggle_readonly" => {
                self.opts.read_only = !self.opts.read_only;
                self.last_message = format!(
                    "Read-Only Guard: {}",
                    if self.opts.read_only {
                        "ACTIVE"
                    } else {
                        "INACTIVE"
                    }
                );
                Ok(json!({ "read_only": self.opts.read_only }))
            }
            "edit_toggle_confirm" => {
                self.arm_confirm = !self.arm_confirm;
                self.last_message = format!(
                    "Arm Confirm Gate: {}",
                    if self.arm_confirm {
                        "ARMED"
                    } else {
                        "DISARMED"
                    }
                );
                Ok(json!({ "arm_confirm": self.arm_confirm }))
            }
            "edit_preferences" => {
                // The suite shell owns Edit > Preferences (settings dialog).
                Ok(json!({ "dialog": "shell-preferences" }))
            }
            "view_mode_cards" => {
                self.view_mode = OutputFormat::Cards;
                Ok(json!({ "view_mode": "cards" }))
            }
            "view_mode_table" => {
                self.view_mode = OutputFormat::List;
                Ok(json!({ "view_mode": "table" }))
            }
            "view_mode_json" => {
                self.view_mode = OutputFormat::Json;
                Ok(json!({ "view_mode": "json" }))
            }
            "view_page_1" => {
                self.goto_page(Page::Dashboard);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 1 }))
            }
            "view_page_2" => {
                self.goto_page(Page::Processes);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 2 }))
            }
            "view_page_ports" => {
                self.goto_page(Page::Ports);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": "ports" }))
            }
            "view_page_3" => {
                self.goto_page(Page::CpuAuditAndThermals);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 3 }))
            }
            "view_page_4" => {
                self.goto_page(Page::RamWeeder);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 4 }))
            }
            "view_page_5" => {
                self.goto_page(Page::FileOps);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 5 }))
            }
            "view_page_6" => {
                self.goto_page(Page::LockInspector);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 6 }))
            }
            "view_page_7" => {
                self.goto_page(Page::ServicesNssm);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 7 }))
            }
            "view_page_8" => {
                self.goto_page(Page::StartupAndRegistry);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 8 }))
            }
            "view_page_9" => {
                self.goto_page(Page::DoctorAndHelp);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 9 }))
            }
            "view_page_10" => {
                self.goto_page(Page::DiskTreemap);
                self.page_num = 1;
                self.sort_col = 0;
                Ok(json!({ "page": 10 }))
            }
            "view_page_11" => {
                self.goto_page(Page::ShellConsole);
                Ok(json!({ "page": 11 }))
            }
            "view_page_12" => {
                self.goto_page(Page::Settings);
                Ok(json!({ "page": 12 }))
            }
            "view_page_13" => {
                self.goto_page(Page::Commander);
                Ok(json!({ "page": 13 }))
            }
            "view_page_14" => {
                self.goto_page(Page::EditorViewer);
                Ok(json!({ "page": 14 }))
            }
            "cmd_open_rename" => {
                self.goto_page(Page::Rename);
                Ok(json!({ "page": "rename" }))
            }
            "cmd_open_sync" => {
                self.goto_page(Page::Sync);
                Ok(json!({ "page": "sync" }))
            }
            "view_page_rename" => {
                self.goto_page(Page::Rename);
                Ok(json!({ "page": "rename" }))
            }
            "view_page_sync" => {
                self.goto_page(Page::Sync);
                Ok(json!({ "page": "sync" }))
            }
            "view_zoom_in" => Ok(json!({ "zoom": "in" })),
            "view_zoom_out" => Ok(json!({ "zoom": "out" })),
            "view_zoom_reset" => Ok(json!({ "zoom": "reset" })),
            "view_theme_dark" | "view_theme_light" => {
                // The suite shell owns View > Interface Theme (skins) and Dark/Light.
                Ok(json!({ "theme": "shell" }))
            }
            "cmd_refresh_telemetry" => {
                self.status_json = self.exec(&Command::Status).ok();
                self.weeder_json = self.exec(&Command::WeederScan).ok();
                self.last_message = "Telemetry & RAM weeder metrics refreshed.".to_string();
                Ok(json!({ "telemetry": "refreshed" }))
            }
            "cmd_scan_procs" => {
                let filter = if self.proc_filter.trim().is_empty() {
                    None
                } else {
                    Some(self.proc_filter.trim().to_string())
                };
                self.procs_json = self.exec(&Command::ProcList { filter, limit: 250 }).ok();
                self.goto_page(Page::Processes);
                Ok(json!({ "scan": "procs" }))
            }
            "cmd_scan_ports" => {
                let port = self.port_filter.trim().parse::<u16>().ok();
                self.ports_json = self
                    .exec(&Command::PortMap {
                        port,
                        listening_only: true,
                    })
                    .ok();
                self.goto_page(Page::Ports);
                Ok(json!({ "scan": "ports" }))
            }
            "cmd_scan_weeder" => {
                self.weeder_json = self.exec(&Command::WeederScan).ok();
                self.goto_page(Page::RamWeeder);
                Ok(json!({ "scan": "weeder" }))
            }
            "cmd_run_cpu_audit" => {
                let filter = if self.cpu_filter.trim().is_empty() {
                    None
                } else {
                    Some(self.cpu_filter.trim().to_string())
                };
                self.cpu_audit_json = self
                    .exec(&Command::CpuAudit {
                        filter,
                        min_cpu_seconds: Some(self.min_cpu_sec),
                        min_cpu_percent: Some(self.min_cpu_pct),
                    })
                    .ok();
                self.thermal_json = self.exec(&Command::ThermalStatus).ok();
                self.goto_page(Page::CpuAuditAndThermals);
                Ok(json!({ "scan": "cpu_audit" }))
            }
            "cmd_run_doctor" => {
                self.doctor_json = self.exec(&Command::Doctor).ok();
                self.goto_page(Page::DoctorAndHelp);
                Ok(json!({ "scan": "doctor" }))
            }
            "cmd_scan_mft" => self.menu_action("file_scan_mft"),
            "cmd_treemap_browser" => {
                if let Some(summary) = &self.treemap_summary {
                    let html =
                        wiztree::generate_treemap_html(&summary.path, &summary.largest_files);
                    let temp_p = std::env::temp_dir().join("wincraft_treemap.html");
                    let _ = std::fs::write(&temp_p, html);
                    let _ = ProcessCommand::new("cmd")
                        .args(["/c", "start", "", &temp_p.to_string_lossy()])
                        .spawn();
                    self.last_message =
                        format!("Opened D3 treemap in browser: {}", temp_p.display());
                    Ok(json!({ "treemap_browser": temp_p.display().to_string() }))
                } else {
                    let err = "Scan a drive first before opening treemap in browser.".to_string();
                    self.last_message = err.clone();
                    Err(err)
                }
            }
            "win_reset_layout" => {
                self.show_kpi_ribbon = true;
                self.view_mode = OutputFormat::Cards;
                self.page_num = 1;
                self.sort_col = 0;
                self.last_message = "Layout reset to defaults.".to_string();
                Ok(json!({ "layout": "reset" }))
            }
            "win_toggle_kpi" => {
                self.show_kpi_ribbon = !self.show_kpi_ribbon;
                Ok(json!({ "show_kpi": self.show_kpi_ribbon }))
            }
            // Help dialogs (palette, shortcuts, docs, licenses, about) are the
            // suite shell's; their ids arrive as `shell.*` and never reach here.
            "win_toggle_safety" => Ok(json!({ "dialog": "help-pitfalls" })),
            other => Err(format!("unknown menu action '{other}'")),
        }
    }

    fn export_current_view(&mut self, fmt: OutputFormat) {
        let (dataset_slug, payload_opt) = match self.page {
            Page::Dashboard => ("status", self.status_json.clone()),
            Page::HostDisks => (
                "disks",
                self.status_json
                    .as_ref()
                    .and_then(|st| st.get("disks"))
                    .cloned(),
            ),
            Page::Processes => ("processes", self.procs_json.as_ref().cloned()),
            Page::Ports => ("ports", self.ports_json.as_ref().cloned()),
            Page::CpuAuditAndThermals => ("cpu_audit", self.cpu_audit_json.as_ref().cloned()),
            Page::RamWeeder => ("weeder", self.weeder_json.as_ref().cloned()),
            Page::FileOps => ("fileops", self.fileops_json.as_ref().cloned()),
            Page::LockInspector => ("locks", self.lock_json.as_ref().cloned()),
            Page::ServicesNssm => ("services", self.services_json.as_ref().cloned()),
            Page::StartupAndRegistry => (
                "startup",
                self.startup_json
                    .as_ref()
                    .or(self.reg_json.as_ref())
                    .cloned(),
            ),
            Page::DoctorAndHelp => ("tools", Some(json!({ "tools": tools_catalog() }))),
            Page::DiskTreemap => ("treemap", None),
            Page::ShellConsole => ("shell", self.shell_output.as_ref().cloned()),
            Page::Settings => ("settings", None),
            Page::Commander => ("commander", None),
            Page::Rename => ("rename", self.cmd_rename_plan.clone()),
            Page::Sync => (
                "sync",
                self.cmd_sync_plan
                    .clone()
                    .or_else(|| self.cmd_cmp_result.clone()),
            ),
            Page::EditorViewer => ("editor", None),
        };

        let Some(payload) = payload_opt else {
            self.last_message =
                "No active tabular dataset on current workspace to export.".to_string();
            return;
        };

        let tab = payload_to_tabular(&payload);

        let ext = fmt.extension();
        let _ = std::fs::create_dir_all(&self.export_dir);
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let file_path = self
            .export_dir
            .join(format!("{dataset_slug}_{epoch}.{ext}"));
        let total_cap = tab.rows.len().max(1);
        let (all_filtered, _, _) = filter_sort_paginate(
            tab.clone(),
            Some(self.table_filter.as_str()),
            Some(self.sort_col),
            self.sort_asc,
            1,
            total_cap,
        );
        let body = render_tabular(&all_filtered, &payload, fmt);
        match std::fs::write(&file_path, body) {
            Ok(()) => {
                self.last_message = format!(
                    "Exported {} rows ({:?}) -> {}",
                    all_filtered.rows.len(),
                    fmt,
                    file_path.display()
                );
            }
            Err(e) => {
                self.last_message = format!("Export failed ({}): {e}", file_path.display());
            }
        }
    }

    fn handle_pending_action(&mut self, action: PendingAction) {
        match action {
            PendingAction::BrowseMount(mount) => {
                self.target_path = mount.clone();
                self.goto_page(Page::FileOps);
                self.fileops_json = self
                    .exec(&Command::FsList {
                        path: PathBuf::from(&mount),
                        recursive: false,
                        depth: 1,
                    })
                    .ok();
            }
            PendingAction::LargeFilesMount(mount) => {
                self.target_path = mount.clone();
                self.goto_page(Page::FileOps);
                self.fileops_json = self
                    .exec(&Command::FsLarge {
                        path: PathBuf::from(&mount),
                        min_size_bytes: 10 * 1024 * 1024,
                        limit: 50,
                        skip_build_dirs: true,
                    })
                    .ok();
            }
            PendingAction::DupsMount(mount) => {
                self.target_path = mount.clone();
                self.goto_page(Page::FileOps);
                self.fileops_json = self
                    .exec(&Command::FsDups {
                        path: PathBuf::from(&mount),
                        skip_build_dirs: true,
                    })
                    .ok();
            }
            PendingAction::InspectLockPath(path) => {
                self.lock_path = path.clone();
                self.goto_page(Page::LockInspector);
                self.lock_json = self
                    .exec(&Command::LockInspect {
                        path: PathBuf::from(&path),
                    })
                    .ok();
            }
            PendingAction::HashFilePath(path) => {
                if let Ok(res) = self.exec(&Command::FsHash {
                    path: PathBuf::from(&path),
                }) {
                    let sha = res
                        .get("sha256")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown");
                    self.last_message = format!("SHA-256 ({path}): {sha}");
                }
            }
            PendingAction::FilterProcessPid(pid) => {
                self.table_filter = pid;
                self.page_num = 1;
            }
            PendingAction::ReapPid(pid) => {
                if let Ok(res) = self.exec(&Command::WeederReap {
                    pid,
                    confirm: self.arm_confirm,
                }) {
                    self.last_message = format!("Reaped PID {pid}: {res}");
                    self.weeder_json = self.exec(&Command::WeederScan).ok();
                }
            }
            PendingAction::ServiceControl { name, action } => {
                if let Ok(res) = self.exec(&Command::SvcControl {
                    name: name.clone(),
                    action: action.clone(),
                    confirm: self.arm_confirm,
                }) {
                    let ok = res
                        .get("success")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    self.last_message = format!("Service {name} ({action}): success={ok}");
                }
            }
        }
    }

    fn render_kpi_ribbon(&mut self, ui: &mut egui::Ui) {
        let (disks_count, max_disk_pct, procs_count, weeder_count, weeder_mb, dead_path_count) =
            if let Some(ref st) = self.status_json {
                let disks = st.get("disks").and_then(|v| v.as_array());
                let d_cnt = disks.map(|a| a.len()).unwrap_or(0);
                let max_pct = disks
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|d| d.get("used_percent").and_then(|v| v.as_f64()))
                            .fold(0.0_f64, f64::max)
                    })
                    .unwrap_or(0.0);
                let p_cnt = st
                    .get("running_processes")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let w_cnt = st
                    .get("weeder_candidates")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let w_mb = self
                    .weeder_json
                    .as_ref()
                    .and_then(|v| v.get("reclaimable_mb"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let dp_cnt = st
                    .get("dead_path_entries")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                (d_cnt, max_pct, p_cnt, w_cnt, w_mb, dp_cnt)
            } else {
                (0, 0.0, 0, 0, 0.0, 0)
            };

        ui.horizontal_wrapped(|ui| {
            let disk_color = if max_disk_pct >= 95.0 {
                Color32::from_rgb(248, 113, 113)
            } else if max_disk_pct >= 85.0 {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(52, 211, 153)
            };
            badge(
                ui,
                &format!("Volumes: {disks_count} (peak {max_disk_pct:.1}%)"),
                disk_color,
                Color32::from_rgb(20, 30, 42),
            );
            badge(
                ui,
                &format!("Processes: {procs_count}"),
                Color32::from_rgb(56, 189, 248),
                Color32::from_rgb(17, 28, 44),
            );
            let weeder_color = if weeder_count > 0 {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(52, 211, 153)
            };
            badge(
                ui,
                &format!("Weeder: {weeder_count} orphans ({weeder_mb:.1} MB)"),
                weeder_color,
                Color32::from_rgb(28, 25, 18),
            );
            let path_color = if dead_path_count > 0 {
                Color32::from_rgb(251, 191, 36)
            } else {
                Color32::from_rgb(52, 211, 153)
            };
            badge(
                ui,
                &format!("Dead PATH: {dead_path_count}"),
                path_color,
                Color32::from_rgb(22, 27, 36),
            );
            if self.opts.read_only {
                badge(
                    ui,
                    "READ-ONLY LOCKED",
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgb(45, 30, 12),
                );
            } else if self.arm_confirm {
                badge(
                    ui,
                    "MUTATIONS ARMED (confirm=true)",
                    Color32::from_rgb(248, 113, 113),
                    Color32::from_rgb(48, 18, 22),
                );
            } else {
                badge(
                    ui,
                    "SAFE MODE (confirm=false)",
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(14, 36, 28),
                );
            }
        });
    }

    fn render_dataset_controls_and_body(
        &mut self,
        ui: &mut egui::Ui,
        dataset_slug: &str,
        payload: &Value,
    ) {
        let tab = payload_to_tabular(payload);
        let col_count = tab.headers.len().max(1);
        if self.sort_col >= col_count {
            self.sort_col = 0;
        }
        self.page_num = self.page_num.max(1);

        let (mut paged_tab, total_rows, total_pages) = filter_sort_paginate(
            tab.clone(),
            Some(self.table_filter.as_str()),
            Some(self.sort_col),
            self.sort_asc,
            self.page_num,
            self.page_size,
        );
        if self.page_num > total_pages {
            self.page_num = total_pages.max(1);
            let (repaged, _, _) = filter_sort_paginate(
                tab.clone(),
                Some(self.table_filter.as_str()),
                Some(self.sort_col),
                self.sort_asc,
                self.page_num,
                self.page_size,
            );
            paged_tab = repaged;
        }

        // Control Bar 1: View Mode (Cards [default] | List | JSON), Filter, and Export (CSV | MD | TXT | JSON)
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("View:").strong());
                if ui
                    .selectable_label(self.view_mode == OutputFormat::Cards, "🗂 Cards (Default)")
                    .clicked()
                {
                    self.view_mode = OutputFormat::Cards;
                }
                if ui
                    .selectable_label(self.view_mode == OutputFormat::List, "☰ List / Table")
                    .clicked()
                {
                    self.view_mode = OutputFormat::List;
                }
                if ui
                    .selectable_label(self.view_mode == OutputFormat::Json, "{ } JSON")
                    .clicked()
                {
                    self.view_mode = OutputFormat::Json;
                }

                ui.separator();
                ui.label(RichText::new("🔍 Filter:").strong());
                let filter_resp = ui.text_edit_singleline(&mut self.table_filter);
                if filter_resp.changed() {
                    self.page_num = 1;
                }
                if !self.table_filter.is_empty() && ui.button("✕ Clear").clicked() {
                    self.table_filter.clear();
                    self.page_num = 1;
                }

                ui.separator();
                ui.label(RichText::new("📤 Export:").strong());
                for (btn_label, ext, fmt) in [
                    ("CSV", "csv", OutputFormat::Csv),
                    ("MD", "md", OutputFormat::Md),
                    ("TXT", "txt", OutputFormat::Txt),
                    ("JSON", "json", OutputFormat::Json),
                ] {
                    if ui.button(btn_label).clicked() {
                        let _ = std::fs::create_dir_all(&self.export_dir);
                        let epoch = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let file_path = self
                            .export_dir
                            .join(format!("{dataset_slug}_{epoch}.{ext}"));
                        let total_cap = tab.rows.len().max(1);
                        let (all_filtered, _, _) = filter_sort_paginate(
                            tab.clone(),
                            Some(self.table_filter.as_str()),
                            Some(self.sort_col),
                            self.sort_asc,
                            1,
                            total_cap,
                        );
                        let body = render_tabular(&all_filtered, payload, fmt);
                        match std::fs::write(&file_path, body) {
                            Ok(()) => {
                                self.last_message = format!(
                                    "Exported {} rows ({}) -> {}",
                                    all_filtered.rows.len(),
                                    btn_label,
                                    file_path.display()
                                );
                            }
                            Err(e) => {
                                self.last_message =
                                    format!("Export failed ({}): {e}", file_path.display());
                            }
                        }
                    }
                }
                if ui.button("📂 Open Exports Folder").clicked() {
                    let _ = std::fs::create_dir_all(&self.export_dir);
                    let dir = self.export_dir.clone();
                    self.open_external_file(&dir);
                }
            });

            // Control Bar 2: Sorting & Pagination
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("⇅ Sort:").strong());
                for (idx, h) in tab.headers.iter().enumerate() {
                    let active = self.sort_col == idx;
                    let arrow = if active {
                        if self.sort_asc {
                            " ▲"
                        } else {
                            " ▼"
                        }
                    } else {
                        ""
                    };
                    if ui.selectable_label(active, format!("{h}{arrow}")).clicked() {
                        if self.sort_col == idx {
                            self.sort_asc = !self.sort_asc;
                        } else {
                            self.sort_col = idx;
                            self.sort_asc = true;
                        }
                        self.page_num = 1;
                    }
                }

                ui.separator();
                ui.label(RichText::new("Rows/Page:").strong());
                for sz in [10usize, 25, 50, 100] {
                    if ui
                        .selectable_label(self.page_size == sz, sz.to_string())
                        .clicked()
                    {
                        self.page_size = sz;
                        self.page_num = 1;
                    }
                }

                ui.separator();
                if ui.button("⏮ First").clicked() {
                    self.page_num = 1;
                }
                if ui.button("◀ Prev").clicked() && self.page_num > 1 {
                    self.page_num -= 1;
                }
                badge(
                    ui,
                    &format!(
                        "Page {} / {} ({} of {} items)",
                        self.page_num,
                        total_pages,
                        paged_tab.rows.len(),
                        total_rows
                    ),
                    Color32::from_rgb(103, 232, 249),
                    Color32::from_rgb(15, 28, 42),
                );
                if ui.button("Next ▶").clicked() && self.page_num < total_pages {
                    self.page_num += 1;
                }
                if ui.button("Last ⏭").clicked() {
                    self.page_num = total_pages;
                }
            });
        });

        ui.add_space(6.0);

        let mut pending: Option<PendingAction> = None;
        let cc = card_colors(ui);

        // Dataset Content Rendering
        match self.view_mode {
            OutputFormat::Json => {
                ui.monospace(
                    serde_json::to_string_pretty(payload).unwrap_or_else(|_| "{}".to_string()),
                );
            }
            OutputFormat::List => {
                egui::Grid::new(format!("grid_{dataset_slug}"))
                    .striped(true)
                    .spacing([14.0, 7.0])
                    .show(ui, |ui| {
                        for (idx, h) in paged_tab.headers.iter().enumerate() {
                            let arrow = if self.sort_col == idx {
                                if self.sort_asc {
                                    " ▲"
                                } else {
                                    " ▼"
                                }
                            } else {
                                ""
                            };
                            if ui
                                .button(RichText::new(format!("{h}{arrow}")).strong())
                                .clicked()
                            {
                                if self.sort_col == idx {
                                    self.sort_asc = !self.sort_asc;
                                } else {
                                    self.sort_col = idx;
                                    self.sort_asc = true;
                                }
                                self.page_num = 1;
                            }
                        }
                        ui.label(RichText::new("Quick Actions").strong());
                        ui.end_row();

                        for row in &paged_tab.rows {
                            for cell in row {
                                ui.monospace(cell);
                            }
                            ui.horizontal(|ui| {
                                Self::render_row_quick_actions(ui, dataset_slug, row, &mut pending);
                            });
                            ui.end_row();
                        }
                    });
            }
            OutputFormat::Cards | OutputFormat::Csv | OutputFormat::Md | OutputFormat::Txt => {
                if paged_tab.rows.is_empty() {
                    ui.label(
                        RichText::new("No items to display (empty dataset or filter matched nothing). Try clearing the filter or switching to List view.")
                            .color(cc.muted),
                    );
                }
                let start_idx = (self.page_num.saturating_sub(1)) * self.page_size + 1;
                // Responsive columns: 1 column on narrow windows, 2 on wide.
                // Fixed 510px min-width previously pushed the 2nd column off-screen
                // (vertical-only ScrollArea => clipped cards looked like "cards broken").
                let avail = ui.available_width();
                let cols = if avail < 720.0 { 1 } else { 2 };
                let card_w =
                    ((avail - (cols as f32 - 1.0) * 14.0) / cols as f32 - 18.0).clamp(260.0, 620.0);
                egui::Grid::new(format!("cards_{dataset_slug}"))
                    .num_columns(cols)
                    .spacing([14.0, 12.0])
                    .show(ui, |ui| {
                        for (i, row) in paged_tab.rows.iter().enumerate() {
                            ui.group(|ui| {
                                ui.set_min_width(card_w);
                                ui.set_max_width(card_w);
                                // Grid cells are LeftToRight: force a vertical
                                // stack or every block lands side-by-side and
                                // field rows collapse into a sliver.
                                ui.vertical(|ui| {
                                    let title_col = row.first().map(|s| s.as_str()).unwrap_or("-");
                                    let second_col = row.get(1).map(|s| s.as_str()).unwrap_or("");

                                    // Card Header with status badges
                                    ui.horizontal_wrapped(|ui| {
                                        badge(
                                            ui,
                                            &format!("#{}", start_idx + i),
                                            Color32::from_rgb(103, 232, 249),
                                            Color32::from_rgb(14, 33, 48),
                                        );
                                        ui.label(
                                            RichText::new(title_col)
                                                .size(15.5)
                                                .strong()
                                                .color(cc.title),
                                        );
                                        if !second_col.is_empty() {
                                            ui.label(
                                                RichText::new(format!("· {second_col}"))
                                                    .monospace()
                                                    .color(cc.label),
                                            );
                                        }
                                        Self::render_card_badges(ui, dataset_slug, row);
                                    });

                                    // Optional visual gauge for Disks & Processes
                                    Self::render_card_gauge(ui, dataset_slug, row);

                                    ui.separator();
                                    for (h, val) in paged_tab.headers.iter().zip(row.iter()) {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("{h}:")).color(cc.label),
                                            );
                                            ui.monospace(RichText::new(val).color(cc.value));
                                        });
                                    }

                                    // Contextual Quick Actions footer
                                    ui.separator();
                                    ui.horizontal_wrapped(|ui| {
                                        Self::render_row_quick_actions(
                                            ui,
                                            dataset_slug,
                                            row,
                                            &mut pending,
                                        );
                                    });
                                }); // end vertical card stack
                            });
                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                        // Close a trailing incomplete row so a lone last card still renders.
                        if paged_tab.rows.len() % cols != 0 {
                            ui.end_row();
                        }
                    });
            }
        }

        if let Some(act) = pending {
            self.handle_pending_action(act);
        }
    }

    fn render_card_badges(ui: &mut egui::Ui, dataset_slug: &str, row: &[String]) {
        match dataset_slug {
            "services" => {
                let state = row.get(2).map(|s| s.as_str()).unwrap_or("");
                if state.eq_ignore_ascii_case("RUNNING") {
                    badge(
                        ui,
                        "● RUNNING",
                        Color32::from_rgb(52, 211, 153),
                        Color32::from_rgb(12, 38, 28),
                    );
                } else {
                    badge(
                        ui,
                        state,
                        Color32::from_rgb(148, 163, 184),
                        Color32::from_rgb(30, 36, 46),
                    );
                }
            }
            "processes" => {
                let prot = row.get(5).map(|s| s.as_str()).unwrap_or("false");
                if prot == "true" {
                    badge(
                        ui,
                        "🛡 Protected Host Process",
                        Color32::from_rgb(251, 191, 36),
                        Color32::from_rgb(44, 32, 12),
                    );
                }
            }
            "ports" => {
                let fleet_svc = row.get(5).map(|s| s.as_str()).unwrap_or("");
                if !fleet_svc.is_empty() && fleet_svc != "-" {
                    badge(
                        ui,
                        &format!("★ Fleet: {fleet_svc}"),
                        Color32::from_rgb(251, 191, 36),
                        Color32::from_rgb(46, 34, 12),
                    );
                }
            }
            _ => {}
        }
    }

    fn render_card_gauge(ui: &mut egui::Ui, dataset_slug: &str, row: &[String]) {
        if dataset_slug == "disks" {
            if let Some(pct) = row.get(1).and_then(|s| s.parse::<f32>().ok()) {
                let frac = (pct / 100.0).clamp(0.0, 1.0);
                let fill = if pct >= 95.0 {
                    Color32::from_rgb(239, 68, 68)
                } else if pct >= 85.0 {
                    Color32::from_rgb(245, 158, 11)
                } else {
                    Color32::from_rgb(16, 185, 129)
                };
                let free_gb = row.get(2).map(|s| s.as_str()).unwrap_or("?");
                let total_gb = row.get(3).map(|s| s.as_str()).unwrap_or("?");
                ui.add(egui::ProgressBar::new(frac).fill(fill).text(format!(
                    "{pct:.1}% used ({free_gb} GB free of {total_gb} GB)"
                )));
            }
        } else if dataset_slug == "processes" || dataset_slug == "weeder" {
            if let Some(mem_mb) = row.get(2).and_then(|s| s.parse::<f32>().ok()) {
                let frac = (mem_mb / 4096.0).clamp(0.02, 1.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .fill(Color32::from_rgb(14, 165, 233))
                        .text(format!("{mem_mb:.1} MB working set")),
                );
            }
        }
    }

    fn render_row_quick_actions(
        ui: &mut egui::Ui,
        dataset_slug: &str,
        row: &[String],
        pending: &mut Option<PendingAction>,
    ) {
        match dataset_slug {
            "disks" => {
                if let Some(mount) = row.first() {
                    if ui.small_button("📂 Browse").clicked() {
                        *pending = Some(PendingAction::BrowseMount(mount.clone()));
                    }
                    if ui.small_button("🔍 Large Files").clicked() {
                        *pending = Some(PendingAction::LargeFilesMount(mount.clone()));
                    }
                    if ui.small_button("🧬 Duplicates").clicked() {
                        *pending = Some(PendingAction::DupsMount(mount.clone()));
                    }
                }
            }
            "processes" | "weeder" => {
                let pid_str = row.first().cloned().unwrap_or_default();
                let prot = row.get(5).map(|s| s.as_str()).unwrap_or("false") == "true";
                if ui.small_button("🔎 Filter PID").clicked() {
                    *pending = Some(PendingAction::FilterProcessPid(pid_str.clone()));
                }
                if !prot {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        if ui.small_button("🧹 Reap PID").clicked() {
                            *pending = Some(PendingAction::ReapPid(pid));
                        }
                    }
                }
            }
            "audit" => {
                let pid_str = row.first().cloned().unwrap_or_default();
                let status_str = row.get(2).map(|s| s.as_str()).unwrap_or("");
                if ui.small_button("🔎 Filter PID").clicked() {
                    *pending = Some(PendingAction::FilterProcessPid(pid_str.clone()));
                }
                if status_str.contains("UNAUTHORIZED") || status_str.contains("SUSPICIOUS") {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        if ui.small_button("🧹 Reap Rogue PID").clicked() {
                            *pending = Some(PendingAction::ReapPid(pid));
                        }
                    }
                }
            }
            "ports" => {
                if let Some(pid_str) = row.get(4) {
                    if ui.small_button("🔎 Filter Owning PID").clicked() {
                        *pending = Some(PendingAction::FilterProcessPid(pid_str.clone()));
                    }
                }
            }
            "fileops" => {
                // Path is column 0 in items/files/matches
                if let Some(p) = row.first() {
                    if p.contains('\\') || p.contains('/') {
                        if ui.small_button("🔒 Who Locks This?").clicked() {
                            *pending = Some(PendingAction::InspectLockPath(p.clone()));
                        }
                        if ui.small_button("#️⃣ SHA-256").clicked() {
                            *pending = Some(PendingAction::HashFilePath(p.clone()));
                        }
                    }
                }
            }
            "services" => {
                if let Some(svc_name) = row.first() {
                    if ui.small_button("🔄 Restart (sc.exe)").clicked() {
                        *pending = Some(PendingAction::ServiceControl {
                            name: svc_name.clone(),
                            action: "restart".to_string(),
                        });
                    }
                    if ui.small_button("▶ Start").clicked() {
                        *pending = Some(PendingAction::ServiceControl {
                            name: svc_name.clone(),
                            action: "start".to_string(),
                        });
                    }
                    if ui.small_button("⏹ Stop").clicked() {
                        *pending = Some(PendingAction::ServiceControl {
                            name: svc_name.clone(),
                            action: "stop".to_string(),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    fn render_treemap_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let fixed_drives = wiztree::list_fixed_drives();
        let is_elevated = wiztree::is_elevated();

        // Header: title row (short, never overflows) + wrapping drive strip + always-visible actions row
        ui.horizontal(|ui| {
            ui.heading(
                RichText::new("🗺️ Hierarchical Cushion Treemap")
                    .strong()
                    .color(Color32::from_rgb(56, 189, 248)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(summary) = &self.treemap_summary {
                    let total_gb = (summary.total_size_bytes as f64) / 1_073_741_824.0;
                    ui.label(
                        RichText::new(format!(
                            "{:.2} GB Scanned ({} files)",
                            total_gb, summary.total_files
                        ))
                        .strong()
                        .color(Color32::WHITE),
                    );
                }
            });
        });

        // Drive selector strip - wraps to as many lines as needed, never pushes buttons off-screen
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Drive:").color(Color32::GRAY));
            for d in &fixed_drives {
                let can_mft = wiztree::can_read_mft(&d.root);
                let label = if can_mft {
                    format!("{} ✓ (MFT Ready)", d.root)
                } else {
                    format!("{} 🔒 (Needs Admin)", d.root)
                };
                if ui
                    .selectable_label(self.treemap_drive == d.root, label)
                    .clicked()
                {
                    self.treemap_drive = d.root.clone();
                    self.treemap_zoom_path = None;
                    self.treemap_selected_tile = None;
                }
            }
        });

        // Actions row - always on its own line so Scan can never be pushed off-screen
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(RichText::new("⚡ Scan MFT Drive").strong())
                .clicked()
            {
                let drive_target = self.treemap_drive.clone();
                match wiztree::scan_drive_usage(&drive_target, 5000) {
                    Ok(records) => {
                        let summary = wiztree::analyze_disk_records(&drive_target, &records, 50);
                        self.last_message = format!(
                            "MFT scan complete for {drive_target}: {} files scanned ({:.2} GB)",
                            summary.total_files,
                            summary.total_size_bytes as f64 / 1_073_741_824.0
                        );
                        self.treemap_summary = Some(summary);
                        self.treemap_zoom_path = None;
                        self.treemap_selected_tile = None;
                    }
                    Err(e) => {
                        self.last_message = format!("MFT scan failed for {drive_target}: {e}");
                    }
                }
            }

            if let Some(summary) = &self.treemap_summary {
                if ui.button("🌐 Open Interactive D3 in Browser").clicked() {
                    let html =
                        wiztree::generate_treemap_html(&summary.path, &summary.largest_files);
                    let temp_p = std::env::temp_dir().join("wincraft_treemap.html");
                    let _ = std::fs::write(&temp_p, html);
                    let _ = std::process::Command::new("cmd")
                        .args(["/c", "start", "", &temp_p.to_string_lossy()])
                        .spawn();
                }
            }
            ui.label(
                RichText::new("Tip: click a folder tile to zoom in, breadcrumb to zoom out.")
                    .color(Color32::DARK_GRAY)
                    .small(),
            );
        });

        if !is_elevated {
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("ℹ️ User Privilege Notice:").color(Color32::from_rgb(245, 158, 11)).strong());
                ui.label("Running as standard user. For instant 1-second MFT scans on restricted drives (C:\\, D:\\), click '🛡️ Relaunch as Admin' in the top header.");
            });
        }

        ui.separator();

        let Some(summary) = self.treemap_summary.clone() else {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Select a fixed drive above and click '⚡ Scan MFT Drive' to render the cushion treemap.").color(Color32::GRAY));
                ui.label(RichText::new("WizTree direct MFT reads complete in sub-seconds with zero CPU waste.").color(Color32::DARK_GRAY).small());
            });
            return;
        };

        let Some(tree_root) = &summary.file_tree else {
            ui.label("No file tree available in summary.");
            return;
        };

        let active_root = if let Some(target) = &self.treemap_zoom_path {
            match find_node_by_path(tree_root, target) {
                Some(n) => n,
                None => tree_root,
            }
        } else {
            tree_root
        };

        // Breadcrumb Navigation - wraps so deep paths never push Zoom Out off-screen
        let mut next_zoom_path: Option<Option<String>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Location:").color(Color32::GRAY).small());
            if ui
                .button(RichText::new(format!("📁 Root ({})", tree_root.name)).small())
                .clicked()
            {
                next_zoom_path = Some(None);
            }

            if let Some(zoom_p) = &self.treemap_zoom_path {
                let relative = if zoom_p.starts_with(&tree_root.path) {
                    zoom_p[tree_root.path.len()..].trim_start_matches(['\\', '/'])
                } else {
                    zoom_p.as_str()
                };

                let mut accumulated = tree_root.path.clone();
                for part in relative.split(['\\', '/']).filter(|s| !s.is_empty()) {
                    accumulated.push('\\');
                    accumulated.push_str(part);
                    let target_path = accumulated.clone();
                    ui.label(RichText::new(">").color(Color32::DARK_GRAY).small());
                    if ui.button(RichText::new(part).small().strong()).clicked() {
                        next_zoom_path = Some(Some(target_path));
                    }
                }
            }

            if self.treemap_zoom_path.is_some() && ui.button("⬆️ Zoom Out to Root").clicked() {
                next_zoom_path = Some(None);
            }
        });
        if let Some(target) = next_zoom_path {
            self.treemap_zoom_path = target;
        }

        // Top Category Legend - wraps to second line on narrow windows
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("File Types:").color(Color32::GRAY).small());
            let legend_items = [
                ("Videos (.mp4, .mkv)", Color32::from_rgb(168, 85, 247)),
                ("Archives (.zip, .iso)", Color32::from_rgb(249, 115, 22)),
                ("Binaries (.exe, .dll)", Color32::from_rgb(34, 197, 94)),
                (
                    "AI / Data (.safetensors, .db)",
                    Color32::from_rgb(236, 72, 153),
                ),
                ("Docs (.pdf, .docx)", Color32::from_rgb(56, 189, 248)),
            ];
            for (name, color) in legend_items {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, color);
                    ui.label(RichText::new(name).small());
                });
            }
        });

        ui.add_space(4.0);

        let inspector_height = 44.0;
        let available_rect = ui.available_rect_before_wrap();
        let treemap_rect = egui::Rect::from_min_size(
            available_rect.min,
            Vec2::new(
                available_rect.width(),
                (available_rect.height() - inspector_height).max(140.0),
            ),
        );

        let canvas_response = ui.allocate_rect(treemap_rect, egui::Sense::click());
        let painter = ui.painter_at(treemap_rect);

        // Draw dark canvas background
        painter.rect_filled(treemap_rect, 4.0, Color32::from_rgb(11, 15, 25));
        painter.rect_stroke(
            treemap_rect,
            4.0,
            egui::Stroke::new(1.0, Color32::from_rgb(30, 41, 59)),
            egui::StrokeKind::Outside,
        );

        let pointer_pos = ctx.pointer_hover_pos();
        let mut hovered_tile: Option<TreemapTile> = None;
        let mut hovered_folder: Option<TreemapTile> = None;
        let mut new_selected_tile: Option<TreemapTile> = None;
        let mut new_zoom_folder: Option<String> = None;

        let bounds = LayoutRect {
            x: treemap_rect.min.x,
            y: treemap_rect.min.y,
            w: treemap_rect.width(),
            h: treemap_rect.height(),
        };

        let layout = compute_hierarchical_treemap(active_root, bounds, 5);

        // Draw Folder Enveloping Containers
        for folder in &layout.folder_tiles {
            let rect = egui::Rect::from_min_size(
                egui::pos2(folder.rect.x, folder.rect.y),
                Vec2::new(folder.rect.w, folder.rect.h),
            );

            if rect.width() < 4.0 || rect.height() < 4.0 {
                continue;
            }

            let is_f_hovered = pointer_pos.is_some_and(|pos| rect.contains(pos));
            if is_f_hovered {
                hovered_folder = Some(folder.clone());
                if canvas_response.clicked() {
                    new_zoom_folder = Some(folder.path.clone());
                }
            }

            painter.rect_filled(rect, 3.0, Color32::from_rgb(15, 23, 42));
            painter.rect_stroke(
                rect,
                3.0,
                egui::Stroke::new(1.2, Color32::from_rgb(51, 65, 85)),
                egui::StrokeKind::Outside,
            );

            if rect.width() > 65.0 && rect.height() > 36.0 {
                let header_rect =
                    egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 14.0));
                painter.rect_filled(header_rect, 2.0, Color32::from_rgb(30, 41, 59));

                let header_clip = painter.with_clip_rect(header_rect);
                header_clip.text(
                    header_rect.left_top() + Vec2::new(4.0, 1.0),
                    egui::Align2::LEFT_TOP,
                    format!("📁 {}", folder.name),
                    egui::FontId::proportional(10.0),
                    Color32::from_rgb(203, 213, 225),
                );

                let size_str = format_bytes(folder.size);
                header_clip.text(
                    header_rect.right_top() - Vec2::new(4.0, -1.0),
                    egui::Align2::RIGHT_TOP,
                    size_str,
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(148, 163, 184),
                );
            }
        }

        // Draw File Cushions
        for file in &layout.file_tiles {
            let rect = egui::Rect::from_min_size(
                egui::pos2(file.rect.x, file.rect.y),
                Vec2::new(file.rect.w, file.rect.h),
            );

            let tile_rect = rect.shrink(1.0);
            if tile_rect.width() <= 1.0 || tile_rect.height() <= 1.0 {
                continue;
            }

            let is_hovered = pointer_pos.is_some_and(|pos| tile_rect.contains(pos));
            if is_hovered {
                hovered_tile = Some(file.clone());
                if canvas_response.clicked() {
                    new_selected_tile = Some(file.clone());
                }
                if canvas_response.double_clicked() {
                    let _ = std::process::Command::new("explorer")
                        .args(["/select,", &file.path])
                        .spawn();
                }
            }

            let base_color =
                Color32::from_rgb(file.color_rgb[0], file.color_rgb[1], file.color_rgb[2]);

            painter.rect_filled(tile_rect, 2.0, base_color);

            // 3D Cushion Bevel borders
            painter.line_segment(
                [tile_rect.left_top(), tile_rect.right_top()],
                egui::Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
            );
            painter.line_segment(
                [tile_rect.left_top(), tile_rect.left_bottom()],
                egui::Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 65)),
            );
            painter.line_segment(
                [tile_rect.left_bottom(), tile_rect.right_bottom()],
                egui::Stroke::new(1.2, Color32::from_rgba_unmultiplied(0, 0, 0, 110)),
            );
            painter.line_segment(
                [tile_rect.right_top(), tile_rect.right_bottom()],
                egui::Stroke::new(1.2, Color32::from_rgba_unmultiplied(0, 0, 0, 110)),
            );

            if tile_rect.width() > 18.0 && tile_rect.height() > 18.0 {
                let shine_w = (tile_rect.width() * 0.45).min(40.0);
                let shine_h = (tile_rect.height() * 0.45).min(40.0);
                let shine_rect = egui::Rect::from_min_size(
                    tile_rect.min + Vec2::splat(1.5),
                    Vec2::new(shine_w, shine_h),
                );
                painter.rect_filled(
                    shine_rect,
                    2.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 25),
                );
            }

            let is_selected = self
                .treemap_selected_tile
                .as_ref()
                .is_some_and(|s| s.path == file.path);
            if is_hovered {
                painter.rect_stroke(
                    tile_rect,
                    2.0,
                    egui::Stroke::new(2.5, Color32::from_rgb(250, 204, 21)),
                    egui::StrokeKind::Outside,
                );
            } else if is_selected {
                painter.rect_stroke(
                    tile_rect,
                    2.0,
                    egui::Stroke::new(2.0, Color32::from_rgb(56, 189, 248)),
                    egui::StrokeKind::Outside,
                );
            }

            if tile_rect.width() > 50.0 && tile_rect.height() > 22.0 {
                let text_clip = painter.with_clip_rect(tile_rect);
                let size_str = format_bytes(file.size);

                let label_pos = tile_rect.left_top() + Vec2::new(5.0, 3.0);
                text_clip.text(
                    label_pos + Vec2::splat(1.0),
                    egui::Align2::LEFT_TOP,
                    &file.name,
                    egui::FontId::proportional(11.0),
                    Color32::from_black_alpha(200),
                );
                text_clip.text(
                    label_pos,
                    egui::Align2::LEFT_TOP,
                    &file.name,
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );

                if tile_rect.width() > 70.0 && tile_rect.height() > 38.0 {
                    let size_pos = tile_rect.right_bottom() - Vec2::new(5.0, 3.0);
                    text_clip.text(
                        size_pos + Vec2::splat(1.0),
                        egui::Align2::RIGHT_BOTTOM,
                        &size_str,
                        egui::FontId::proportional(10.0),
                        Color32::from_black_alpha(200),
                    );
                    text_clip.text(
                        size_pos,
                        egui::Align2::RIGHT_BOTTOM,
                        &size_str,
                        egui::FontId::proportional(10.0),
                        Color32::from_rgb(226, 232, 240),
                    );
                }
            }
        }

        // Draw Enclosing Parent Folder Outline on File Hover
        if let Some(hovered_f) = &hovered_tile {
            if let Some(parent) = layout
                .folder_tiles
                .iter()
                .find(|p| p.path == hovered_f.parent_path)
            {
                let p_rect = egui::Rect::from_min_size(
                    egui::pos2(parent.rect.x, parent.rect.y),
                    Vec2::new(parent.rect.w, parent.rect.h),
                );
                painter.rect_stroke(
                    p_rect,
                    3.0,
                    egui::Stroke::new(2.0, Color32::from_rgb(56, 189, 248)),
                    egui::StrokeKind::Outside,
                );
            }
        }

        if let Some(st) = new_selected_tile {
            self.treemap_selected_tile = Some(st);
        }
        if let Some(zf) = new_zoom_folder {
            self.treemap_zoom_path = Some(zf);
        }

        // Tooltip
        if let Some(hovered) = &hovered_tile {
            let size_str = format_bytes(hovered.size);
            if let Some(pos) = pointer_pos {
                egui::Area::new(egui::Id::unique("treemap_hover_tip"))
                    .fixed_pos(pos + Vec2::new(14.0, 14.0))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.strong(&hovered.name);
                            ui.label(
                                RichText::new(format!("Path: {}", hovered.path))
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                            ui.label(
                                RichText::new(format!("Enclosing Folder: {}", hovered.parent_path))
                                    .color(Color32::from_rgb(56, 189, 248))
                                    .small(),
                            );
                            ui.horizontal(|ui| {
                                ui.label("Size:");
                                ui.label(
                                    RichText::new(format!("{} ({} bytes)", size_str, hovered.size))
                                        .color(Color32::from_rgb(56, 189, 248))
                                        .strong(),
                                );
                            });
                            if !hovered.extension.is_empty() {
                                ui.label(format!("Extension: .{}", hovered.extension));
                            }
                        });
                    });
            }
        } else if let Some(hf) = &hovered_folder {
            let size_str = format_bytes(hf.size);
            if let Some(pos) = pointer_pos {
                egui::Area::new(egui::Id::unique("treemap_folder_tip"))
                    .fixed_pos(pos + Vec2::new(14.0, 14.0))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.strong(format!("📁 {}", hf.name));
                            ui.label(
                                RichText::new(format!("Path: {}", hf.path))
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                            ui.horizontal(|ui| {
                                ui.label("Cumulative Size:");
                                ui.label(
                                    RichText::new(format!("{} ({} bytes)", size_str, hf.size))
                                        .color(Color32::from_rgb(56, 189, 248))
                                        .strong(),
                                );
                            });
                            ui.label(
                                RichText::new("💡 Click folder to zoom into contents")
                                    .color(Color32::GRAY)
                                    .small(),
                            );
                        });
                    });
            }
        }

        // Bottom Inspector Bar - two wrapped rows so long paths never push buttons off-screen
        ui.add_space(4.0);
        ui.vertical(|ui| {
            if let Some(tile) = self.treemap_selected_tile.clone() {
                ui.horizontal_wrapped(|ui| {
                    let size_str = format_bytes(tile.size);
                    let icon = if tile.is_folder { "📁" } else { "📄" };
                    ui.label(RichText::new(format!("{icon} {}", tile.name)).strong());
                    ui.label(
                        RichText::new(format!("• {size_str}"))
                            .color(Color32::from_rgb(56, 189, 248))
                            .strong(),
                    );
                    ui.label(
                        RichText::new(format!("• {}", tile.path))
                            .color(Color32::from_rgb(148, 163, 184))
                            .small(),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    if tile.is_folder && ui.button("🔍 Zoom In").clicked() {
                        self.treemap_zoom_path = Some(tile.path.clone());
                    }
                    if ui
                        .button("🔒 Who Locks This?")
                        .on_hover_text("Switch to Restart Manager Lock Inspector for this path")
                        .clicked()
                    {
                        self.lock_path = tile.path.clone();
                        self.goto_page(Page::LockInspector);
                    }
                    if ui.button("📋 Copy Path").clicked() {
                        ui.ctx().copy_text(tile.path.clone());
                    }
                    if ui.button("📂 Reveal in Explorer").clicked() {
                        let _ = std::process::Command::new("explorer")
                            .args(["/select,", &tile.path])
                            .spawn();
                    }
                });
            } else {
                ui.label(
                    RichText::new("Hover or click any cushion tile or folder to inspect.")
                        .color(Color32::GRAY),
                );
            }
        });
    }
}

impl WinCraftApp {
    fn commander_load(&mut self, left: bool) {
        let path = if left {
            self.cmd_left.trim().to_string()
        } else {
            self.cmd_right.trim().to_string()
        };
        if left {
            if let Some(slot) = self.cmd_left_tabs.get_mut(self.cmd_left_tab) {
                *slot = path.clone();
            }
        } else if let Some(slot) = self.cmd_right_tabs.get_mut(self.cmd_right_tab) {
            *slot = path.clone();
        }
        let entries = if path.is_empty() {
            Vec::new()
        } else {
            wincraft_core::fileops::fs_list(Path::new(&path), false, 1)
                .ok()
                .and_then(|v| v.get("items").cloned())
                .and_then(|items| {
                    serde_json::from_value::<Vec<wincraft_core::fileops::FileEntry>>(items).ok()
                })
                .unwrap_or_default()
        };
        if left {
            self.cmd_left_entries = entries;
            self.cmd_left_sel = None;
        } else {
            self.cmd_right_entries = entries;
            self.cmd_right_sel = None;
        }
    }

    /// Quick-filter jump: enter the first matching directory or select the first file.
    fn cmd_jump(&mut self, left: bool) {
        let quick = if left {
            self.cmd_left_quick.trim().to_lowercase()
        } else {
            self.cmd_right_quick.trim().to_lowercase()
        };
        let entries = if left {
            self.cmd_left_entries.clone()
        } else {
            self.cmd_right_entries.clone()
        };
        let first = entries
            .iter()
            .find(|e| quick.is_empty() || e.name.to_lowercase().contains(&quick))
            .cloned();
        if let Some(e) = first {
            if e.is_dir {
                if left {
                    self.cmd_left = e.path;
                } else {
                    self.cmd_right = e.path;
                }
                self.commander_load(left);
            } else if left {
                self.cmd_left_sel = Some(e.path);
            } else {
                self.cmd_right_sel = Some(e.path);
            }
        }
    }

    /// Enqueue copy jobs derived from the last folder comparison.
    fn queue_from_compare(&mut self, to_right: bool) {
        let Some(res) = self.cmd_cmp_result.clone() else {
            return;
        };
        let lroot = res
            .get("left")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let rroot = res
            .get("right")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut jobs: Vec<(String, String, String)> = Vec::new();
        for key in ["only_in_left", "only_in_right", "different"] {
            if let Some(arr) = res.get(key).and_then(|v| v.as_array()) {
                for item in arr {
                    let rel = item.as_str().map(str::to_string).or_else(|| {
                        item.get("path")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                    });
                    if let Some(rel) = rel {
                        let (src_root, dst_root) = if to_right {
                            (&lroot, &rroot)
                        } else {
                            (&rroot, &lroot)
                        };
                        jobs.push((
                            Path::new(src_root).join(&rel).display().to_string(),
                            Path::new(dst_root).join(&rel).display().to_string(),
                            format!("{rel} {}", if to_right { "-> right" } else { "-> left" }),
                        ));
                    }
                }
            }
        }
        self.cmd_queue.extend(jobs);
    }

    /// Persist Commander UI state (filters, presets, rules, pins) when it changes.
    fn save_commander_state(&mut self) {
        let st = CommanderState {
            left_quick: self.cmd_left_quick.clone(),
            right_quick: self.cmd_right_quick.clone(),
            left_view: self.cmd_left_view.clone(),
            right_view: self.cmd_right_view.clone(),
            hl_rules: self.cmd_hl_rules.clone(),
            pins: self.cmd_pins.iter().cloned().collect(),
        };
        let s = serde_json::to_string(&st).unwrap_or_default();
        if s != self.cmd_state_saved {
            self.cmd_state_saved = s.clone();
            let _ = std::fs::create_dir_all(default_state_dir());
            let _ = std::fs::write(commander_state_path(), s);
        }
    }

    fn commander_select_tab(&mut self, left: bool, idx: usize) {
        if left {
            if idx < self.cmd_left_tabs.len() {
                self.cmd_left_tab = idx;
                self.cmd_left = self.cmd_left_tabs[idx].clone();
                self.commander_load(true);
            }
        } else if idx < self.cmd_right_tabs.len() {
            self.cmd_right_tab = idx;
            self.cmd_right = self.cmd_right_tabs[idx].clone();
            self.commander_load(false);
        }
    }

    fn commander_go_up(&mut self, left: bool) {
        let cur = if left {
            self.cmd_left.clone()
        } else {
            self.cmd_right.clone()
        };
        let trimmed = cur.trim();
        if let Some(parent) = Path::new(trimmed).parent() {
            let p = parent.display().to_string();
            if !p.is_empty() && p != trimmed {
                if left {
                    self.cmd_left = p;
                } else {
                    self.cmd_right = p;
                }
                self.commander_load(left);
            }
        }
    }

    fn sort_entries(entries: &mut [wincraft_core::fileops::FileEntry], key: &str, asc: bool) {
        entries.sort_by(|a, b| {
            if a.is_dir != b.is_dir {
                return b.is_dir.cmp(&a.is_dir);
            }
            let ord = match key {
                "size" => a.size_bytes.cmp(&b.size_bytes),
                "date" => a.modified_epoch.cmp(&b.modified_epoch),
                "links" => a.nlink.cmp(&b.nlink),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            if asc {
                ord
            } else {
                ord.reverse()
            }
        });
    }

    fn render_commander_pane(&mut self, ui: &mut egui::Ui, left: bool) {
        let de = self.lang_de;
        let tabs = if left {
            self.cmd_left_tabs.clone()
        } else {
            self.cmd_right_tabs.clone()
        };
        let active_tab = if left {
            self.cmd_left_tab
        } else {
            self.cmd_right_tab
        };
        let mut switch_to: Option<usize> = None;
        let mut new_tab = false;
        let mut close_tab = false;
        ui.horizontal_wrapped(|ui| {
            for (i, t) in tabs.iter().enumerate() {
                let label = Path::new(t)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| t.clone());
                if ui
                    .selectable_label(i == active_tab, label)
                    .on_hover_text(t.as_str())
                    .clicked()
                {
                    switch_to = Some(i);
                }
            }
            if ui
                .small_button("+")
                .on_hover_text("New tab on the current folder")
                .clicked()
            {
                new_tab = true;
            }
            if tabs.len() > 1
                && ui
                    .small_button("x")
                    .on_hover_text("Close the active tab")
                    .clicked()
            {
                close_tab = true;
            }
        });
        if let Some(i) = switch_to {
            self.commander_select_tab(left, i);
        }
        if new_tab {
            if left {
                let cur = self.cmd_left.clone();
                self.cmd_left_tabs.push(cur);
                self.cmd_left_tab = self.cmd_left_tabs.len() - 1;
                self.commander_load(true);
            } else {
                let cur = self.cmd_right.clone();
                self.cmd_right_tabs.push(cur);
                self.cmd_right_tab = self.cmd_right_tabs.len() - 1;
                self.commander_load(false);
            }
        }
        if close_tab {
            if left && self.cmd_left_tabs.len() > 1 {
                self.cmd_left_tabs.remove(self.cmd_left_tab);
                if self.cmd_left_tab >= self.cmd_left_tabs.len() {
                    self.cmd_left_tab = self.cmd_left_tabs.len() - 1;
                }
                let p = self.cmd_left_tabs[self.cmd_left_tab].clone();
                self.cmd_left = p;
                self.commander_load(true);
            } else if !left && self.cmd_right_tabs.len() > 1 {
                self.cmd_right_tabs.remove(self.cmd_right_tab);
                if self.cmd_right_tab >= self.cmd_right_tabs.len() {
                    self.cmd_right_tab = self.cmd_right_tabs.len() - 1;
                }
                let p = self.cmd_right_tabs[self.cmd_right_tab].clone();
                self.cmd_right = p;
                self.commander_load(false);
            }
        }
        ui.horizontal(|ui| {
            let is_active = self.cmd_active_left == left;
            let title = if left {
                if de {
                    "Linkes Panel"
                } else {
                    "Left pane"
                }
            } else if de {
                "Rechtes Panel"
            } else {
                "Right pane"
            };
            if ui
                .selectable_label(is_active, RichText::new(title).strong())
                .on_hover_text("Click or press Tab to focus this pane")
                .clicked()
            {
                self.cmd_active_left = left;
            }
            if is_active {
                ui.label(
                    RichText::new("[ACTIVE]")
                        .small()
                        .strong()
                        .color(Color32::from_rgb(56, 189, 248)),
                );
            }
            if ui
                .button(if de { "Hoch" } else { "Up" })
                .on_hover_text("Parent directory (Backspace)")
                .clicked()
            {
                self.cmd_active_left = left;
                self.commander_go_up(left);
            }
            if ui.button(if de { "Neu laden" } else { "Reload" }).clicked() {
                self.cmd_active_left = left;
                self.commander_load(left);
            }
        });
        self.render_commander_drive_bar(ui, left);
        ui.horizontal(|ui| {
            if left {
                ui.add(egui::TextEdit::singleline(&mut self.cmd_left).desired_width(280.0));
            } else {
                ui.add(egui::TextEdit::singleline(&mut self.cmd_right).desired_width(280.0));
            }
            if ui.button("Go").clicked() {
                self.commander_load(left);
            }
        });
        ui.horizontal(|ui| {
            for (key, label) in [
                ("name", "Name"),
                ("size", if de { "Größe" } else { "Size" }),
                ("date", if de { "Geändert" } else { "Modified" }),
                ("links", "Links"),
            ] {
                let (cur, asc) = if left {
                    (self.cmd_left_sort.as_str(), self.cmd_left_sort_asc)
                } else {
                    (self.cmd_right_sort.as_str(), self.cmd_right_sort_asc)
                };
                let arrow = if cur == key {
                    if asc {
                        " \u{25B2}"
                    } else {
                        " \u{25BC}"
                    }
                } else {
                    ""
                };
                if ui
                    .button(RichText::new(format!("{label}{arrow}")).strong().small())
                    .clicked()
                {
                    if left {
                        if self.cmd_left_sort == key {
                            self.cmd_left_sort_asc = !self.cmd_left_sort_asc;
                        } else {
                            self.cmd_left_sort = key.to_string();
                            self.cmd_left_sort_asc = true;
                        }
                    } else if self.cmd_right_sort == key {
                        self.cmd_right_sort_asc = !self.cmd_right_sort_asc;
                    } else {
                        self.cmd_right_sort = key.to_string();
                        self.cmd_right_sort_asc = true;
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            let marked = if left {
                self.cmd_left_marks.len()
            } else {
                self.cmd_right_marks.len()
            };
            ui.label(
                RichText::new(format!(
                    "{}: {marked} (Ctrl+click toggles)",
                    if de { "Markiert" } else { "Marked" }
                ))
                .small()
                .weak(),
            );
            if ui
                .small_button(if de { "Alle markieren" } else { "Mark all" })
                .clicked()
            {
                let all: BTreeSet<String> = if left {
                    self.cmd_left_entries
                        .iter()
                        .map(|e| e.path.clone())
                        .collect()
                } else {
                    self.cmd_right_entries
                        .iter()
                        .map(|e| e.path.clone())
                        .collect()
                };
                if left {
                    self.cmd_left_marks = all;
                } else {
                    self.cmd_right_marks = all;
                }
            }
            if ui
                .small_button(if de { "Marken löschen" } else { "Clear marks" })
                .clicked()
            {
                if left {
                    self.cmd_left_marks.clear();
                } else {
                    self.cmd_right_marks.clear();
                }
            }
        });
        let dark = ui.visuals().dark_mode;
        let hard_color = if dark {
            Color32::from_rgb(103, 232, 249)
        } else {
            Color32::from_rgb(14, 116, 144)
        };
        let link_color = if dark {
            Color32::from_rgb(196, 181, 253)
        } else {
            Color32::from_rgb(109, 40, 217)
        };
        let mut entries = if left {
            self.cmd_left_entries.clone()
        } else {
            self.cmd_right_entries.clone()
        };
        let (sort_key, sort_asc) = if left {
            (self.cmd_left_sort.clone(), self.cmd_left_sort_asc)
        } else {
            (self.cmd_right_sort.clone(), self.cmd_right_sort_asc)
        };
        Self::sort_entries(&mut entries, &sort_key, sort_asc);
        let quick = if left {
            self.cmd_left_quick.trim().to_lowercase()
        } else {
            self.cmd_right_quick.trim().to_lowercase()
        };
        if !quick.is_empty() {
            entries.retain(|e| e.name.to_lowercase().contains(&quick));
        }
        let view = if left {
            self.cmd_left_view.clone()
        } else {
            self.cmd_right_view.clone()
        };
        let hl_rules: Vec<(String, String)> = self
            .cmd_hl_rules
            .split(';')
            .filter_map(|part| {
                let (g, c) = part.split_once('=')?;
                let g = g.trim();
                if g.is_empty() {
                    None
                } else {
                    Some((g.to_string(), c.trim().to_string()))
                }
            })
            .collect();
        let sel = if left {
            self.cmd_left_sel.clone()
        } else {
            self.cmd_right_sel.clone()
        };
        let marks = if left {
            self.cmd_left_marks.clone()
        } else {
            self.cmd_right_marks.clone()
        };
        let hl = self.cmd_highlight_links;
        let mut clicked_dir: Option<String> = None;
        let mut clicked_sel: Option<String> = None;
        let mut clicked_mark: Option<String> = None;
        let pane_scroll_h = if self.cmd_maximize {
            (ui.available_height() - 28.0).max(460.0)
        } else {
            250.0
        };
        egui::ScrollArea::vertical()
            .id_salt(("cmd_pane", left))
            .max_height(pane_scroll_h)
            .show(ui, |ui| {
                for e in &entries {
                    let is_sel = sel.as_deref() == Some(e.path.as_str());
                    let marked = marks.contains(&e.path);
                    let mark = if marked { "[*]" } else { "[ ]" };
                    let name_col = if e.is_dir {
                        format!("[DIR] {}", e.name)
                    } else {
                        format!("[FILE] {}", e.name)
                    };
                    let mut row = if view == "compact" {
                        format!("{mark} {name_col} {}", format_bytes(e.size_bytes))
                    } else if view == "links" {
                        let mut r = format!("{mark} {name_col} \u{00B7} nlink {}", e.nlink);
                        if let Some(t) = &e.link_target {
                            r.push_str(&format!(" -> {t}"));
                        }
                        r
                    } else {
                        let mut r = format!(
                            "{mark} {name_col} {} \u{00B7} {} \u{00B7} {}",
                            format_bytes(e.size_bytes),
                            e.modified_epoch,
                            e.nlink
                        );
                        if e.nlink > 1 {
                            r.push_str(&format!(" \u{00B7} L{}", e.nlink));
                        }
                        if let Some(t) = &e.link_target {
                            r.push_str(&format!(" -> {t}"));
                        }
                        r
                    };
                    if row.is_empty() {
                        row = name_col;
                    }
                    let mut rt = RichText::new(row).monospace();
                    let rule_hit = hl_rules
                        .iter()
                        .find(|(g, _)| wincraft_core::dirapi::glob_match(g, &e.name))
                        .map(|(_, pal)| palette_color(pal));
                    if let Some(c) = rule_hit {
                        rt = rt.color(c);
                    } else if hl {
                        if e.is_symlink || e.link_target.is_some() {
                            rt = rt.color(link_color);
                        } else if e.nlink > 1 {
                            rt = rt.color(hard_color);
                        }
                    }
                    if ui.selectable_label(is_sel, rt).clicked() {
                        let ctrl = ui.input(|i| i.modifiers.ctrl);
                        if ctrl {
                            clicked_mark = Some(e.path.clone());
                        } else {
                            clicked_sel = Some(e.path.clone());
                            if e.is_dir {
                                clicked_dir = Some(e.path.clone());
                            }
                        }
                    }
                }
            });
        if let Some(p) = clicked_mark {
            if left {
                if !self.cmd_left_marks.remove(&p) {
                    self.cmd_left_marks.insert(p);
                }
            } else if !self.cmd_right_marks.remove(&p) {
                self.cmd_right_marks.insert(p);
            }
        }
        if let Some(p) = clicked_sel {
            if left {
                self.cmd_left_sel = Some(p);
            } else {
                self.cmd_right_sel = Some(p);
            }
        }
        if let Some(dir) = clicked_dir {
            if left {
                self.cmd_left = dir;
            } else {
                self.cmd_right = dir;
            }
            self.commander_load(left);
        }
    }

    /// FAR-style Commander page (Page 13): dual panes with link columns and
    /// highlight, link dialog (Alt+F6), attributes/dates, multi-rename with
    /// preview, hex viewer and folder compare.
    fn render_commander_page(&mut self, ui: &mut egui::Ui) {
        let de = self.lang_de;
        if !self.cmd_loaded {
            self.commander_load(true);
            self.commander_load(false);
            self.cmd_loaded = true;
        }
        self.handle_commander_keys(ui.ctx());
        if self.cmd_maximize {
            self.render_far_fkey_bar(ui);
            self.render_commander_mkdir_bar(ui);
            ui.add_space(4.0);
            self.render_commander_dual_panes(ui);
            if !self.cmd_msg.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&self.cmd_msg).monospace().strong());
            }
            return;
        }
        ui.heading(if de { "FAR-Commander" } else { "FAR Commander" });
        ui.label(if de {
            "Zwei Panels, Link-Dialog (Alt+F6), Attribute/Datum, Multi-Rename mit Vorschau, Hex-Ansicht, Ordnervergleich. Ändernde Aktionen brauchen die Confirm-Schranke in der Kopfleiste."
        } else {
            "Dual panes, link dialog (Alt+F6), attributes/dates, multi-rename with preview, hex viewer and folder compare. Mutating actions need the Confirm gate armed in the top bar."
        });
        ui.horizontal(|ui| {
            if ui
                .button(if de {
                    "Seite Ordner umbenennen"
                } else {
                    "Open Folder Rename page"
                })
                .clicked()
            {
                self.cmd_rename_dir = self.cmd_left.clone();
                self.goto_page(Page::Rename);
            }
            if ui
                .button(if de {
                    "Seite Ordner synchronisieren"
                } else {
                    "Open Folder Sync page"
                })
                .clicked()
            {
                self.cmd_cmp_left = self.cmd_left.clone();
                self.cmd_cmp_right = self.cmd_right.clone();
                self.goto_page(Page::Sync);
            }
        });
        self.render_far_fkey_bar(ui);
        self.render_commander_mkdir_bar(ui);
        // Copy queue: one item per frame so the window stays responsive.
        if !self.cmd_queue.is_empty() && self.arm_confirm {
            let (src, dst, label) = self.cmd_queue.remove(0);
            let cmd = Command::FsFile {
                args: wincraft_core::fileapi::FileOpArgs {
                    operation: "copy_file".to_string(),
                    path: Some(PathBuf::from(src)),
                    destination_path: Some(PathBuf::from(dst)),
                    overwrite: true,
                    create_parents: true,
                    confirm: true,
                    ..Default::default()
                },
            };
            self.cmd_msg = match self.exec(&cmd) {
                Ok(_) => format!("queue: copied {label} ({} left)", self.cmd_queue.len()),
                Err(e) => format!("queue item failed ({label}): {e}"),
            };
            if self.cmd_queue.is_empty() {
                self.cmd_do_compare();
            }
        }
        if !self.cmd_queue.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Queue: {} pending{}",
                        self.cmd_queue.len(),
                        if self.arm_confirm {
                            ""
                        } else {
                            " (arm Confirm to run)"
                        }
                    ))
                    .strong(),
                );
                if ui.small_button("Clear queue").clicked() {
                    self.cmd_queue.clear();
                }
            });
        }
        ui.horizontal(|ui| {
            if ui
                .button(if de { "Beide neu laden" } else { "Reload both" })
                .clicked()
            {
                self.commander_load(true);
                self.commander_load(false);
            }
            ui.checkbox(
                &mut self.cmd_highlight_links,
                if de {
                    "Hardlinks (L>1) und Links hervorheben"
                } else {
                    "Highlight hard links (L>1) and symlinks/junctions"
                },
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Quick L:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_left_quick).desired_width(90.0));
            ui.label("R:");
            ui.add(egui::TextEdit::singleline(&mut self.cmd_right_quick).desired_width(90.0));
            ui.separator();
            ui.label("View L:");
            for v in ["full", "compact", "links"] {
                if ui.selectable_label(self.cmd_left_view == v, v).clicked() {
                    self.cmd_left_view = v.to_string();
                }
            }
            ui.label("R:");
            for v in ["full", "compact", "links"] {
                if ui.selectable_label(self.cmd_right_view == v, v).clicked() {
                    self.cmd_right_view = v.to_string();
                }
            }
            ui.separator();
            ui.label("Rules:");
            ui.add(
                egui::TextEdit::singleline(&mut self.cmd_hl_rules)
                    .desired_width(170.0)
                    .hint_text("*.bak=amber;*.tmp=red"),
            );
            if ui.small_button("Jump L").clicked() {
                self.cmd_jump(true);
            }
            if ui.small_button("Jump R").clicked() {
                self.cmd_jump(false);
            }
            if ui.small_button("Open selected").clicked() {
                if let Some(s) = self
                    .cmd_left_sel
                    .clone()
                    .or_else(|| self.cmd_right_sel.clone())
                {
                    self.open_external_file(Path::new(&s));
                }
            }
            if ui.small_button("Pin selection").clicked() {
                if let Some(s) = self
                    .cmd_left_sel
                    .clone()
                    .or_else(|| self.cmd_right_sel.clone())
                {
                    self.cmd_pins.insert(s);
                }
            }
            if ui.small_button("Pin marked").clicked() {
                let marked: Vec<String> = self
                    .cmd_left_marks
                    .iter()
                    .chain(self.cmd_right_marks.iter())
                    .cloned()
                    .collect();
                for m in marked {
                    self.cmd_pins.insert(m);
                }
            }
        });
        ui.add_space(4.0);
        self.render_commander_dual_panes(ui);
        if !self.cmd_msg.is_empty() {
            ui.separator();
            ui.label(RichText::new(&self.cmd_msg).monospace().strong());
        }
        ui.separator();

        egui::CollapsingHeader::new(if de {
            "Temporäres Panel (angeheftete Dateien)"
        } else {
            "Temporary panel (pinned files)"
        })
        .default_open(false)
        .show(ui, |ui| {
            let pins: Vec<String> = self.cmd_pins.iter().cloned().collect();
            if pins.is_empty() {
                ui.label(
                    RichText::new(if de {
                        "Mit 'Pin selection' oder 'Pin marked' Dateien anheften."
                    } else {
                        "Pin files with 'Pin selection' or 'Pin marked'."
                    })
                    .weak(),
                );
            }
            let mut unpin: Option<String> = None;
            let mut copy_req: Option<(String, String, bool)> = None;
            for p in &pins {
                ui.horizontal(|ui| {
                    ui.monospace(p);
                    if ui
                        .small_button(if de {
                            "Kopieren -> rechts"
                        } else {
                            "Copy to right"
                        })
                        .clicked()
                    {
                        copy_req = Some((p.clone(), self.cmd_right.clone(), true));
                    }
                    if ui
                        .small_button(if de {
                            "Kopieren -> links"
                        } else {
                            "Copy to left"
                        })
                        .clicked()
                    {
                        copy_req = Some((p.clone(), self.cmd_left.clone(), false));
                    }
                    if ui
                        .small_button(if de { "Lösen" } else { "Unpin" })
                        .clicked()
                    {
                        unpin = Some(p.clone());
                    }
                });
            }
            if let Some(p) = unpin {
                self.cmd_pins.remove(&p);
            }
            if let Some((src, dir, to_right)) = copy_req {
                let name = Path::new(&src)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let dst = Path::new(&dir).join(name).display().to_string();
                let armed = self.arm_confirm;
                let cmd = Command::FsFile {
                    args: wincraft_core::fileapi::FileOpArgs {
                        operation: "copy_file".to_string(),
                        path: Some(PathBuf::from(src)),
                        destination_path: Some(PathBuf::from(dst)),
                        overwrite: false,
                        create_parents: true,
                        confirm: armed,
                        ..Default::default()
                    },
                };
                self.cmd_msg = match self.exec(&cmd) {
                    Ok(_) => {
                        self.commander_load(to_right);
                        "copied from temporary panel".to_string()
                    }
                    Err(e) => format!("copy failed: {e}"),
                };
            }
        });

        egui::CollapsingHeader::new(if de {
            "Archiv-Browser"
        } else {
            "Archive browser"
        })
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(if de { "Archiv:" } else { "Archive:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_archive_path).desired_width(380.0));
                if ui
                    .button(if de { "Aus Auswahl" } else { "From selection" })
                    .clicked()
                {
                    if let Some(s) = self
                        .cmd_left_sel
                        .clone()
                        .or_else(|| self.cmd_right_sel.clone())
                    {
                        self.cmd_archive_path = s;
                    }
                }
                if ui.button(if de { "Auflisten" } else { "List" }).clicked() {
                    let cmd = Command::FsArchiveList {
                        archive: PathBuf::from(self.cmd_archive_path.trim()),
                    };
                    self.cmd_archive_out = Some(match self.exec(&cmd) {
                        Ok(v) => v,
                        Err(e) => json!({ "error": e }),
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(if de { "Entpacken nach:" } else { "Extract to:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_archive_dest).desired_width(240.0));
                ui.label(if de {
                    "Nur Einträge:"
                } else {
                    "Only entries:"
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_archive_entries).desired_width(170.0),
                );
                let armed = self.arm_confirm;
                let can = armed
                    && !self.cmd_archive_path.trim().is_empty()
                    && !self.cmd_archive_dest.trim().is_empty();
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(if de { "Entpacken" } else { "Extract" }),
                    )
                    .clicked()
                {
                    let names: Vec<String> = self
                        .cmd_archive_entries
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let cmd = if names.is_empty() {
                        Command::FsArchiveExtract {
                            archive: PathBuf::from(self.cmd_archive_path.trim()),
                            destination: PathBuf::from(self.cmd_archive_dest.trim()),
                            overwrite: false,
                            confirm: armed,
                        }
                    } else {
                        Command::FsArchiveExtractEntries {
                            archive: PathBuf::from(self.cmd_archive_path.trim()),
                            destination: PathBuf::from(self.cmd_archive_dest.trim()),
                            entries: names,
                            overwrite: false,
                            confirm: armed,
                        }
                    };
                    self.cmd_msg = match self.exec(&cmd) {
                        Ok(v) => format!(
                            "extracted {} files ({} bytes)",
                            v.get("files_extracted")
                                .and_then(|x| x.as_u64())
                                .unwrap_or(0),
                            v.get("bytes_extracted")
                                .and_then(|x| x.as_u64())
                                .unwrap_or(0)
                        ),
                        Err(e) => format!("extract failed: {e}"),
                    };
                }
                if !armed {
                    ui.label(RichText::new("Confirm nicht aktiv").weak());
                }
            });
            if let Some(res) = self.cmd_archive_out.clone() {
                if let Some(err) = res.get("error").and_then(|v| v.as_str()) {
                    ui.colored_label(Color32::from_rgb(248, 113, 113), err);
                } else {
                    ui.label(format!(
                        "{} entries ({})",
                        res.get("entry_count").and_then(|v| v.as_u64()).unwrap_or(0),
                        res.get("tool").and_then(|v| v.as_str()).unwrap_or("?")
                    ));
                    egui::ScrollArea::vertical()
                        .id_salt("archive_entries")
                        .max_height(160.0)
                        .show(ui, |ui| {
                            if let Some(arr) = res.get("entries").and_then(|v| v.as_array()) {
                                for it in arr.iter().take(400) {
                                    let n = it.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                    match it.get("size_bytes").and_then(|v| v.as_u64()) {
                                        Some(sz) => {
                                            ui.monospace(format!("{n}  ({sz} bytes)"));
                                        }
                                        None => {
                                            ui.monospace(n);
                                        }
                                    }
                                }
                            }
                        });
                }
            }
        });

        egui::CollapsingHeader::new(if de {
            "Kommandozeile (Alt+F12) mit Verlauf"
        } else {
            "Command line dock (Alt+F12) with history"
        })
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(">");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cli).desired_width(520.0));
                let armed = self.arm_confirm;
                if ui
                    .add_enabled(
                        armed,
                        egui::Button::new(if de { "Ausführen" } else { "Run" }),
                    )
                    .clicked()
                {
                    let command = self.cmd_cli.clone();
                    if !command.trim().is_empty() {
                        let cmd = Command::ShellPowershell {
                            command: command.clone(),
                            working_directory: None,
                            timeout_seconds: 30,
                            max_output_size: 8000,
                            stdin_data: None,
                            confirm: armed,
                        };
                        match self.exec(&cmd) {
                            Ok(v) => {
                                self.cmd_cli_out = Some(format!(
                                    "exit {} - {} ms\n{}",
                                    v.get("exit_code").and_then(|x| x.as_i64()).unwrap_or(-1),
                                    v.get("execution_time_ms")
                                        .and_then(|x| x.as_u64())
                                        .unwrap_or(0),
                                    v.get("stdout").and_then(|x| x.as_str()).unwrap_or("")
                                ));
                            }
                            Err(e) => self.cmd_cli_out = Some(format!("error: {e}")),
                        }
                        self.cmd_cli_history.push(command);
                        if self.cmd_cli_history.len() > 50 {
                            self.cmd_cli_history.remove(0);
                        }
                        let path = default_state_dir().join("cmd_history.json");
                        let _ = std::fs::create_dir_all(default_state_dir());
                        let _ = std::fs::write(
                            &path,
                            serde_json::to_string(&self.cmd_cli_history).unwrap_or_default(),
                        );
                    }
                }
                if !armed {
                    ui.label(RichText::new("Confirm nicht aktiv").weak());
                }
            });
            if !self.cmd_cli_history.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let recent: Vec<String> =
                        self.cmd_cli_history.iter().rev().take(8).cloned().collect();
                    for h in recent {
                        let label: String = h.chars().take(22).collect();
                        if ui.small_button(label).clicked() {
                            self.cmd_cli = h;
                        }
                    }
                });
            }
            if let Some(out) = self.cmd_cli_out.clone() {
                let mut t = out;
                ui.add(
                    egui::TextEdit::multiline(&mut t)
                        .code_editor()
                        .interactive(false)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );
            }
        });

        egui::CollapsingHeader::new(if de {
            "Link-Dialog (Alt+F6): Hardlink / Symlink / Junction"
        } else {
            "Link dialog (Alt+F6): hard link / symlink / junction"
        })
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(if de {
                    "Ziel (existiert):"
                } else {
                    "Target (exists):"
                });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_link_target).desired_width(430.0));
                if ui
                    .button(if de { "Aus Auswahl" } else { "Use selection" })
                    .clicked()
                {
                    if let Some(sel) = self.cmd_left_sel.clone() {
                        self.cmd_link_target = sel;
                        let name = Path::new(&self.cmd_link_target)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "link".to_string());
                        let dir = self.cmd_right.trim().to_string();
                        if !dir.is_empty() {
                            self.cmd_link_new = Path::new(&dir).join(&name).display().to_string();
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(if de {
                    "Neuer Link-Pfad:"
                } else {
                    "New link path:"
                });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_link_new).desired_width(430.0));
            });
            ui.horizontal(|ui| {
                ui.label(if de { "Typ:" } else { "Type:" });
                for t in ["hard", "symlink", "junction"] {
                    if ui.selectable_label(self.cmd_link_type == t, t).clicked() {
                        self.cmd_link_type = t.to_string();
                    }
                }
                let armed = self.arm_confirm;
                let create = ui
                    .add_enabled(
                        armed,
                        egui::Button::new(if de { "Link erstellen" } else { "Create link" }),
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
                if create {
                    let cmd = Command::FsLink {
                        args: wincraft_core::links::LinkOpArgs {
                            operation: "create_link".to_string(),
                            path: Some(PathBuf::from(self.cmd_link_target.trim())),
                            destination_path: Some(PathBuf::from(self.cmd_link_new.trim())),
                            link_type: self.cmd_link_type.clone(),
                            recursive: false,
                            confirm: armed,
                        },
                    };
                    self.cmd_msg = match self.exec(&cmd) {
                        Ok(v) => {
                            self.commander_load(true);
                            self.commander_load(false);
                            format!(
                                "{} {} -> {}",
                                self.cmd_link_type,
                                v.get("link").and_then(|x| x.as_str()).unwrap_or("ok"),
                                v.get("target").and_then(|x| x.as_str()).unwrap_or("?")
                            )
                        }
                        Err(e) => format!("link failed: {e}"),
                    };
                }
            });
        });

        egui::CollapsingHeader::new(if de {
            "Attribute & Datum der Auswahl"
        } else {
            "Attributes & dates of the selected file"
        })
        .default_open(false)
        .show(ui, |ui| {
            let sel = self
                .cmd_left_sel
                .clone()
                .or_else(|| self.cmd_right_sel.clone());
            match &sel {
                Some(p) => {
                    ui.label(RichText::new(p).monospace());
                }
                None => {
                    ui.label(
                        RichText::new(if de {
                            "Datei in einem Panel auswählen."
                        } else {
                            "Select a file in a pane."
                        })
                        .weak(),
                    );
                }
            }
            ui.horizontal(|ui| {
                let have = sel.is_some();
                if ui
                    .add_enabled(
                        have,
                        egui::Button::new(if de { "Attribute" } else { "Attributes" }),
                    )
                    .clicked()
                {
                    if let Some(p) = &sel {
                        let cmd = Command::FsGetAttributes {
                            path: PathBuf::from(p),
                        };
                        self.cmd_meta = Some(match self.exec(&cmd) {
                            Ok(v) => {
                                if let Some(attrs) = v.get("attributes").and_then(|a| a.as_object())
                                {
                                    self.cmd_attrs.clear();
                                    for (k, val) in attrs {
                                        self.cmd_attrs
                                            .insert(k.clone(), val.as_bool().unwrap_or(false));
                                    }
                                }
                                serde_json::to_string_pretty(&v)
                                    .unwrap_or_else(|_| "{}".to_string())
                            }
                            Err(e) => format!("error: {e}"),
                        });
                    }
                }
                if ui
                    .add_enabled(have, egui::Button::new(if de { "Daten" } else { "Dates" }))
                    .clicked()
                {
                    if let Some(p) = &sel {
                        let cmd = Command::FsGetDates {
                            path: PathBuf::from(p),
                        };
                        self.cmd_meta = Some(match self.exec(&cmd) {
                            Ok(v) => {
                                self.cmd_date_created = v
                                    .get("created")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                self.cmd_date_modified = v
                                    .get("modified")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                self.cmd_date_accessed = v
                                    .get("accessed")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                serde_json::to_string_pretty(&v)
                                    .unwrap_or_else(|_| "{}".to_string())
                            }
                            Err(e) => format!("error: {e}"),
                        });
                    }
                }
            });
            ui.separator();
            ui.label(
                RichText::new(if de {
                    "Attribute setzen (nur markierte Änderungen, Confirm nötig):"
                } else {
                    "Set attributes (only ticked changes, needs Confirm):"
                })
                .small()
                .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                for name in [
                    "readonly",
                    "hidden",
                    "system",
                    "archive",
                    "temporary",
                    "offline",
                    "encrypted",
                ] {
                    let mut val = *self.cmd_attrs.get(name).unwrap_or(&false);
                    if ui.checkbox(&mut val, name).changed() {
                        self.cmd_attrs.insert(name.to_string(), val);
                    }
                }
            });
            ui.horizontal(|ui| {
                let armed = self.arm_confirm;
                let can = sel.is_some() && armed;
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(if de {
                            "Attribute anwenden"
                        } else {
                            "Apply attributes"
                        }),
                    )
                    .clicked()
                {
                    if let Some(p) = &sel {
                        let cmd = Command::FsSetAttributes {
                            path: PathBuf::from(p),
                            attributes: self.cmd_attrs.clone(),
                            confirm: armed,
                        };
                        self.cmd_meta = Some(match self.exec(&cmd) {
                            Ok(v) => serde_json::to_string_pretty(&v)
                                .unwrap_or_else(|_| "{}".to_string()),
                            Err(e) => format!("error: {e}"),
                        });
                    }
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
            ui.separator();
            ui.label(
                RichText::new(if de {
                    "Daten setzen (RFC 3339 oder YYYY-MM-DD HH:MM:SS, leer = unverändert):"
                } else {
                    "Set dates (RFC 3339 or YYYY-MM-DD HH:MM:SS, empty = unchanged):"
                })
                .small()
                .strong(),
            );
            ui.horizontal(|ui| {
                ui.label("Created:");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_date_created).desired_width(190.0));
                ui.label("Modified:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_date_modified).desired_width(190.0),
                );
                ui.label("Accessed:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_date_accessed).desired_width(190.0),
                );
            });
            ui.horizontal(|ui| {
                let armed = self.arm_confirm;
                let can = sel.is_some() && armed;
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(if de { "Daten anwenden" } else { "Apply dates" }),
                    )
                    .clicked()
                {
                    if let Some(p) = &sel {
                        let opt = |s: &str| {
                            let t = s.trim();
                            if t.is_empty() {
                                None
                            } else {
                                Some(t.to_string())
                            }
                        };
                        let cmd = Command::FsSetDates {
                            path: PathBuf::from(p),
                            created: opt(&self.cmd_date_created),
                            modified: opt(&self.cmd_date_modified),
                            accessed: opt(&self.cmd_date_accessed),
                            confirm: armed,
                        };
                        self.cmd_meta = Some(match self.exec(&cmd) {
                            Ok(v) => serde_json::to_string_pretty(&v)
                                .unwrap_or_else(|_| "{}".to_string()),
                            Err(e) => format!("error: {e}"),
                        });
                    }
                }
            });
            if let Some(meta) = self.cmd_meta.clone() {
                let mut text = meta;
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
            }
        });

        egui::CollapsingHeader::new(if de {
            "Multi-Rename (FAR): Vorschau und Anwenden"
        } else {
            "Multi-rename (FAR): preview and apply"
        })
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(if de { "Ordner:" } else { "Folder:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_dir).desired_width(430.0));
                if ui
                    .button(if de {
                        "Aus linkem Panel"
                    } else {
                        "From left pane"
                    })
                    .clicked()
                {
                    self.cmd_rename_dir = self.cmd_left.clone();
                }
                ui.checkbox(&mut self.cmd_rename_regex, "regex");
                ui.checkbox(
                    &mut self.cmd_rename_dirs,
                    if de { "Ordner" } else { "folders" },
                );
                ui.label("counter:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_rename_counter).desired_width(50.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label(if de { "Praefix:" } else { "Prefix:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_prefix).desired_width(90.0));
                ui.label("Suffix:");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_suffix).desired_width(90.0));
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
                ui.label(if de { "Suchen:" } else { "Find:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_rename_find).desired_width(140.0));
                ui.label(if de { "Ersetzen:" } else { "Replace:" });
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_rename_replace).desired_width(140.0),
                );
                ui.label("Filter:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cmd_rename_filter).desired_width(100.0),
                );
            });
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
                        egui::Button::new(if de { "Undo" } else { "Undo last" }),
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
                    let cmd = Command::FsMultiRename {
                        args: wincraft_core::farops::RenameArgs {
                            path: Some(PathBuf::from(self.cmd_rename_dir.trim())),
                            undo: true,
                            dry_run: false,
                            confirm: armed,
                            ..Default::default()
                        },
                    };
                    match self.exec(&cmd) {
                        Ok(v) => {
                            self.cmd_msg = format!(
                                "undo renamed: {}",
                                v.get("renamed").and_then(|x| x.as_u64()).unwrap_or(0)
                            );
                            self.commander_load(true);
                            self.commander_load(false);
                            self.cmd_rename_plan = None;
                        }
                        Err(e) => {
                            self.cmd_msg = format!("undo failed: {e}");
                        }
                    }
                }
                if preview || apply {
                    let filter = self.cmd_rename_filter.trim().to_string();
                    let cmd = Command::FsMultiRename {
                        args: wincraft_core::farops::RenameArgs {
                            path: Some(PathBuf::from(self.cmd_rename_dir.trim())),
                            renames: Vec::new(),
                            find: Some(self.cmd_rename_find.clone()),
                            replace: Some(self.cmd_rename_replace.clone()),
                            filter: if filter.is_empty() {
                                None
                            } else {
                                Some(filter)
                            },
                            recursive: self.cmd_rename_dirs,
                            case_sensitive: false,
                            regex: self.cmd_rename_regex,
                            counter_start: self
                                .cmd_rename_counter
                                .trim()
                                .parse::<u64>()
                                .unwrap_or(0),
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
                            confirm: armed,
                        },
                    };
                    match self.exec(&cmd) {
                        Ok(v) => {
                            if apply {
                                self.cmd_msg = format!(
                                    "renamed: {}",
                                    v.get("renamed").and_then(|x| x.as_u64()).unwrap_or(0)
                                );
                                self.commander_load(true);
                                self.commander_load(false);
                                self.cmd_rename_plan = None;
                            } else {
                                self.cmd_rename_plan = Some(v);
                            }
                        }
                        Err(e) => {
                            self.cmd_msg = format!("rename failed: {e}");
                        }
                    }
                }
            });
            if let Some(plan) = self.cmd_rename_plan.clone() {
                let count = plan.get("count").and_then(|v| v.as_u64()).unwrap_or(0);
                let conflicts = plan.get("conflicts").and_then(|v| v.as_u64()).unwrap_or(0);
                ui.label(format!(
                    "{}: {count}, conflicts: {conflicts}",
                    if de { "Vorschau" } else { "Preview" }
                ));
                let mut lines: Vec<String> = Vec::new();
                if let Some(arr) = plan.get("plan").and_then(|v| v.as_array()) {
                    for item in arr.iter().take(60) {
                        let from = item.get("from").and_then(|v| v.as_str()).unwrap_or("");
                        let to = item.get("to").and_then(|v| v.as_str()).unwrap_or("");
                        let conflict = item
                            .get("conflict")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        lines.push(format!(
                            "{}{from}  ->  {to}",
                            if conflict { "CONFLICT: " } else { "" }
                        ));
                    }
                }
                let mut text = lines.join("\n");
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );
            }
        });

        egui::CollapsingHeader::new(if de {
            "Split / Combine (Datei teilen und zusammenführen)"
        } else {
            "Split / combine (file splitter)"
        })
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(if de { "Datei:" } else { "File:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_split_path).desired_width(430.0));
                let sel = self
                    .cmd_left_sel
                    .clone()
                    .or_else(|| self.cmd_right_sel.clone());
                if ui
                    .add_enabled(
                        sel.is_some(),
                        egui::Button::new(if de { "Aus Auswahl" } else { "From selection" }),
                    )
                    .clicked()
                {
                    if let Some(s) = sel {
                        self.cmd_split_path = s;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(if de {
                    "Teilgröße (Bytes):"
                } else {
                    "Part size (bytes):"
                });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_split_part).desired_width(120.0));
                ui.label(if de {
                    "Ziel-Präfix (optional):"
                } else {
                    "Destination prefix (optional):"
                });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_split_dest).desired_width(280.0));
                ui.checkbox(&mut self.cmd_split_overwrite, "overwrite");
            });
            ui.horizontal(|ui| {
                let armed = self.arm_confirm;
                let have = !self.cmd_split_path.trim().is_empty();
                let split = ui
                    .add_enabled(
                        armed && have,
                        egui::Button::new(if de { "Teilen" } else { "Split" }),
                    )
                    .clicked();
                let combine = ui
                    .add_enabled(
                        armed && have,
                        egui::Button::new(if de { "Zusammenführen" } else { "Combine" }),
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
                if split || combine {
                    let dest = self.cmd_split_dest.trim().to_string();
                    let part_size = parse_human_size(&self.cmd_split_part);
                    let cmd = Command::FsSplit {
                        args: wincraft_core::farops::SplitArgs {
                            operation: if split {
                                "split".to_string()
                            } else {
                                "combine".to_string()
                            },
                            path: Some(PathBuf::from(self.cmd_split_path.trim())),
                            destination_path: if dest.is_empty() {
                                None
                            } else {
                                Some(PathBuf::from(dest))
                            },
                            part_size_bytes: part_size,
                            overwrite: self.cmd_split_overwrite,
                            confirm: armed,
                        },
                    };
                    self.cmd_msg = match self.exec(&cmd) {
                        Ok(v) => {
                            if split {
                                format!(
                                    "split into {} parts ({} bytes)",
                                    v.get("part_count").and_then(|x| x.as_u64()).unwrap_or(0),
                                    v.get("total_bytes").and_then(|x| x.as_u64()).unwrap_or(0)
                                )
                            } else {
                                format!(
                                    "combined {} parts -> {} bytes (checksum verified: {})",
                                    v.get("parts_used").and_then(|x| x.as_u64()).unwrap_or(0),
                                    v.get("total_bytes").and_then(|x| x.as_u64()).unwrap_or(0),
                                    v.get("parts_verified")
                                        .and_then(|x| x.as_u64())
                                        .unwrap_or(0)
                                )
                            }
                        }
                        Err(e) => format!("split/combine failed: {e}"),
                    };
                }
            });
        });

        egui::CollapsingHeader::new(if de { "Hex-Ansicht" } else { "Hex viewer" })
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(if de { "Datei:" } else { "File:" });
                    ui.add(egui::TextEdit::singleline(&mut self.cmd_hex_path).desired_width(430.0));
                    let sel = self
                        .cmd_left_sel
                        .clone()
                        .or_else(|| self.cmd_right_sel.clone());
                    if ui
                        .add_enabled(
                            sel.is_some(),
                            egui::Button::new(if de { "Aus Auswahl" } else { "From selection" }),
                        )
                        .clicked()
                    {
                        if let Some(s) = sel {
                            self.cmd_hex_path = s;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Offset:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cmd_hex_offset).desired_width(80.0),
                    );
                    ui.label(if de { "Länge:" } else { "Length:" });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cmd_hex_length).desired_width(60.0),
                    );
                    if ui.button(if de { "Anzeigen" } else { "Dump" }).clicked() {
                        self.run_hex(None);
                    }
                    let off = self.cmd_hex_offset.trim().parse::<u64>().unwrap_or(0);
                    let len = self.cmd_hex_length.trim().parse::<u64>().unwrap_or(256);
                    if ui
                        .button(if de {
                            "\u{25C0} Zurück"
                        } else {
                            "\u{25C0} Prev"
                        })
                        .clicked()
                    {
                        self.cmd_hex_offset = off.saturating_sub(len).to_string();
                        self.run_hex(None);
                    }
                    if ui
                        .button(if de {
                            "Weiter \u{25B6}"
                        } else {
                            "Next \u{25B6}"
                        })
                        .clicked()
                    {
                        self.cmd_hex_offset = off.saturating_add(len).to_string();
                        self.run_hex(None);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(if de { "Bytes suchen:" } else { "Find bytes:" });
                    ui.add(egui::TextEdit::singleline(&mut self.cmd_hex_find).desired_width(160.0));
                    if ui.button(if de { "Suchen" } else { "Find" }).clicked() {
                        self.run_hex(None);
                    }
                    if ui
                        .button(if de { "Weitersuchen" } else { "Find next" })
                        .clicked()
                    {
                        if let Some(m) = self.cmd_hex_last_match {
                            self.cmd_hex_offset = (m + 1).to_string();
                        }
                        self.run_hex(None);
                    }
                    if ui
                        .add_enabled(
                            self.cmd_hex_out.is_some(),
                            egui::Button::new(if de { "Hex kopieren" } else { "Copy hex" }),
                        )
                        .clicked()
                    {
                        if let Some(t) = self.cmd_hex_out.clone() {
                            ui.ctx().copy_text(t);
                        }
                    }
                });
                if !self.cmd_hex_meta.is_empty() {
                    ui.label(RichText::new(&self.cmd_hex_meta).monospace().weak());
                }
                if let Some(hex) = self.cmd_hex_out.clone() {
                    egui::ScrollArea::both()
                        .id_salt("commander_hex")
                        .max_height(260.0)
                        .show(ui, |ui| {
                            let mut text = hex;
                            ui.add(
                                egui::TextEdit::multiline(&mut text)
                                    .code_editor()
                                    .interactive(false)
                                    .desired_rows(8)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                }
            });

        egui::CollapsingHeader::new(if de {
            "Ordner vergleichen (mit Kopieren)"
        } else {
            "Compare folders (with copy sync)"
        })
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(if de { "Links:" } else { "Left:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_left).desired_width(320.0));
                ui.label(if de { "Rechts:" } else { "Right:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_right).desired_width(320.0));
                if ui
                    .button(if de { "Panel-Pfade" } else { "Pane paths" })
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
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_include).desired_width(80.0));
                ui.label("exclude:");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_exclude).desired_width(80.0));
                ui.label("slack:");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_cmp_slack).desired_width(40.0));
                if ui
                    .button(if de { "Vergleichen" } else { "Compare" })
                    .clicked()
                {
                    self.cmd_do_compare();
                }
                if !self.arm_confirm {
                    ui.label(
                        RichText::new(if de {
                            "Confirm ist nicht aktiv (Kopieren gesperrt)."
                        } else {
                            "Confirm gate is not armed (copy actions locked)."
                        })
                        .weak(),
                    );
                }
            });
            if let Some(res) = self.cmd_cmp_result.clone() {
                let lroot = res
                    .get("left")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let rroot = res
                    .get("right")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                ui.label(format!(
                    "mode {}: identical {}, different {}, only left {}, only right {}",
                    res.get("mode").and_then(|x| x.as_str()).unwrap_or("?"),
                    res.get("identical").and_then(|x| x.as_u64()).unwrap_or(0),
                    res.get("different_count")
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0),
                    res.get("only_in_left_count")
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0),
                    res.get("only_in_right_count")
                        .and_then(|x| x.as_u64())
                        .unwrap_or(0),
                ));
                let armed = self.arm_confirm;
                ui.horizontal(|ui| {
                    if ui
                        .button(if de {
                            "Alle -> rechts in Warteschlange"
                        } else {
                            "Queue all -> right"
                        })
                        .clicked()
                    {
                        self.queue_from_compare(true);
                    }
                    if ui
                        .button(if de {
                            "Alle -> links in Warteschlange"
                        } else {
                            "Queue all -> left"
                        })
                        .clicked()
                    {
                        self.queue_from_compare(false);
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
                    let sync_apply = ui
                        .add_enabled(
                            armed,
                            egui::Button::new(if de { "Sync anwenden" } else { "Apply sync" }),
                        )
                        .clicked();
                    if sync_apply {
                        self.cmd_do_sync(true);
                    }
                });
                if let Some(plan) = self.cmd_sync_plan.clone() {
                    ui.label(format!(
                        "sync {}: copies {}, deletes {}, skips {}",
                        plan.get("sync_mode")
                            .and_then(|x| x.as_str())
                            .unwrap_or("?"),
                        plan.get("copy_count").and_then(|x| x.as_u64()).unwrap_or(0),
                        plan.get("delete_count")
                            .and_then(|x| x.as_u64())
                            .unwrap_or(0),
                        plan.get("skip_count").and_then(|x| x.as_u64()).unwrap_or(0),
                    ));
                }
                let mut pending: Option<(String, String, String)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("cmd_cmp_rows")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for key in ["only_in_left", "only_in_right", "different"] {
                            if let Some(arr) = res.get(key).and_then(|x| x.as_array()) {
                                for item in arr {
                                    let rel = if let Some(s) = item.as_str() {
                                        s.to_string()
                                    } else if let Some(s) =
                                        item.get("path").and_then(|x| x.as_str())
                                    {
                                        s.to_string()
                                    } else {
                                        continue;
                                    };
                                    let left_p = Path::new(&lroot).join(&rel).display().to_string();
                                    let right_p =
                                        Path::new(&rroot).join(&rel).display().to_string();
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("[{key}] {rel}")).monospace(),
                                        );
                                        if key != "only_in_right"
                                            && ui
                                                .add_enabled(
                                                    armed,
                                                    egui::Button::new(if de {
                                                        "\u{2192} nach rechts"
                                                    } else {
                                                        "\u{2192} Copy to right"
                                                    }),
                                                )
                                                .on_hover_text(format!("{left_p} -> {right_p}"))
                                                .clicked()
                                        {
                                            pending = Some((
                                                left_p.clone(),
                                                right_p.clone(),
                                                format!("copied {rel} to right"),
                                            ));
                                        }
                                        if key != "only_in_left"
                                            && ui
                                                .add_enabled(
                                                    armed,
                                                    egui::Button::new(if de {
                                                        "\u{2190} nach links"
                                                    } else {
                                                        "\u{2190} Copy to left"
                                                    }),
                                                )
                                                .on_hover_text(format!("{right_p} -> {left_p}"))
                                                .clicked()
                                        {
                                            pending = Some((
                                                right_p.clone(),
                                                left_p.clone(),
                                                format!("copied {rel} to left"),
                                            ));
                                        }
                                    });
                                }
                            }
                        }
                    });
                if let Some((src, dst, msg)) = pending {
                    let cmd = Command::FsFile {
                        args: wincraft_core::fileapi::FileOpArgs {
                            operation: "copy_file".to_string(),
                            path: Some(PathBuf::from(src)),
                            destination_path: Some(PathBuf::from(dst)),
                            overwrite: true,
                            create_parents: true,
                            confirm: armed,
                            ..Default::default()
                        },
                    };
                    self.cmd_msg = match self.exec(&cmd) {
                        Ok(_) => {
                            self.cmd_do_compare();
                            msg
                        }
                        Err(e) => format!("sync copy failed: {e}"),
                    };
                }
            }
        });
        self.save_commander_state();
    }

    fn cmd_do_compare(&mut self) {
        let cmd = Command::FsCompareTrees {
            args: wincraft_core::farops::CompareTreesArgs {
                path: Some(PathBuf::from(self.cmd_cmp_left.trim())),
                path2: Some(PathBuf::from(self.cmd_cmp_right.trim())),
                mode: self.cmd_cmp_mode.clone(),
                recursive: self.cmd_cmp_recursive,
                max_results: 200,
                include: if self.cmd_cmp_include.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_cmp_include.clone())
                },
                exclude: if self.cmd_cmp_exclude.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_cmp_exclude.clone())
                },
                slack_secs: self.cmd_cmp_slack.trim().parse::<u64>().unwrap_or(0),
            },
        };
        match self.exec(&cmd) {
            Ok(v) => {
                self.cmd_cmp_result = Some(v);
            }
            Err(e) => {
                self.cmd_cmp_result = None;
                self.cmd_msg = format!("compare failed: {e}");
            }
        }
    }

    fn cmd_do_sync(&mut self, apply: bool) {
        let cmd = Command::FsSync {
            args: wincraft_core::syncops::SyncArgs {
                path: Some(PathBuf::from(self.cmd_cmp_left.trim())),
                path2: Some(PathBuf::from(self.cmd_cmp_right.trim())),
                sync_mode: self.cmd_sync_mode.clone(),
                mode: self.cmd_cmp_mode.clone(),
                recursive: self.cmd_cmp_recursive,
                include: if self.cmd_cmp_include.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_cmp_include.clone())
                },
                exclude: if self.cmd_cmp_exclude.trim().is_empty() {
                    None
                } else {
                    Some(self.cmd_cmp_exclude.clone())
                },
                slack_secs: self.cmd_cmp_slack.trim().parse::<u64>().unwrap_or(0),
                dry_run: !apply,
                confirm: self.arm_confirm,
            },
        };
        match self.exec(&cmd) {
            Ok(v) => {
                self.cmd_sync_plan = Some(v);
                if apply {
                    self.cmd_do_compare();
                    self.commander_load(true);
                    self.commander_load(false);
                    self.cmd_msg = "sync applied".to_string();
                }
            }
            Err(e) => {
                self.cmd_sync_plan = None;
                self.cmd_msg = format!("sync failed: {e}");
            }
        }
    }

    /// Run `win_fs_hex` using the shared hex fields (path override optional).
    fn run_hex(&mut self, path: Option<&str>) {
        let file_path = path
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.cmd_hex_path.trim().to_string());
        if file_path.is_empty() {
            self.cmd_hex_meta = "no file selected".to_string();
            return;
        }
        let offset = self.cmd_hex_offset.trim().parse::<u64>().unwrap_or(0);
        let length = self.cmd_hex_length.trim().parse::<usize>().unwrap_or(256);
        let find = self.cmd_hex_find.trim().to_string();
        let cmd = Command::FsHex {
            args: wincraft_core::farops::HexArgs {
                path: Some(PathBuf::from(&file_path)),
                offset,
                length,
                find: if find.is_empty() {
                    None
                } else {
                    Some(find.clone())
                },
            },
        };
        match self.exec(&cmd) {
            Ok(v) => {
                let off = v.get("offset").and_then(|x| x.as_u64()).unwrap_or(offset);
                let n = v.get("bytes_read").and_then(|x| x.as_u64()).unwrap_or(0);
                let size = v.get("file_size").and_then(|x| x.as_u64()).unwrap_or(0);
                let more = v.get("has_more").and_then(|x| x.as_bool()).unwrap_or(false);
                let matched = v.get("match_offset").and_then(|x| x.as_u64());
                let mut meta = format!(
                    "bytes {off}..{} of {size}{}",
                    off + n,
                    if more { " (more)" } else { "" }
                );
                if !find.is_empty() {
                    match matched {
                        Some(m) => {
                            meta.push_str(&format!(" - found '{find}' at {m} (0x{m:x})"));
                            self.cmd_hex_offset = m.to_string();
                            self.cmd_hex_last_match = Some(m);
                        }
                        None => {
                            meta.push_str(&format!(" - '{find}' not found from {offset}"));
                            self.cmd_hex_last_match = None;
                        }
                    }
                }
                self.cmd_hex_meta = meta;
                self.cmd_hex_out = Some(
                    v.get("hex")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                );
            }
            Err(e) => {
                self.cmd_hex_out = None;
                self.cmd_hex_meta = format!("hex failed: {e}");
            }
        }
    }

    /// Editor & Viewer page (Page 14): F3-style viewer with line numbers and
    /// F4-style editor with local find/replace, confirm-gated Save (atomic,
    /// `.bak`) and Undo last save. UTF-8 files.
    fn render_editor_page(&mut self, ui: &mut egui::Ui) {
        let de = self.lang_de;
        ui.heading(if de {
            "Editor & Betrachter"
        } else {
            "Editor & Viewer"
        });
        ui.label(if de {
            "Betrachter mit Zeilennummern und Editor mit Suchen/Ersetzen, Speichern (atomar, .bak) und Undo des letzten Speicherns. UTF-8-Dateien."
        } else {
            "Viewer with line numbers and editor with find/replace, Save (atomic, .bak) and Undo last save. UTF-8 files."
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(if de { "Datei:" } else { "File:" });
            ui.add(egui::TextEdit::singleline(&mut self.cmd_edit_path).desired_width(430.0));
            if ui
                .button(if de { "Aus Auswahl" } else { "From selection" })
                .clicked()
            {
                if let Some(s) = self
                    .cmd_left_sel
                    .clone()
                    .or_else(|| self.cmd_right_sel.clone())
                {
                    self.cmd_edit_path = s;
                }
            }
            if ui.button(if de { "Laden" } else { "Load" }).clicked() {
                self.cmd_edit_loaded = false;
                let path = self.cmd_edit_path.trim().to_string();
                let cmd = Command::FsFile {
                    args: wincraft_core::fileapi::FileOpArgs {
                        operation: "read_file".to_string(),
                        path: Some(PathBuf::from(path)),
                        encoding: Some(self.cmd_edit_encoding.clone()),
                        ..Default::default()
                    },
                };
                match self.exec(&cmd) {
                    Ok(v) => {
                        self.cmd_edit_content = v
                            .get("content")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        self.cmd_edit_msg =
                            format!("{} lines", self.cmd_edit_content.lines().count());
                        self.cmd_edit_loaded = true;
                        self.cmd_hex_path = self.cmd_edit_path.trim().to_string();
                        self.cmd_hex_offset = "0".to_string();
                        self.cmd_hex_find.clear();
                        self.cmd_hex_last_match = None;
                        self.cmd_hex_meta.clear();
                        self.cmd_hex_out = None;
                    }
                    Err(e) => {
                        self.cmd_edit_msg = format!("load failed (UTF-8 only): {e}");
                    }
                }
            }
            if self.cmd_edit_loaded {
                let mode = if self.cmd_edit_hex {
                    2
                } else if self.cmd_edit_viewer {
                    0
                } else {
                    1
                };
                if ui
                    .selectable_label(mode == 0, if de { "Betrachter" } else { "Viewer" })
                    .clicked()
                {
                    self.cmd_edit_viewer = true;
                    self.cmd_edit_hex = false;
                }
                if ui.selectable_label(mode == 2, "Hex").clicked() {
                    self.cmd_edit_viewer = false;
                    self.cmd_edit_hex = true;
                    let path = self.cmd_edit_path.trim().to_string();
                    if self.cmd_hex_path != path {
                        self.cmd_hex_path = path.clone();
                        self.cmd_hex_offset = "0".to_string();
                        self.cmd_hex_find.clear();
                        self.cmd_hex_last_match = None;
                    }
                    self.run_hex(Some(&path));
                }
                if ui.selectable_label(mode == 1, "Editor").clicked() {
                    self.cmd_edit_viewer = false;
                    self.cmd_edit_hex = false;
                }
                ui.separator();
                ui.label(if de { "Kodierung:" } else { "Encoding:" });
                for enc in ["utf-8", "cp1252", "latin-1", "utf-16le", "utf-16be"] {
                    if ui
                        .selectable_label(self.cmd_edit_encoding == enc, enc)
                        .clicked()
                    {
                        self.cmd_edit_encoding = enc.to_string();
                    }
                }
            }
        });
        if !self.cmd_edit_msg.is_empty() {
            ui.label(RichText::new(&self.cmd_edit_msg).monospace().weak());
        }
        if !self.cmd_edit_loaded {
            ui.label(
                RichText::new(if de {
                    "Datei laden, um sie anzuzeigen oder zu bearbeiten."
                } else {
                    "Load a file to view or edit it."
                })
                .weak(),
            );
            return;
        }
        if self.cmd_edit_hex {
            ui.horizontal_wrapped(|ui| {
                ui.label("Offset:");
                ui.add(egui::TextEdit::singleline(&mut self.cmd_hex_offset).desired_width(90.0));
                ui.label(if de { "Fenster:" } else { "Window:" });
                for size in [256usize, 1024, 4096, 16384] {
                    let label = size.to_string();
                    if ui
                        .selectable_label(self.cmd_hex_length == label, label.as_str())
                        .clicked()
                    {
                        self.cmd_hex_length = label;
                        self.run_hex(None);
                    }
                }
                ui.separator();
                let off = self.cmd_hex_offset.trim().parse::<u64>().unwrap_or(0);
                let len = self.cmd_hex_length.trim().parse::<u64>().unwrap_or(256);
                if ui.button(if de { "Erste" } else { "First" }).clicked() {
                    self.cmd_hex_offset = "0".to_string();
                    self.cmd_hex_last_match = None;
                    self.run_hex(None);
                }
                if ui
                    .button(if de {
                        "\u{25C0} Zurück"
                    } else {
                        "\u{25C0} Prev"
                    })
                    .clicked()
                {
                    self.cmd_hex_offset = off.saturating_sub(len).to_string();
                    self.run_hex(None);
                }
                if ui
                    .button(if de {
                        "Weiter \u{25B6}"
                    } else {
                        "Next \u{25B6}"
                    })
                    .clicked()
                {
                    self.cmd_hex_offset = off.saturating_add(len).to_string();
                    self.run_hex(None);
                }
                if ui.button("Go").clicked() {
                    self.run_hex(None);
                }
            });
            ui.horizontal(|ui| {
                ui.label(if de { "Bytes suchen:" } else { "Find bytes:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_hex_find).desired_width(160.0));
                if ui.button(if de { "Suchen" } else { "Find" }).clicked() {
                    self.run_hex(None);
                }
                if ui
                    .button(if de { "Weitersuchen" } else { "Find next" })
                    .clicked()
                {
                    if let Some(m) = self.cmd_hex_last_match {
                        self.cmd_hex_offset = (m + 1).to_string();
                    }
                    self.run_hex(None);
                }
                if ui
                    .add_enabled(
                        self.cmd_hex_out.is_some(),
                        egui::Button::new(if de { "Hex kopieren" } else { "Copy hex" }),
                    )
                    .clicked()
                {
                    if let Some(t) = self.cmd_hex_out.clone() {
                        ui.ctx().copy_text(t);
                    }
                }
            });
            if !self.cmd_hex_meta.is_empty() {
                ui.label(RichText::new(&self.cmd_hex_meta).monospace().weak());
            }
            if let Some(hex) = self.cmd_hex_out.clone() {
                egui::ScrollArea::both()
                    .id_salt("hex_view")
                    .max_height(480.0)
                    .show(ui, |ui| {
                        let mut text = hex;
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .code_editor()
                                .interactive(false)
                                .desired_rows(20)
                                .desired_width(f32::INFINITY),
                        );
                    });
            }
            return;
        }
        if self.cmd_edit_viewer {
            let content = self.cmd_edit_content.clone();
            let dark = ui.visuals().dark_mode;
            egui::ScrollArea::both()
                .id_salt("editor_viewer")
                .max_height(520.0)
                .show(ui, |ui| {
                    for (i, line) in content.lines().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{:>5}", i + 1)).monospace().weak());
                            ui.label(syntax_job(line, dark));
                        });
                    }
                });
        } else {
            ui.horizontal(|ui| {
                ui.label(if de { "Suchen:" } else { "Find:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_edit_find).desired_width(180.0));
                ui.label(if de { "Ersetzen:" } else { "Replace:" });
                ui.add(egui::TextEdit::singleline(&mut self.cmd_edit_replace).desired_width(180.0));
                ui.checkbox(&mut self.cmd_edit_regex, "regex");
                if ui
                    .add_enabled(
                        !self.cmd_edit_find.is_empty(),
                        egui::Button::new(if de { "Alle ersetzen" } else { "Replace all" }),
                    )
                    .clicked()
                {
                    let find = self.cmd_edit_find.clone();
                    let repl = self.cmd_edit_replace.clone();
                    self.cmd_edit_history.push(self.cmd_edit_content.clone());
                    if self.cmd_edit_history.len() > 20 {
                        self.cmd_edit_history.remove(0);
                    }
                    if self.cmd_edit_regex {
                        let pattern = format!("(?m){find}");
                        match regex::Regex::new(&pattern) {
                            Ok(re) => {
                                let count = re.find_iter(&self.cmd_edit_content).count();
                                self.cmd_edit_content =
                                    re.replace_all(&self.cmd_edit_content, repl.as_str()).to_string();
                                self.cmd_edit_msg = format!(
                                    "regex replaced {count} occurrence(s) in the buffer - press Save to persist"
                                );
                            }
                            Err(e) => self.cmd_edit_msg = format!("invalid regex: {e}"),
                        }
                    } else {
                        let count = self.cmd_edit_content.matches(&find).count();
                        self.cmd_edit_content = self.cmd_edit_content.replace(&find, &repl);
                        self.cmd_edit_msg = format!(
                            "replaced {count} occurrence(s) in the buffer - press Save to persist"
                        );
                    }
                }
            });
            ui.horizontal(|ui| {
                let armed = self.arm_confirm;
                let save = ui
                    .add_enabled(
                        armed,
                        egui::Button::new(if de { "Speichern" } else { "Save" }),
                    )
                    .clicked();
                let undo = ui
                    .add_enabled(
                        armed,
                        egui::Button::new(if de {
                            "Letztes Speichern rückgängig"
                        } else {
                            "Undo last save"
                        }),
                    )
                    .clicked();
                if ui
                    .add_enabled(
                        !self.cmd_edit_history.is_empty(),
                        egui::Button::new(if de {
                            "Puffer rückgängig"
                        } else {
                            "Undo edit"
                        }),
                    )
                    .clicked()
                {
                    if let Some(prev) = self.cmd_edit_history.pop() {
                        self.cmd_edit_content = prev;
                        self.cmd_edit_msg = "buffer restored from edit history".to_string();
                    }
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
                if save {
                    self.cmd_edit_history.push(self.cmd_edit_content.clone());
                    if self.cmd_edit_history.len() > 20 {
                        self.cmd_edit_history.remove(0);
                    }
                    let cmd = Command::FsFile {
                        args: wincraft_core::fileapi::FileOpArgs {
                            operation: "write_file".to_string(),
                            path: Some(PathBuf::from(self.cmd_edit_path.trim())),
                            content: Some(self.cmd_edit_content.clone()),
                            encoding: Some(self.cmd_edit_encoding.clone()),
                            confirm: armed,
                            create_parents: true,
                            ..Default::default()
                        },
                    };
                    self.cmd_edit_msg = match self.exec(&cmd) {
                        Ok(v) => format!(
                            "saved {} bytes (backup: {})",
                            v.get("bytes_written").and_then(|x| x.as_u64()).unwrap_or(0),
                            v.get("backup_path")
                                .and_then(|x| x.as_str())
                                .unwrap_or("none")
                        ),
                        Err(e) => format!("save failed: {e}"),
                    };
                }
                if undo {
                    let cmd = Command::FsFile {
                        args: wincraft_core::fileapi::FileOpArgs {
                            operation: "undo_edit".to_string(),
                            path: Some(PathBuf::from(self.cmd_edit_path.trim())),
                            confirm: armed,
                            ..Default::default()
                        },
                    };
                    self.cmd_edit_msg = match self.exec(&cmd) {
                        Ok(_) => "restored newest .bak - press Load to see it".to_string(),
                        Err(e) => format!("undo failed: {e}"),
                    };
                }
            });
            egui::ScrollArea::both()
                .id_salt("editor_edit")
                .max_height(480.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.cmd_edit_content)
                            .code_editor()
                            .desired_rows(20)
                            .desired_width(f32::INFINITY),
                    );
                });
        }
    }

    /// Shell console: run PowerShell or cmd.exe through the command bus with
    /// the confirm gate, hard timeout and truncated output capture.
    fn render_shell_page(&mut self, ui: &mut egui::Ui) {
        let de = self.lang_de;
        ui.heading(if de { "Shell-Konsole" } else { "Shell Console" });
        ui.label(if de {
            "Befehle laufen über wincraft_core::dispatch (win_shell_powershell / win_shell_cmd). Laufzeit-Schalter: Confirm-Schranke gegen 'Bestätigen' in der Kopfleiste."
        } else {
            "Commands run through wincraft_core::dispatch (win_shell_powershell / win_shell_cmd). Execution gate: arm 'Confirm' in the top bar."
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Shell:");
            for kind in ["powershell", "cmd"] {
                if ui.selectable_label(self.shell_kind == kind, kind).clicked() {
                    self.shell_kind = kind.to_string();
                    self.shell_command = if kind == "cmd" {
                        "echo %COMPUTERNAME%".to_string()
                    } else {
                        "Get-Date -Format o".to_string()
                    };
                }
            }
            ui.separator();
            ui.label("Timeout (s):");
            ui.add(egui::DragValue::new(&mut self.shell_timeout).range(1..=300));
        });
        ui.horizontal(|ui| {
            ui.label(if de {
                "Arbeitsverzeichnis:"
            } else {
                "Working dir:"
            });
            ui.add(egui::TextEdit::singleline(&mut self.shell_cwd).desired_width(680.0));
        });
        ui.label(if de { "Befehl:" } else { "Command:" });
        ui.add(
            egui::TextEdit::multiline(&mut self.shell_command)
                .code_editor()
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            let armed = self.arm_confirm;
            let run = ui
                .add_enabled(
                    armed,
                    egui::Button::new(if de { "Ausführen" } else { "Run" }),
                )
                .on_hover_text(if armed {
                    if de {
                        "Befehl ausführen"
                    } else {
                        "Run the command"
                    }
                } else if de {
                    "Confirm-Schranke in der Kopfleiste aktivieren, um Befehle auszuführen"
                } else {
                    "Arm Confirm in the top bar to run commands"
                })
                .clicked();
            if !armed {
                ui.label(
                    RichText::new(if de {
                        "Confirm ist nicht aktiv - Ausführen gesperrt."
                    } else {
                        "Confirm gate is not armed - Run is locked."
                    })
                    .weak(),
                );
            }
            if run {
                let cwd = self.shell_cwd.trim();
                let cwd = if cwd.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(cwd))
                };
                let cmd = if self.shell_kind == "cmd" {
                    Command::ShellCmd {
                        command: self.shell_command.clone(),
                        working_directory: cwd,
                        timeout_seconds: self.shell_timeout,
                        max_output_size: 10_000,
                        stdin_data: None,
                        confirm: self.arm_confirm,
                    }
                } else {
                    Command::ShellPowershell {
                        command: self.shell_command.clone(),
                        working_directory: cwd,
                        timeout_seconds: self.shell_timeout,
                        max_output_size: 10_000,
                        stdin_data: None,
                        confirm: self.arm_confirm,
                    }
                };
                self.shell_output = Some(match self.exec(&cmd) {
                    Ok(v) => v,
                    Err(e) => json!({ "success": false, "error": e }),
                });
            }
        });
        if let Some(out) = self.shell_output.clone() {
            ui.separator();
            let ok = out
                .get("success")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let code = out.get("exit_code").and_then(|v| v.as_i64()).unwrap_or(-1);
            let ms = out
                .get("execution_time_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let timed_out = out
                .get("timed_out")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            ui.horizontal_wrapped(|ui| {
                badge(
                    ui,
                    if ok {
                        "OK"
                    } else if de {
                        "FEHLER"
                    } else {
                        "FAILED"
                    },
                    if ok {
                        Color32::from_rgb(52, 211, 153)
                    } else {
                        Color32::from_rgb(248, 113, 113)
                    },
                    if ok {
                        Color32::from_rgb(12, 38, 28)
                    } else {
                        Color32::from_rgb(52, 16, 16)
                    },
                );
                ui.label(format!("exit_code={code}  {ms} ms"));
                if timed_out {
                    ui.label(if de {
                        "Timeout - Prozess beendet"
                    } else {
                        "timed out - process killed"
                    });
                }
            });
            if let Some(err_text) = out.get("error").and_then(|v| v.as_str()) {
                ui.colored_label(Color32::from_rgb(248, 113, 113), err_text);
            }
            if let Some(stdout) = out.get("stdout").and_then(|v| v.as_str()) {
                if !stdout.is_empty() {
                    ui.label(RichText::new("stdout").strong());
                    ui.add(
                        egui::TextEdit::multiline(&mut stdout.to_string())
                            .code_editor()
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    );
                }
            }
            if let Some(stderr) = out.get("stderr").and_then(|v| v.as_str()) {
                if !stderr.is_empty() {
                    ui.label(RichText::new("stderr").strong());
                    ui.add(
                        egui::TextEdit::multiline(&mut stderr.to_string())
                            .code_editor()
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                }
            }
        }
    }

    /// Full-window Settings view: domain settings, LLM/MCP facts, startup
    /// preference and data notes. Appearance and Skins live in View > Interface Theme.
    fn render_settings_page(&mut self, ui: &mut egui::Ui) {
        let de = self.lang_de;
        ui.heading(if de { "Einstellungen" } else { "Settings" });
        ui.label(if de {
            "Erscheinungsbild, Farbschema (Skins) und Sprache: Menü Ansicht > Farbschema / Sprache."
        } else {
            "Appearance, interface theme (skins) and language: View > Interface Theme / Language."
        });
        ui.separator();

        ui.label(
            RichText::new(if de {
                "Sicherheit & Arbeitsablauf"
            } else {
                "Safety & workflow"
            })
            .strong(),
        );
        let mut read_only = self.opts.read_only;
        if ui
            .checkbox(
                &mut read_only,
                if de {
                    "Nur-Lesen-Schutz (Read-Only)"
                } else {
                    "Read-Only guard"
                },
            )
            .on_hover_text(if de {
                "Blockiert alle ändernden Befehle"
            } else {
                "Blocks every mutating command"
            })
            .changed()
        {
            let _ = self.menu_action("edit_toggle_readonly");
        }
        let mut arm = self.arm_confirm;
        if ui
            .checkbox(
                &mut arm,
                if de {
                    "Bestätigungsschranke (Confirm) aktiv"
                } else {
                    "Arm confirm gate (mutating verbs)"
                },
            )
            .changed()
        {
            let _ = self.menu_action("edit_toggle_confirm");
        }
        ui.horizontal(|ui| {
            ui.label(if de {
                "Standard-Ansicht:"
            } else {
                "Default view mode:"
            });
            for (fmt, label) in [
                (OutputFormat::Cards, "Cards"),
                (OutputFormat::List, "Table"),
                (OutputFormat::Json, "JSON"),
            ] {
                if ui.selectable_label(self.view_mode == fmt, label).clicked() {
                    self.view_mode = fmt;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(if de {
                "Export-Ordner:"
            } else {
                "Export folder:"
            });
            ui.monospace(self.export_dir.display().to_string());
            if ui.button(if de { "Öffnen" } else { "Open" }).clicked() {
                let dir = self.export_dir.clone();
                self.open_external_file(&dir);
            }
        });
        ui.horizontal(|ui| {
            ui.label(if de {
                "Broschüren-Ordner:"
            } else {
                "Brochure folder:"
            });
            ui.monospace(self.brochure_dir.display().to_string());
        });
        ui.horizontal(|ui| {
            ui.label(if de {
                "Treemap-Laufwerk:"
            } else {
                "Treemap drive:"
            });
            ui.text_edit_singleline(&mut self.treemap_drive);
        });
        ui.separator();

        ui.label(RichText::new("LLM & Settings").strong());
        ui.label(if de {
            "LLM-Anbieter, Modell und Schlüssel verwaltet die Suite-Shell: Fenster > LLM & Settings. Chat-Dock: Window > Chat (Ctrl+J)."
        } else {
            "LLM provider, model and keys are managed by the suite shell: Window > LLM & Settings. Chat dock: Window > Chat (Ctrl+J)."
        });
        ui.separator();

        ui.label(RichText::new("Agentic MCP").strong());
        ui.monospace(format!(
            "wincraft mcp            (stdio JSON-RPC 2.0, {} tools)",
            wincraft_core::tools_catalog().len()
        ));
        ui.monospace("wincraft <verb> ...     (CLI, e.g. wincraft status --json)");
        ui.monospace("wincraft-app --smoke    (headless status + menu parity check)");
        ui.separator();

        ui.label(RichText::new(if de { "Start" } else { "Startup" }).strong());
        let mut show = self.welcome.show_on_startup;
        let show_label = if de {
            "Willkommensfenster beim Start zeigen"
        } else {
            "Show welcome overlay on startup"
        };
        if ui.checkbox(&mut show, show_label).changed() {
            self.welcome.set_show_on_startup(show);
        }
        if ui
            .button(if de {
                "Willkommensfenster jetzt zeigen"
            } else {
                "Show welcome now"
            })
            .clicked()
        {
            self.welcome.open = true;
        }
        ui.separator();

        ui.label(
            RichText::new(if de {
                "Daten: alle Ansichten lesen den Host live; es gibt keine Demo-Daten und keinen Reset nötig."
            } else {
                "Data: every view reads the live host; no demo data ships and nothing needs resetting."
            })
            .weak(),
        );
    }

    /// Draw the active workspace page into the central panel.
    fn render_active_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.quit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.quit_requested = false;
        }
        egui::ScrollArea::vertical()
            .id_salt(("wincraft_page", self.page.index()))
            .show(ui, |ui| match self.page {
            Page::Dashboard => {
                self.render_dashboard_page(ui);
            }
            Page::HostDisks => {
                ui.heading("Host Overview & Logical Disk Volumes (Click a Card Action to Inspect in FileOps)");
                if let Some(st) = self.status_json.clone() {
                    if let Some(disks) = st.get("disks") {
                        let wrapped = json!({ "volumes": disks });
                        self.render_dataset_controls_and_body(ui, "disks", &wrapped);
                    } else {
                        self.render_dataset_controls_and_body(ui, "status", &st);
                    }
                }
            }
            Page::Processes => {
                ui.heading("Processes");
                ui.horizontal(|ui| {
                    ui.label("Process query:");
                    ui.text_edit_singleline(&mut self.proc_filter);
                    if ui.button("⚡ Scan Processes").clicked() {
                        let filter = if self.proc_filter.trim().is_empty() {
                            None
                        } else {
                            Some(self.proc_filter.trim().to_string())
                        };
                        self.procs_json =
                            self.exec(&Command::ProcList { filter, limit: 250 }).ok();
                    }
                });
                if let Some(procs) = self.procs_json.clone() {
                    ui.separator();
                    ui.label(RichText::new("Running Processes:").strong());
                    self.render_dataset_controls_and_body(ui, "processes", &procs);
                }
            }
            Page::Ports => {
                ui.heading("Ports & Active Connections");
                ui.horizontal(|ui| {
                    ui.label("Port:");
                    ui.text_edit_singleline(&mut self.port_filter);
                    if ui.button("Scan Listening Ports").clicked() {
                        let port = self.port_filter.trim().parse::<u16>().ok();
                        self.ports_json = self
                            .exec(&Command::PortMap {
                                port,
                                listening_only: true,
                            })
                            .ok();
                    }
                });
                if let Some(ports) = self.ports_json.clone() {
                    ui.separator();
                    ui.label(RichText::new("Listening TCP/UDP Ports:").strong());
                    self.render_dataset_controls_and_body(ui, "ports", &ports);
                }
            }
            Page::CpuAuditAndThermals => {
                ui.heading("CPU Hogger & Compute Audit + Host Thermals (Rogue Process & Miner Detector)");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("🔥 Run CPU Hogger Audit").clicked() {
                        let filter = if self.cpu_filter.trim().is_empty() {
                            None
                        } else {
                            Some(self.cpu_filter.trim().to_string())
                        };
                        self.cpu_audit_json = self
                            .exec(&Command::CpuAudit {
                                filter,
                                min_cpu_seconds: Some(self.min_cpu_sec),
                                min_cpu_percent: Some(self.min_cpu_pct),
                            })
                            .ok();
                    }
                    if ui.button("🌡 Query Host Thermals").clicked() {
                        self.thermal_json = self.exec(&Command::ThermalStatus).ok();
                    }
                    ui.separator();
                    ui.label("Filter:");
                    ui.text_edit_singleline(&mut self.cpu_filter);
                    ui.label("Min CPU (s):");
                    ui.add(
                        egui::DragValue::new(&mut self.min_cpu_sec)
                            .range(0.0..=3600.0)
                            .speed(5.0),
                    );
                    ui.label("Min CPU (%):");
                    ui.add(
                        egui::DragValue::new(&mut self.min_cpu_pct)
                            .range(0.0..=100.0)
                            .speed(1.0),
                    );
                });
                if let Some(ref therm) = self.thermal_json.clone() {
                    ui.separator();
                    ui.label(RichText::new("Host Processor & Thermal Metrics:").strong());
                    self.render_dataset_controls_and_body(ui, "thermal", therm);
                }
                if let Some(ref audit) = self.cpu_audit_json.clone() {
                    ui.separator();
                    ui.label(
                        RichText::new("Compute Audit Candidates & Rogue Process Detection:")
                            .strong(),
                    );
                    self.render_dataset_controls_and_body(ui, "audit", audit);
                }
            }
            Page::RamWeeder => {
                ui.heading("RAM Weeder -- Orphan Cargo Test & Zombie Engine Detector");
                ui.horizontal(|ui| {
                    if ui.button("🧹 Run Weeder Scan").clicked() {
                        self.weeder_json = self.exec(&Command::WeederScan).ok();
                    }
                    ui.label("Tip: Enable 'Arm Confirm Gate' in the top bar before clicking 'Reap PID' on an orphan process card.");
                });
                if let Some(w) = self.weeder_json.clone() {
                    self.render_dataset_controls_and_body(ui, "weeder", &w);
                }
            }
            Page::FileOps => {
                ui.heading("High-Speed FileOps (DU, Large Files, 3-Stage Duplicates, Grep)");
                ui.horizontal(|ui| {
                    ui.label("Directory:");
                    ui.text_edit_singleline(&mut self.target_path);
                });
                ui.horizontal_wrapped(|ui| {
                    let p = PathBuf::from(self.target_path.trim());
                    if ui.button("📂 List Directory").clicked() {
                        self.fileops_json = self
                            .exec(&Command::FsList {
                                path: p.clone(),
                                recursive: true,
                                depth: 2,
                            })
                            .ok();
                    }
                    if ui.button("📊 Disk Usage (DU)").clicked() {
                        self.fileops_json = self
                            .exec(&Command::FsDu {
                                path: p.clone(),
                                skip_build_dirs: true,
                            })
                            .ok();
                    }
                    if ui.button("🧬 Find Duplicates (3-Stage SHA-256)").clicked() {
                        self.fileops_json = self
                            .exec(&Command::FsDups {
                                path: p.clone(),
                                skip_build_dirs: true,
                            })
                            .ok();
                    }
                    if ui.button("🐘 Find Largest Files").clicked() {
                        self.fileops_json = self
                            .exec(&Command::FsLarge {
                                path: p.clone(),
                                min_size_bytes: 16384,
                                limit: 100,
                                skip_build_dirs: true,
                            })
                            .ok();
                    }
                    ui.label("Grep:");
                    ui.text_edit_singleline(&mut self.grep_query);
                    ui.checkbox(&mut self.grep_regex, "Regex");
                    if ui.button("🔍 Search Text").clicked() {
                        let q = self.grep_query.clone();
                        let regex = self.grep_regex;
                        self.fileops_json = self
                            .exec(&Command::FsGrep {
                                path: p,
                                query: q,
                                ext: None,
                                max_matches: 200,
                                regex,
                            })
                            .ok();
                    }
                });
                if let Some(f) = self.fileops_json.clone() {
                    self.render_dataset_controls_and_body(ui, "fileops", &f);
                }
            }
            Page::LockInspector => {
                ui.heading("Who Locks This File? (Native Windows Restart Manager rstrtmgr.dll)");
                ui.horizontal(|ui| {
                    ui.label("File or Directory Path:");
                    ui.text_edit_singleline(&mut self.lock_path);
                    if ui.button("🔒 Inspect Locks").clicked() {
                        let p = PathBuf::from(self.lock_path.trim());
                        self.lock_json = self.exec(&Command::LockInspect { path: p }).ok();
                    }
                });
                if let Some(l) = self.lock_json.clone() {
                    self.render_dataset_controls_and_body(ui, "locks", &l);
                }
            }
            Page::ServicesNssm => {
                ui.heading("Windows Services & NSSM-Safe Controller");
                ui.horizontal(|ui| {
                    ui.label("Service query:");
                    ui.text_edit_singleline(&mut self.svc_filter);
                    if ui.button("⚙ Query Services").clicked() {
                        let filter = if self.svc_filter.trim().is_empty() {
                            None
                        } else {
                            Some(self.svc_filter.trim().to_string())
                        };
                        self.services_json = self
                            .exec(&Command::SvcList {
                                filter,
                                state: None,
                                limit: 300,
                            })
                            .ok();
                    }
                });
                if let Some(s) = self.services_json.clone() {
                    self.render_dataset_controls_and_body(ui, "services", &s);
                }
            }
            Page::StartupAndRegistry => {
                ui.heading("Autoruns, Scheduled Tasks, Registry & Event Logs");
                ui.horizontal(|ui| {
                    if ui.button("🚀 List Startup Autoruns").clicked() {
                        self.startup_json = self.exec(&Command::StartupList).ok();
                    }
                    if ui.button("📜 Tail System Event Log").clicked() {
                        self.events_json = self
                            .exec(&Command::EventTail {
                                channel: "System".to_string(),
                                count: 25,
                            })
                            .ok();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Registry Key:");
                    ui.text_edit_singleline(&mut self.reg_key);
                    if ui.button("🔑 Read Key").clicked() {
                        let k = self.reg_key.trim().to_string();
                        self.reg_json = self
                            .exec(&Command::RegRead {
                                key: k,
                                value: None,
                            })
                            .ok();
                    }
                });
                if let Some(r) = self.reg_json.clone() {
                    self.render_dataset_controls_and_body(ui, "registry", &r);
                }
                if let Some(st) = self.startup_json.clone() {
                    self.render_dataset_controls_and_body(ui, "startup", &st);
                }
                if let Some(ev) = self.events_json.clone() {
                    self.render_dataset_controls_and_body(ui, "events", &ev);
                }
            }
            Page::DoctorAndHelp => {
                ui.heading("Toolchain Doctor, Brochure Assets & 31 MCP Tools Catalog");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("🩺 Re-run Doctor").clicked() {
                        self.doctor_json = self.exec(&Command::Doctor).ok();
                    }
                    if ui.button("📖 Open PDF Brochure").clicked() {
                        let p = self.brochure_dir.join("wincraft-brochure.pdf");
                        self.open_external_file(&p);
                    }
                    if ui.button("📚 Open EPUB Brochure").clicked() {
                        let p = self.brochure_dir.join("wincraft-brochure.epub");
                        self.open_external_file(&p);
                    }
                    if ui.button("🌐 Open HTML Brochure").clicked() {
                        let p = self.brochure_dir.join("wincraft-brochure.html");
                        self.open_external_file(&p);
                    }
                });
                let tools_val = json!({ "tools": tools_catalog() });
                self.render_dataset_controls_and_body(ui, "tools", &tools_val);
            }
            Page::DiskTreemap => {
                let ctx = ui.ctx().clone();
                self.render_treemap_page(ui, &ctx);
            }
            Page::ShellConsole => {
                self.render_shell_page(ui);
            }
            Page::Settings => {
                self.render_settings_page(ui);
            }
            Page::Commander => {
                self.render_commander_page(ui);
            }
            Page::Rename => {
                self.render_rename_page(ui);
            }
            Page::Sync => {
                self.render_sync_page(ui);
            }
            Page::EditorViewer => {
                self.render_editor_page(ui);
            }
        });
    }
}

/// Suite shell frame: nav rail, skins, i18n, menu bar, Help Center, palette, chat dock.
impl SuiteApp for WinCraftApp {
    fn name(&self) -> &'static str {
        "WinCraft"
    }
    fn id(&self) -> &'static str {
        "wincraft"
    }
    fn tone(&self) -> Tone {
        Tone::Teal
    }
    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
    fn tools(&self) -> Vec<Value> {
        wincraft_core::mcp_tools::tools_json()
    }
    fn call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let cmd = wincraft_core::mcp_tools::parse_mcp_tool_call(tool, args)?;
        self.exec(&cmd)
    }
    fn reload(&mut self) -> Result<(), String> {
        self.status_json = self.exec(&Command::Status).ok();
        self.doctor_json = self.exec(&Command::Doctor).ok();
        self.procs_json = self
            .exec(&Command::ProcList {
                filter: None,
                limit: 100,
            })
            .ok();
        self.weeder_json = self.exec(&Command::WeederScan).ok();
        Ok(())
    }
    fn nav(&self, f: &Frame) -> Vec<NavEntry> {
        // Order pages contiguously by group so craft-biz-ui emits exactly 5 collapsible
        // group headers (only the first item in each group sets `.group(...)`).
        const NAV_ORDER: &[Page] = &[
            // Overview
            Page::Dashboard,
            // Host
            Page::HostDisks,
            Page::Processes,
            Page::Ports,
            Page::CpuAuditAndThermals,
            Page::RamWeeder,
            // Files
            Page::FileOps,
            Page::LockInspector,
            Page::DiskTreemap,
            Page::Commander,
            Page::Rename,
            Page::Sync,
            Page::EditorViewer,
            // System
            Page::ServicesNssm,
            Page::StartupAndRegistry,
            Page::ShellConsole,
            // Workstation
            Page::DoctorAndHelp,
            Page::Settings,
        ];
        let mut last_group: Option<&'static str> = None;
        NAV_ORDER
            .iter()
            .map(|p| {
                let mut entry =
                    NavEntry::new(p.icon(), f.t(p.label_de(), p.label())).view(p.index());
                let group = p.nav_group(f.lang_de);
                if group != last_group {
                    if let Some(g) = group {
                        entry = entry.group(g);
                    }
                    last_group = group;
                }
                entry
            })
            .collect()
    }
    fn view(&mut self, ui: &mut Ui, view: usize, f: &mut Frame) {
        self.page = Page::from_index(view);
        self.lang_de = f.lang_de;
        self.tick_auto_refresh(ui.ctx());
        if let Some(v) = self.goto.take() {
            f.goto(v);
        }
        match self.welcome.draw(ui.ctx()) {
            WelcomeAction::ScanMft => {
                let _ = self.menu_action("file_scan_mft");
            }
            WelcomeAction::OpenHelp => {
                f.open_help(craft_biz_ui::help::HelpTab::GetStarted);
            }
            WelcomeAction::RefreshMetrics => {
                let _ = self.menu_action("cmd_refresh_telemetry");
            }
            WelcomeAction::EnterWorkspace | WelcomeAction::None => {}
        }
        let hide_ribbon =
            self.page == Page::Dashboard || (self.page == Page::Commander && self.cmd_maximize);
        if self.show_kpi_ribbon && !hide_ribbon {
            self.render_kpi_ribbon(ui);
            ui.separator();
        }
        self.render_active_page(ui);
    }
    fn chat(&self) -> bool {
        true
    }
    fn top_actions(&mut self, ui: &mut Ui, f: &mut Frame) {
        if wiztree::is_elevated() {
            ui.label(
                RichText::new("Admin")
                    .small()
                    .strong()
                    .color(Color32::from_rgb(34, 197, 94)),
            );
        } else if ui
            .button(f.t("Als Admin starten", "Elevate"))
            .on_hover_text(f.t(
                "Über UAC neu starten für direkten MFT-Lesezugriff",
                "Relaunch elevated via UAC for raw MFT direct-read access",
            ))
            .clicked()
        {
            let _ = self.menu_action("file_relaunch_admin");
        }
        if ui
            .selectable_label(self.opts.read_only, f.t("Nur-Lesen", "Read-Only"))
            .on_hover_text(f.t(
                "Nur-Lesen-Schutz umschalten",
                "Click to toggle read-only guard",
            ))
            .clicked()
        {
            let _ = self.menu_action("edit_toggle_readonly");
        }
        if ui
            .selectable_label(self.arm_confirm, f.t("Bestätigen", "Confirm"))
            .on_hover_text(f.t(
                "Bestätigungsschranke für Änderungen umschalten",
                "Click to toggle mutation confirmation gate",
            ))
            .clicked()
        {
            let _ = self.menu_action("edit_toggle_confirm");
        }
        if ui
            .button(f.t("Aktualisieren", "Refresh"))
            .on_hover_text(f.t("Alle Host-Metriken neu lesen", "Refresh all host metrics"))
            .clicked()
        {
            let _ = self.menu_action("cmd_refresh_telemetry");
        }
        for (fmt, label) in [
            (OutputFormat::Cards, f.t("Karten", "Cards")),
            (OutputFormat::List, f.t("Tabelle", "Table")),
            (OutputFormat::Json, "JSON"),
        ] {
            if ui.selectable_label(self.view_mode == fmt, label).clicked() {
                self.view_mode = fmt;
            }
        }
    }
    fn bus(&self) -> &Bus {
        &self.bus
    }
    fn wiring(&self) -> Wiring {
        (Vec::new(), Vec::new())
    }
    fn status_info(&self) -> String {
        format!("{} | {}", self.page.label(), self.last_message)
    }
    fn smoke_tool(&self) -> &'static str {
        "win_status"
    }
    fn preferences_view(&self) -> Option<usize> {
        Some(Page::Settings.index())
    }
    fn help_md(&self) -> Option<&'static str> {
        Some(include_str!("../../../HELP.md"))
    }
    fn docs(&self) -> Vec<Doc> {
        vec![
            Doc::embedded(
                "HELP",
                PathBuf::from("HELP.md"),
                include_str!("../../../HELP.md"),
            ),
            Doc::embedded(
                "Tools",
                PathBuf::from("docs/TOOLS.md"),
                include_str!("../../../docs/TOOLS.md"),
            ),
            Doc::embedded(
                "Safety",
                PathBuf::from("docs/SAFETY.md"),
                include_str!("../../../docs/SAFETY.md"),
            ),
            Doc::embedded(
                "PRD",
                PathBuf::from("docs/PRD.md"),
                include_str!("../../../docs/PRD.md"),
            ),
            Doc::embedded(
                "UI Parity",
                PathBuf::from("docs/UI_PARITY.md"),
                include_str!("../../../docs/UI_PARITY.md"),
            ),
            Doc::embedded(
                "Parity",
                PathBuf::from("docs/PARITY.md"),
                include_str!("../../../docs/PARITY.md"),
            ),
            Doc::embedded(
                "Tiered Plan",
                PathBuf::from("docs/TIERED_PLAN.md"),
                include_str!("../../../docs/TIERED_PLAN.md"),
            ),
        ]
    }
    fn info(&self) -> AppInfo {
        AppInfo {
            name: "WinCraft".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "Windows host, RAM Weeder, Restart Manager lock inspector, FileOps and NSSM-safe SysAdmin studio.".into(),
            license: "MIT OR Apache-2.0".into(),
            repository: "https://github.com/sandraschi/wincraft".into(),
            safety: "Safe Rust: zero unsafe code in the app crate".into(),
            ..AppInfo::default()
        }
    }
    fn menus(&self, f: &Frame) -> AppMenus {
        let cmd = egui::Modifiers::COMMAND;
        let file_new = vec![
            Item::action(
                f.t("MFT-Laufwerk scannen...", "Scan MFT Drive..."),
                "file_scan_mft",
            )
            .key(cmd, egui::Key::M),
            Item::action(
                f.t("Sicherungsordner öffnen", "Open Backups Folder"),
                "file_open_backups",
            ),
            Item::action(
                f.t("Als Admin neu starten (UAC)", "Relaunch as Admin (UAC)"),
                "file_relaunch_admin",
            ),
        ];
        let export = vec![
            Item::action(
                f.t("Ansicht als CSV exportieren...", "Export View as CSV..."),
                "file_export_csv",
            )
            .key(cmd, egui::Key::E),
            Item::action(
                f.t(
                    "Ansicht als Markdown exportieren...",
                    "Export View as Markdown...",
                ),
                "file_export_md",
            ),
            Item::action(
                f.t("Ansicht als Text exportieren...", "Export View as Text..."),
                "file_export_txt",
            ),
            Item::action(
                f.t("Ansicht als JSON exportieren...", "Export View as JSON..."),
                "file_export_json",
            ),
        ];
        let ro = if self.opts.read_only {
            f.t("Nur-Lesen-Schutz: EIN", "Read-Only Guard: ON")
        } else {
            f.t("Nur-Lesen-Schutz: AUS", "Read-Only Guard: OFF")
        };
        let arm = if self.arm_confirm {
            f.t("Bestätigungsschranke: SCHARF", "Confirm Gate: ARMED")
        } else {
            f.t("Bestätigungsschranke: SICHER", "Confirm Gate: SAFE")
        };
        let safety = vec![
            Item::action(ro, "edit_toggle_readonly"),
            Item::action(arm, "edit_toggle_confirm"),
            Item::action(f.t("Filter leeren", "Clear Filters"), "edit_clear_filter"),
        ];
        let commands = vec![
            Item::action(
                f.t(
                    "Telemetrie & Metriken aktualisieren",
                    "Refresh Telemetry & Metrics",
                ),
                "cmd_refresh_telemetry",
            ),
            Item::action(
                f.t("Laufende Prozesse scannen", "Scan Running Processes"),
                "cmd_scan_procs",
            ),
            Item::action(
                f.t("Lauschende Ports scannen", "Scan Active Listening Ports"),
                "cmd_scan_ports",
            ),
            Item::action(
                f.t("RAM-Arbeitssätze scannen", "Scan RAM Working Sets"),
                "cmd_scan_weeder",
            ),
            Item::action(
                f.t("CPU-Thermik & Audit ausführen", "Run CPU Thermals & Audit"),
                "cmd_run_cpu_audit",
            ),
            Item::action(
                f.t(
                    "Restart-Manager-Doctor prüfen",
                    "Verify Restart Manager Doctor",
                ),
                "cmd_run_doctor",
            ),
            Item::action(
                f.t("MFT-Datensätze scannen", "Scan Drive MFT Records"),
                "cmd_scan_mft",
            ),
            Item::action(
                f.t("Ordner umbenennen", "Open Folder Rename"),
                "cmd_open_rename",
            ),
            Item::action(
                f.t("Ordner synchronisieren", "Open Folder Sync"),
                "cmd_open_sync",
            ),
            Item::action(
                f.t("Treemap im Browser öffnen", "Open Treemap in Browser"),
                "cmd_treemap_browser",
            ),
        ];
        let window = vec![
            Item::action(
                f.t("Host-KPI-Leiste umschalten", "Toggle Host KPI Ribbon"),
                "win_toggle_kpi",
            ),
            Item::action(
                f.t("Panel-Layout zurücksetzen", "Reset Panel Layout"),
                "win_reset_layout",
            ),
        ];
        let help = vec![
            Item::action(
                f.t("PDF-Broschüre öffnen", "Open PDF Brochure"),
                "file_pdf_brochure",
            ),
            Item::action(
                f.t("EPUB-Broschüre öffnen", "Open EPUB Brochure"),
                "file_epub_brochure",
            ),
            Item::action(
                f.t("HTML5-Broschüre öffnen", "Open HTML5 Brochure"),
                "file_html_brochure",
            ),
        ];
        AppMenus {
            file_new,
            export,
            middle: vec![
                Menu::new(f.t("Befehle", "Commands"), commands),
                Menu::new(f.t("Sicherheit", "Safety"), safety),
            ],
            window,
            help,
            ..AppMenus::default()
        }
    }
    fn menu_action(&mut self, id: &str, _f: &mut Frame) {
        let _ = WinCraftApp::menu_action(self, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_dispatch_matches_core_dispatch_and_defaults_to_cards() {
        let mut app = WinCraftApp::default();
        assert_eq!(app.view_mode, OutputFormat::Cards);
        let core_tools = dispatch(&Command::Tools, &ExecOptions::default());
        let app_tools = app.exec(&Command::Tools);
        assert!(core_tools.is_ok());
        assert!(app_tools.is_ok());
        assert_eq!(core_tools.ok(), app_tools.ok());
    }

    #[test]
    fn suite_shell_surface_is_complete() {
        let app = WinCraftApp::default();
        assert_eq!(app.name(), "WinCraft");
        assert_eq!(app.id(), "wincraft");
        assert_eq!(app.smoke_tool(), "win_status");
        assert!(app.help_md().is_some());
        assert!(app.docs().len() >= 3);
        assert!(app.tools().len() >= 30);
        assert!(app.chat());
        let idle = Frame::idle();
        let nav = app.nav(&idle);
        assert_eq!(nav.len(), Page::all().len());
        assert!(nav.iter().any(|e| e.group.as_deref() == Some("Overview")));
        assert!(nav.iter().any(|e| e.group.as_deref() == Some("Host")));
        assert!(nav.iter().any(|e| e.group.as_deref() == Some("Files")));
        assert!(nav.iter().any(|e| e.group.as_deref() == Some("System")));
        assert!(nav
            .iter()
            .any(|e| e.group.as_deref() == Some("Workstation")));
        let menus = app.menus(&idle);
        assert!(menus.middle.iter().any(|m| m.title == "Commands"));
        assert!(menus.export.len() >= 4);
        assert!(menus
            .file_new
            .iter()
            .any(|i| i.label == "Relaunch as Admin (UAC)"));
    }

    #[test]
    fn suite_call_routes_through_core_dispatch() {
        let mut app = WinCraftApp::default();
        let via_tool = app.call("win_tools", &json!({}));
        let direct = dispatch(&Command::Tools, &ExecOptions::default());
        assert!(via_tool.is_ok());
        assert_eq!(via_tool.ok(), direct.ok());
    }

    /// Headless layout regression test for the Cards grid (no GPU needed:
    /// `run_pass` only produces shapes). Fails if a card's field label and
    /// value wrap onto separate lines (the "vertical sliver" bug) instead of
    /// sharing one row.
    #[test]
    fn cards_grid_field_label_and_value_share_a_line() {
        let payload = json!({
            "volumes": [
                {"mount": "C:\\", "used_percent": "94.7", "free_gb": "98.07", "total_gb": "1862.2"},
                {"mount": "D:\\", "used_percent": "93.4", "free_gb": "122.75", "total_gb": "1862.91"}
            ]
        });
        let mut app = WinCraftApp {
            view_mode: OutputFormat::Cards,
            ..Default::default()
        };

        let ctx = egui::Context::default();
        let make_raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            ..Default::default()
        };
        // Passes 1-2 warm fonts/layout; the final pass is inspected.
        for _ in 0..2 {
            let output = ctx.run_pass(make_raw(), |ctx| {
                egui::Area::new(egui::Id::unique("cards_layout_test"))
                    .fixed_pos(egui::Pos2::ZERO)
                    .show(ctx, |ui| {
                        ui.set_width(1920.0);
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            app.render_dataset_controls_and_body(ui, "disks", &payload);
                        });
                    });
            });
            std::mem::forget(output.textures_delta);
        }
        // Re-run once more to collect positions for the assertions below.
        let output = ctx.run_pass(make_raw(), |ctx| {
            egui::Area::new(egui::Id::unique("cards_layout_test"))
                .fixed_pos(egui::Pos2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(1920.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        app.render_dataset_controls_and_body(ui, "disks", &payload);
                    });
                });
        });
        std::mem::forget(output.textures_delta);

        let mut mount_pos: Option<(f32, f32)> = None;
        let mut values: Vec<(f32, f32)> = Vec::new();
        let mut all: Vec<String> = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(ts) = &clipped.shape {
                let text = ts.galley.text();
                all.push(format!(
                    "y={:6.1} x={:6.1} w={:6.1} h={:5.1} {text:?}",
                    ts.pos.y,
                    ts.pos.x,
                    ts.galley.size().x,
                    ts.galley.size().y
                ));
                if text == "Mount:" && mount_pos.is_none() {
                    mount_pos = Some((ts.pos.x, ts.pos.y));
                } else if text == "C:\\" {
                    values.push((ts.pos.x, ts.pos.y));
                }
            }
        }
        all.sort();
        assert!(
            mount_pos.is_some() && !values.is_empty(),
            "expected the 'Mount:' label and a 'C:\\' value to be laid out"
        );
        let (mx, my) = mount_pos.unwrap_or((0.0, 0.0));
        // The field value must sit on the same line, just right of its label.
        // (Matching by y alone is ambiguous: the card title is also "C:\\".)
        let shares_line = values
            .iter()
            .any(|(x, y)| (y - my).abs() < 4.0 && *x - mx > 10.0 && *x - mx < 400.0);
        assert!(
            shares_line,
            "card field label at ({mx:.1}, {my:.1}) has no value sharing its line; layout:\n{}",
            all.join("\n")
        );
    }

    /// Throwaway bisection harness (not part of the suite): minimal
    /// group-in-grid card that dumps text geometry so the wrap collapse
    /// can be bisected without touching prod code paths.
    #[test]
    fn cards_minimal_repro_probes() {
        let ctx = egui::Context::default();
        let make_raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            ..Default::default()
        };
        for _ in 0..3 {
            let output = ctx.run_pass(make_raw(), |ctx| {
                egui::Area::new(egui::Id::unique("cards_min_repro"))
                    .fixed_pos(egui::Pos2::ZERO)
                    .show(ctx, |ui| {
                        ui.set_width(1920.0);
                        ui.horizontal(|ui| {
                            eprintln!("H-ROW avail0={:.1}", ui.available_width());
                            ui.label("AAA");
                            eprintln!("H-ROW avail1={:.1}", ui.available_width());
                            ui.label("BBB");
                            eprintln!("H-ROW avail2={:.1}", ui.available_width());
                        });
                        ui.horizontal_wrapped(|ui| {
                            eprintln!("W-ROW avail0={:.1}", ui.available_width());
                            ui.label("AAA");
                            eprintln!("W-ROW avail1={:.1}", ui.available_width());
                            ui.label("BBB");
                            eprintln!("W-ROW avail2={:.1}", ui.available_width());
                        });
                        egui::Grid::new("repro_grid").num_columns(2).show(ui, |ui| {
                            for _ in 0..2 {
                                ui.group(|ui| {
                                    ui.set_min_width(620.0);
                                    ui.set_max_width(620.0);
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("Mount:");
                                            ui.monospace("C:\\");
                                        });
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("L2A");
                                            ui.label("L2B");
                                        });
                                        ui.horizontal_wrapped(|ui| {
                                            let _ = ui.small_button("BTN");
                                            ui.label("after-btn");
                                        });
                                    });
                                });
                                ui.end_row();
                            }
                        });
                    });
            });
            std::mem::forget(output.textures_delta);
            let mut dump: Vec<String> = Vec::new();
            for clipped in &output.shapes {
                if let egui::Shape::Text(ts) = &clipped.shape {
                    dump.push(format!(
                        "y={:6.1} x={:6.1} w={:6.1} {:?}",
                        ts.pos.y,
                        ts.pos.x,
                        ts.galley.size().x,
                        ts.galley.text()
                    ));
                }
            }
            dump.sort();
            for line in &dump {
                eprintln!("MINI {line}");
            }
        }
    }

    #[test]
    fn menu_catalog_contains_standard_entries_and_pages() {
        assert!(MENU_CATALOG.len() >= 30);
        let ids: Vec<&str> = MENU_CATALOG.iter().map(|(id, _, _)| *id).collect();
        assert!(ids.contains(&"file_scan_mft"));
        assert!(ids.contains(&"file_export_csv"));
        assert!(ids.contains(&"file_relaunch_admin"));
        assert!(ids.contains(&"file_quit"));
        assert!(ids.contains(&"edit_filter"));
        assert!(ids.contains(&"edit_toggle_readonly"));
        assert!(ids.contains(&"edit_toggle_confirm"));
        assert!(ids.contains(&"view_mode_cards"));
        assert!(ids.contains(&"view_mode_table"));
        assert!(ids.contains(&"view_mode_json"));
        assert!(ids.contains(&"cmd_refresh_telemetry"));
        assert!(ids.contains(&"help_palette"));
        assert!(ids.contains(&"help_shortcuts"));
        assert!(ids.contains(&"help_about"));
        assert_eq!(Page::all().len(), 18);
        assert!(Page::all().contains(&Page::Dashboard));
        assert!(Page::all().contains(&Page::HostDisks));
        assert!(Page::all().contains(&Page::Processes));
        assert!(Page::all().contains(&Page::Ports));
        assert!(Page::all().contains(&Page::Settings));
        assert!(Page::all().contains(&Page::ShellConsole));
        assert!(Page::all().contains(&Page::Commander));
        assert!(Page::all().contains(&Page::Rename));
        assert!(Page::all().contains(&Page::Sync));
        assert!(Page::all().contains(&Page::EditorViewer));
        assert_eq!(Page::from_index(Page::Dashboard.index()), Page::Dashboard);
        assert_eq!(Page::from_index(Page::HostDisks.index()), Page::HostDisks);
        assert_eq!(Page::from_index(Page::Commander.index()), Page::Commander);
        assert_eq!(Page::from_index(Page::Rename.index()), Page::Rename);
        assert_eq!(Page::from_index(Page::Sync.index()), Page::Sync);
        assert_eq!(
            Page::from_index(Page::EditorViewer.index()),
            Page::EditorViewer
        );
        let app = WinCraftApp::default();
        assert_eq!(
            app.tools().len(),
            wincraft_core::tools_catalog().len(),
            "app tools() mirrors the core catalog"
        );
    }

    #[test]
    fn every_mcp_tool_has_a_window_entry() {
        let app = WinCraftApp::default();
        let res = craft_biz_ui::coverage::check(&app.tools(), COVERAGE);
        assert!(
            res.is_ok(),
            "every MCP tool maps to a place in the window: {res:?}"
        );
    }

    #[test]
    fn settings_page_is_the_preferences_target() {
        let app = WinCraftApp::default();
        assert_eq!(app.preferences_view(), Some(Page::Settings.index()));
        assert_eq!(Page::from_index(Page::Settings.index()), Page::Settings);
    }

    #[test]
    fn menu_actions_update_app_state() {
        let mut app = WinCraftApp::default();

        assert_eq!(app.view_mode, OutputFormat::Cards);
        assert!(app.menu_action("view_mode_table").is_ok());
        assert_eq!(app.view_mode, OutputFormat::List);
        assert!(app.menu_action("view_mode_json").is_ok());
        assert_eq!(app.view_mode, OutputFormat::Json);
        assert!(app.menu_action("view_mode_cards").is_ok());
        assert_eq!(app.view_mode, OutputFormat::Cards);

        assert!(!app.opts.read_only);
        assert!(app.menu_action("edit_toggle_readonly").is_ok());
        assert!(app.opts.read_only);

        assert!(!app.arm_confirm);
        assert!(app.menu_action("edit_toggle_confirm").is_ok());
        assert!(app.arm_confirm);

        assert_eq!(app.page, Page::Dashboard);
        assert!(app.menu_action("view_page_10").is_ok());
        assert_eq!(app.page, Page::DiskTreemap);
        assert_eq!(app.goto, Some(Page::DiskTreemap.index()));

        // Help dialogs are the shell's now; unknown ids stay explicit errors.
        assert!(app.menu_action("help_palette").is_err());
    }

    #[test]
    fn ascii_hygiene_zero_em_dashes_in_source() {
        let src = include_str!("lib.rs");
        assert!(
            !src.contains('\u{2014}'),
            "lib.rs must not contain em dashes (U+2014)"
        );
        let bin = include_str!("main.rs");
        assert!(
            !bin.contains('\u{2014}'),
            "main.rs must not contain em dashes (U+2014)"
        );
    }
}
