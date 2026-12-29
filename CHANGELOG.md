# Changelog

## [Unreleased]

## [0.4.0] - 2026-12-29

### Added
- Dashboard landing page with a welcome hero, live KPI tiles, color-coded volume progress bars with FileOps/Treemap shortcuts, and quick-start buttons. Host & Disks stays as its own page. Sidebar pages sit in collapsible groups: Overview, Host, Files, System, Workstation (`craft-biz` / `craft-biz-ui` bumped to `v0.3.11`).
- End-to-end JSON-RPC test suite in `wincraft-mcp` verifying all 60 catalog tool schemas, parser wiring, `ping`/`prompts/list`/`resources/list`/notifications, sandboxed `tools/call` file/dir/search/json roundtrips, and confirm-gate / `--read-only` refusals.
- `docs/gaps.md` documenting Windows-only scope and remaining partial/planned items honestly.
- Folder Rename and Folder Sync workstation pages (17 pages). Commands menu and Commander buttons open them. Rename page: find/replace, regex, prefix/suffix, case, recursive, folders, tokens, preview, confirm-gated Apply and Undo. Sync page: compare filters/slack/recursive, then update/mirror/two-way preview and confirm-gated Apply.
- Folder sync and batch rename (catalog 59 -> 60): `win_fs_sync` (`syncops.rs`) with `update` / `mirror` / `two_way`, dry-run default, mirror deletions listed first, `.bak` before overwrite/delete; CLI `sync`. `win_fs_compare_trees` gains include/exclude globs, mtime slack, and newer/older/orphan classification. `win_fs_multi_rename` gains folder rename, prefix/suffix, case, `{date}`/`{time}`/`{parent}` tokens, and an undo sidecar. Commander compare panel gets filters, slack, and sync preview/apply; rename panel gets prefix/suffix/case/folders/undo.
- FAR extras round 2 + UX split (catalog 58 -> 59): `win_fs_archive_list` (zip native / 7z -slt / tar -tf); `win_fs_file` gains `encoding` (utf-8, latin-1, cp1252, utf-16le, utf-16be with BOM) and `regex` edit; `win_fs_multi_rename` gains regex + `{n}`/`{n:03}` counter tokens; `search` gains regex mode (`count_pattern` regex flag, new `grep_regex`); split writes a `.sha256` manifest and combine verifies parts against it. UI: Processes and Ports are now separate pages (Processes page 2, Ports page 3 - 15 pages total); Commander gains quick filter, view presets (full/compact/links), user highlight rule (glob + palette), Temporary panel (pins, copy to left/right), Archive browser (list + extract all), command line dock with persisted history, multi-rename regex/counter controls, split human sizes (700M) + checksum-verified message; Editor gains encoding selector, regex replace, edit-history undo. CLI: `file --encoding/--regex`, `rename --regex/--counter-start`, `search --regex`, `fs-archive-list`.
- WinOps / FileOps parity batch (catalog 46 -> 58): `win_fs_compress` (compress/decompress zip, tar, gztar via native zip or Windows tar.exe), `win_json` (read, validate, format, write, RFC 7386 patch, extract_from_text), `win_sys_query` (info, memory, network, performance, health, test_port, wmi_query), `win_proc_mgmt` (info, resources, kill via weeder allowlist), `win_env_vars` (list/get/set/delete, user|machine), `win_firewall` (list/add/delete, diag), `win_acl` (icacls get/grant/revoke/inheritance), `win_task_admin` (create/delete/run), `win_reg_admin` (list_keys/delete/export/import), `win_event_admin` (query/list_channels/export/clear), `win_apps` (list/uninstall), `win_accounts` (users/groups/mutations via net.exe). `win_fs_hash` gains sha1/md5 algorithms (new md-5/sha1 deps). CLI: `admin --area <area> --op <op>`, `json --op`, `compress --archive-format`, `fs-hash --algorithm`. Read-only ops are free; mutating ops confirm-gated and refused under `--read-only`; an area with no mutating op stays read-only.
- Hex viewer improvements: `win_fs_hex` window raised to 65,536 bytes with `has_more`/`next_offset` paging fields and optional `find` byte text (streamed 64 KiB-chunk search with overlap; dump starts at `match_offset`, null when not found); CLI `hex --find`. Editor & Viewer page gains **Hex mode**: window size selector (256 B, 1, 4, 16 KB), First / Prev / Next paging, Find bytes + Find next, Copy hex, status line (`bytes a..b of size (more)`); Commander hex section gets Prev/Next + Find + Copy too. Unit test covers paging, find hit/miss and length clamp.
- FAR extras (follow-up): `win_fs_archive_extract` (`fileops.rs`: native ZIP extract with enclosed-name guard and overwrite/skip, RAR/7z/tar via `7z.exe` when installed else Windows `tar.exe`; confirm-gated; CLI `fs-archive-extract`; catalog 45 -> 46). Commander: per-pane tabs (+/x), sortable columns (Name/Size/Modified/Links, asc/desc), Ctrl+click multi-select marks with Mark all/Clear, attribute set checkboxes + Apply attributes, date fields + Apply dates (confirm-gated), Split/Combine panel, compare folders with per-row copy-right/copy-left sync (confirm-gated, auto re-compare). New page 14 Editor & Viewer: line-number viewer, editor with local find/replace, confirm-gated Save (atomic, `.bak`) and Undo last save (UTF-8). Screenshots refreshed (`wincraft-commander.png`, new `wincraft-editor.png`).
- Phase D UI: FAR Commander page (view 12, Page 13): dual panes (Up/Reload/Go, rows with `L<n>` hard-link count, link target and a highlight toggle for hard links and symlinks/junctions), link dialog (Alt+F6: hard / symlink / junction, confirm-gated), Attributes & Dates of the selection, multi-rename with preview plan (conflicts flagged) and confirm-gated Apply, hex viewer, compare folders (size / mtime / hash). COVERAGE rows updated to point at the page. Screenshot `docs/screenshots/wincraft-commander.png`.
- Phase D (FAR-derived backend): `win_fs_link` (`links.rs`: create_link hard/symlink/junction, read_link, delete_link removes the link only, link_info, find_hardlinked via Win32 GetFileInformationByHandle), `win_fs_multi_rename` (`farops.rs`: rule or explicit pairs, dry_run preview, two-phase swap staging, conflict refusal), `win_fs_split` (split/combine `<name>.partNNN`), `win_fs_hex` (hex + ASCII dump), `win_fs_compare_trees` (size / mtime / SHA-256). `fs_list`/`fs_large` entries now carry `nlink`, `is_symlink`, `link_target`. CLI verbs `link`, `rename`, `split`, `hex`, `compare-trees`; catalog 40 -> 45 tools.
- Phase C (filesystem-mcp payload): three portmanteau tools and core modules - `win_fs_file` (`fileapi.rs`: read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit), `win_fs_dir` (`dirapi.rs`: list_directory, create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory), `win_fs_search` (`searchapi.rs`: count_pattern, search_files, compare_files unified diff, extract_log_lines, find_todos, find_symbols, validate_json, analyze_project). Atomic LF-normalised writes (temp sibling + rename), per-path lock, `.bak` before write/edit, confirm gate + read-only on mutating ops; CLI verbs `file --op`, `dir --op`, `search --op`; catalog 37 -> 40 tools.
- Phase B (winops payload): `win_shell_powershell` and `win_shell_cmd` (`wincraft-core/src/shell.rs`) with working directory, timeout 1-300 s (process killed on expiry), stdin, separate stdout/stderr capture, UTF-8 decoding, truncation, exit code, execution time; `wincraft shell` CLI verb; Shell Console page (view 10) in the window, Run locked until the Confirm gate is armed.
- File metadata tools ported from winops: `win_fs_get_attributes`, `win_fs_set_attributes`, `win_fs_get_dates`, `win_fs_set_dates` (`wincraft-core/src/filemeta.rs`, Win32 Get/SetFileAttributesW and Get/SetFileTime); CLI verbs `fs-attributes` and `fs-dates`; mutating forms confirm-gated and blocked by the read-only switch.
- First-run Welcome overlay (`wincraft-app/src/welcome.rs`): three starter actions (Scan MFT drive, Open Help Center, Refresh host metrics), "show on startup" preference persisted in `%LOCALAPPDATA%\wincraft\welcome.json`.
- Settings page (view 11, the Edit > Preferences target): Read-Only and Confirm toggles, default view mode, export/brochure folders, treemap drive, LLM/MCP facts, welcome startup preference, data notes.
- German/English labels for the navigation rail, top-bar actions, app menus and Settings page; shell chrome follows the shell language switch.
- `COVERAGE` table mapping all 37 MCP tools to window places with a test via `craft_biz_ui::coverage::check`.
- Docs stack: `docs/ARCHITECTURE.md`, `docs/CONFIGURATION.md`, `docs/DEVELOPMENT.md`, `docs/TROUBLESHOOTING.md`, `llms.txt`, `docs/screenshots/` (welcome, dashboard, settings, shell console) and a README Preview section.

