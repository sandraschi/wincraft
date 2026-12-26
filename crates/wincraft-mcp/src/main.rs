//! `wincraft` / `wincraft-mcp`: L2 unified CLI and stdio JSON-RPC 2.0 MCP server.
//! All verbs route through `wincraft_core::dispatch`.

use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use wincraft_core::{
    dispatch, filter_sort_paginate, payload_to_tabular, render_tabular, Command, ExecOptions,
    OutputFormat,
};

#[derive(Parser, Debug)]
#[command(
    name = "wincraft",
    version,
    about = "WinCraft: Pure-Rust Windows host, RAM Weeder, Restart Manager lock inspector, FileOps, and NSSM-safe SysAdmin studio"
)]
struct Cli {
    /// Run deterministic self-test and exit
    #[arg(long)]
    smoke: bool,

    /// Enforce read-only mode (refuse all mutating verbs)
    #[arg(long, global = true)]
    read_only: bool,

    /// Confine all filesystem/lock/archive paths to this root directory
    #[arg(long, global = true)]
    root: Option<PathBuf>,

    /// Output format: cards (default), list, json, csv, md, txt
    #[arg(long, global = true, default_value = "cards")]
    format: String,

    /// Emit JSON output (shorthand for --format json)
    #[arg(long, global = true)]
    json: bool,

    /// Filter output rows by case-insensitive substring
    #[arg(long, global = true, default_value = "")]
    query_filter: String,

    /// Sort column index (0-based)
    #[arg(long, global = true)]
    sort_col: Option<usize>,

    /// Sort descending instead of ascending
    #[arg(long, global = true)]
    desc: bool,

    /// Page number (1-based)
    #[arg(long, global = true, default_value_t = 1)]
    page: usize,

    /// Rows per page (0 = all rows)
    #[arg(long, global = true, default_value_t = 25)]
    page_size: usize,

    /// Export formatted output to a file (.csv, .md, .txt, or .json)
    #[arg(long, global = true)]
    export: Option<PathBuf>,

    #[command(subcommand)]
    verb: Option<Verb>,
}

