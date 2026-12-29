# WinCraft Command & MCP Tool Catalog

Last reviewed: 2026-12-29

Generated from `wincraft tools --json` (60 tools). Every tool ID below has a matching `@id` row in `i18n/en.tsv`.

| Command ID | Domain | Read-Only | Confirm-Gated | Description |
|---|---|---|---|---|
| `win_status` | system | yes | no | Host summary: version, read-only state, disk volumes, process count, and PATH health. |
| `win_doctor` | system | yes | no | Verify native Restart Manager FFI, Windows admin binaries (sc, reg, wevtutil, robocopy), and Sysinternals cache. |
| `win_disk_list` | system | yes | no | List logical disk volumes (A:..Z:) with free/used/total GB via Win32 GetDiskFreeSpaceExW. |
| `win_env_audit` | system | yes | no | Audit PATH environment variable for dead/missing directories and duplicate entries. |
| `win_proc_list` | processes | yes | no | List running Windows processes sorted by memory usage with protected-process classification. |
| `win_port_map` | processes | yes | no | Map active TCP/UDP ports to owning PIDs and correlate with fleet WEBAPP_PORTS.md assignments. |
| `win_weeder_scan` | weeder | yes | no | Scan for orphaned cargo test binaries, stale headless engines, and runaway workers holding RAM. |
| `win_weeder_reap` | weeder | no | yes | Terminate a non-protected process by PID (requires confirm=true; refuses protected system processes). |
| `win_lock_inspect` | fileops | yes | no | Who locks this file or directory? Queries Windows Restart Manager (rstrtmgr.dll) for locking PIDs. |
| `win_fs_list` | fileops | yes | no | List directory contents with depth control, sizes, and modified timestamps. |
| `win_fs_du` | fileops | yes | no | Fast recursive directory disk usage breakdown + top file extensions. |
| `win_fs_large` | fileops | yes | no | Find largest files exceeding a byte threshold (optionally skipping build dirs). |
| `win_fs_dups` | fileops | yes | no | 3-stage streaming duplicate file detector (size -> 4KB SHA-256 prefix -> full 64KB streaming SHA-256). |
| `win_fs_hash` | fileops | yes | no | Compute streaming FIPS 180-4 SHA-256 digest and byte size of a file. |
| `win_fs_grep` | fileops | yes | no | Search text files for a substring (or regex when regex=true) while skipping binary files and build directories. |
| `win_fs_backup_write` | fileops | no | yes | Write a file safely with mandatory timestamped .bak backup creation if the file exists (confirm=true). |
| `win_fs_undo_backup` | fileops | no | yes | Restore the most recent .bak backup for a file (confirm=true). |
| `win_fs_archive_inspect` | fileops | yes | no | Inspect entries and compression ratios inside a .zip archive. |
| `win_fs_archive_create` | fileops | no | yes | Create a deflated .zip archive from a file or directory (confirm=true). |
| `win_svc_list` | sysadmin | yes | no | List Windows services with state and PID. |
| `win_svc_control` | sysadmin | no | yes | Start, stop, or restart a Windows service via sc.exe with NSSM-safe detection (confirm=true). |
| `win_startup_list` | sysadmin | yes | no | List Windows startup autorun entries across HKCU/HKLM Run keys and Startup folders. |
| `win_task_list` | sysadmin | yes | no | List Windows Scheduled Tasks via schtasks. |
| `win_reg_read` | sysadmin | yes | no | Read values and subkeys from a Windows Registry key. |
| `win_reg_write` | sysadmin | no | yes | Write an HKCU Registry value after exporting a timestamped .reg backup (confirm=true). |
| `win_event_tail` | sysadmin | yes | no | Query recent critical/error/warning events from a Windows Event Log channel. |
| `win_cpu_audit` | diagnostics | yes | no | Audit running processes for unauthorized CPU hogs, suspicious volatile paths, and known crypto miner signatures. |
| `win_thermal_status` | diagnostics | yes | no | Query host CPU load percentage, core topology, clock speeds, and thermal throttle heuristics. |
| `win_mft_search` | storage | yes | no | Sub-second NTFS Master File Table (MFT) wildcard file search across single or all fixed drives. |
| `win_disk_usage` | storage | yes | no | Fast MFT-based disk space consumption summary, top largest files, and extension breakdown. |
| `win_treemap` | storage | yes | no | Generate self-contained interactive D3.js hierarchical cushion treemap HTML. |
| `win_shell_powershell` | shell | no | yes | Run a PowerShell command (working directory, timeout 1-300 s, stdin, truncated stdout/stderr, exit code). Requires confirm=true. |
| `win_shell_cmd` | shell | no | yes | Run a cmd.exe command (working directory, timeout 1-300 s, stdin, truncated stdout/stderr, exit code). Requires confirm=true. |
| `win_fs_get_attributes` | files | yes | no | Read NTFS attributes (readonly, hidden, system, archive, temporary, offline, encrypted) plus type and size of a file or directory. |
| `win_fs_set_attributes` | files | no | yes | Set named NTFS attributes (true sets, false clears; unnamed attributes are preserved). Requires confirm=true. |
| `win_fs_get_dates` | files | yes | no | Read created, modified and accessed timestamps (RFC 3339 UTC) of a file or directory. |
| `win_fs_set_dates` | files | no | yes | Set created, modified and/or accessed timestamps (RFC 3339 or 'YYYY-MM-DD HH:MM:SS' local). Requires confirm=true. |
| `win_fs_file` | files | no | yes | Portmanteau file_ops: read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit, lock_status. Atomic LF-normalised writes with .bak; mutating operations require confirm=true. |
| `win_fs_dir` | files | no | yes | Portmanteau dir_ops: list_directory, create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory. Mutating operations require confirm=true. |
| `win_fs_search` | files | yes | no | Portmanteau search_ops: count_pattern, grep_regex, search_files (filename glob), compare_files (unified diff), extract_log_lines, find_todos, find_symbols, validate_json, validate_config, run_linter, analyze_project. |
| `win_fs_link` | files | no | yes | FAR-derived link operations: create_link (hard, symlink or NTFS junction), read_link, delete_link (removes the link only), link_info (kind, nlink, link_target), find_hardlinked (files grouped by volume serial + file index). Mutating operations require confirm=true. |
| `win_fs_multi_rename` | files | no | yes | FAR/BRU multi-rename: find/replace (regex, {n}/{date}/{time}/{parent}), prefix/suffix, case, folders, dry_run preview (default true), undo sidecar. Applying (dry_run=false) requires confirm=true; swaps use staging; conflicts refuse the batch. |
| `win_fs_split` | files | no | yes | Split a file into numbered parts (<name>.part001...) or combine parts back into one file. Requires confirm=true; overwrite=true allows replacing existing parts/destination. |
| `win_fs_hex` | files | yes | no | Hex + ASCII dump of up to 4096 bytes at an offset (FAR hex viewer backend). |
| `win_fs_compare_trees` | files | yes | no | Compare two directory trees by size, mtime or SHA-256: only_in_left/right orphans, different (newer_left/newer_right), identical; include/exclude globs and mtime slack. |
| `win_fs_sync` | files | no | yes | Sync two folders: update (copy left->right, keep right extras), mirror (make right match left, deletions listed first), or two_way (copy newer both ways, skip same-time conflicts). dry_run defaults true; applying requires confirm=true and writes a .bak before overwrite/delete. |
| `win_fs_archive_extract` | files | no | yes | Extract an archive: ZIP natively (path-traversal guarded, overwrite flag), RAR/7z/tar through 7z.exe when installed else Windows tar.exe (bsdtar). Requires confirm=true. |
| `win_fs_archive_list` | files | yes | no | List archive entries: ZIP natively (names, sizes, compression); RAR/7z/tar via 7z.exe -slt when installed else tar.exe -tf (names only). |
| `win_fs_compress` | files | no | yes | Compress or decompress a path: zip (native create/extract) or tar/gztar (Windows tar.exe). overwrite required to replace an existing destination. Requires confirm=true. |
| `win_json` | files | no | yes | JSON utilities: read (summary + value if small), validate, format, write, patch (RFC 7386 merge patch), extract_from_text. write/patch are confirm-gated and use atomic .bak writes. |
| `win_sys_query` | system | yes | no | Host queries: info (OS/CPU/RAM/uptime), memory, network adapters, performance counters snapshot, health checks, test_port (TCP connect + latency), wmi_query (WQL via CIM). |
| `win_proc_mgmt` | processes | no | yes | Process management: info (PID details: command line, exe, parent), resources (top processes by CPU/memory), kill (confirm-gated, protected allowlist via the RAM Weeder guard). |
| `win_env_vars` | system | no | yes | Environment variables: list, get, set, delete for user or machine scope. set/delete require confirm=true. |
| `win_firewall` | network | no | yes | Windows Firewall rules (list with filter, add, delete) and network diagnostics (ipconfig, route, DNS servers). add/delete require confirm=true. |
| `win_acl` | files | no | yes | NTFS permissions via icacls: get, grant, revoke, inheritance (enable/disable/remove). Mutating ops require confirm=true. |
| `win_task_admin` | system | no | yes | Scheduled task management via schtasks: create (ONCE/DAILY/WEEKLY/MONTHLY/HOURLY/ONLOGON/ONSTART/ONIDLE), delete, run. Requires confirm=true. Listing stays in win_task_list. |
| `win_reg_admin` | system | no | yes | Registry administration: list_keys, delete (value or key), export to .reg, import from .reg. Mutating ops require confirm=true. |
| `win_event_admin` | system | no | yes | Event logs: query (channel, level, provider, limit), list_channels, export .evtx, clear (optional backup path). export/clear require confirm=true. |
| `win_apps` | system | no | yes | Installed programs: list (uninstall registry keys, filter, limit) and uninstall (runs the registered QuietUninstallString/UninstallString via cmd in the background). Uninstall requires confirm=true. |
| `win_accounts` | system | no | yes | Local users and groups via net.exe: list_users, list_groups, group_members, add_user, remove_user, set_password, manage_group (add/remove). Mutating ops require confirm=true. |
