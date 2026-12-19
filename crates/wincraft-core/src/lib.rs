#![recursion_limit = "1024"]
//! `wincraft-core`: L1 core for WinCraft.
//! Subsumes Windows host operations, RAM Weeder, Restart Manager file-lock inspection,
//! high-speed FileOps, NSSM-safe service control, and auto-backed-up Registry operations
//! behind a single deterministic `dispatch` bus.

pub mod cpu_audit;
pub mod dirapi;
pub mod export;
pub mod farops;
pub mod fileapi;
pub mod filemeta;
pub mod fileops;
pub mod hash;
pub mod jsonops;
pub mod links;
pub mod locks;
pub mod mcp_tools;
pub mod proc_ports;
pub mod searchapi;
pub mod shell;
pub mod syncops;
pub mod sysadmin;
pub mod winadmin;
pub mod wiztree;

pub use export::{
    export_to_file, filter_sort_paginate, payload_to_tabular, render_payload, render_tabular,
    OutputFormat, TabularData,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinError {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for WinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for WinError {}

impl WinError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExecOptions {
    pub read_only: bool,
    pub root: Option<PathBuf>,
    pub backup_dir: PathBuf,
    pub ports_doc: Option<PathBuf>,
}

impl Default for ExecOptions {
    fn default() -> Self {
        let backup_dir = std::env::var("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("wincraft").join("backups"))
            .unwrap_or_else(|_| std::env::temp_dir().join("wincraft_backups"));
        // Optional port registry document; set WINCRAFT_PORTS_DOC to enable it.
        let ports_doc = std::env::var_os("WINCRAFT_PORTS_DOC")
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        Self {
            read_only: std::env::var("WINCRAFT_READ_ONLY")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            root: None,
            backup_dir,
            ports_doc,
        }
    }
}

impl ExecOptions {
    pub fn check_path_allowed(&self, target: &Path) -> Result<PathBuf, WinError> {
        let Some(ref root) = self.root else {
            return Ok(target.to_path_buf());
        };
        let canon_root = root.canonicalize().map_err(|e| {
            WinError::new(
                "ROOT_ERROR",
                format!("Invalid --root {}: {e}", root.display()),
            )
        })?;
        let candidate = if target.exists() {
            target.canonicalize().map_err(|e| {
                WinError::new(
                    "PATH_ERROR",
                    format!("Cannot resolve {}: {e}", target.display()),
                )
            })?
        } else if let Some(parent) = target.parent() {
            let cp = parent.canonicalize().map_err(|e| {
                WinError::new(
                    "PATH_ERROR",
                    format!("Cannot resolve parent {}: {e}", parent.display()),
                )
            })?;
            cp.join(target.file_name().unwrap_or_default())
        } else {
            target.to_path_buf()
        };
        if !candidate.starts_with(&canon_root) {
            return Err(WinError::new(
                "PATH_CONFINEMENT",
                format!(
                    "Path '{}' is outside confined root '{}'",
                    candidate.display(),
                    canon_root.display()
                ),
            ));
        }
        Ok(candidate)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum Command {
    Status,
    Doctor,
    Tools,
    DiskList,
    EnvAudit,
    ProcList {
        filter: Option<String>,
        limit: usize,
    },
    PortMap {
        port: Option<u16>,
        listening_only: bool,
    },
    WeederScan,
    WeederReap {
        pid: u32,
        confirm: bool,
    },
    LockInspect {
        path: PathBuf,
    },
    FsList {
        path: PathBuf,
        recursive: bool,
        depth: usize,
    },
    FsDu {
        path: PathBuf,
        skip_build_dirs: bool,
    },
    FsLarge {
        path: PathBuf,
        min_size_bytes: u64,
        limit: usize,
        skip_build_dirs: bool,
    },
    FsDups {
        path: PathBuf,
        skip_build_dirs: bool,
    },
    FsHash {
        path: PathBuf,
    },
    FsGrep {
        path: PathBuf,
        query: String,
        ext: Option<String>,
        max_matches: usize,
        #[serde(default)]
        regex: bool,
    },
    FsBackupWrite {
        path: PathBuf,
        content: String,
        confirm: bool,
    },
    FsUndoBackup {
        path: PathBuf,
        confirm: bool,
    },
    FsArchiveInspect {
        path: PathBuf,
    },
    FsArchiveCreate {
        source: PathBuf,
        dest_zip: PathBuf,
        confirm: bool,
    },
    SvcList {
        filter: Option<String>,
        state: Option<String>,
        limit: usize,
    },
    SvcControl {
        name: String,
        action: String,
        confirm: bool,
    },
    StartupList,
    TaskList {
        filter: Option<String>,
        limit: usize,
    },
    RegRead {
        key: String,
        value: Option<String>,
    },
    RegWrite {
        key: String,
        value: String,
        reg_type: String,
        data: String,
        confirm: bool,
    },
    EventTail {
        channel: String,
        count: usize,
    },
    CpuAudit {
        filter: Option<String>,
        min_cpu_seconds: Option<f64>,
        min_cpu_percent: Option<f64>,
    },
    ThermalStatus,
    MftSearch {
        pattern: String,
        path: Option<String>,
        search_all: bool,
        limit: Option<usize>,
    },
    DiskUsageMft {
        path: String,
        top_n: Option<usize>,
    },
    TreemapHtml {
        path: String,
        out_file: Option<String>,
    },
    ShellPowershell {
        command: String,
        working_directory: Option<PathBuf>,
        timeout_seconds: u64,
        max_output_size: usize,
        stdin_data: Option<String>,
        confirm: bool,
    },
    ShellCmd {
        command: String,
        working_directory: Option<PathBuf>,
        timeout_seconds: u64,
        max_output_size: usize,
        stdin_data: Option<String>,
        confirm: bool,
    },
    FsGetAttributes {
        path: PathBuf,
    },
    FsSetAttributes {
        path: PathBuf,
        attributes: BTreeMap<String, bool>,
        confirm: bool,
    },
    FsGetDates {
        path: PathBuf,
    },
    FsSetDates {
        path: PathBuf,
        created: Option<String>,
        modified: Option<String>,
        accessed: Option<String>,
        confirm: bool,
    },
    FsFile {
        args: fileapi::FileOpArgs,
    },
    FsDir {
        args: dirapi::DirOpArgs,
    },
    FsSearch {
        args: searchapi::SearchOpArgs,
    },
    FsLink {
        args: links::LinkOpArgs,
    },
    FsMultiRename {
        args: farops::RenameArgs,
    },
    FsSplit {
        args: farops::SplitArgs,
    },
    FsHex {
        args: farops::HexArgs,
    },
    FsCompareTrees {
        args: farops::CompareTreesArgs,
    },
    FsSync {
        args: syncops::SyncArgs,
    },
    FsArchiveExtract {
        archive: PathBuf,
        destination: PathBuf,
        overwrite: bool,
        confirm: bool,
    },
    FsArchiveList {
        archive: PathBuf,
    },
    FsArchiveExtractEntries {
        archive: PathBuf,
        destination: PathBuf,
        entries: Vec<String>,
        overwrite: bool,
        confirm: bool,
    },
    FsCompress {
        operation: String,
        format: String,
        source: PathBuf,
        destination: PathBuf,
        overwrite: bool,
        confirm: bool,
    },
    FsHashAlgo {
        path: PathBuf,
        algorithm: String,
    },
    WinJson {
        args: jsonops::JsonOpArgs,
    },
    WinAdmin {
        area: String,
        args: Box<winadmin::WinAdminArgs>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub domain: &'static str,
    pub read_only: bool,
    pub confirm_gated: bool,
    pub description: &'static str,
}

pub fn tools_catalog() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "win_status",
            domain: "system",
            read_only: true,
            confirm_gated: false,
            description: "Host summary: version, read-only state, disk volumes, process count, and PATH health.",
        },
        ToolSpec {
            name: "win_doctor",
            domain: "system",
            read_only: true,
            confirm_gated: false,
            description: "Verify native Restart Manager FFI, Windows admin binaries (sc, reg, wevtutil, robocopy), and Sysinternals cache.",
        },
        ToolSpec {
            name: "win_disk_list",
            domain: "system",
            read_only: true,
            confirm_gated: false,
            description: "List logical disk volumes (A:..Z:) with free/used/total GB via Win32 GetDiskFreeSpaceExW.",
        },
        ToolSpec {
            name: "win_env_audit",
            domain: "system",
            read_only: true,
            confirm_gated: false,
            description: "Audit PATH environment variable for dead/missing directories and duplicate entries.",
        },
        ToolSpec {
            name: "win_proc_list",
            domain: "processes",
            read_only: true,
            confirm_gated: false,
            description: "List running Windows processes sorted by memory usage with protected-process classification.",
        },
        ToolSpec {
            name: "win_port_map",
            domain: "processes",
            read_only: true,
            confirm_gated: false,
            description: "Map active TCP/UDP ports to owning PIDs and correlate with fleet WEBAPP_PORTS.md assignments.",
        },
        ToolSpec {
            name: "win_weeder_scan",
            domain: "weeder",
            read_only: true,
            confirm_gated: false,
            description: "Scan for orphaned cargo test binaries, stale headless engines, and runaway workers holding RAM.",
        },
        ToolSpec {
            name: "win_weeder_reap",
            domain: "weeder",
            read_only: false,
            confirm_gated: true,
            description: "Terminate a non-protected process by PID (requires confirm=true; refuses protected system processes).",
        },
        ToolSpec {
            name: "win_lock_inspect",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Who locks this file or directory? Queries Windows Restart Manager (rstrtmgr.dll) for locking PIDs.",
        },
        ToolSpec {
            name: "win_fs_list",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "List directory contents with depth control, sizes, and modified timestamps.",
        },
        ToolSpec {
            name: "win_fs_du",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Fast recursive directory disk usage breakdown + top file extensions.",
        },
        ToolSpec {
            name: "win_fs_large",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Find largest files exceeding a byte threshold (optionally skipping build dirs).",
        },
        ToolSpec {
            name: "win_fs_dups",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "3-stage streaming duplicate file detector (size -> 4KB SHA-256 prefix -> full 64KB streaming SHA-256).",
        },
        ToolSpec {
            name: "win_fs_hash",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Compute streaming FIPS 180-4 SHA-256 digest and byte size of a file.",
        },
        ToolSpec {
            name: "win_fs_grep",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Search text files for a substring (or regex when regex=true) while skipping binary files and build directories.",
        },
        ToolSpec {
            name: "win_fs_backup_write",
            domain: "fileops",
            read_only: false,
            confirm_gated: true,
            description: "Write a file safely with mandatory timestamped .bak backup creation if the file exists (confirm=true).",
        },
        ToolSpec {
            name: "win_fs_undo_backup",
            domain: "fileops",
            read_only: false,
            confirm_gated: true,
            description: "Restore the most recent .bak backup for a file (confirm=true).",
        },
        ToolSpec {
            name: "win_fs_archive_inspect",
            domain: "fileops",
            read_only: true,
            confirm_gated: false,
            description: "Inspect entries and compression ratios inside a .zip archive.",
        },
        ToolSpec {
            name: "win_fs_archive_create",
            domain: "fileops",
            read_only: false,
            confirm_gated: true,
            description: "Create a deflated .zip archive from a file or directory (confirm=true).",
        },
        ToolSpec {
            name: "win_svc_list",
            domain: "sysadmin",
            read_only: true,
            confirm_gated: false,
            description: "List Windows services with state and PID.",
        },
        ToolSpec {
            name: "win_svc_control",
            domain: "sysadmin",
            read_only: false,
            confirm_gated: true,
            description: "Start, stop, or restart a Windows service via sc.exe with NSSM-safe detection (confirm=true).",
        },
        ToolSpec {
            name: "win_startup_list",
            domain: "sysadmin",
            read_only: true,
            confirm_gated: false,
            description: "List Windows startup autorun entries across HKCU/HKLM Run keys and Startup folders.",
        },
        ToolSpec {
            name: "win_task_list",
            domain: "sysadmin",
            read_only: true,
            confirm_gated: false,
            description: "List Windows Scheduled Tasks via schtasks.",
        },
        ToolSpec {
            name: "win_reg_read",
            domain: "sysadmin",
            read_only: true,
            confirm_gated: false,
            description: "Read values and subkeys from a Windows Registry key.",
        },
        ToolSpec {
            name: "win_reg_write",
            domain: "sysadmin",
            read_only: false,
            confirm_gated: true,
            description: "Write an HKCU Registry value after exporting a timestamped .reg backup (confirm=true).",
        },
        ToolSpec {
            name: "win_event_tail",
            domain: "sysadmin",
            read_only: true,
            confirm_gated: false,
            description: "Query recent critical/error/warning events from a Windows Event Log channel.",
        },
        ToolSpec {
            name: "win_cpu_audit",
            domain: "diagnostics",
            read_only: true,
            confirm_gated: false,
            description: "Audit running processes for unauthorized CPU hogs, suspicious volatile paths, and known crypto miner signatures.",
        },
        ToolSpec {
            name: "win_thermal_status",
            domain: "diagnostics",
            read_only: true,
            confirm_gated: false,
            description: "Query host CPU load percentage, core topology, clock speeds, and thermal throttle heuristics.",
        },
        ToolSpec {
            name: "win_mft_search",
            domain: "storage",
            read_only: true,
            confirm_gated: false,
            description: "Sub-second NTFS Master File Table (MFT) wildcard file search across single or all fixed drives.",
        },
        ToolSpec {
            name: "win_disk_usage",
            domain: "storage",
            read_only: true,
            confirm_gated: false,
            description: "Fast MFT-based disk space consumption summary, top largest files, and extension breakdown.",
        },
        ToolSpec {
            name: "win_treemap",
            domain: "storage",
            read_only: true,
            confirm_gated: false,
            description: "Generate self-contained interactive D3.js hierarchical cushion treemap HTML.",
        },
        ToolSpec {
            name: "win_shell_powershell",
            domain: "shell",
            read_only: false,
            confirm_gated: true,
            description: "Run a PowerShell command (working directory, timeout 1-300 s, stdin, truncated stdout/stderr, exit code). Requires confirm=true.",
        },
        ToolSpec {
            name: "win_shell_cmd",
            domain: "shell",
            read_only: false,
            confirm_gated: true,
            description: "Run a cmd.exe command (working directory, timeout 1-300 s, stdin, truncated stdout/stderr, exit code). Requires confirm=true.",
        },
        ToolSpec {
            name: "win_fs_get_attributes",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "Read NTFS attributes (readonly, hidden, system, archive, temporary, offline, encrypted) plus type and size of a file or directory.",
        },
        ToolSpec {
            name: "win_fs_set_attributes",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Set named NTFS attributes (true sets, false clears; unnamed attributes are preserved). Requires confirm=true.",
        },
        ToolSpec {
            name: "win_fs_get_dates",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "Read created, modified and accessed timestamps (RFC 3339 UTC) of a file or directory.",
        },
        ToolSpec {
            name: "win_fs_set_dates",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Set created, modified and/or accessed timestamps (RFC 3339 or 'YYYY-MM-DD HH:MM:SS' local). Requires confirm=true.",
        },
        ToolSpec {
            name: "win_fs_file",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Portmanteau file_ops: read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit, lock_status. Atomic LF-normalised writes with .bak; mutating operations require confirm=true.",
        },
        ToolSpec {
            name: "win_fs_dir",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Portmanteau dir_ops: list_directory, create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory. Mutating operations require confirm=true.",
        },
        ToolSpec {
            name: "win_fs_search",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "Portmanteau search_ops: count_pattern, grep_regex, search_files (filename glob), compare_files (unified diff), extract_log_lines, find_todos, find_symbols, validate_json, validate_config, run_linter, analyze_project.",
        },
        ToolSpec {
            name: "win_fs_link",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "FAR-derived link operations: create_link (hard, symlink or NTFS junction), read_link, delete_link (removes the link only), link_info (kind, nlink, link_target), find_hardlinked (files grouped by volume serial + file index). Mutating operations require confirm=true.",
        },
        ToolSpec {
            name: "win_fs_multi_rename",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "FAR/BRU multi-rename: find/replace (regex, {n}/{date}/{time}/{parent}), prefix/suffix, case, folders, dry_run preview (default true), undo sidecar. Applying (dry_run=false) requires confirm=true; swaps use staging; conflicts refuse the batch.",
        },
        ToolSpec {
            name: "win_fs_split",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Split a file into numbered parts (<name>.part001...) or combine parts back into one file. Requires confirm=true; overwrite=true allows replacing existing parts/destination.",
        },
        ToolSpec {
            name: "win_fs_hex",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "Hex + ASCII dump of up to 4096 bytes at an offset (FAR hex viewer backend).",
        },
        ToolSpec {
            name: "win_fs_compare_trees",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "Compare two directory trees by size, mtime or SHA-256: only_in_left/right orphans, different (newer_left/newer_right), identical; include/exclude globs and mtime slack.",
        },
        ToolSpec {
            name: "win_fs_sync",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Sync two folders: update (copy left->right, keep right extras), mirror (make right match left, deletions listed first), or two_way (copy newer both ways, skip same-time conflicts). dry_run defaults true; applying requires confirm=true and writes a .bak before overwrite/delete.",
        },
        ToolSpec {
            name: "win_fs_archive_extract",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Extract an archive: ZIP natively (path-traversal guarded, overwrite flag), RAR/7z/tar through 7z.exe when installed else Windows tar.exe (bsdtar). Requires confirm=true.",
        },
        ToolSpec {
            name: "win_fs_archive_list",
            domain: "files",
            read_only: true,
            confirm_gated: false,
            description: "List archive entries: ZIP natively (names, sizes, compression); RAR/7z/tar via 7z.exe -slt when installed else tar.exe -tf (names only).",
        },
        ToolSpec {
            name: "win_fs_compress",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "Compress or decompress a path: zip (native create/extract) or tar/gztar (Windows tar.exe). overwrite required to replace an existing destination. Requires confirm=true.",
        },
        ToolSpec {
            name: "win_json",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "JSON utilities: read (summary + value if small), validate, format, write, patch (RFC 7386 merge patch), extract_from_text. write/patch are confirm-gated and use atomic .bak writes.",
        },
        ToolSpec {
            name: "win_sys_query",
            domain: "system",
            read_only: true,
            confirm_gated: false,
            description: "Host queries: info (OS/CPU/RAM/uptime), memory, network adapters, performance counters snapshot, health checks, test_port (TCP connect + latency), wmi_query (WQL via CIM).",
        },
        ToolSpec {
            name: "win_proc_mgmt",
            domain: "processes",
            read_only: false,
            confirm_gated: true,
            description: "Process management: info (PID details: command line, exe, parent), resources (top processes by CPU/memory), kill (confirm-gated, protected allowlist via the RAM Weeder guard).",
        },
        ToolSpec {
            name: "win_env_vars",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Environment variables: list, get, set, delete for user or machine scope. set/delete require confirm=true.",
        },
        ToolSpec {
            name: "win_firewall",
            domain: "network",
            read_only: false,
            confirm_gated: true,
            description: "Windows Firewall rules (list with filter, add, delete) and network diagnostics (ipconfig, route, DNS servers). add/delete require confirm=true.",
        },
        ToolSpec {
            name: "win_acl",
            domain: "files",
            read_only: false,
            confirm_gated: true,
            description: "NTFS permissions via icacls: get, grant, revoke, inheritance (enable/disable/remove). Mutating ops require confirm=true.",
        },
        ToolSpec {
            name: "win_task_admin",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Scheduled task management via schtasks: create (ONCE/DAILY/WEEKLY/MONTHLY/HOURLY/ONLOGON/ONSTART/ONIDLE), delete, run. Requires confirm=true. Listing stays in win_task_list.",
        },
        ToolSpec {
            name: "win_reg_admin",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Registry administration: list_keys, delete (value or key), export to .reg, import from .reg. Mutating ops require confirm=true.",
        },
        ToolSpec {
            name: "win_event_admin",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Event logs: query (channel, level, provider, limit), list_channels, export .evtx, clear (optional backup path). export/clear require confirm=true.",
        },
        ToolSpec {
            name: "win_apps",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Installed programs: list (uninstall registry keys, filter, limit) and uninstall (runs the registered QuietUninstallString/UninstallString via cmd in the background). Uninstall requires confirm=true.",
        },
        ToolSpec {
            name: "win_accounts",
            domain: "system",
            read_only: false,
            confirm_gated: true,
            description: "Local users and groups via net.exe: list_users, list_groups, group_members, add_user, remove_user, set_password, manage_group (add/remove). Mutating ops require confirm=true.",
        },
    ]
}

pub fn dispatch(cmd: &Command, opts: &ExecOptions) -> Result<Value, WinError> {
    match cmd {
        Command::Status => {
            let disks = sysadmin::disk_list()
                .unwrap_or_else(|_| serde_json::json!({"count": 0, "volumes": []}));
            let env_rep = sysadmin::env_audit().unwrap_or_else(|_| serde_json::json!({}));
            let procs = proc_ports::enumerate_processes().unwrap_or_default();
            let weeder = proc_ports::weeder_scan().unwrap_or_else(|_| serde_json::json!({}));
            Ok(serde_json::json!({
                "status": "ok",
                "craft": "wincraft",
                "version": env!("CARGO_PKG_VERSION"),
                "read_only": opts.read_only,
                "root": opts.root.as_ref().map(|p| p.display().to_string()),
                "backup_dir": opts.backup_dir.display().to_string(),
                "tool_count": tools_catalog().len(),
                "running_processes": procs.len(),
                "weeder_candidates": weeder.get("candidate_count").and_then(|v| v.as_u64()).unwrap_or(0),
                "dead_path_entries": env_rep.get("dead_directory_count").and_then(|v| v.as_u64()).unwrap_or(0),
                "disks": disks.get("volumes").cloned().unwrap_or_else(|| serde_json::json!([])),
            }))
        }
        Command::Doctor => sysadmin::doctor().map_err(|e| WinError::new("DOCTOR_ERROR", e)),
        Command::Tools => Ok(serde_json::json!({
            "count": tools_catalog().len(),
            "tools": tools_catalog(),
        })),
        Command::DiskList => sysadmin::disk_list().map_err(|e| WinError::new("DISK_ERROR", e)),
        Command::EnvAudit => sysadmin::env_audit().map_err(|e| WinError::new("ENV_ERROR", e)),
        Command::ProcList { filter, limit } => proc_ports::proc_list(filter.as_deref(), *limit)
            .map_err(|e| WinError::new("PROC_ERROR", e)),
        Command::PortMap {
            port,
            listening_only,
        } => proc_ports::port_map(*port, *listening_only, opts.ports_doc.as_deref())
            .map_err(|e| WinError::new("PORT_ERROR", e)),
        Command::WeederScan => {
            proc_ports::weeder_scan().map_err(|e| WinError::new("WEEDER_ERROR", e))
        }
        Command::WeederReap { pid, confirm } => {
            proc_ports::weeder_reap(*pid, *confirm, opts.read_only)
                .map_err(|e| WinError::new("WEEDER_REFUSED", e))
        }
        Command::LockInspect { path } => {
            let p = opts.check_path_allowed(path)?;
            let rep = locks::inspect_locks(&p).map_err(|e| WinError::new("LOCK_ERROR", e))?;
            serde_json::to_value(rep).map_err(|e| WinError::new("SERDE_ERROR", e.to_string()))
        }
        Command::FsList {
            path,
            recursive,
            depth,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_list(&p, *recursive, *depth).map_err(|e| WinError::new("FS_ERROR", e))
        }
        Command::FsDu {
            path,
            skip_build_dirs,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_du(&p, *skip_build_dirs).map_err(|e| WinError::new("FS_ERROR", e))
        }
        Command::FsLarge {
            path,
            min_size_bytes,
            limit,
            skip_build_dirs,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_large(&p, *min_size_bytes, *limit, *skip_build_dirs)
                .map_err(|e| WinError::new("FS_ERROR", e))
        }
        Command::FsDups {
            path,
            skip_build_dirs,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_dups(&p, *skip_build_dirs).map_err(|e| WinError::new("FS_ERROR", e))
        }
        Command::FsHash { path } => {
            let p = opts.check_path_allowed(path)?;
            let (sha256, size_bytes) =
                hash::sha256_file(&p).map_err(|e| WinError::new("HASH_ERROR", e.to_string()))?;
            Ok(serde_json::json!({
                "file": p.display().to_string(),
                "algorithm": "sha256",
                "sha256": sha256,
                "size_bytes": size_bytes,
            }))
        }
        Command::FsGrep {
            path,
            query,
            ext,
            max_matches,
            regex,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_grep_ex(&p, query, ext.as_deref(), *max_matches, *regex)
                .map_err(|e| WinError::new("GREP_ERROR", e))
        }
        Command::FsBackupWrite {
            path,
            content,
            confirm,
        } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_backup_write(&p, content, *confirm, opts.read_only)
                .map_err(|e| WinError::new("WRITE_REFUSED", e))
        }
        Command::FsUndoBackup { path, confirm } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_undo_backup(&p, *confirm, opts.read_only)
                .map_err(|e| WinError::new("UNDO_REFUSED", e))
        }
        Command::FsArchiveInspect { path } => {
            let p = opts.check_path_allowed(path)?;
            fileops::fs_archive_inspect(&p).map_err(|e| WinError::new("ARCHIVE_ERROR", e))
        }
        Command::FsArchiveCreate {
            source,
            dest_zip,
            confirm,
        } => {
            let src = opts.check_path_allowed(source)?;
            let dst = opts.check_path_allowed(dest_zip)?;
            fileops::fs_archive_create(&src, &dst, *confirm, opts.read_only)
                .map_err(|e| WinError::new("ARCHIVE_REFUSED", e))
        }
        Command::SvcList {
            filter,
            state,
            limit,
        } => sysadmin::svc_list(filter.as_deref(), state.as_deref(), *limit)
            .map_err(|e| WinError::new("SVC_ERROR", e)),
        Command::SvcControl {
            name,
            action,
            confirm,
        } => sysadmin::svc_control(name, action, *confirm, opts.read_only)
            .map_err(|e| WinError::new("SVC_REFUSED", e)),
        Command::StartupList => {
            sysadmin::startup_list().map_err(|e| WinError::new("STARTUP_ERROR", e))
        }
        Command::TaskList { filter, limit } => sysadmin::task_list(filter.as_deref(), *limit)
            .map_err(|e| WinError::new("TASK_ERROR", e)),
        Command::RegRead { key, value } => {
            sysadmin::reg_read(key, value.as_deref()).map_err(|e| WinError::new("REG_ERROR", e))
        }
        Command::RegWrite {
            key,
            value,
            reg_type,
            data,
            confirm,
        } => sysadmin::reg_write(
            key,
            value,
            reg_type,
            data,
            &opts.backup_dir,
            *confirm,
            opts.read_only,
        )
        .map_err(|e| WinError::new("REG_REFUSED", e)),
        Command::EventTail { channel, count } => {
            sysadmin::event_tail(channel, *count).map_err(|e| WinError::new("EVENT_ERROR", e))
        }
        Command::CpuAudit {
            filter,
            min_cpu_seconds,
            min_cpu_percent,
        } => cpu_audit::cpu_audit(filter.as_deref(), *min_cpu_seconds, *min_cpu_percent, None)
            .map_err(|e| WinError::new("CPU_AUDIT_ERROR", e)),
        Command::ThermalStatus => {
            cpu_audit::thermal_status().map_err(|e| WinError::new("THERMAL_ERROR", e))
        }
        Command::MftSearch {
            pattern,
            path,
            search_all,
            limit,
        } => {
            let max_r = limit.unwrap_or(500);
            let target_path = path.clone().unwrap_or_else(|| "C:\\".to_string());
            let mut target_drives = Vec::new();
            if *search_all || target_path == "*" || target_path.eq_ignore_ascii_case("all") {
                for d in wiztree::list_fixed_drives() {
                    target_drives.push(d.root);
                }
            } else {
                let drive_prefix =
                    if target_path.len() >= 2 && target_path.chars().nth(1) == Some(':') {
                        format!("{}:\\", target_path.chars().next().unwrap_or('C'))
                    } else {
                        "C:\\".to_string()
                    };
                target_drives.push(drive_prefix);
            }

            let mut all_results = Vec::new();
            for drive in &target_drives {
                let remaining = if max_r > 0 && max_r > all_results.len() {
                    max_r - all_results.len()
                } else {
                    max_r
                };
                if max_r > 0 && all_results.len() >= max_r {
                    break;
                }
                if let Ok(mut records) = wiztree::search_single_drive(drive, pattern, remaining) {
                    if target_path != "*"
                        && !target_path.eq_ignore_ascii_case("all")
                        && target_path.len() > 3
                    {
                        let norm_filter = target_path.to_lowercase();
                        records.retain(|r| r.path.to_lowercase().starts_with(&norm_filter));
                    }
                    all_results.extend(records);
                }
            }

            let result = wiztree::SearchResult {
                success: true,
                pattern: pattern.clone(),
                search_path: target_path,
                count: all_results.len(),
                results: all_results,
                drives_searched: target_drives,
            };
            serde_json::to_value(result)
                .map_err(|e| WinError::new("SERIALIZE_ERROR", e.to_string()))
        }
        Command::DiskUsageMft { path, top_n } => {
            let n = top_n.unwrap_or(25);
            let drive_prefix = if path.len() >= 2 && path.chars().nth(1) == Some(':') {
                format!("{}:\\", path.chars().next().unwrap_or('C'))
            } else {
                "C:\\".to_string()
            };
            let records = wiztree::scan_drive_usage(&drive_prefix, 5000)
                .map_err(|e| WinError::new("WIZTREE_ERROR", e))?;
            let summary = wiztree::analyze_disk_records(path, &records, n);
            serde_json::to_value(summary)
                .map_err(|e| WinError::new("SERIALIZE_ERROR", e.to_string()))
        }
        Command::TreemapHtml { path, out_file } => {
            let drive_prefix = if path.len() >= 2 && path.chars().nth(1) == Some(':') {
                format!("{}:\\", path.chars().next().unwrap_or('C'))
            } else {
                "C:\\".to_string()
            };
            let records = wiztree::scan_drive_usage(&drive_prefix, 5000)
                .map_err(|e| WinError::new("WIZTREE_ERROR", e))?;
            let html = wiztree::generate_treemap_html(path, &records);

            if let Some(out_p) = out_file {
                std::fs::write(out_p, &html).map_err(|e| {
                    WinError::new("IO_ERROR", format!("Failed to write treemap HTML: {e}"))
                })?;
                Ok(serde_json::json!({
                    "success": true,
                    "output_file": out_p,
                    "size_bytes": html.len(),
                }))
            } else {
                let temp_html = std::env::temp_dir().join("wincraft_treemap.html");
                std::fs::write(&temp_html, &html).map_err(|e| {
                    WinError::new("IO_ERROR", format!("Failed to write treemap HTML: {e}"))
                })?;
                Ok(serde_json::json!({
                    "success": true,
                    "output_file": temp_html.display().to_string(),
                    "size_bytes": html.len(),
                }))
            }
        }
        Command::ShellPowershell {
            command,
            working_directory,
            timeout_seconds,
            max_output_size,
            stdin_data,
            confirm,
        } => {
            if opts.read_only {
                return Err(WinError::new(
                    "READ_ONLY",
                    "WinCraft is in read-only mode; shell commands are refused",
                ));
            }
            if !*confirm {
                return Err(WinError::new(
                    "CONFIRM_REQUIRED",
                    "win_shell_powershell is mutating and requires confirm=true",
                ));
            }
            let cwd = match working_directory {
                Some(p) => Some(opts.check_path_allowed(p)?),
                None => None,
            };
            shell::run_shell(&shell::ShellRequest {
                shell: "powershell",
                command,
                working_directory: cwd.as_deref(),
                timeout_seconds: *timeout_seconds,
                max_output_size: *max_output_size,
                stdin_data: stdin_data.as_deref(),
            })
            .map_err(|e| WinError::new("SHELL_ERROR", e))
        }
        Command::ShellCmd {
            command,
            working_directory,
            timeout_seconds,
            max_output_size,
            stdin_data,
            confirm,
        } => {
            if opts.read_only {
                return Err(WinError::new(
                    "READ_ONLY",
                    "WinCraft is in read-only mode; shell commands are refused",
                ));
            }
            if !*confirm {
                return Err(WinError::new(
                    "CONFIRM_REQUIRED",
                    "win_shell_cmd is mutating and requires confirm=true",
                ));
            }
            let cwd = match working_directory {
                Some(p) => Some(opts.check_path_allowed(p)?),
                None => None,
            };
            shell::run_shell(&shell::ShellRequest {
                shell: "cmd",
                command,
                working_directory: cwd.as_deref(),
                timeout_seconds: *timeout_seconds,
                max_output_size: *max_output_size,
                stdin_data: stdin_data.as_deref(),
            })
            .map_err(|e| WinError::new("SHELL_ERROR", e))
        }
        Command::FsGetAttributes { path } => {
            let p = opts.check_path_allowed(path)?;
            filemeta::get_attributes(&p).map_err(|e| WinError::new("ATTR_ERROR", e))
        }
        Command::FsSetAttributes {
            path,
            attributes,
            confirm,
        } => {
            if opts.read_only {
                return Err(WinError::new(
                    "READ_ONLY",
                    "WinCraft is in read-only mode; fs_set_attributes refused",
                ));
            }
            if !*confirm {
                return Err(WinError::new(
                    "CONFIRM_REQUIRED",
                    "win_fs_set_attributes is mutating and requires confirm=true",
                ));
            }
            let p = opts.check_path_allowed(path)?;
            filemeta::set_attributes(&p, attributes).map_err(|e| WinError::new("ATTR_REFUSED", e))
        }
        Command::FsGetDates { path } => {
            let p = opts.check_path_allowed(path)?;
            filemeta::get_dates(&p).map_err(|e| WinError::new("DATES_ERROR", e))
        }
        Command::FsSetDates {
            path,
            created,
            modified,
            accessed,
            confirm,
        } => {
            if opts.read_only {
                return Err(WinError::new(
                    "READ_ONLY",
                    "WinCraft is in read-only mode; fs_set_dates refused",
                ));
            }
            if !*confirm {
                return Err(WinError::new(
                    "CONFIRM_REQUIRED",
                    "win_fs_set_dates is mutating and requires confirm=true",
                ));
            }
            let p = opts.check_path_allowed(path)?;
            filemeta::set_dates(
                &p,
                created.as_deref(),
                modified.as_deref(),
                accessed.as_deref(),
            )
            .map_err(|e| WinError::new("DATES_REFUSED", e))
        }
        Command::FsFile { args } => {
            let op = args.operation.as_str();
            if fileapi::is_mutating(op) {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        format!("WinCraft is in read-only mode; {op} refused"),
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        format!("{op} is mutating and requires confirm=true"),
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.destination_path {
                checked.destination_path = Some(opts.check_path_allowed(p)?);
            }
            if !args.paths.is_empty() {
                let mut paths = Vec::with_capacity(args.paths.len());
                for p in &args.paths {
                    paths.push(opts.check_path_allowed(p)?);
                }
                checked.paths = paths;
            }
            if op == "undo_edit" || op == "undo" {
                let p = checked
                    .path
                    .as_deref()
                    .ok_or_else(|| WinError::new("MISSING_ARG", "Missing 'path' for undo_edit"))?;
                fileapi::undo_edit(p, args.confirm, opts.read_only)
                    .map_err(|e| WinError::new("UNDO_REFUSED", e))
            } else {
                fileapi::run(op, &checked).map_err(|e| WinError::new("FILE_ERROR", e))
            }
        }
        Command::FsDir { args } => {
            let op = args.operation.as_str();
            if dirapi::is_mutating(op) {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        format!("WinCraft is in read-only mode; {op} refused"),
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        format!("{op} is mutating and requires confirm=true"),
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.destination_path {
                checked.destination_path = Some(opts.check_path_allowed(p)?);
            }
            dirapi::run(op, &checked).map_err(|e| WinError::new("DIR_ERROR", e))
        }
        Command::FsSearch { args } => {
            let op = args.operation.as_str();
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.path2 {
                checked.path2 = Some(opts.check_path_allowed(p)?);
            }
            searchapi::run(op, &checked).map_err(|e| WinError::new("SEARCH_ERROR", e))
        }
        Command::FsLink { args } => {
            let op = args.operation.as_str();
            if links::is_mutating(op) {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        format!("WinCraft is in read-only mode; {op} refused"),
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        format!("{op} is mutating and requires confirm=true"),
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.destination_path {
                checked.destination_path = Some(opts.check_path_allowed(p)?);
            }
            links::run(op, &checked).map_err(|e| WinError::new("LINK_ERROR", e))
        }
        Command::FsMultiRename { args } => {
            if !args.dry_run {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        "WinCraft is in read-only mode; multi_rename refused",
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        "multi_rename with dry_run=false is mutating and requires confirm=true",
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            farops::multi_rename(&checked).map_err(|e| WinError::new("RENAME_ERROR", e))
        }
        Command::FsSplit { args } => {
            if opts.read_only {
                return Err(WinError::new(
                    "READ_ONLY",
                    format!("WinCraft is in read-only mode; {} refused", args.operation),
                ));
            }
            if !args.confirm {
                return Err(WinError::new(
                    "CONFIRM_REQUIRED",
                    "win_fs_split is mutating and requires confirm=true",
                ));
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.destination_path {
                checked.destination_path = Some(opts.check_path_allowed(p)?);
            }
            farops::split_op(&checked).map_err(|e| WinError::new("SPLIT_ERROR", e))
        }
        Command::FsHex { args } => {
            let p = args
                .path
                .as_deref()
                .ok_or_else(|| WinError::new("MISSING_ARG", "Missing 'path' for win_fs_hex"))?;
            let p = opts.check_path_allowed(p)?;
            farops::hex_dump(&p, args.offset, args.length, args.find.as_deref())
                .map_err(|e| WinError::new("HEX_ERROR", e))
        }
        Command::FsCompareTrees { args } => {
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.path2 {
                checked.path2 = Some(opts.check_path_allowed(p)?);
            }
            farops::compare_trees(&checked).map_err(|e| WinError::new("COMPARE_ERROR", e))
        }
        Command::FsSync { args } => {
            if !args.dry_run {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        "WinCraft is in read-only mode; sync refused",
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        "win_fs_sync with dry_run=false is mutating and requires confirm=true",
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(p) = &args.path2 {
                checked.path2 = Some(opts.check_path_allowed(p)?);
            }
            syncops::sync_trees(&checked).map_err(|e| WinError::new("SYNC_ERROR", e))
        }
        Command::FsArchiveExtract {
            archive,
            destination,
            overwrite,
            confirm,
        } => {
            let src = opts.check_path_allowed(archive)?;
            let dst = opts.check_path_allowed(destination)?;
            fileops::fs_archive_extract(&src, &dst, *overwrite, *confirm, opts.read_only)
                .map_err(|e| WinError::new("ARCHIVE_REFUSED", e))
        }
        Command::FsArchiveList { archive } => {
            let src = opts.check_path_allowed(archive)?;
            fileops::fs_archive_list(&src).map_err(|e| WinError::new("ARCHIVE_ERROR", e))
        }
        Command::FsArchiveExtractEntries {
            archive,
            destination,
            entries,
            overwrite,
            confirm,
        } => {
            let src = opts.check_path_allowed(archive)?;
            let dst = opts.check_path_allowed(destination)?;
            fileops::fs_archive_extract_entries(
                &src,
                &dst,
                entries,
                *overwrite,
                *confirm,
                opts.read_only,
            )
            .map_err(|e| WinError::new("ARCHIVE_REFUSED", e))
        }
        Command::FsCompress {
            operation,
            format,
            source,
            destination,
            overwrite,
            confirm,
        } => {
            let src = opts.check_path_allowed(source)?;
            let dst = opts.check_path_allowed(destination)?;
            fileops::fs_compress(
                operation,
                format,
                &src,
                &dst,
                *overwrite,
                *confirm,
                opts.read_only,
            )
            .map_err(|e| WinError::new("COMPRESS_REFUSED", e))
        }
        Command::FsHashAlgo { path, algorithm } => {
            let p = opts.check_path_allowed(path)?;
            let algo = algorithm.to_ascii_lowercase();
            let (digest, size) = match algo.as_str() {
                "sha256" => hash::sha256_file(&p),
                "sha1" => hash::sha1_file(&p),
                "md5" => hash::md5_file(&p),
                other => {
                    return Err(WinError::new(
                        "HASH_ERROR",
                        format!("Unsupported hash algorithm '{other}' (use sha256, sha1 or md5)"),
                    ))
                }
            }
            .map_err(|e| WinError::new("HASH_ERROR", e.to_string()))?;
            let mut payload = serde_json::json!({
                "file": p.display().to_string(),
                "algorithm": algo,
                "hash": digest,
                "size_bytes": size,
            });
            if algo == "sha256" {
                payload["sha256"] = serde_json::json!(digest);
            }
            Ok(payload)
        }
        Command::WinJson { args } => {
            let op = args.operation.as_str();
            if matches!(op, "write" | "write_json" | "patch" | "patch_json") {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        format!("WinCraft is in read-only mode; json {op} refused"),
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        format!("json {op} is mutating and requires confirm=true"),
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            jsonops::run(&checked).map_err(|e| WinError::new("JSON_ERROR", e))
        }
        Command::WinAdmin { area, args } => {
            winadmin::check_area(area).map_err(|e| WinError::new("ADMIN_ERROR", e))?;
            let op = args.operation.as_str();
            if winadmin::is_mutating(area, op) {
                if opts.read_only {
                    return Err(WinError::new(
                        "READ_ONLY",
                        format!("WinCraft is in read-only mode; {area} {op} refused"),
                    ));
                }
                if !args.confirm {
                    return Err(WinError::new(
                        "CONFIRM_REQUIRED",
                        format!("{area} {op} is mutating and requires confirm=true"),
                    ));
                }
            }
            let mut checked = args.clone();
            if let Some(p) = &args.path {
                checked.path = Some(opts.check_path_allowed(p)?);
            }
            if let Some(d) = &args.destination {
                checked.destination = Some(opts.check_path_allowed(d)?);
            }
            winadmin::run(area, &checked, opts.read_only)
                .map_err(|e| WinError::new("ADMIN_ERROR", e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn catalog_has_60_tools_and_valid_metadata() {
        let tools = tools_catalog();
        assert_eq!(tools.len(), 60);
        for t in &tools {
            assert!(t.name.starts_with("win_"));
            assert!(!t.description.is_empty());
            if !t.read_only {
                assert!(
                    t.confirm_gated,
                    "mutating tool {} must be confirm_gated",
                    t.name
                );
            }
        }
    }

    #[test]
    fn duplicate_finder_3_stage_and_du_work() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let root = tmp.path();
        let a = root.join("alpha.txt");
        let b = root.join("beta_copy.txt");
        let c = root.join("unique.txt");
        let payload = "WinCraft 3-stage duplicate detection payload!\n".repeat(200);
        assert!(fs::write(&a, &payload).is_ok());
        assert!(fs::write(&b, &payload).is_ok());
        assert!(fs::write(&c, b"different size and content").is_ok());

        let opts = ExecOptions::default();
        let Ok(dups_val) = dispatch(
            &Command::FsDups {
                path: root.to_path_buf(),
                skip_build_dirs: true,
            },
            &opts,
        ) else {
            return;
        };
        assert_eq!(
            dups_val.get("duplicate_groups").and_then(|v| v.as_u64()),
            Some(1)
        );
        assert_eq!(
            dups_val
                .get("total_reclaimable_bytes")
                .and_then(|v| v.as_u64()),
            Some(payload.len() as u64)
        );

        let Ok(du_val) = dispatch(
            &Command::FsDu {
                path: root.to_path_buf(),
                skip_build_dirs: true,
            },
            &opts,
        ) else {
            return;
        };
        assert_eq!(du_val.get("total_files").and_then(|v| v.as_u64()), Some(3));
    }

    #[test]
    fn backup_write_and_undo_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("config.toml");
        assert!(fs::write(&file, "version = 1\n").is_ok());

        let opts = ExecOptions::default();
        // Without confirm=true, must refuse
        let refused = dispatch(
            &Command::FsBackupWrite {
                path: file.clone(),
                content: "version = 2\n".to_string(),
                confirm: false,
            },
            &opts,
        );
        assert!(refused.is_err());

        // With confirm=true, creates .bak and updates file
        let written = dispatch(
            &Command::FsBackupWrite {
                path: file.clone(),
                content: "version = 2\n".to_string(),
                confirm: true,
            },
            &opts,
        );
        assert!(written.is_ok());
        assert_eq!(
            fs::read_to_string(&file).ok().as_deref(),
            Some("version = 2\n")
        );

        // Undo restores "version = 1\n"
        let undone = dispatch(
            &Command::FsUndoBackup {
                path: file.clone(),
                confirm: true,
            },
            &opts,
        );
        assert!(undone.is_ok());
        assert_eq!(
            fs::read_to_string(&file).ok().as_deref(),
            Some("version = 1\n")
        );
    }

    #[test]
    fn path_confinement_blocks_escape() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let opts = ExecOptions {
            root: Some(tmp.path().to_path_buf()),
            ..Default::default()
        };

        let outside = PathBuf::from(r"C:\Windows\System32");
        let res = dispatch(
            &Command::FsList {
                path: outside,
                recursive: false,
                depth: 1,
            },
            &opts,
        );
        assert!(res.is_err());
    }

    #[test]
    fn confirm_and_protected_gates_protect_system_processes_and_registry() {
        let opts = ExecOptions::default();
        // System PID 4 must always be refused even with confirm=true
        let reap_sys = dispatch(
            &Command::WeederReap {
                pid: 4,
                confirm: true,
            },
            &opts,
        );
        assert!(reap_sys.is_err());

        // HKLM registry write must be refused by HKCU safety gate
        let reg_hklm = dispatch(
            &Command::RegWrite {
                key: r"HKLM\Software\WinCraftTest".to_string(),
                value: "Test".to_string(),
                reg_type: "REG_SZ".to_string(),
                data: "1".to_string(),
                confirm: true,
            },
            &opts,
        );
        assert!(reg_hklm.is_err());
    }

    #[test]
    fn restart_manager_lock_inspect_runs_cleanly() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let locked_file = tmp.path().join("sample.dat");
        assert!(fs::write(&locked_file, b"hello restart manager").is_ok());
        let opts = ExecOptions::default();
        let res = dispatch(&Command::LockInspect { path: locked_file }, &opts);
        assert!(res.is_ok());
    }

    #[test]
    fn zip_archive_create_and_inspect_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let src_dir = tmp.path().join("src_data");
        assert!(fs::create_dir_all(&src_dir).is_ok());
        assert!(fs::write(src_dir.join("a.txt"), b"hello zip world").is_ok());
        let zip_path = tmp.path().join("bundle.zip");

        let opts = ExecOptions::default();
        let created = dispatch(
            &Command::FsArchiveCreate {
                source: src_dir,
                dest_zip: zip_path.clone(),
                confirm: true,
            },
            &opts,
        );
        assert!(created.is_ok());

        let inspected = dispatch(&Command::FsArchiveInspect { path: zip_path }, &opts);
        assert!(inspected.is_ok());
    }
}
