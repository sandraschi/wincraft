//! MCP tool name/argument <-> [`Command`] mapping and the public tool schema.
//!
//! Shared by the L2 `wincraft-mcp` stdio server and the L3 `wincraft-app`
//! desktop window so CLI, MCP and GUI never diverge.

use crate::{tools_catalog, Command};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Parse an MCP tool call (`win_fs_list` or the short `fs_list`) into a [`Command`].
pub fn parse_mcp_tool_call(tool_name: &str, args: &Value) -> Result<Command, String> {
    let norm = tool_name.replace('.', "_");
    let str_arg = |k: &str| args.get(k).and_then(|v| v.as_str()).map(|s| s.to_string());
    let bool_arg = |k: &str, def: bool| args.get(k).and_then(|v| v.as_bool()).unwrap_or(def);
    let u64_arg = |k: &str, def: u64| args.get(k).and_then(|v| v.as_u64()).unwrap_or(def);
    let admin_from = |operation: &str| crate::winadmin::WinAdminArgs {
        operation: operation.to_string(),
        query: str_arg("query"),
        channel: str_arg("channel"),
        key: str_arg("key"),
        name: str_arg("name"),
        value: str_arg("value"),
        scope: str_arg("scope"),
        path: str_arg("path").map(PathBuf::from),
        destination: str_arg("destination")
            .or_else(|| str_arg("destination_path"))
            .map(PathBuf::from),
        host: str_arg("host"),
        port: args.get("port").and_then(|v| v.as_u64()).map(|n| n as u16),
        pid: args.get("pid").and_then(|v| v.as_u64()).map(|n| n as u32),
        timeout_ms: args.get("timeout_ms").and_then(|v| v.as_u64()),
        limit: args
            .get("limit")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize),
        level: str_arg("level"),
        provider: str_arg("provider"),
        action: str_arg("action"),
        spec: str_arg("spec"),
        direction: str_arg("direction"),
        protocol: str_arg("protocol"),
        local_port: str_arg("local_port"),
        schedule: str_arg("schedule"),
        command: str_arg("command"),
        start_time: str_arg("start_time"),
        start_date: str_arg("start_date"),
        password: str_arg("password"),
        group: str_arg("group"),
        user: str_arg("user"),
        confirm: bool_arg("confirm", false),
    };
    let admin_op = |area: &str| -> Result<Command, String> {
        let operation = str_arg("operation")
            .ok_or_else(|| format!("Missing 'operation' for win_{area} (or short '{area}')"))?;
        Ok(Command::WinAdmin {
            area: area.to_string(),
            args: Box::new(admin_from(&operation)),
        })
    };

    match norm.as_str() {
        "win_status" | "status" => Ok(Command::Status),
        "win_doctor" | "doctor" => Ok(Command::Doctor),
        "win_tools" | "tools" => Ok(Command::Tools),
        "win_disk_list" | "disk_list" => Ok(Command::DiskList),
        "win_env_audit" | "env_audit" => Ok(Command::EnvAudit),
        "win_proc_list" | "proc_list" => Ok(Command::ProcList {
            filter: str_arg("filter"),
            limit: u64_arg("limit", 50) as usize,
        }),
        "win_port_map" | "port_map" => Ok(Command::PortMap {
            port: args.get("port").and_then(|v| v.as_u64()).map(|n| n as u16),
            listening_only: bool_arg("listening_only", true),
        }),
        "win_weeder_scan" | "weeder_scan" => Ok(Command::WeederScan),
        "win_weeder_reap" | "weeder_reap" => {
            let pid = args
                .get("pid")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "Missing required integer argument 'pid'".to_string())?
                as u32;
            Ok(Command::WeederReap {
                pid,
                confirm: bool_arg("confirm", false),
            })
        }
        "win_lock_inspect" | "lock_inspect" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::LockInspect {
                path: PathBuf::from(path),
            })
        }
        "win_fs_list" | "fs_list" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsList {
                path: PathBuf::from(path),
                recursive: bool_arg("recursive", false),
                depth: u64_arg("depth", 2) as usize,
            })
        }
        "win_fs_du" | "fs_du" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsDu {
                path: PathBuf::from(path),
                skip_build_dirs: bool_arg("skip_build_dirs", true),
            })
        }
        "win_fs_large" | "fs_large" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsLarge {
                path: PathBuf::from(path),
                min_size_bytes: u64_arg("min_size_bytes", 1_048_576),
                limit: u64_arg("limit", 25) as usize,
                skip_build_dirs: bool_arg("skip_build_dirs", true),
            })
        }
        "win_fs_dups" | "fs_dups" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsDups {
                path: PathBuf::from(path),
                skip_build_dirs: bool_arg("skip_build_dirs", true),
            })
        }
        "win_fs_hash" | "fs_hash" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            let algorithm = str_arg("algorithm").unwrap_or_else(|| "sha256".to_string());
            if algorithm.eq_ignore_ascii_case("sha256") {
                Ok(Command::FsHash {
                    path: PathBuf::from(path),
                })
            } else {
                Ok(Command::FsHashAlgo {
                    path: PathBuf::from(path),
                    algorithm,
                })
            }
        }
        "win_fs_grep" | "fs_grep" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            let query = str_arg("query").ok_or_else(|| "Missing 'query'".to_string())?;
            Ok(Command::FsGrep {
                path: PathBuf::from(path),
                query,
                ext: str_arg("ext"),
                max_matches: u64_arg("max_matches", 100) as usize,
                regex: bool_arg("regex", false),
            })
        }
        "win_fs_backup_write" | "fs_backup_write" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            let content = str_arg("content").ok_or_else(|| "Missing 'content'".to_string())?;
            Ok(Command::FsBackupWrite {
                path: PathBuf::from(path),
                content,
                confirm: bool_arg("confirm", false),
            })
        }
        "win_fs_undo_backup" | "fs_undo_backup" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsUndoBackup {
                path: PathBuf::from(path),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_fs_archive_inspect" | "fs_archive_inspect" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsArchiveInspect {
                path: PathBuf::from(path),
            })
        }
        "win_fs_archive_create" | "fs_archive_create" => {
            let source = str_arg("source").ok_or_else(|| "Missing 'source'".to_string())?;
            let dest_zip = str_arg("dest_zip").ok_or_else(|| "Missing 'dest_zip'".to_string())?;
            Ok(Command::FsArchiveCreate {
                source: PathBuf::from(source),
                dest_zip: PathBuf::from(dest_zip),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_svc_list" | "svc_list" => Ok(Command::SvcList {
            filter: str_arg("filter"),
            state: str_arg("state"),
            limit: u64_arg("limit", 100) as usize,
        }),
        "win_svc_control" | "svc_control" => {
            let name = str_arg("name").ok_or_else(|| "Missing 'name'".to_string())?;
            let action = str_arg("action").ok_or_else(|| "Missing 'action'".to_string())?;
            Ok(Command::SvcControl {
                name,
                action,
                confirm: bool_arg("confirm", false),
            })
        }
        "win_startup_list" | "startup_list" => Ok(Command::StartupList),
        "win_task_list" | "task_list" => Ok(Command::TaskList {
            filter: str_arg("filter"),
            limit: u64_arg("limit", 50) as usize,
        }),
        "win_reg_read" | "reg_read" => {
            let key = str_arg("key").ok_or_else(|| "Missing 'key'".to_string())?;
            Ok(Command::RegRead {
                key,
                value: str_arg("value"),
            })
        }
        "win_reg_write" | "reg_write" => {
            let key = str_arg("key").ok_or_else(|| "Missing 'key'".to_string())?;
            let value = str_arg("value").ok_or_else(|| "Missing 'value'".to_string())?;
            let data = str_arg("data").ok_or_else(|| "Missing 'data'".to_string())?;
            Ok(Command::RegWrite {
                key,
                value,
                reg_type: str_arg("reg_type").unwrap_or_else(|| "REG_SZ".to_string()),
                data,
                confirm: bool_arg("confirm", false),
            })
        }
        "win_event_tail" | "event_tail" => Ok(Command::EventTail {
            channel: str_arg("channel").unwrap_or_else(|| "System".to_string()),
            count: u64_arg("count", 10) as usize,
        }),
        "win_cpu_audit" | "cpu_audit" => Ok(Command::CpuAudit {
            filter: str_arg("filter"),
            min_cpu_seconds: args.get("min_cpu_seconds").and_then(|v| v.as_f64()),
            min_cpu_percent: args.get("min_cpu_percent").and_then(|v| v.as_f64()),
        }),
        "win_thermal_status" | "thermal_status" | "thermal" => Ok(Command::ThermalStatus),
        "win_mft_search" | "mft_search" | "wiztree_search" => {
            let pattern = str_arg("pattern").ok_or_else(|| "Missing 'pattern'".to_string())?;
            Ok(Command::MftSearch {
                pattern,
                path: str_arg("path"),
                search_all: bool_arg("all", false) || bool_arg("search_all", false),
                limit: args
                    .get("limit")
                    .or_else(|| args.get("max_results"))
                    .and_then(|v| v.as_u64())
                    .map(|u| u as usize),
            })
        }
        "win_disk_usage" | "disk_usage" | "wiztree_disk_usage" => {
            let path = str_arg("path").unwrap_or_else(|| "C:\\".to_string());
            Ok(Command::DiskUsageMft {
                path,
                top_n: args
                    .get("top_n")
                    .or_else(|| args.get("top"))
                    .and_then(|v| v.as_u64())
                    .map(|u| u as usize),
            })
        }
        "win_treemap" | "treemap" | "wiztree_treemap" => {
            let path = str_arg("path").unwrap_or_else(|| "C:\\".to_string());
            Ok(Command::TreemapHtml {
                path,
                out_file: str_arg("out").or_else(|| str_arg("out_file")),
            })
        }
        "win_shell_powershell" | "shell_powershell" | "powershell" => {
            let command = str_arg("command").ok_or_else(|| "Missing 'command'".to_string())?;
            Ok(Command::ShellPowershell {
                command,
                working_directory: str_arg("working_directory")
                    .or_else(|| str_arg("cwd"))
                    .map(PathBuf::from),
                timeout_seconds: u64_arg("timeout_seconds", 30),
                max_output_size: u64_arg("max_output_size", 10000) as usize,
                stdin_data: str_arg("stdin_data"),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_shell_cmd" | "shell_cmd" | "cmd" => {
            let command = str_arg("command").ok_or_else(|| "Missing 'command'".to_string())?;
            Ok(Command::ShellCmd {
                command,
                working_directory: str_arg("working_directory")
                    .or_else(|| str_arg("cwd"))
                    .map(PathBuf::from),
                timeout_seconds: u64_arg("timeout_seconds", 30),
                max_output_size: u64_arg("max_output_size", 10000) as usize,
                stdin_data: str_arg("stdin_data"),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_fs_get_attributes" | "fs_get_attributes" | "fs_attributes" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsGetAttributes {
                path: PathBuf::from(path),
            })
        }
        "win_fs_set_attributes" | "fs_set_attributes" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            let Some(obj) = args.get("attributes").and_then(|v| v.as_object()) else {
                return Err("Missing 'attributes' object (e.g. {\"hidden\": true})".to_string());
            };
            let mut attributes = BTreeMap::new();
            for (name, value) in obj {
                let flag = value
                    .as_bool()
                    .ok_or_else(|| format!("Attribute '{name}' must be true or false"))?;
                attributes.insert(name.clone(), flag);
            }
            Ok(Command::FsSetAttributes {
                path: PathBuf::from(path),
                attributes,
                confirm: bool_arg("confirm", false),
            })
        }
        "win_fs_get_dates" | "fs_get_dates" | "fs_dates" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsGetDates {
                path: PathBuf::from(path),
            })
        }
        "win_fs_set_dates" | "fs_set_dates" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsSetDates {
                path: PathBuf::from(path),
                created: str_arg("created"),
                modified: str_arg("modified"),
                accessed: str_arg("accessed"),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_fs_file" | "fs_file" => {
            let operation = str_arg("operation")
                .ok_or_else(|| "Missing 'operation' for win_fs_file".to_string())?;
            let str_list = |k: &str| -> Vec<String> {
                args.get(k)
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let file_paths = if args.get("paths").is_some() {
                str_list("paths")
            } else {
                str_list("file_paths")
            };
            Ok(Command::FsFile {
                args: crate::fileapi::FileOpArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    destination_path: str_arg("destination_path").map(PathBuf::from),
                    content: str_arg("content"),
                    old_string: str_arg("old_string").or_else(|| str_arg("old_str")),
                    new_string: str_arg("new_string").or_else(|| str_arg("new_str")),
                    paths: file_paths.into_iter().map(PathBuf::from).collect(),
                    offset: args
                        .get("offset")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as usize),
                    limit: args
                        .get("limit")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as usize),
                    lines: u64_arg("lines", 10) as usize,
                    replace_all: bool_arg("replace_all", false),
                    overwrite: bool_arg("overwrite", false),
                    create_parents: bool_arg("create_parents", true),
                    ensure_newline: bool_arg("ensure_newline", true),
                    max_file_size_mb: args
                        .get("max_file_size_mb")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(10.0),
                    encoding: str_arg("encoding"),
                    regex_edit: bool_arg("regex", false),
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_fs_dir" | "fs_dir" => {
            let operation = str_arg("operation")
                .ok_or_else(|| "Missing 'operation' for win_fs_dir".to_string())?;
            let exclude = args
                .get("exclude_patterns")
                .or_else(|| args.get("exclude"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            Ok(Command::FsDir {
                args: crate::dirapi::DirOpArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    destination_path: str_arg("destination_path").map(PathBuf::from),
                    recursive: bool_arg("recursive", false),
                    include_hidden: bool_arg("include_hidden", false),
                    create_parents: bool_arg("create_parents", true),
                    exist_ok: bool_arg("exist_ok", true),
                    max_depth: u64_arg("max_depth", 0) as usize,
                    pattern: str_arg("pattern"),
                    exclude_patterns: exclude,
                    overwrite: bool_arg("overwrite", false),
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_fs_search" | "fs_search" => {
            let operation = str_arg("operation")
                .ok_or_else(|| "Missing 'operation' for win_fs_search".to_string())?;
            let str_list = |k: &str| -> Vec<String> {
                args.get(k)
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let default_recursive = matches!(
                operation.as_str(),
                "find_todos" | "find_symbols" | "analyze_project" | "grep_regex"
            );
            Ok(Command::FsSearch {
                args: crate::searchapi::SearchOpArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    path2: str_arg("path2").map(PathBuf::from),
                    search_pattern: str_arg("search_pattern").or_else(|| str_arg("pattern")),
                    case_sensitive: bool_arg("case_sensitive", false),
                    recursive: bool_arg("recursive", default_recursive),
                    include_hidden: bool_arg("include_hidden", false),
                    max_results: u64_arg("max_results", 100) as usize,
                    max_matches: u64_arg("max_matches", 0) as usize,
                    max_lines: u64_arg("max_lines", 100) as usize,
                    start_time: str_arg("start_time"),
                    end_time: str_arg("end_time"),
                    log_levels: str_list("log_levels"),
                    exclude_log_levels: str_list("exclude_log_levels"),
                    regex: bool_arg("regex", false),
                },
            })
        }
        "win_fs_link" | "fs_link" => {
            let operation = str_arg("operation")
                .ok_or_else(|| "Missing 'operation' for win_fs_link".to_string())?;
            Ok(Command::FsLink {
                args: crate::links::LinkOpArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    destination_path: str_arg("destination_path").map(PathBuf::from),
                    link_type: str_arg("link_type").unwrap_or_else(|| "hard".to_string()),
                    recursive: bool_arg("recursive", false),
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_fs_multi_rename" | "fs_multi_rename" | "multi_rename" => {
            let renames = args
                .get("renames")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let from = item.get("from").and_then(|v| v.as_str())?;
                            let to = item.get("to").and_then(|v| v.as_str())?;
                            Some(crate::farops::RenamePair {
                                from: from.to_string(),
                                to: to.to_string(),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let dry_run = if let Some(apply) = args.get("apply").and_then(|v| v.as_bool()) {
                !apply
            } else {
                bool_arg("dry_run", true)
            };
            Ok(Command::FsMultiRename {
                args: crate::farops::RenameArgs {
                    path: str_arg("path").map(PathBuf::from),
                    renames,
                    find: str_arg("find"),
                    replace: str_arg("replace"),
                    filter: str_arg("filter"),
                    recursive: bool_arg("recursive", false),
                    case_sensitive: bool_arg("case_sensitive", false),
                    regex: bool_arg("regex", false),
                    counter_start: u64_arg("counter_start", 0),
                    dry_run,
                    confirm: bool_arg("confirm", false),
                    include_dirs: bool_arg("include_dirs", false),
                    case: str_arg("case"),
                    prefix: str_arg("prefix"),
                    suffix: str_arg("suffix"),
                    undo: bool_arg("undo", false),
                },
            })
        }
        "win_fs_split" | "fs_split" | "split_combine" => {
            let operation = str_arg("operation").ok_or_else(|| {
                "Missing 'operation' for win_fs_split (split or combine)".to_string()
            })?;
            Ok(Command::FsSplit {
                args: crate::farops::SplitArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    destination_path: str_arg("destination_path").map(PathBuf::from),
                    part_size_bytes: u64_arg("part_size_bytes", 0),
                    overwrite: bool_arg("overwrite", false),
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_fs_archive_extract" | "fs_archive_extract" => {
            let archive = str_arg("archive")
                .or_else(|| str_arg("path"))
                .ok_or_else(|| "Missing 'archive' for win_fs_archive_extract".to_string())?;
            let destination = str_arg("destination")
                .or_else(|| str_arg("destination_path"))
                .ok_or_else(|| "Missing 'destination' for win_fs_archive_extract".to_string())?;
            let entries: Vec<String> = args
                .get("entries")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if entries.is_empty() {
                Ok(Command::FsArchiveExtract {
                    archive: PathBuf::from(archive),
                    destination: PathBuf::from(destination),
                    overwrite: bool_arg("overwrite", false),
                    confirm: bool_arg("confirm", false),
                })
            } else {
                Ok(Command::FsArchiveExtractEntries {
                    archive: PathBuf::from(archive),
                    destination: PathBuf::from(destination),
                    entries,
                    overwrite: bool_arg("overwrite", false),
                    confirm: bool_arg("confirm", false),
                })
            }
        }
        "win_fs_hex" | "fs_hex" | "hex_dump" | "read_hex" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            Ok(Command::FsHex {
                args: crate::farops::HexArgs {
                    path: Some(PathBuf::from(path)),
                    offset: u64_arg("offset", 0),
                    length: u64_arg("length", 256) as usize,
                    find: str_arg("find"),
                },
            })
        }
        "win_fs_compare_trees" | "fs_compare_trees" | "compare_directory_trees" => {
            Ok(Command::FsCompareTrees {
                args: crate::farops::CompareTreesArgs {
                    path: str_arg("path").map(PathBuf::from),
                    path2: str_arg("path2").map(PathBuf::from),
                    mode: str_arg("mode").unwrap_or_else(|| "size".to_string()),
                    recursive: bool_arg("recursive", true),
                    max_results: u64_arg("max_results", 500) as usize,
                    include: str_arg("include"),
                    exclude: str_arg("exclude"),
                    slack_secs: u64_arg("slack_secs", 0),
                },
            })
        }
        "win_fs_sync" | "fs_sync" | "sync_trees" => {
            let dry_run = if let Some(apply) = args.get("apply").and_then(|v| v.as_bool()) {
                !apply
            } else {
                bool_arg("dry_run", true)
            };
            Ok(Command::FsSync {
                args: crate::syncops::SyncArgs {
                    path: str_arg("path").map(PathBuf::from),
                    path2: str_arg("path2").map(PathBuf::from),
                    sync_mode: str_arg("sync_mode").unwrap_or_else(|| "update".to_string()),
                    mode: str_arg("mode").unwrap_or_else(|| "mtime".to_string()),
                    recursive: bool_arg("recursive", true),
                    include: str_arg("include"),
                    exclude: str_arg("exclude"),
                    slack_secs: u64_arg("slack_secs", 0),
                    dry_run,
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_fs_archive_list" | "fs_archive_list" => {
            let archive = str_arg("archive")
                .or_else(|| str_arg("path"))
                .ok_or_else(|| "Missing 'archive' for win_fs_archive_list".to_string())?;
            Ok(Command::FsArchiveList {
                archive: PathBuf::from(archive),
            })
        }
        "win_fs_compress" | "fs_compress" => {
            let operation = str_arg("operation").ok_or_else(|| {
                "Missing 'operation' for win_fs_compress (compress or decompress)".to_string()
            })?;
            let source = str_arg("source")
                .or_else(|| str_arg("path"))
                .ok_or_else(|| "Missing 'source' for win_fs_compress".to_string())?;
            let destination = str_arg("destination")
                .or_else(|| str_arg("destination_path"))
                .ok_or_else(|| "Missing 'destination' for win_fs_compress".to_string())?;
            Ok(Command::FsCompress {
                operation,
                format: str_arg("format").unwrap_or_default(),
                source: PathBuf::from(source),
                destination: PathBuf::from(destination),
                overwrite: bool_arg("overwrite", false),
                confirm: bool_arg("confirm", false),
            })
        }
        "win_json" | "json" => {
            let operation = str_arg("operation")
                .ok_or_else(|| "Missing 'operation' for win_json".to_string())?;
            Ok(Command::WinJson {
                args: crate::jsonops::JsonOpArgs {
                    operation,
                    path: str_arg("path").map(PathBuf::from),
                    value: args.get("value").cloned(),
                    patch: args.get("patch").cloned(),
                    text: str_arg("text"),
                    compact: bool_arg("compact", false),
                    confirm: bool_arg("confirm", false),
                },
            })
        }
        "win_sys_query" | "sys_query" => admin_op("sys_query"),
        "win_proc_mgmt" | "proc_mgmt" => admin_op("proc_mgmt"),
        "win_env_vars" | "env_vars" => admin_op("env_vars"),
        "win_firewall" | "firewall" => admin_op("firewall"),
        "win_acl" | "acl" => admin_op("acl"),
        "win_task_admin" | "task_admin" => admin_op("task_admin"),
        "win_reg_admin" | "reg_admin" => admin_op("reg_admin"),
        "win_event_admin" | "event_admin" => admin_op("event_admin"),
        "win_apps" | "apps" => admin_op("apps"),
        "win_accounts" | "accounts" => admin_op("accounts"),
        other => Err(format!("Unknown WinCraft MCP tool: {other}")),
    }
}

/// Tool objects for MCP `tools/list` and the suite shell palette/coverage.
pub fn tools_json() -> Vec<Value> {
    tools_catalog()
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "annotations": {
                    "readOnlyHint": t.read_only,
                    "destructiveHint": t.confirm_gated,
                    "domain": t.domain,
                },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Target file or directory path" },
                        "pattern": { "type": "string", "description": "Wildcard pattern for MFT file search (e.g. *.pdf)" },
                        "all": { "type": "boolean", "description": "Search all connected fixed NTFS drives" },
                        "top": { "type": "integer", "description": "Top N largest files or extensions" },
                        "out": { "type": "string", "description": "Output path for treemap HTML" },
                        "filter": { "type": "string", "description": "Optional name/substring filter" },
                        "query": { "type": "string", "description": "Search query for win_fs_grep" },
                        "pid": { "type": "integer", "description": "Process ID for win_weeder_reap" },
                        "port": { "type": "integer", "description": "Port filter for win_port_map" },
                        "name": { "type": "string", "description": "Service name for win_svc_control" },
                        "action": { "type": "string", "description": "start | stop | restart" },
                        "key": { "type": "string", "description": "Registry key path" },
                        "value": { "type": "string", "description": "Registry value name, env var value, or any JSON value for win_json write" },
                        "data": { "type": "string", "description": "Registry value data" },
                        "channel": { "type": "string", "description": "Event log channel (System or Application)" },
                        "min_cpu_seconds": { "type": "number", "description": "Minimum cumulative CPU seconds threshold for audit" },
                        "min_cpu_percent": { "type": "number", "description": "Minimum instantaneous CPU percent threshold for audit" },
                        "command": { "type": "string", "description": "Command line for win_shell_powershell / win_shell_cmd" },
                        "working_directory": { "type": "string", "description": "Optional working directory for shell commands" },
                        "timeout_seconds": { "type": "integer", "description": "Hard timeout 1-300 seconds (default 30)" },
                        "max_output_size": { "type": "integer", "description": "Truncate stdout/stderr at this many characters (default 10000)" },
                        "stdin_data": { "type": "string", "description": "Optional data piped to stdin" },
                        "attributes": { "type": "object", "description": "Attribute changes for win_fs_set_attributes: readonly, hidden, system, archive, temporary, offline, encrypted -> boolean" },
                        "created": { "type": "string", "description": "Creation timestamp for win_fs_set_dates (RFC 3339 or YYYY-MM-DD HH:MM:SS local)" },
                        "modified": { "type": "string", "description": "Modification timestamp for win_fs_set_dates" },
                        "accessed": { "type": "string", "description": "Access timestamp for win_fs_set_dates" },
                        "operation": { "type": "string", "description": "Operation name for win_fs_file / win_fs_dir / win_fs_search" },
                        "destination_path": { "type": "string", "description": "Destination for move/copy/copy_tree/move_directory" },
                        "content": { "type": "string", "description": "File content for write_file / append_file" },
                        "old_string": { "type": "string", "description": "Text to replace for edit_file (alias old_str)" },
                        "new_string": { "type": "string", "description": "Replacement for edit_file (alias new_str)" },
                        "paths": { "type": "array", "items": { "type": "string" }, "description": "File paths for read_multiple_files" },
                        "offset": { "type": "integer", "description": "0-based line offset for read_file_lines" },
                        "limit": { "type": "integer", "description": "Line limit for read_file_lines" },
                        "lines": { "type": "integer", "description": "Number of lines for head_file / tail_file (default 10)" },
                        "replace_all": { "type": "boolean", "description": "edit_file: replace every occurrence (default false: first only)" },
                        "overwrite": { "type": "boolean", "description": "Allow replacing an existing destination" },
                        "create_parents": { "type": "boolean", "description": "Create missing parent directories (default true)" },
                        "ensure_newline": { "type": "boolean", "description": "append_file: add a newline if the file does not end with one (default true)" },
                        "exist_ok": { "type": "boolean", "description": "create_directory: succeed when the directory already exists (default true)" },
                        "max_depth": { "type": "integer", "description": "directory_tree depth (default 3) or list_directory depth (default 2)" },
                        "search_pattern": { "type": "string", "description": "Text/glob/pattern for count_pattern, search_files (filename glob), find_symbols (filter); alias pattern" },
                        "exclude_patterns": { "type": "array", "items": { "type": "string" }, "description": "directory_tree: glob patterns to exclude" },
                        "path2": { "type": "string", "description": "Second file for compare_files" },
                        "case_sensitive": { "type": "boolean", "description": "count_pattern: case-sensitive match" },
                        "recursive": { "type": "boolean", "description": "Search/walk subdirectories" },
                        "include_hidden": { "type": "boolean", "description": "Include dot-prefixed entries" },
                        "max_results": { "type": "integer", "description": "Cap for search_files / find_todos / find_symbols / analyze_project" },
                        "max_matches": { "type": "integer", "description": "compare_files diff line cap (default 200)" },
                        "max_lines": { "type": "integer", "description": "extract_log_lines line cap (default 100)" },
                        "start_time": { "type": "string", "description": "extract_log_lines: ISO timestamp lower bound" },
                        "end_time": { "type": "string", "description": "extract_log_lines: ISO timestamp upper bound" },
                        "log_levels": { "type": "array", "items": { "type": "string" }, "description": "extract_log_lines: include lines containing any level (e.g. ERROR)" },
                        "exclude_log_levels": { "type": "array", "items": { "type": "string" }, "description": "extract_log_lines: drop lines containing any level" },
                        "link_type": { "type": "string", "description": "win_fs_link create_link: hard | symlink | junction (default hard)" },
                        "renames": { "type": "array", "items": { "type": "object", "properties": { "from": { "type": "string" }, "to": { "type": "string" } } }, "description": "win_fs_multi_rename: explicit from/to pairs (relative to path)" },
                        "find": { "type": "string", "description": "win_fs_multi_rename: substring to find in file names" },
                        "replace": { "type": "string", "description": "win_fs_multi_rename: replacement for find (may be empty)" },
                        "filter": { "type": "string", "description": "win_fs_multi_rename: glob filter on file names (e.g. *.log)" },
                        "dry_run": { "type": "boolean", "description": "win_fs_multi_rename: preview only (default true; pass false or apply=true to rename, needs confirm=true)" },
                        "apply": { "type": "boolean", "description": "win_fs_multi_rename: convenience opposite of dry_run" },
                        "part_size_bytes": { "type": "integer", "description": "win_fs_split split: bytes per part (default 10 MB)" },
                        "length": { "type": "integer", "description": "win_fs_hex: bytes to dump (default 256, max 65536)" },
                        "find": { "type": "string", "description": "win_fs_hex: byte text to search for from offset; dump starts at the match (match_offset, null if not found)" },
                        "mode": { "type": "string", "description": "win_fs_compare_trees / win_fs_sync: size | mtime | hash" },
                        "include": { "type": "string", "description": "win_fs_compare_trees / win_fs_sync: glob include on names or relative paths" },
                        "exclude": { "type": "string", "description": "win_fs_compare_trees / win_fs_sync: glob exclude" },
                        "slack_secs": { "type": "integer", "description": "win_fs_compare_trees / win_fs_sync: mtime slack in seconds" },
                        "sync_mode": { "type": "string", "description": "win_fs_sync: update | mirror | two_way (default update)" },
                        "include_dirs": { "type": "boolean", "description": "win_fs_multi_rename: also rename directories" },
                        "prefix": { "type": "string", "description": "win_fs_multi_rename: prefix (tokens {n} {date} {time} {parent})" },
                        "suffix": { "type": "string", "description": "win_fs_multi_rename: suffix before the extension" },
                        "case": { "type": "string", "description": "win_fs_multi_rename: lower | upper | title" },
                        "undo": { "type": "boolean", "description": "win_fs_multi_rename: reverse the last rename from the undo sidecar" },
                        "archive": { "type": "string", "description": "Archive path for win_fs_archive_extract / win_fs_archive_list (alias path)" },
                        "entries": { "type": "array", "items": { "type": "string" }, "description": "win_fs_archive_extract: extract only these entry names (omit for all)" },
                        "destination": { "type": "string", "description": "Extraction directory (win_fs_archive_extract) or destination path (win_fs_compress, admin exports)" },
                        "source": { "type": "string", "description": "Source path for win_fs_compress" },
                        "format": { "type": "string", "description": "win_fs_compress: zip | tar | gztar (default inferred from extension)" },
                        "algorithm": { "type": "string", "description": "win_fs_hash: sha256 (default) | sha1 | md5" },
                        "text": { "type": "string", "description": "win_json extract_from_text: arbitrary text to scan" },
                        "patch": { "type": "object", "description": "win_json patch: RFC 7386 merge patch object" },
                        "compact": { "type": "boolean", "description": "win_json write/patch/format: emit compact JSON instead of pretty" },
                        "encoding": { "type": "string", "description": "win_fs_file: text encoding utf-8 (default), latin-1, cp1252, utf-16le, utf-16be" },
                        "regex": { "type": "boolean", "description": "win_fs_file edit: old_string is a regex; win_fs_grep / win_fs_multi_rename / win_fs_search: regex mode" },
                        "counter_start": { "type": "integer", "description": "win_fs_multi_rename: first value for {n} counter tokens (default 1)" },
                        "host": { "type": "string", "description": "sys_query test_port: host name or IP" },
                        "timeout_ms": { "type": "integer", "description": "sys_query test_port: connect timeout in milliseconds (default 2000)" },
                        "level": { "type": "string", "description": "event_admin query: critical | error | warning | information | verbose" },
                        "provider": { "type": "string", "description": "event_admin query: provider name filter" },
                        "scope": { "type": "string", "description": "env_vars: user (default) | machine" },
                        "spec": { "type": "string", "description": "acl grant/revoke: icacls permission spec (e.g. DOMAIN\\user:R)" },
                        "direction": { "type": "string", "description": "firewall add: inbound | outbound (default inbound)" },
                        "protocol": { "type": "string", "description": "firewall add: TCP | UDP | Any (default TCP)" },
                        "local_port": { "type": "string", "description": "firewall add: local port(s), digits/commas/dashes" },
                        "schedule": { "type": "string", "description": "task_admin create: ONCE | DAILY | WEEKLY | MONTHLY | HOURLY | ONLOGON | ONSTART | ONIDLE (default ONCE)" },
                        "start_time": { "type": "string", "description": "task_admin create: HH:MM start time (default 09:00)" },
                        "start_date": { "type": "string", "description": "task_admin create: YYYY/MM/DD start date" },
                        "password": { "type": "string", "description": "accounts add_user/set_password: account password" },
                        "group": { "type": "string", "description": "accounts group_members/manage_group: group name" },
                        "user": { "type": "string", "description": "accounts manage_group: user name to add or remove" },
                        "confirm": { "type": "boolean", "description": "Required true for mutating verbs" }
                    }
                }
            })
        })
        .collect()
}
