# WinCraft — Parity & Consolidation Matrix

Consolidation status 2026-12-18 (v0.3.0 + Phases A-D): all `file_ops`, `dir_ops`, `search_ops` (minus the gaps at the bottom), winops shell, file attributes/dates and the FAR-derived operations are shipped in `wincraft-core` (45 MCP tools).

| Capability | Legacy Python Source | WinCraft (`v0.1.0` shipped; 2026-12-18 status) | Notes |
|---|---|---|---|
| Logical disk free/used GB | `system-admin-mcp`, `windows-operations-mcp` | **Shipped (`win_disk_list`)** | Native Win32 `GetLogicalDrives` + `GetDiskFreeSpaceExW` FFI |
| Process table & memory sorting | `system-admin-mcp`, `sysinternals-mcp` | **Shipped (`win_proc_list`)** | Includes protected-process allowlist classification |
| Port-to-PID + Fleet Repo Owner | `sysinternals-mcp` (`tcpvcon`) | **Shipped (`win_port_map`)** | Auto-correlates against `WEBAPP_PORTS.md` |
| RAM Weeder (orphan test/engine reaper) | `system-admin-mcp` (`ram_weeder_tool`) | **Shipped (`win_weeder_scan` / `win_weeder_reap`)** | Protected allowlist + `confirm=true` gate |
| Who Locks This File? | `sysinternals-mcp` (`handle64`) | **Shipped (`win_lock_inspect`)** | Native Win32 `rstrtmgr.dll` FFI (zero external binary required) |
| Directory size (`du`) & Large files | `filesystem-mcp`, `filecraft`, `sysinternals-mcp` | **Shipped (`win_fs_du`, `win_fs_large`)** | Skips `.git`/`target`/`node_modules` by default |
| Duplicate file detection | `filesystem-mcp`, `filecraft` | **Shipped (`win_fs_dups`)** | 3-stage: size -> 4KB SHA-256 prefix -> 64KB streaming SHA-256 |
| Atomic `.bak` write & undo | `filesystem-mcp` | **Shipped (`win_fs_backup_write`, `win_fs_undo_backup`)** | Timestamped `.bak` sibling backup + instant restore |
| Archive inspect & pack | `winrar-mcp`, `windows-operations-mcp` | **Shipped (`win_fs_archive_inspect`, `win_fs_archive_create`)** | Native `.zip` in Rust; probes `Rar.exe`/`7z.exe` in `win_doctor` |
| Windows Services & NSSM safety | `windows-operations-mcp`, `system-admin-mcp` | **Shipped (`win_svc_list`, `win_svc_control`)** | Detects NSSM wrapper via `sc.exe qc` |
| Registry CRUD with `.reg` backup | `windows-operations-mcp` | **Shipped (`win_reg_read`, `win_reg_write`)** | Auto-exports `.reg` backup before mutating `HKCU` |
| Autoruns, Scheduled Tasks, Event Logs | `windows-operations-mcp`, `sysinternals-mcp` | **Shipped (`win_startup_list`, `win_task_list`, `win_event_tail`)** | Native `reg.exe`, `schtasks.exe`, `wevtutil.exe` |
| Raw NTFS MFT undelete | `system-admin-mcp` | **Out of scope for v0.1.0** | Requires raw volume elevation (`\\.\C:`); stays in `system-admin-mcp` elevated bridge until Phase 2 |
| Shell / PowerShell / CMD execution | `windows-operations-mcp` (`winops_cmd`) | **Shipped (`win_shell_powershell`, `win_shell_cmd`)** | Working dir, timeout 1-300 s with kill, stdin, UTF-8 capture, truncation; confirm-gated; Shell Console page |
| File attributes (readonly/hidden/system/archive/encrypted...) | `windows-operations-mcp` (`attributes.py`) | **Shipped (`win_fs_get_attributes`, `win_fs_set_attributes`)** | Win32 Get/SetFileAttributesW; set applies only named flags |
| File dates (created/modified/accessed) | `windows-operations-mcp` (`dates.py`) | **Shipped (`win_fs_get_dates`, `win_fs_set_dates`)** | Win32 Get/SetFileTime, RFC 3339 UTC in/out |
| Generic file ops (read/write/edit/copy/move/delete/head/tail/append/touch/info/lines/multiple/undo) | `filesystem-mcp` (`file_ops`) | **Shipped (`win_fs_file`)** | Atomic LF writes, per-path lock, `.bak` before write/edit |
| Directory ops (create/remove/tree/empty dirs/copy_tree/move) | `filesystem-mcp` (`dir_ops`) | **Shipped (`win_fs_dir`)** | `list_directory` shares `fs_list`; glob include/exclude on tree |
| Search ops (count/search_files/compare/extract_log/find_todos/find_symbols/validate_json/analyze_project) | `filesystem-mcp` (`search_ops`) | **Shipped (`win_fs_search`)** | LCS unified diff; declaration scanner for symbols |
| Links (hard/symlink/junction), link info, hard-link groups | FAR idea (Alt+F6), none in Python servers | **Shipped (`win_fs_link`, `nlink`/`link_target` in `fs_list`)** | Symlink needs admin/Developer Mode; junction via `mklink /J`; delete removes link only |
| Multi-rename with preview | FAR multi-rename / Bulk Rename Utility | **Shipped (`win_fs_multi_rename`)** | dry_run preview, conflict refusal, staged swaps, prefix/suffix/case, folders, `{date}`/`{time}`/`{parent}`, undo sidecar |
| Split / combine, hex dump, folder tree compare | FAR plugins / Beyond Compare | **Shipped (`win_fs_split`, `win_fs_hex`, `win_fs_compare_trees`)** | `.partNNN` parts, hex dump, size/mtime/SHA-256 compare with include/exclude, slack, newer/older/orphan |
| Folder sync (update / mirror / two-way) | Beyond Compare | **Shipped (`win_fs_sync`)** | dry-run plan, mirror deletions listed first, `.bak` before overwrite/delete |
| Linter runner, config validator, generic compress/decompress, LLM file workflow | `filesystem-mcp` (`run_linter`, `validate_config`, `compress`/`decompress`, `agentic_file_workflow`) | **Not ported** | Zip covered by `win_fs_archive_*`; others remain Python-only (see PRD section 5) |
| `system-admin-mcp` (sysadminops) fold-in | `system-admin-mcp` | **Open (Phase F)** | Decision with Sandra; file recovery / security / permissions overlap wincraft sysadmin |
