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
            Ok(Command::FsHash {
                path: PathBuf::from(path),
            })
        }
        "win_fs_grep" | "fs_grep" => {
            let path = str_arg("path").ok_or_else(|| "Missing 'path'".to_string())?;
            let query = str_arg("query").ok_or_else(|| "Missing 'query'".to_string())?;
            Ok(Command::FsGrep {
                path: PathBuf::from(path),
                query,
                ext: str_arg("ext"),
                max_matches: u64_arg("max_matches", 100) as usize,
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
                        "value": { "type": "string", "description": "Registry value name" },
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
                        "confirm": { "type": "boolean", "description": "Required true for mutating verbs" }
                    }
                }
            })
        })
        .collect()
}