### Changed
- wincraft-app now runs on the shared craft-biz-ui suite shell (`craft_biz_ui::app::Shell`): nav rail with sidebar/button-bar switch, skins, i18n chrome, top bar, menu bar, tabbed Help Center (embedded HELP.md + docs), command palette, shared chat dock, zoom and persisted settings replace the app's hand-rolled chrome. The app implements `SuiteApp` (tools, call, nav, view, menus, docs, info).
- Cards in the dataset views follow the active light/dark theme (`card_colors(ui)`) instead of hardcoded dark-theme greys.
- MCP tool name/argument parsing and the public tool schema moved into `wincraft_core::mcp_tools` (`parse_mcp_tool_call`, `tools_json`) so CLI, MCP server and desktop window share one mapping.

## [0.3.0] - 2026-11-26

First tagged release (no prior tags; workspace version 0.1.0 covered
 v0.1.0 and v0.2.0 scope below, now consolidated under v0.3.0).

### Added
- MFT storage tools (`win_mft_search` sub-second NTFS wildcard search, `win_disk_usage` space and extension summary, `win_treemap` self-contained D3 cushion HTML) and L3 Page 10 hierarchical cushion treemap with breadcrumb drill-down and in-app Relaunch as Admin.
- Publishable `cushion-treemap` crate (squarified hierarchical layout); `wincraft-core` treemap delegates to it.
- Craft menu bar standard in `wincraft-app` (`File` through `Help`), Command Palette (`Ctrl+K`), Keyboard Shortcuts (`F1`), Help Center, bottom status bar, elevation pill.
- Light theme plus dark theme (vector Sun/Moon toggle) with Ctrl+wheel zoom (0.6x to 2.5x).
- T2 floor: 29 core integration tests (57 total: 18 core unit + 29 integration + 2 mcp + 8 app).
- CI: `.github/workflows/rust-ci.yml` (fmt, clippy `-D warnings`, `cargo test --workspace`).
- README feature matrix (Implemented / Partial / Planned).
- LF guarantee: `fs_backup_write` and exports normalize CRLF/CR to LF.
- `mcpb/manifest.json` regenerated from the live server (31 tools).
- LICENSE-MIT and LICENSE-APACHE (MIT OR Apache-2.0).

