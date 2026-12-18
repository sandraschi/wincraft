# WinCraft — Tools Reference (46 Tools)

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
| `win_fs_grep` | `fs-grep` | `fileops` | Yes | No | Search text files while skipping binaries and build dirs. |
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
| `win_fs_file` | `file --op <op>` | `files` | **No** (read ops are read-only) | **Yes** for mutating ops | filesystem-mcp `file_ops` port. Operations: `read_file`, `write_file`, `edit_file`, `delete_file`, `move_file`, `copy_file`, `file_exists`, `get_file_info`, `read_file_lines`, `read_multiple_files`, `head_file`, `tail_file`, `append_file`, `touch_file`, `undo_edit`. Atomic LF writes + per-path lock + `.bak`; mutating ops need `confirm=true`. |
| `win_fs_dir` | `dir --op <op>` | `files` | **No** (list/tree/find_empty are read-only) | **Yes** for mutating ops | filesystem-mcp `dir_ops` port. Operations: `list_directory`, `create_directory`, `remove_directory`, `directory_tree`, `find_empty_directories`, `copy_tree`, `move_directory`. |
| `win_fs_search` | `search --op <op>` | `files` | Yes | No | filesystem-mcp `search_ops` port. Operations: `count_pattern`, `search_files` (filename glob), `compare_files` (unified diff), `extract_log_lines`, `find_todos`, `find_symbols`, `validate_json`, `analyze_project`. |
| `win_fs_link` | `link --op <op>` | `files` | **No** (read ops are read-only) | **Yes** for create_link / delete_link | FAR links: `create_link` (`link_type`: hard, symlink, junction; `path` target, `destination_path` new link), `read_link`, `delete_link` (removes the link only; refuses non-links), `link_info` (kind, nlink, link_target), `find_hardlinked` (groups by volume serial + file index). Symlinks need Administrator or Developer Mode; junctions use `mklink /J`; hard links need the same NTFS/ReFS volume. `fs_list` / `get_file_info` also carry `nlink`, `is_symlink`, `link_target`. |
| `win_fs_multi_rename` | `rename ...` | `files` | **No** (dry run is harmless) | **Yes** when `dry_run=false` / `apply=true` | FAR multi-rename: rule (`find`, `replace`, optional `filter` glob, `case_sensitive`) or explicit `renames: [{from,to}]`; `dry_run` defaults true and returns a preview plan with conflict flags; applying uses two-phase staging (swaps work) and refuses conflicts. |
| `win_fs_split` | `split --op <op>` | `files` | **No** | **Yes** | `split`: writes `<name>.partNNN` parts (default 10 MB); `combine`: joins parts to `destination_path` (default the base path, overwriting it). `overwrite=true` replaces existing parts/destination. |
| `win_fs_hex` | `hex` | `files` | Yes | No | Hex + ASCII dump: `offset` (default 0), `length` (default 256, max 65536), optional `find` byte text (streamed search from `offset`; dump starts at `match_offset`, null when absent). Returns `hex` text, `rows`, `file_size`, `has_more`, `next_offset`, `match_offset`. |
| `win_fs_compare_trees` | `compare-trees` | `files` | Yes | No | Compare two directory trees (`path`, `path2`) with `mode`: `size` (default), `mtime` or `hash` (SHA-256); reports `only_in_left`, `only_in_right`, `different`, `identical`. |
| `win_fs_archive_extract` | `fs-archive-extract --archive F --destination D` | `files` | **No** | **Yes** | Extract an archive: ZIP natively (enclosed-name traversal guard, `overwrite` or skip existing), `.rar` / `.7z` / tar through `7z.exe` when installed, else Windows `tar.exe` (bsdtar). `confirm=true` required. |
