# WinCraft — Tools Reference (60 Tools)

Every tool is available over stdio MCP (`win_<name>` or `win.<name>`) and via the `wincraft` CLI (`wincraft <kebab-verb>`).

## Global CLI Output, Pagination, Sort, Filter & Export Flags

| Flag | Default | Description |
|---|---|---|
| `--format <FMT>` | `cards` | Output mode: `cards` (default), `list`, `json`, `csv`, `md`, `txt` |
| `--json` | `false` | Shorthand for `--format json` |
| `--query-filter <TEXT>` | `""` | Filter rows by case-insensitive substring across any column |
| `--sort-col <INDEX>` | `0` | Sort by 0-based column index (numeric-aware) |
| `--desc` | `false` | Sort descending instead of ascending |
| `--page <N>` | `1` | 1-based page number |
| `--page-size <N>` | `25` | Rows per page (`0` = all rows) |
| `--export <PATH>` | None | Export full filtered/sorted dataset to `.csv`, `.md`, `.txt`, or `.json` |

| Tool | CLI Verb | Domain | Read-Only | Confirm Gate | Description |
|---|---|---|---|---|---|
| `win_status` | `status` | `system` | Yes | No | Host overview: disks, process count, weeder count, dead PATH count. |
| `win_doctor` | `doctor` | `system` | Yes | No | Check Restart Manager FFI, `sc.exe`, `reg.exe`, `wevtutil.exe`, `robocopy.exe`, `Rar.exe`, `7z.exe`, and Sysinternals cache. |
| `win_disk_list` | `disk-list` | `system` | Yes | No | Enumerate logical volumes (`A:`..`Z:`) via Win32 `GetDiskFreeSpaceExW`. |
| `win_env_audit` | `env-audit` | `system` | Yes | No | Audit `PATH` for dead/missing directories and duplicate entries. |
| `win_proc_list` | `proc-list` | `processes` | Yes | No | List running processes sorted by memory with protected status. |
| `win_port_map` | `port-map` | `processes` | Yes | No | Map TCP/UDP ports to PIDs and correlate with `WEBAPP_PORTS.md`. |
| `win_weeder_scan` | `weeder-scan` | `weeder` | Yes | No | Detect orphaned cargo test binaries, headless engines, and runaway workers. |
| `win_weeder_reap` | `weeder-reap` | `weeder` | **No** | **Yes** | Terminate a non-protected PID (`confirm=true`). |
| `win_lock_inspect` | `lock-inspect` | `fileops` | Yes | No | Query Win32 Restart Manager (`rstrtmgr.dll`) for processes locking a file/folder. |
| `win_fs_list` | `fs-list` | `fileops` | Yes | No | List directory contents with depth control. |
| `win_fs_du` | `fs-du` | `fileops` | Yes | No | Recursive directory disk usage + top file extensions. |
| `win_fs_large` | `fs-large` | `fileops` | Yes | No | Find largest files above byte threshold. |
| `win_fs_dups` | `fs-dups` | `fileops` | Yes | No | 3-stage streaming SHA-256 duplicate file finder. |
| `win_fs_hash` | `fs-hash` | `fileops` | Yes | No | Compute streaming FIPS 180-4 SHA-256 digest of a file. |
| `win_fs_grep` | `fs-grep` | `fileops` | Yes | No | Search text files while skipping binaries and build dirs. Pass `regex=true` (CLI `--regex`) to treat `query` as a case-insensitive regular expression. |
| `win_fs_backup_write` | `fs-backup-write` | `fileops` | **No** | **Yes** | Write file after creating a timestamped `.bak` backup (`confirm=true`). |
| `win_fs_undo_backup` | `fs-undo-backup` | `fileops` | **No** | **Yes** | Restore the most recent `.bak` backup for a file (`confirm=true`). |
| `win_fs_archive_inspect` | `fs-archive-inspect` | `fileops` | Yes | No | Inspect entries and compression ratios inside a `.zip` archive. |
| `win_fs_archive_create` | `fs-archive-create` | `fileops` | **No** | **Yes** | Create a deflated `.zip` archive from a file or directory (`confirm=true`). |
| `win_svc_list` | `svc-list` | `sysadmin` | Yes | No | List Windows services with state and PID. |
| `win_svc_control` | `svc-control` | `sysadmin` | **No** | **Yes** | Start, stop, or restart a service via `sc.exe` with NSSM detection (`confirm=true`). |
| `win_startup_list` | `startup-list` | `sysadmin` | Yes | No | List startup autoruns across `HKCU`/`HKLM` Run keys and Startup folder. |
| `win_task_list` | `task-list` | `sysadmin` | Yes | No | List Windows Scheduled Tasks (`schtasks`). |
| `win_reg_read` | `reg-read` | `sysadmin` | Yes | No | Read values and subkeys from a Registry key. |
| `win_reg_write` | `reg-write` | `sysadmin` | **No** | **Yes** | Write an `HKCU` Registry value after exporting a `.reg` backup (`confirm=true`). |
| `win_event_tail` | `event-tail` | `sysadmin` | Yes | No | Tail recent critical/error/warning events from Windows Event Logs. |
| `win_cpu_audit` | `cpu-audit` | `system` | Yes | No | Audit CPU hoggers by cumulative CPU seconds and instantaneous percent. |
| `win_thermal_status` | `thermal` | `system` | Yes | No | Host CPU and thermal readings. |
| `win_mft_search` | `mft-search` | `storage` | Yes | No | Sub-second NTFS MFT wildcard file search (`--pattern`, `--path`, `--all`, `--limit`). |
| `win_disk_usage` | `disk-usage` | `storage` | Yes | No | MFT-based disk space consumption and extension summary (`--path`, `--top`). |
| `win_treemap` | `treemap` | `storage` | Yes | No | Self-contained interactive D3 cushion treemap HTML (`--path`, `--out`). |
| `win_shell_powershell` | `shell --shell powershell` | `shell` | **No** | **Yes** | Run a PowerShell command (`--command`, `--cwd`, `--timeout` 1-300 s, `--max-output`, `--stdin`, `confirm=true`). Returns stdout, stderr, exit_code, timed_out, execution_time_ms, truncated. |
| `win_shell_cmd` | `shell --shell cmd` | `shell` | **No** | **Yes** | Run a cmd.exe command with the same options and result shape. |
| `win_fs_get_attributes` | `fs-attributes --path P` | `files` | Yes | No | Read NTFS attributes (readonly, hidden, system, archive, temporary, offline, encrypted) plus type/size. |
| `win_fs_set_attributes` | `fs-attributes --path P --set NAME=true|false` | `files` | **No** | **Yes** | Set named attributes, preserve the rest (`confirm=true`). |
| `win_fs_get_dates` | `fs-dates --path P` | `files` | Yes | No | Read created/modified/accessed timestamps (RFC 3339 UTC). |
| `win_fs_set_dates` | `fs-dates --path P --modified T` | `files` | **No** | **Yes** | Set any of created/modified/accessed (RFC 3339 or `YYYY-MM-DD HH:MM:SS` local), `confirm=true`. |
| `win_fs_file` | `file --op <op>` | `files` | **No** (read ops are read-only) | **Yes** for mutating ops | filesystem-mcp `file_ops` port. Operations: `read_file`, `write_file`, `edit_file`, `delete_file`, `move_file`, `copy_file`, `file_exists`, `get_file_info`, `read_file_lines`, `read_multiple_files`, `head_file`, `tail_file`, `append_file`, `touch_file`, `undo_edit`, `lock_status`. Text ops take `encoding` (`utf-8`, `latin-1`, `cp1252`, `utf-16le`, `utf-16be`); `edit_file` takes `regex=true` (`$1` groups). `lock_status` lists in-process write-lock paths and prunes idle entries. Atomic LF writes + per-path lock + `.bak`; mutating ops need `confirm=true`. |
| `win_fs_dir` | `dir --op <op>` | `files` | **No** (list/tree/find_empty are read-only) | **Yes** for mutating ops | filesystem-mcp `dir_ops` port. Operations: `list_directory`, `create_directory`, `remove_directory`, `directory_tree`, `find_empty_directories`, `copy_tree`, `move_directory`. |
| `win_fs_search` | `search --op <op>` | `files` | Yes | No | filesystem-mcp `search_ops` port. Operations: `count_pattern`, `grep_regex`, `search_files` (filename glob), `compare_files` (unified diff), `extract_log_lines`, `find_todos`, `find_symbols`, `validate_json`, `validate_config` (`.json` / `.toml`; YAML returns explicit unsupported), `run_linter` (`.py` via ruff or py_compile, `.ts`/`.js` via biome if on PATH, `.rs` skipped to stay read-only), `analyze_project`. `count_pattern` takes `regex=true` (CLI `--regex`). |
| `win_fs_link` | `link --op <op>` | `files` | **No** (read ops are read-only) | **Yes** for create_link / delete_link | FAR links: `create_link` (`link_type`: hard, symlink, junction; `path` target, `destination_path` new link), `read_link`, `delete_link` (removes the link only; refuses non-links), `link_info` (kind, nlink, link_target), `find_hardlinked` (groups by volume serial + file index). Symlinks need Administrator or Developer Mode; junctions use `mklink /J`; hard links need the same NTFS/ReFS volume. `fs_list` / `get_file_info` also carry `nlink`, `is_symlink`, `link_target`. |
| `win_fs_multi_rename` | `rename ...` | `files` | **No** (dry run is harmless) | **Yes** when `dry_run=false` / `apply=true` | Multi-rename: rule (`find`, `replace`, optional `filter` glob, `case_sensitive`, `regex`, `counter_start`, `prefix`, `suffix`, `case` lower/upper/title, `include_dirs`) or explicit `renames: [{from,to}]`; templates support `{n}`, `{n:03}`, `{date}`, `{time}`, `{parent}`; `dry_run` defaults true; applying writes `.wincraft-rename-undo.json`; `undo=true` reverses that log. CLI: `--regex`, `--counter-start N`, `--prefix`, `--suffix`, `--case`, `--include-dirs`, `--undo`. |
| `win_fs_split` | `split --op <op>` | `files` | **No** | **Yes** | `split`: writes `<name>.partNNN` parts (default 10 MB); `combine`: joins parts to `destination_path` (default the base path, overwriting it). `overwrite=true` replaces existing parts/destination. |
| `win_fs_hex` | `hex` | `files` | Yes | No | Hex + ASCII dump: `offset` (default 0), `length` (default 256, max 65536), optional `find` byte text (streamed search from `offset`; dump starts at `match_offset`, null when absent). Returns `hex` text, `rows`, `file_size`, `has_more`, `next_offset`, `match_offset`. |
| `win_fs_compare_trees` | `compare-trees` | `files` | Yes | No | Compare two directory trees (`path`, `path2`) with `mode`: `size` (default), `mtime` or `hash` (SHA-256); reports orphans (`only_in_left` / `only_in_right`), `different` with `newer` (`newer_left` / `newer_right` / `same_time`), `identical`. Filters: `include`, `exclude`, `slack_secs`, `recursive`. |
| `win_fs_sync` | `sync` | `files` | **No** (dry run is harmless) | **Yes** when `dry_run=false` / `apply=true` | Sync folders: `sync_mode` `update` (copy left to right, keep right extras), `mirror` (make right match left; deletions listed first), `two_way` (copy newer both ways; same-time conflicts skipped). Compare criterion `mode` size/mtime/hash plus include/exclude/slack. Dry-run default; apply copies with a timestamped `.bak` before overwrite or delete. |
| `win_fs_archive_extract` | `fs-archive-extract --archive F --destination D` | `files` | **No** | **Yes** | Extract an archive: ZIP natively (enclosed-name traversal guard, `overwrite` or skip existing), `.rar` / `.7z` / tar through `7z.exe` when installed, else Windows `tar.exe` (bsdtar). `confirm=true` required. Pass `entries: ["name", ...]` (CLI `--entries a,b`) to extract only those entries. |
| `win_fs_archive_list` | `fs-archive-list --archive F` | `files` | Yes | No | List archive entries: ZIP natively (names, sizes, compressed sizes); RAR/7z via `7z l -slt` when installed, else tar via `tar -tf` (names only). |
| `win_fs_compress` | `compress --op compress\|decompress --archive-format zip\|tar\|gztar --source S --destination D` | `files` | **No** | **Yes** | zip via native create/extract, tar/gztar via Windows `tar.exe`; `overwrite` required to replace existing destination. |
| `win_json` | `json --op read\|validate\|format\|write\|patch\|extract_from_text` | `files` | **No** (write/patch mutating) | **Yes** for write/patch | JSON read summary, validate, pretty/compact format, write (atomic `.bak`), RFC 7386 merge patch, extract first JSON value from arbitrary text. `value` / `patch` accept any JSON; CLI takes JSON strings. |
| `win_sys_query` | `admin --area sys_query --op <op>` | `system` | Yes | No | `info` (OS/CPU/RAM/uptime), `memory`, `network` (adapters IP/DNS/gateway), `performance` snapshot, `health` (Rust-side checks: volumes, disk headroom, process visibility, PATH health), `test_port` (`--host --port --timeout-ms`), `wmi_query` (`--query` WQL, `--limit`). |
| `win_proc_mgmt` | `admin --area proc_mgmt --op <op>` | `processes` | **No** (kill mutating) | **Yes** for kill | `info --pid`, `resources --limit` (top by CPU with working set), `kill --pid --confirm` (same protected allowlist as the RAM Weeder). |
| `win_env_vars` | `admin --area env_vars --op list\|get\|set\|delete --scope user\|machine` | `system` | **No** (set/delete mutating) | **Yes** for set/delete | Environment variables per scope (`list`, `get --name`, `set --name --value`, `delete --name`). |
| `win_firewall` | `admin --area firewall --op list\|add\|delete\|diag` | `network` | **No** (add/delete mutating) | **Yes** for add/delete | `list [--query substr] [--limit]`, `add --name [--direction --action --protocol --local-port]`, `delete --name`, `diag` (ipconfig / route / DNS text). |
| `win_acl` | `admin --area acl --op get\|grant\|revoke\|inheritance --path P` | `files` | **No** (mutating ops) | **Yes** for grant/revoke/inheritance | icacls output; `grant/revoke --spec`, `inheritance --action enable\|disable\|remove`. |
| `win_task_admin` | `admin --area task_admin --op create\|delete\|run --name N` | `system` | **No** | **Yes** | `create --command C [--schedule ONCE\|DAILY\|WEEKLY\|MONTHLY\|HOURLY\|ONLOGON\|ONSTART\|ONIDLE] [--start-time HH:MM] [--start-date YYYY/MM/DD]`, `delete`, `run`. List with `win_task_list`. |
| `win_reg_admin` | `admin --area reg_admin --op list_keys\|delete\|export\|import --key K` | `system` | **No** (mutating ops) | **Yes** for delete/export/import | `list_keys` (subkeys), `delete --key [--name value]` (value or key), `export --destination file.reg`, `import --path file.reg`. Read/write single values via `win_reg_read` / `win_reg_write`. |
| `win_event_admin` | `admin --area event_admin --op query\|list_channels\|export\|clear` | `system` | **No** (export/clear mutating) | **Yes** for export/clear | `query [--channel] [--level critical\|error\|warning\|information\|verbose] [--provider] [--limit]`, `list_channels`, `export --destination file.evtx`, `clear [--destination backup.evtx]`. |
| `win_apps` | `admin --area apps --op list\|uninstall` | `system` | **No** (uninstall mutating) | **Yes** for uninstall | `list [--query substr] [--limit]` installed programs from uninstall registry keys; `uninstall --name` finds the exact DisplayName and starts its Quiet/UninstallString via cmd in the background. |
| `win_accounts` | `admin --area accounts --op <op>` | `system` | **No** (mutating ops) | **Yes** for mutations | `list_users`, `list_groups`, `group_members --group G`, `add_user --name --password`, `remove_user --name`, `set_password --name --password`, `manage_group --group --user --action add\|remove` (net.exe). |