### Fixed
- MCP protocol version string 2024-11-05 to 2026-07-28.
- Treemap header wrapping; Scan action always visible.

## [0.2.0] - 2026-11-11

### Added
- **CPU Hogger & Compute Audit (`win_cpu_audit` / `wincraft cpu-audit`)**: Audits running processes for high cumulative or instantaneous CPU consumption, categorizing into Precleared System, Precleared Dev, Unauthorized Hogs, Suspicious Paths (volatile `%TEMP%` / `Downloads` / system masquerading outside System32), and Known Crypto Miner Signatures (`xmrig`, `minerd`, `ethminer`, `nbminer`, etc.).
- **Host Thermal & Processor Diagnostics (`win_thermal_status` / `wincraft thermal`)**: Queries CPU load percentage, core count, logical processors, clock speeds, and thermal throttling state under high heat.
- **Dedicated Desktop Page in `wincraft-app`**: 9-page workstation featuring `Page 3: CPU Audit & Thermals` with instant reap quick actions for rogue PIDs, customizable threshold sliders for CPU seconds and CPU %, Cards/List/JSON view switching, and full tabular export.
- Expanded WinCraft tool suite from 26 to 28 MCP tools.

## [0.1.0] - 2026-11-09

### Added
- Initial Pure-Rust ArtCraft 3-tier release (`wincraft-core`, `wincraft-mcp`, `wincraft-app`) subsuming Windows host, FileOps, RAM Weeder, and Sysinternals/SysAdmin operations.
- **Native Win32 Restart Manager (`rstrtmgr.dll` FFI)**: `win_lock_inspect` identifies exact locking PIDs and application names for any file or folder without third-party drivers.
- **3-Stage Streaming Duplicate Detector**: `win_fs_dups` groups by file size, filters by 4 KB SHA-256 prefix, and streams 64 KB blocks for full FIPS 180-4 SHA-256 verification.
- **RAM Weeder**: `win_weeder_scan` and confirm-gated `win_weeder_reap` with a protected Windows/host process allowlist.
- **Fleet Port Mapper**: `win_port_map` correlates `netstat -ano` TCP/UDP PIDs against `mcp-central-docs/operations/WEBAPP_PORTS.md`.
- **Write-Safety Guards**: `win_fs_backup_write` / `win_fs_undo_backup` (`.bak` snapshots), `win_reg_write` (`.reg` backup export + `HKCU` confinement), and `win_svc_control` (NSSM-aware `sc.exe stop/start`).
- **8-Page Native Desktop Studio (`wincraft-app`)**: Host & Disks, Processes & Ports, RAM Weeder, FileOps, Lock Inspector, Services & NSSM, Startup & Registry, Doctor & Tools.
- **Cards (Default) / List / JSON View Switcher + Pagination, Sorting, Filtering & Export**: All collection outputs in `wincraft-app` and `wincraft` CLI default to **Cards** view and switch cleanly between `Cards`, `List` (table), and `JSON`, with live substring filtering, numeric-aware column sorting, pagination (`10`/`25`/`50`/`100`), and export to `CSV`, `MD` (Markdown table), `TXT`, or `JSON`.