#[derive(Subcommand, Debug, Clone)]
#[allow(clippy::large_enum_variant)] // the Admin portmanteau carries every admin flag
enum Verb {
    /// Host summary: disks, processes, RAM weeder candidates, and PATH health
    Status,
    /// Probe native Restart Manager FFI, Windows system tools, and Sysinternals cache
    Doctor,
    /// List all 60 MCP tools and their safety metadata
    Tools,
    /// List logical disk volumes (A:..Z:) via Win32 GetDiskFreeSpaceExW
    DiskList,
    /// Audit PATH for dead/missing directories and duplicates
    EnvAudit,
    /// List running Windows processes sorted by memory
    ProcList {
        #[arg(long)]
        filter: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Map TCP/UDP ports to owning PIDs (with optional port-table correlation)
    PortMap {
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        all: bool,
    },
    /// Scan for orphaned cargo test binaries, headless engines, and runaway workers
    WeederScan,
    /// Terminate a non-protected process by PID (requires --confirm)
    WeederReap {
        #[arg(long)]
        pid: u32,
        #[arg(long)]
        confirm: bool,
    },
    /// Who locks this file or directory? (Native Windows Restart Manager rstrtmgr.dll)
    LockInspect {
        #[arg(long)]
        path: PathBuf,
    },
    /// List directory contents
    FsList {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        recursive: bool,
        #[arg(long, default_value_t = 2)]
        depth: usize,
    },
    /// Recursive directory disk usage breakdown + top extensions
    FsDu {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, default_value_t = true)]
        skip_build_dirs: bool,
    },
    /// Find largest files exceeding threshold
    FsLarge {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, default_value_t = 1_048_576)]
        min_size: u64,
        #[arg(long, default_value_t = 25)]
        limit: usize,
        #[arg(long, default_value_t = true)]
        skip_build_dirs: bool,
    },
    /// 3-stage streaming duplicate file detector
    FsDups {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, default_value_t = true)]
        skip_build_dirs: bool,
    },
    /// Compute a streaming file hash (sha256 default, or sha1 / md5)
    FsHash {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, default_value = "sha256")]
        algorithm: String,
    },
    /// Search text files for a query string
    FsGrep {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        query: String,
        #[arg(long)]
        ext: Option<String>,
        #[arg(long, default_value_t = 100)]
        max_matches: usize,
        #[arg(long)]
        regex: bool,
    },
    /// Write file with mandatory timestamped .bak backup
    FsBackupWrite {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        content: String,
        #[arg(long)]
        confirm: bool,
    },
    /// Restore most recent .bak backup for a file
    FsUndoBackup {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        confirm: bool,
    },
    /// Inspect entries inside a .zip archive
    FsArchiveInspect {
        #[arg(long)]
        path: PathBuf,
    },
    /// Create a .zip archive from a file or directory
    FsArchiveCreate {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        dest: PathBuf,
        #[arg(long)]
        confirm: bool,
    },
    /// List Windows services
    SvcList {
        #[arg(long)]
        filter: Option<String>,
        #[arg(long)]
        state: Option<String>,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    /// Start, stop, or restart a Windows service via sc.exe (NSSM-safe)
    SvcControl {
        #[arg(long)]
        name: String,
        #[arg(long)]
        action: String,
        #[arg(long)]
        confirm: bool,
    },
    /// List Windows startup autorun entries
    StartupList,
    /// List Windows Scheduled Tasks
    TaskList {
        #[arg(long)]
        filter: Option<String>,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Read a Windows Registry key
    RegRead {
        #[arg(long)]
        key: String,
        #[arg(long)]
        value: Option<String>,
    },
    /// Write an HKCU Windows Registry value with automatic .reg backup
    RegWrite {
        #[arg(long)]
        key: String,
        #[arg(long)]
        value: String,
        #[arg(long, default_value = "REG_SZ")]
        reg_type: String,
        #[arg(long)]
        data: String,
        #[arg(long)]
        confirm: bool,
    },
    /// Tail Windows Event Log warnings and errors
    EventTail {
        #[arg(long, default_value = "System")]
        channel: String,
        #[arg(long, default_value_t = 10)]
        count: usize,
    },
    /// Audit running processes for unauthorized CPU hogs, suspicious paths, and crypto miners
    CpuAudit {
        #[arg(long)]
        filter: Option<String>,
        #[arg(long)]
        min_cpu_sec: Option<f64>,
        #[arg(long)]
        min_cpu_pct: Option<f64>,
    },
    /// Query host processor topology, clock speeds, and thermal throttle heuristics
    Thermal,
    /// Sub-second NTFS MFT wildcard file search
    MftSearch {
        #[arg(long)]
        pattern: String,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Fast MFT-based disk space consumption summary
    DiskUsage {
        #[arg(long)]
        path: String,
        #[arg(long)]
        top: Option<usize>,
    },
    /// Generate self-contained interactive D3.js cushion treemap HTML
    Treemap {
        #[arg(long)]
        path: String,
        #[arg(long)]
        out: Option<String>,
    },
    /// Run a shell command (PowerShell or cmd.exe); requires --confirm
    Shell {
        #[arg(long, value_parser = ["powershell", "cmd"], default_value = "powershell")]
        shell: String,
        #[arg(long)]
        command: String,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long, default_value_t = 30)]
        timeout: u64,
        #[arg(long, default_value_t = 10000)]
        max_output: usize,
        #[arg(long)]
        stdin: Option<String>,
        #[arg(long)]
        confirm: bool,
    },
    /// Read NTFS file attributes, or set them with --set name=true|false
    FsAttributes {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, value_parser = parse_attr_kv)]
        set: Vec<(String, bool)>,
        #[arg(long)]
        confirm: bool,
    },
    /// Read file timestamps, or set created/modified/accessed (RFC 3339 or 'YYYY-MM-DD HH:MM:SS')
    FsDates {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        created: Option<String>,
        #[arg(long)]
        modified: Option<String>,
        #[arg(long)]
        accessed: Option<String>,
        #[arg(long)]
        confirm: bool,
    },
    /// Portmanteau file_ops (read_file, write_file, edit_file, delete_file, move_file, copy_file, ...)
    File {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        destination_path: Option<PathBuf>,
        #[arg(long)]
        content: Option<String>,
        #[arg(long)]
        old_string: Option<String>,
        #[arg(long)]
        new_string: Option<String>,
        #[arg(long, value_delimiter = ',')]
        paths: Vec<PathBuf>,
        #[arg(long)]
        offset: Option<usize>,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long, default_value_t = 10)]
        lines: usize,
        #[arg(long)]
        replace_all: bool,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        no_create_parents: bool,
        #[arg(long)]
        no_ensure_newline: bool,
        #[arg(long, default_value_t = 10.0)]
        max_file_size_mb: f64,
        #[arg(long)]
        encoding: Option<String>,
        #[arg(long)]
        regex: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Portmanteau dir_ops (list_directory, create_directory, remove_directory, directory_tree, ...)
    Dir {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        destination_path: Option<PathBuf>,
        #[arg(long)]
        recursive: bool,
        #[arg(long)]
        include_hidden: bool,
        #[arg(long)]
        no_create_parents: bool,
        #[arg(long)]
        no_exist_ok: bool,
        #[arg(long, default_value_t = 0)]
        max_depth: usize,
        #[arg(long)]
        pattern: Option<String>,
        #[arg(long, value_delimiter = ',')]
        exclude: Vec<String>,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Portmanteau search_ops (count_pattern, search_files, compare_files, extract_log_lines, find_todos, find_symbols, validate_json, analyze_project)
    Search {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        path2: Option<PathBuf>,
        #[arg(long)]
        pattern: Option<String>,
        #[arg(long)]
        case_sensitive: bool,
        #[arg(long)]
        recursive: bool,
        #[arg(long)]
        include_hidden: bool,
        #[arg(long, default_value_t = 100)]
        max_results: usize,
        #[arg(long, default_value_t = 0)]
        max_matches: usize,
        #[arg(long, default_value_t = 100)]
        max_lines: usize,
        #[arg(long)]
        start_time: Option<String>,
        #[arg(long)]
        end_time: Option<String>,
        #[arg(long, value_delimiter = ',')]
        log_levels: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        exclude_log_levels: Vec<String>,
        #[arg(long)]
        regex: bool,
    },
    /// FAR link operations (create_link, read_link, delete_link, link_info, find_hardlinked)
    Link {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        destination_path: Option<PathBuf>,
        #[arg(long, default_value = "hard")]
        link_type: String,
        #[arg(long)]
        recursive: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Multi-rename with preview (rule or --rename from=to); pass --apply to rename
    Rename {
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        find: Option<String>,
        #[arg(long)]
        replace: Option<String>,
        #[arg(long)]
        filter: Option<String>,
        #[arg(long, value_delimiter = ',')]
        rename: Vec<String>,
        #[arg(long)]
        recursive: bool,
        #[arg(long)]
        case_sensitive: bool,
        #[arg(long)]
        regex: bool,
        #[arg(long, default_value_t = 0)]
        counter_start: u64,
        #[arg(long)]
        include_dirs: bool,
        #[arg(long)]
        prefix: Option<String>,
        #[arg(long)]
        suffix: Option<String>,
        #[arg(long)]
        case: Option<String>,
        #[arg(long)]
        undo: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// List entries of an archive (zip native; rar/7z via 7z.exe, tar via tar.exe)
    FsArchiveList {
        #[arg(long)]
        archive: PathBuf,
    },
    /// Split a file into numbered parts or combine parts back
    Split {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        destination_path: Option<PathBuf>,
        #[arg(long, default_value_t = 0)]
        part_size: u64,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Hex + ASCII dump of a file range (optional --find byte text)
    Hex {
        #[arg(long)]
        path: PathBuf,
        #[arg(long, default_value_t = 0)]
        offset: u64,
        #[arg(long, default_value_t = 256)]
        length: usize,
        #[arg(long)]
        find: Option<String>,
    },
    /// Extract an archive (ZIP native; RAR/7z/tar via 7z.exe or tar.exe); optional --entries names
    FsArchiveExtract {
        #[arg(long)]
        archive: PathBuf,
        #[arg(long)]
        destination: PathBuf,
        #[arg(long, value_delimiter = ',')]
        entries: Vec<String>,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Compare two directory trees (size | mtime | hash)
    CompareTrees {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        path2: PathBuf,
        #[arg(long, default_value = "size")]
        mode: String,
        #[arg(long, default_value_t = 500)]
        max_results: usize,
        #[arg(long)]
        include: Option<String>,
        #[arg(long)]
        exclude: Option<String>,
        #[arg(long, default_value_t = 0)]
        slack_secs: u64,
        #[arg(long)]
        no_recursive: bool,
    },
    /// Sync two folders (update | mirror | two_way); preview unless --apply
    Sync {
        #[arg(long)]
        path: PathBuf,
        #[arg(long)]
        path2: PathBuf,
        #[arg(long, default_value = "update")]
        sync_mode: String,
        #[arg(long, default_value = "mtime")]
        mode: String,
        #[arg(long)]
        include: Option<String>,
        #[arg(long)]
        exclude: Option<String>,
        #[arg(long, default_value_t = 0)]
        slack_secs: u64,
        #[arg(long)]
        no_recursive: bool,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Compress or decompress a path (zip | tar | gztar)
    Compress {
        #[arg(long)]
        op: String,
        #[arg(long)]
        archive_format: Option<String>,
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        destination: PathBuf,
        #[arg(long)]
        overwrite: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// JSON utilities (--op read|validate|format|write|patch|extract_from_text)
    Json {
        #[arg(long)]
        op: String,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        value: Option<String>,
        #[arg(long)]
        patch: Option<String>,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        compact: bool,
        #[arg(long)]
        confirm: bool,
    },
    /// Windows admin portmanteau: --area sys_query|proc_mgmt|env_vars|firewall|acl|task_admin|reg_admin|event_admin|apps|accounts --op <op>
    Admin {
        #[arg(long)]
        area: String,
        #[arg(long)]
        op: String,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        channel: Option<String>,
        #[arg(long)]
        key: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        value: Option<String>,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        destination: Option<PathBuf>,
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        pid: Option<u32>,
        #[arg(long)]
        timeout_ms: Option<u64>,
        #[arg(long)]
        limit: Option<usize>,
        #[arg(long)]
        level: Option<String>,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        action: Option<String>,
        #[arg(long)]
        spec: Option<String>,
        #[arg(long)]
        direction: Option<String>,
        #[arg(long)]
        protocol: Option<String>,
        #[arg(long)]
        local_port: Option<String>,
        #[arg(long)]
        schedule: Option<String>,
        #[arg(long)]
        command: Option<String>,
        #[arg(long)]
        start_time: Option<String>,
        #[arg(long)]
        start_date: Option<String>,
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        user: Option<String>,
        #[arg(long)]
        confirm: bool,
    },
    /// Start stdio JSON-RPC 2.0 MCP server
    Mcp,
}

fn parse_attr_kv(raw: &str) -> Result<(String, bool), String> {
    let (key, value) = raw
        .split_once('=')
        .ok_or_else(|| "--set takes NAME=true|false".to_string())?;
    let flag = match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        other => return Err(format!("bad boolean '{other}' (use true or false)")),
    };
    Ok((key.trim().to_string(), flag))
}

fn verb_to_command(v: Verb) -> Option<Command> {
    match v {
        Verb::Status => Some(Command::Status),
        Verb::Doctor => Some(Command::Doctor),
        Verb::Tools => Some(Command::Tools),
        Verb::DiskList => Some(Command::DiskList),
        Verb::EnvAudit => Some(Command::EnvAudit),
        Verb::ProcList { filter, limit } => Some(Command::ProcList { filter, limit }),
        Verb::PortMap { port, all } => Some(Command::PortMap {
            port,
            listening_only: !all,
        }),
        Verb::WeederScan => Some(Command::WeederScan),
        Verb::WeederReap { pid, confirm } => Some(Command::WeederReap { pid, confirm }),
        Verb::LockInspect { path } => Some(Command::LockInspect { path }),
        Verb::FsList {
            path,
            recursive,
            depth,
        } => Some(Command::FsList {
            path,
            recursive,
            depth,
        }),
        Verb::FsDu {
            path,
            skip_build_dirs,
        } => Some(Command::FsDu {
            path,
            skip_build_dirs,
        }),
        Verb::FsLarge {
            path,
            min_size,
            limit,
            skip_build_dirs,
        } => Some(Command::FsLarge {
            path,
            min_size_bytes: min_size,
            limit,
            skip_build_dirs,
        }),
        Verb::FsDups {
            path,
            skip_build_dirs,
        } => Some(Command::FsDups {
            path,
            skip_build_dirs,
        }),
        Verb::FsHash { path, algorithm } => {
            if algorithm.eq_ignore_ascii_case("sha256") {
                Some(Command::FsHash { path })
            } else {
                Some(Command::FsHashAlgo { path, algorithm })
            }
        }
        Verb::FsGrep {
            path,
            query,
            ext,
            max_matches,
            regex,
        } => Some(Command::FsGrep {
            path,
            query,
            ext,
            max_matches,
            regex,
        }),
        Verb::FsBackupWrite {
            path,
            content,
            confirm,
        } => Some(Command::FsBackupWrite {
            path,
            content,
            confirm,
        }),
        Verb::FsUndoBackup { path, confirm } => Some(Command::FsUndoBackup { path, confirm }),
        Verb::FsArchiveInspect { path } => Some(Command::FsArchiveInspect { path }),
        Verb::FsArchiveCreate {
            source,
            dest,
            confirm,
        } => Some(Command::FsArchiveCreate {
            source,
            dest_zip: dest,
            confirm,
        }),
        Verb::SvcList {
            filter,
            state,
            limit,
        } => Some(Command::SvcList {
            filter,
            state,
            limit,
        }),
        Verb::SvcControl {
            name,
            action,
            confirm,
        } => Some(Command::SvcControl {
            name,
            action,
            confirm,
        }),
        Verb::StartupList => Some(Command::StartupList),
        Verb::TaskList { filter, limit } => Some(Command::TaskList { filter, limit }),
        Verb::RegRead { key, value } => Some(Command::RegRead { key, value }),
        Verb::RegWrite {
            key,
            value,
            reg_type,
            data,
            confirm,
        } => Some(Command::RegWrite {
            key,
            value,
            reg_type,
            data,
            confirm,
        }),
        Verb::EventTail { channel, count } => Some(Command::EventTail { channel, count }),
        Verb::CpuAudit {
            filter,
            min_cpu_sec,
            min_cpu_pct,
        } => Some(Command::CpuAudit {
            filter,
            min_cpu_seconds: min_cpu_sec,
            min_cpu_percent: min_cpu_pct,
        }),
        Verb::Thermal => Some(Command::ThermalStatus),
        Verb::MftSearch {
            pattern,
            path,
            all,
            limit,
        } => Some(Command::MftSearch {
            pattern,
            path,
            search_all: all,
            limit,
        }),
        Verb::DiskUsage { path, top } => Some(Command::DiskUsageMft { path, top_n: top }),
        Verb::Shell {
            shell,
            command,
            cwd,
            timeout,
            max_output,
            stdin,
            confirm,
        } => {
            let working_directory = cwd.map(PathBuf::from);
            if shell == "cmd" {
                Some(Command::ShellCmd {
                    command,
                    working_directory,
                    timeout_seconds: timeout,
                    max_output_size: max_output,
                    stdin_data: stdin,
                    confirm,
                })
            } else {
                Some(Command::ShellPowershell {
                    command,
                    working_directory,
                    timeout_seconds: timeout,
                    max_output_size: max_output,
                    stdin_data: stdin,
                    confirm,
                })
            }
        }
        Verb::FsAttributes { path, set, confirm } => {
            if set.is_empty() {
                Some(Command::FsGetAttributes { path })
            } else {
                Some(Command::FsSetAttributes {
                    path,
                    attributes: set.into_iter().collect(),
                    confirm,
                })
            }
        }
        Verb::FsDates {
            path,
            created,
            modified,
            accessed,
            confirm,
        } => {
            if created.is_none() && modified.is_none() && accessed.is_none() {
                Some(Command::FsGetDates { path })
            } else {
                Some(Command::FsSetDates {
                    path,
                    created,
                    modified,
                    accessed,
                    confirm,
                })
            }
        }
        Verb::File {
            op,
            path,
            destination_path,
            content,
            old_string,
            new_string,
            paths,
            offset,
            limit,
            lines,
            replace_all,
            overwrite,
            no_create_parents,
            no_ensure_newline,
            max_file_size_mb,
            encoding,
            regex,
            confirm,
        } => Some(Command::FsFile {
            args: wincraft_core::fileapi::FileOpArgs {
                operation: op,
                path,
                destination_path,
                content,
                old_string,
                new_string,
                paths,
                offset,
                limit,
                lines,
                replace_all,
                overwrite,
                create_parents: !no_create_parents,
                ensure_newline: !no_ensure_newline,
                max_file_size_mb,
                encoding,
                regex_edit: regex,
                confirm,
            },
        }),
        Verb::Dir {
            op,
            path,
            destination_path,
            recursive,
            include_hidden,
            no_create_parents,
            no_exist_ok,
            max_depth,
            pattern,
            exclude,
            overwrite,
            confirm,
        } => Some(Command::FsDir {
            args: wincraft_core::dirapi::DirOpArgs {
                operation: op,
                path,
                destination_path,
                recursive,
                include_hidden,
                create_parents: !no_create_parents,
                exist_ok: !no_exist_ok,
                max_depth,
                pattern,
                exclude_patterns: exclude,
                overwrite,
                confirm,
            },
        }),
        Verb::Search {
            op,
            path,
            path2,
            pattern,
            case_sensitive,
            recursive,
            include_hidden,
            max_results,
            max_matches,
            max_lines,
            start_time,
            end_time,
            log_levels,
            exclude_log_levels,
            regex,
        } => Some(Command::FsSearch {
            args: wincraft_core::searchapi::SearchOpArgs {
                operation: op,
                path,
                path2,
                search_pattern: pattern,
                case_sensitive,
                recursive,
                include_hidden,
                max_results,
                max_matches,
                max_lines,
                start_time,
                end_time,
                log_levels,
                exclude_log_levels,
                regex,
            },
        }),
        Verb::Link {
            op,
            path,
            destination_path,
            link_type,
            recursive,
            confirm,
        } => Some(Command::FsLink {
            args: wincraft_core::links::LinkOpArgs {
                operation: op,
                path,
                destination_path,
                link_type,
                recursive,
                confirm,
            },
        }),
        Verb::Rename {
            path,
            find,
            replace,
            filter,
            rename,
            recursive,
            case_sensitive,
            regex,
            counter_start,
            include_dirs,
            prefix,
            suffix,
            case,
            undo,
            apply,
            confirm,
        } => {
            let renames = rename
                .iter()
                .filter_map(|raw| {
                    raw.split_once('=')
                        .map(|(f, t)| wincraft_core::farops::RenamePair {
                            from: f.trim().to_string(),
                            to: t.trim().to_string(),
                        })
                })
                .collect();
            Some(Command::FsMultiRename {
                args: wincraft_core::farops::RenameArgs {
                    path,
                    renames,
                    find,
                    replace,
                    filter,
                    recursive,
                    case_sensitive,
                    regex,
                    counter_start,
                    include_dirs,
                    case,
                    prefix,
                    suffix,
                    undo,
                    dry_run: !apply,
                    confirm,
                },
            })
        }
        Verb::Split {
            op,
            path,
            destination_path,
            part_size,
            overwrite,
            confirm,
        } => Some(Command::FsSplit {
            args: wincraft_core::farops::SplitArgs {
                operation: op,
                path: Some(path),
                destination_path,
                part_size_bytes: part_size,
                overwrite,
                confirm,
            },
        }),
        Verb::Hex {
            path,
            offset,
            length,
            find,
        } => Some(Command::FsHex {
            args: wincraft_core::farops::HexArgs {
                path: Some(path),
                offset,
                length,
                find,
            },
        }),
        Verb::FsArchiveList { archive } => Some(Command::FsArchiveList { archive }),
        Verb::FsArchiveExtract {
            archive,
            destination,
            entries,
            overwrite,
            confirm,
        } => {
            if entries.is_empty() {
                Some(Command::FsArchiveExtract {
                    archive,
                    destination,
                    overwrite,
                    confirm,
                })
            } else {
                Some(Command::FsArchiveExtractEntries {
                    archive,
                    destination,
                    entries,
                    overwrite,
                    confirm,
                })
            }
        }
        Verb::CompareTrees {
            path,
            path2,
            mode,
            max_results,
            include,
            exclude,
            slack_secs,
            no_recursive,
        } => Some(Command::FsCompareTrees {
            args: wincraft_core::farops::CompareTreesArgs {
                path: Some(path),
                path2: Some(path2),
                mode,
                recursive: !no_recursive,
                max_results,
                include,
                exclude,
                slack_secs,
            },
        }),
        Verb::Sync {
            path,
            path2,
            sync_mode,
            mode,
            include,
            exclude,
            slack_secs,
            no_recursive,
            apply,
            confirm,
        } => Some(Command::FsSync {
            args: wincraft_core::syncops::SyncArgs {
                path: Some(path),
                path2: Some(path2),
                sync_mode,
                mode,
                recursive: !no_recursive,
                include,
                exclude,
                slack_secs,
                dry_run: !apply,
                confirm,
            },
        }),
        Verb::Compress {
            op,
            archive_format,
            source,
            destination,
            overwrite,
            confirm,
        } => Some(Command::FsCompress {
            operation: op,
            format: archive_format.unwrap_or_default(),
            source,
            destination,
            overwrite,
            confirm,
        }),
        Verb::Json {
            op,
            path,
            value,
            patch,
            text,
            compact,
            confirm,
        } => Some(Command::WinJson {
            args: wincraft_core::jsonops::JsonOpArgs {
                operation: op,
                path,
                value: value
                    .map(|v| serde_json::from_str(&v).unwrap_or(serde_json::Value::String(v))),
                patch: patch.map(|v| serde_json::from_str(&v).unwrap_or(serde_json::Value::Null)),
                text,
                compact,
                confirm,
            },
        }),
        Verb::Admin {
            area,
            op,
            query,
            channel,
            key,
            name,
            value,
            scope,
            path,
            destination,
            host,
            port,
            pid,
            timeout_ms,
            limit,
            level,
            provider,
            action,
            spec,
            direction,
            protocol,
            local_port,
            schedule,
            command,
            start_time,
            start_date,
            password,
            group,
            user,
            confirm,
        } => Some(Command::WinAdmin {
            area,
            args: Box::new(wincraft_core::winadmin::WinAdminArgs {
                operation: op,
                query,
                channel,
                key,
                name,
                value,
                scope,
                path,
                destination,
                host,
                port,
                pid,
                timeout_ms,
                limit,
                level,
                provider,
                action,
                spec,
                direction,
                protocol,
                local_port,
                schedule,
                command,
                start_time,
                start_date,
                password,
                group,
                user,
                confirm,
            }),
        }),
        Verb::Treemap { path, out } => Some(Command::TreemapHtml {
            path,
            out_file: out,
        }),
        Verb::Mcp => None,
    }
}

use wincraft_core::mcp_tools::parse_mcp_tool_call;

fn build_mcp_tools_schema() -> Value {
    json!({ "tools": wincraft_core::mcp_tools::tools_json() })
}

/// Newest MCP revision this server speaks.
const PROTOCOL_VERSION: &str = "2026-07-28";
/// Revisions this server can answer in. On `initialize` the client's requested version is
/// echoed when listed, else [`PROTOCOL_VERSION`] (MCP version negotiation, as in devcraft).
/// Claude Code rejected a fixed 2026-07-28 reply ("protocol version is not supported"), BUG-098.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    PROTOCOL_VERSION,
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];

fn negotiate_protocol(params: Option<&serde_json::Value>) -> &'static str {
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(serde_json::Value::as_str);
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == asked)
        .unwrap_or(PROTOCOL_VERSION)
}

fn handle_rpc_request(req: &Value, opts: &ExecOptions) -> Option<Value> {
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = req.get("id").cloned();

    // JSON-RPC notifications have no id and expect no response
    id.as_ref()?;
    let req_id = id.unwrap_or(Value::Null);

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": negotiate_protocol(req.get("params")),
                "capabilities": {
                    "tools": {},
                    "prompts": {},
                    "resources": {}
                },
                "serverInfo": {
                    "name": "wincraft-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": build_mcp_tools_schema()
        })),
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "prompts": [
                    {
                        "name": "windows_triage",
                        "description": "Full Windows host health, port conflict, and RAM weeder audit."
                    }
                ]
            }
        })),
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "resources": [
                    {
                        "uri": "wincraft://status",
                        "name": "WinCraft Host Status",
                        "mimeType": "application/json"
                    }
                ]
            }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            match parse_mcp_tool_call(tool_name, &args) {
                Ok(cmd) => match dispatch(&cmd, opts) {
                    Ok(payload) => {
                        let text = serde_json::to_string_pretty(&payload)
                            .unwrap_or_else(|_| "{}".to_string());
                        Some(json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "result": {
                                "content": [{ "type": "text", "text": text }],
                                "isError": false
                            }
                        }))
                    }
                    Err(err) => {
                        let text =
                            serde_json::to_string_pretty(&err).unwrap_or_else(|_| err.to_string());
                        Some(json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "result": {
                                "content": [{ "type": "text", "text": text }],
                                "isError": true
                            }
                        }))
                    }
                },
                Err(parse_err) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{ "type": "text", "text": parse_err }],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

fn run_mcp_stdio(opts: &ExecOptions) -> i32 {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else {
            break;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            let err_resp = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": "Parse error" }
            });
            if let Ok(s) = serde_json::to_string(&err_resp) {
                let _ = writeln!(stdout, "{s}");
                let _ = stdout.flush();
            }
            continue;
        };
        if let Some(resp) = handle_rpc_request(&req, opts) {
            if let Ok(s) = serde_json::to_string(&resp) {
                let _ = writeln!(stdout, "{s}");
                let _ = stdout.flush();
            }
        }
    }
    0
}

fn run_smoke(opts: &ExecOptions) -> i32 {
    let Ok(status) = dispatch(&Command::Status, opts) else {
        eprintln!("smoke: FAILED status dispatch");
        return 1;
    };
    let Ok(doc) = dispatch(&Command::Doctor, opts) else {
        eprintln!("smoke: FAILED doctor dispatch");
        return 1;
    };
    let tool_count = status
        .get("tool_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let procs = status
        .get("running_processes")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let disks = status
        .get("disks")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let rm_ok = doc
        .pointer("/tools/restart_manager_rstrtmgr/available")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    println!(
        "smoke: ok (wincraft {}, {} tools, {} disks, {} procs, restart_manager={})",
        env!("CARGO_PKG_VERSION"),
        tool_count,
        disks,
        procs,
        rm_ok
    );
    0
}

fn emit_and_maybe_export(val: &Value, cli: &Cli) {
    let fmt = if cli.json {
        OutputFormat::Json
    } else {
        OutputFormat::parse_str(&cli.format)
    };

    let tab = payload_to_tabular(val);
    let ascending = !cli.desc;
    let effective_page_size = if cli.page_size == 0 {
        tab.rows.len().max(1)
    } else {
        cli.page_size
    };
    let (paged_tab, total_rows, total_pages) = filter_sort_paginate(
        tab.clone(),
        Some(cli.query_filter.as_str()),
        cli.sort_col,
        ascending,
        cli.page,
        effective_page_size,
    );

    if let Some(ref export_path) = cli.export {
        let ext = export_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let export_fmt = match ext.as_str() {
            "csv" => OutputFormat::Csv,
            "md" | "markdown" => OutputFormat::Md,
            "txt" => OutputFormat::Txt,
            "json" => OutputFormat::Json,
            _ => fmt,
        };
        let total_cap = tab.rows.len().max(1);
        let (all_filtered, _, _) = filter_sort_paginate(
            tab,
            Some(cli.query_filter.as_str()),
            cli.sort_col,
            ascending,
            1,
            total_cap,
        );
        let export_body = render_tabular(&all_filtered, val, export_fmt);
        if let Some(parent) = export_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(export_path, export_body) {
            Ok(()) => eprintln!(
                "[exported {} rows ({}) -> {}]",
                all_filtered.rows.len(),
                export_fmt.as_str(),
                export_path.display()
            ),
            Err(e) => eprintln!("[export failed -> {}: {e}]", export_path.display()),
        }
    }

    let rendered = render_tabular(&paged_tab, val, fmt);
    println!("{rendered}");
    if fmt != OutputFormat::Json && fmt != OutputFormat::Csv {
        println!(
            "--- Page {}/{} (showing {} of {} filtered rows; format={}) ---",
            cli.page.min(total_pages),
            total_pages,
            paged_tab.rows.len(),
            total_rows,
            fmt.as_str()
        );
    }
}

fn main() {
    // clap derive for the 40-verb CLI builds a deep command tree; the default
    // 1 MB main-thread stack overflows in debug builds. Run the CLI on a
    // thread with a generously sized stack.
    let spawned = std::thread::Builder::new()
        .name("wincraft-cli".to_string())
        .stack_size(32 * 1024 * 1024)
        .spawn(cli_main);
    match spawned {
        Ok(handle) => {
            if handle.join().is_err() {
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("failed to start CLI thread: {e}");
            std::process::exit(1);
        }
    }
}

fn cli_main() {
    let cli = Cli::parse();
    let mut opts = ExecOptions::default();
    if cli.read_only {
        opts.read_only = true;
    }
    if let Some(ref root) = cli.root {
        opts.root = Some(root.clone());
    }

    if cli.smoke {
        std::process::exit(run_smoke(&opts));
    }

    let Some(ref verb) = cli.verb else {
        // Default to MCP stdio when invoked as `wincraft-mcp` without args, or status otherwise
        let arg0 = std::env::args().next().unwrap_or_default().to_lowercase();
        if arg0.contains("wincraft-mcp") {
            std::process::exit(run_mcp_stdio(&opts));
        }
        match dispatch(&Command::Status, &opts) {
            Ok(v) => {
                emit_and_maybe_export(&v, &cli);
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    };

    let Some(cmd) = verb_to_command(verb.clone()) else {
        std::process::exit(run_mcp_stdio(&opts));
    };

    match dispatch(&cmd, &opts) {
        Ok(val) => {
            emit_and_maybe_export(&val, &cli);
        }
        Err(err) => {
            eprintln!(
                "{}",
                serde_json::to_string_pretty(&err).unwrap_or_else(|_| err.to_string())
            );
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list_roundtrip() {
        let opts = ExecOptions::default();
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        });
        let resp = handle_rpc_request(&init_req, &opts);
        assert!(resp.is_some());

        let list_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        });
        let list_resp = handle_rpc_request(&list_req, &opts).unwrap_or_default();
        let count = list_resp
            .pointer("/result/tools")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        assert_eq!(count, wincraft_core::tools_catalog().len());
        assert_eq!(count, 60);
    }

    #[test]
    fn mcp_dotted_and_underscored_tool_aliases_resolve() {
        let cmd1 = parse_mcp_tool_call("win_status", &json!({}));
        let cmd2 = parse_mcp_tool_call("win.status", &json!({}));
        assert!(cmd1.is_ok());
        assert!(cmd2.is_ok());
    }

    #[test]
    fn phase_b_tool_names_parse_to_commands() {
        let shell = parse_mcp_tool_call(
            "win_shell_cmd",
            &json!({"command": "echo hi", "confirm": true, "timeout_seconds": 5}),
        );
        assert!(
            matches!(&shell, Ok(Command::ShellCmd { command, confirm: true, .. }) if command == "echo hi"),
            "shell parse: {shell:?}"
        );
        let set_attrs = parse_mcp_tool_call(
            "win_fs_set_attributes",
            &json!({"path": "C:/x.txt", "attributes": {"hidden": true}, "confirm": true}),
        );
        assert!(matches!(set_attrs, Ok(Command::FsSetAttributes { .. })));
        let set_dates = parse_mcp_tool_call(
            "win_fs_set_dates",
            &json!({"path": "C:/x.txt", "modified": "2020-01-02T03:04:05Z", "confirm": true}),
        );
        assert!(matches!(set_dates, Ok(Command::FsSetDates { .. })));
        let get_attrs = parse_mcp_tool_call("win_fs_get_attributes", &json!({"path": "C:/x.txt"}));
        assert!(matches!(get_attrs, Ok(Command::FsGetAttributes { .. })));
        let get_dates = parse_mcp_tool_call("win_fs_get_dates", &json!({"path": "C:/x.txt"}));
        assert!(matches!(get_dates, Ok(Command::FsGetDates { .. })));
        let ps = parse_mcp_tool_call("win_shell_powershell", &json!({"command": "1"}));
        assert!(matches!(ps, Ok(Command::ShellPowershell { .. })));
    }

    #[test]
    fn phase_c_portmanteau_tools_parse_to_commands() {
        let file = parse_mcp_tool_call(
            "win_fs_file",
            &json!({"operation": "edit_file", "path": "C:/a.txt", "old_string": "a", "new_string": "b", "confirm": true}),
        );
        assert!(
            matches!(
                &file,
                Ok(Command::FsFile { args })
                    if args.operation == "edit_file"
                        && args.old_string.as_deref() == Some("a")
                        && args.new_string.as_deref() == Some("b")
                        && args.confirm
                        && args.create_parents
            ),
            "file parse: {file:?}"
        );
        let dir = parse_mcp_tool_call(
            "win_fs_dir",
            &json!({"operation": "remove_directory", "path": "C:/tmp/dir", "recursive": true, "confirm": true}),
        );
        assert!(matches!(
            &dir,
            Ok(Command::FsDir { args }) if args.operation == "remove_directory" && args.recursive && args.confirm
        ));
        let search = parse_mcp_tool_call(
            "win_fs_search",
            &json!({"operation": "find_todos", "path": "C:/src", "pattern": "something"}),
        );
        assert!(matches!(
            &search,
            Ok(Command::FsSearch { args })
                if args.operation == "find_todos"
                    && args.recursive
                    && args.search_pattern.as_deref() == Some("something")
        ));
    }

    #[test]
    fn every_catalog_tool_has_valid_schema_and_is_known_to_parser() {
        let opts = ExecOptions::default();
        let list_req = json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/list"
        });
        let list_resp = handle_rpc_request(&list_req, &opts).unwrap_or_default();
        let tools = list_resp
            .pointer("/result/tools")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        assert_eq!(tools.len(), 60);

        for tool in &tools {
            let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let desc = tool
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let schema_type = tool
                .pointer("/inputSchema/type")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            assert!(!name.is_empty(), "tool missing name: {tool}");
            assert!(!desc.is_empty(), "tool {name} missing description");
            assert_eq!(schema_type, "object", "tool {name} schema must be object");

            if let Err(err) = parse_mcp_tool_call(name, &json!({})) {
                assert!(
                    !err.contains("Unknown MCP tool"),
                    "catalog tool {name} is not wired in parse_mcp_tool_call: {err}"
                );
            }
        }
    }

    #[test]
    fn mcp_ping_prompts_resources_and_notifications() {
        let opts = ExecOptions::default();

        // Notification (no id) must return None
        let notif = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle_rpc_request(&notif, &opts).is_none());

        // ping
        let ping = handle_rpc_request(
            &json!({"jsonrpc": "2.0", "id": 11, "method": "ping"}),
            &opts,
        )
        .unwrap_or_default();
        assert!(ping.get("result").is_some());

        // prompts/list
        let prompts = handle_rpc_request(
            &json!({"jsonrpc": "2.0", "id": 12, "method": "prompts/list"}),
            &opts,
        )
        .unwrap_or_default();
        assert!(prompts
            .pointer("/result/prompts")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false));

        // resources/list
        let resources = handle_rpc_request(
            &json!({"jsonrpc": "2.0", "id": 13, "method": "resources/list"}),
            &opts,
        )
        .unwrap_or_default();
        assert!(resources
            .pointer("/result/resources")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false));

        // Unknown method returns JSON-RPC error
        let unknown = handle_rpc_request(
            &json!({"jsonrpc": "2.0", "id": 14, "method": "no/such/method"}),
            &opts,
        )
        .unwrap_or_default();
        assert!(unknown.get("error").is_some());
    }

    #[test]
    fn mcp_tools_call_read_and_sandboxed_file_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let opts = ExecOptions {
            read_only: false,
            root: Some(tmp.path().to_path_buf()),
            ..ExecOptions::default()
        };

        let call = |id: u64, name: &str, args: Value| -> Value {
            handle_rpc_request(
                &json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": name, "arguments": args }
                }),
                &opts,
            )
            .unwrap_or_default()
        };

        // win_doctor & win_disk_list
        let doc = call(20, "win_doctor", json!({}));
        assert_eq!(doc.pointer("/result/isError"), Some(&json!(false)));

        let disks = call(21, "win_disk_list", json!({}));
        assert_eq!(disks.pointer("/result/isError"), Some(&json!(false)));

        // win_fs_file write -> read -> edit -> undo inside TempDir
        let file_path = tmp.path().join("hello.txt");
        let path_str = file_path.to_string_lossy().to_string();

        let wr = call(
            22,
            "win_fs_file",
            json!({"operation": "write_file", "path": path_str, "content": "alpha\nbeta\n", "confirm": true}),
        );
        assert_eq!(
            wr.pointer("/result/isError"),
            Some(&json!(false)),
            "write_file: {wr}"
        );

        let rd = call(
            23,
            "win_fs_file",
            json!({"operation": "read_file", "path": file_path.to_string_lossy()}),
        );
        assert_eq!(rd.pointer("/result/isError"), Some(&json!(false)));
        let rd_text = rd
            .pointer("/result/content/0/text")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(rd_text.contains("alpha"));

        let ed = call(
            24,
            "win_fs_file",
            json!({"operation": "edit_file", "path": file_path.to_string_lossy(), "old_string": "beta", "new_string": "gamma", "confirm": true}),
        );
        assert_eq!(ed.pointer("/result/isError"), Some(&json!(false)));

        // win_fs_dir list_directory + win_fs_search count + win_json validate
        let dir = call(
            25,
            "win_fs_dir",
            json!({"operation": "list_directory", "path": tmp.path().to_string_lossy()}),
        );
        assert_eq!(dir.pointer("/result/isError"), Some(&json!(false)));

        let srch = call(
            26,
            "win_fs_search",
            json!({"operation": "count_pattern", "path": file_path.to_string_lossy(), "pattern": "gamma"}),
        );
        assert_eq!(
            srch.pointer("/result/isError"),
            Some(&json!(false)),
            "count_pattern: {srch}"
        );

        let jpath = tmp.path().join("sample.json");
        let _ = std::fs::write(&jpath, r#"{"ok": true, "n": 42}"#);
        let jval = call(
            27,
            "win_json",
            json!({"operation": "validate", "path": jpath.to_string_lossy()}),
        );
        assert_eq!(jval.pointer("/result/isError"), Some(&json!(false)));
    }

    #[test]
    fn mcp_tools_call_safety_gates_refuse_unconfirmed_and_readonly() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let opts = ExecOptions {
            read_only: false,
            root: Some(tmp.path().to_path_buf()),
            ..ExecOptions::default()
        };
        let ro_opts = ExecOptions {
            read_only: true,
            root: Some(tmp.path().to_path_buf()),
            ..ExecOptions::default()
        };

        let call_with = |o: &ExecOptions, id: u64, name: &str, args: Value| -> Value {
            handle_rpc_request(
                &json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": { "name": name, "arguments": args }
                }),
                o,
            )
            .unwrap_or_default()
        };

        // Unconfirmed mutations must return isError=true
        let reap = call_with(&opts, 30, "win_weeder_reap", json!({"pid": 999999}));
        assert_eq!(reap.pointer("/result/isError"), Some(&json!(true)));

        let shell = call_with(&opts, 31, "win_shell_cmd", json!({"command": "echo hi"}));
        assert_eq!(shell.pointer("/result/isError"), Some(&json!(true)));

        let hklm = call_with(
            &opts,
            32,
            "win_reg_write",
            json!({"path": "HKLM\\SOFTWARE\\Test", "name": "x", "value": "1", "confirm": true}),
        );
        assert_eq!(hklm.pointer("/result/isError"), Some(&json!(true)));

        let fpath = tmp.path().join("blocked.txt");
        let unconfirmed_write = call_with(
            &opts,
            33,
            "win_fs_file",
            json!({"operation": "write_file", "path": fpath.to_string_lossy(), "content": "x"}),
        );
        assert_eq!(
            unconfirmed_write.pointer("/result/isError"),
            Some(&json!(true))
        );

        // Read-only mode must refuse even confirmed writes
        let ro_write = call_with(
            &ro_opts,
            34,
            "win_fs_file",
            json!({"operation": "write_file", "path": fpath.to_string_lossy(), "content": "x", "confirm": true}),
        );
        assert_eq!(ro_write.pointer("/result/isError"), Some(&json!(true)));

        // Unknown tool must return isError=true
        let unknown = call_with(&opts, 35, "win_does_not_exist", json!({}));
        assert_eq!(unknown.pointer("/result/isError"), Some(&json!(true)));
    }
}

#[cfg(test)]
mod bug098_negotiate_tests {
    use super::*;

    #[test]
    fn initialize_echoes_a_supported_client_version() {
        let p = |v: &str| serde_json::json!({ "protocolVersion": v });
        assert_eq!(negotiate_protocol(Some(&p("2024-11-05"))), "2024-11-05");
        assert_eq!(negotiate_protocol(Some(&p("2025-06-18"))), "2025-06-18");
        assert_eq!(negotiate_protocol(Some(&p("1999-01-01"))), PROTOCOL_VERSION);
        assert_eq!(negotiate_protocol(None), PROTOCOL_VERSION);
    }
}
