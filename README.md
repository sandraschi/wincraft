# WinCraft

![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)
![Rust 1.90+](https://img.shields.io/badge/rust-1.90%2B-orange?logo=rust)
![MCP stdio](https://img.shields.io/badge/MCP-stdio-purple)
![ArtCraft harness](https://img.shields.io/badge/ArtCraft-harness-green)

Pure-Rust Windows host, RAM Weeder, Restart Manager file-lock inspector, high-speed FileOps, and NSSM-safe SysAdmin studio (`v0.3.0`).

Subsumes `windows-operations-mcp` (archived 2026-12-18 -> wincraft), `system-admin-mcp` (RAM Weeder), `sysinternals-mcp`, `filesystem-mcp` (archived 2026-12-18 -> wincraft), `winrar-mcp`, the retired Python `filecraft` scaffold, and the vendored WizTree NTFS MFT engine (`wiztree`) for sub-second search and hierarchical enveloping cushion treemaps into one zero-tax ArtCraft 3-tier workspace (`wincraft-core`, `wincraft-mcp`, `wincraft-app`).

## Preview

The desktop window runs on the shared `craft-biz-ui` suite shell (nav rail, skins, menu bar, Help Center, command palette, chat dock, zoom, persisted settings):

![WinCraft first-run welcome overlay](docs/screenshots/wincraft-welcome.png)

![WinCraft dashboard on the suite shell](docs/screenshots/wincraft-dashboard.png)

![WinCraft Settings view](docs/screenshots/wincraft-settings.png)

![WinCraft Shell Console page](docs/screenshots/wincraft-shell.png)

![WinCraft FAR Commander page](docs/screenshots/wincraft-commander.png)

![WinCraft Editor & Viewer page](docs/screenshots/wincraft-editor.png)

## Docs

- [`HELP.md`](HELP.md) -- the seven-section operator guide embedded in the in-app Help Center
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) -- crates, the dispatch bus and the suite shell frame
- [`docs/CONFIGURATION.md`](docs/CONFIGURATION.md) -- environment variables, settings files, backups
- [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) -- toolchain, gates and the shell dependency pins
- [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md) -- known failure modes and fixes
- [`docs/TOOLS.md`](docs/TOOLS.md), [`docs/PRD.md`](docs/PRD.md), [`docs/TIERED_PLAN.md`](docs/TIERED_PLAN.md), [`docs/SAFETY.md`](docs/SAFETY.md)

## Install

Tell Claude, Cursor, Antigravity, or OpenCode: **Install wincraft from github sandraschi.**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install-craft.ps1
```

Installs the Windows app and the CLI (Start Menu shortcut, CLI on the user PATH). `-RegisterClients` also registers the MCP exe with the IDEs that are installed. `-Clients cursor,claude-desktop` limits that list. `-Mcpb` installs the Claude Desktop extension bundle.

## Technical Brochure & Operator Handbook (`docs/brochure/` & `HELP.md`)

- **Operator Guide:** [`HELP.md`](HELP.md) -- 7-section walkthrough (Get Started, Functions, GUI/CLI/MCP Usage, Tips & Tricks, Safety Invariants, Planned Extensions, Ecosystem).
- **Crate Docs:** [`crates/wincraft-core/README.md`](crates/wincraft-core/README.md) (L1), [`crates/wincraft-mcp/README.md`](crates/wincraft-mcp/README.md) (L2 CLI + MCP), [`crates/wincraft-app/README.md`](crates/wincraft-app/README.md) (L3 egui), [`crates/cushion-treemap/README.md`](crates/cushion-treemap/README.md) (treemap layout engine).

WinCraft ships a BookCraft-compiled brochure suite in [`docs/brochure/`](docs/brochure/) following `mcp-central-docs/standards/CRAFT_BROCHURE_STANDARD.md`:
- [`docs/brochure/wincraft-brochure.pdf`](docs/brochure/wincraft-brochure.pdf) -- Print-ready A4 PDF brochure with vector architecture SVG, subsystem cards, and full 26-tool matrix.
- [`docs/brochure/wincraft-brochure.epub`](docs/brochure/wincraft-brochure.epub) -- Reflowable EPUB e-book edition compiled via `bookcraft-cli convert --to epub`.
- [`docs/brochure/wincraft-brochure.html`](docs/brochure/wincraft-brochure.html) -- Canonical HTML5 + inline SVG source (also launchable from the `File -> Open Brochures` menu in `wincraft-app`).

## Quick Start

```powershell
cargo run -p wincraft-mcp --bin wincraft -- --smoke
cargo run -p wincraft-mcp --bin wincraft -- status
cargo run -p wincraft-mcp --bin wincraft -- proc-list --page-size 10
cargo run -p wincraft-mcp --bin wincraft -- svc-list --format list --sort-col 1 --page-size 15
cargo run -p wincraft-mcp --bin wincraft -- disk-list --format md --export exports\disks.csv
cargo run -p wincraft-mcp --bin wincraft -- lock-inspect --path D:\Dev\repos\wincraft\Cargo.toml
cargo run -p wincraft-mcp --bin wincraft -- cpu-audit --page-size 10
cargo run -p wincraft-mcp --bin wincraft -- thermal
cargo run -p wincraft-mcp --bin wincraft -- weeder-scan
cargo run -p wincraft-mcp --bin wincraft -- port-map
cargo run -p wincraft-app
cargo run -p wincraft-app -- --smoke
cargo run -p wincraft-app -- --screenshot docs\screenshots\wincraft-dashboard.png --view 0 --size 1440x900
```

`wincraft-app` accepts the suite shell flags: `--view N`, `--skin NAME`, `--dark` / `--light`, `--lang de|en`, `--zoom F`, `--size WxH`, `--open-help TAB`, `--chat`, `--screenshot PATH`, `--smoke`.

## Output Modes, Pagination, Sorting, Filtering & Export

Every collection output in both the L3 `wincraft-app` desktop UI and the L2 `wincraft` CLI (`processes`, `services`, `ports`, `disks`, `weeder` candidates, `fileops` entries/duplicates/grep matches, `locks`, `startup`, `tasks`, `registry`, and `tools`) supports:

- **View Switcher (Default: `Cards`):** Switch between **🗂 Cards (Default)**, **☰ List / Table**, and **`{ } JSON`** (via UI toolbar or `--format <cards|list|json|csv|md|txt>` / `--json`).
- **Live Filtering:** Case-insensitive substring filter across all columns (UI `Filter:` box or `--query-filter <TEXT>`).
- **Column Sorting:** Numeric-aware ascending/descending sort on any column (clickable column headers/pills in UI or `--sort-col <INDEX> [--desc]`).
- **Pagination:** Configurable page size (`10`, `25`, `50`, `100` in UI; `--page <N> --page-size <N>` in CLI) with `<< First`, `< Prev`, `Page X / Y`, `Next >`, `Last >>`.
- **Export (`CSV`, `MD`, `TXT`, `JSON`):** One-click export buttons in `wincraft-app` (`exports/<dataset>_<timestamp>.<ext>`) and `--export <path>` on any CLI verb.

## 59 MCP Tools (`wincraft mcp` on stdio)

| Domain | Tools |
|---|---|
| **System & Diagnostics** | `win_status`, `win_doctor`, `win_disk_list`, `win_env_audit`, `win_cpu_audit`, `win_thermal_status` |
| **MFT Storage & Treemaps** | `win_mft_search` (sub-second NTFS MFT wildcard lookup), `win_disk_usage` (fast space & extension summary), `win_treemap` (hierarchical cushion HTML) |
| **Processes & Ports** | `win_proc_list`, `win_port_map` (correlated with `WEBAPP_PORTS.md`) |
| **RAM Weeder** | `win_weeder_scan`, `win_weeder_reap` (`confirm=true`, protected system allowlist) |
| **File-Lock Inspector** | `win_lock_inspect` (native Win32 Restart Manager `rstrtmgr.dll` FFI) |
| **High-Speed FileOps** | `win_fs_list`, `win_fs_du`, `win_fs_large`, `win_fs_dups` (3-stage streaming SHA-256), `win_fs_hash`, `win_fs_grep`, `win_fs_backup_write` (mandatory `.bak`), `win_fs_undo_backup`, `win_fs_archive_inspect`, `win_fs_archive_create` |
| **SysAdmin & Registry** | `win_svc_list`, `win_svc_control` (NSSM-safe `sc.exe`), `win_startup_list`, `win_task_list`, `win_reg_read`, `win_reg_write` (auto `.reg` backup), `win_event_tail` |
| **Shell** | `win_shell_powershell`, `win_shell_cmd` (working directory, timeout 1-300 s, stdin, stdout/stderr capture, truncation, exit code; `confirm=true`) |
| **File Metadata** | `win_fs_get_attributes` / `win_fs_set_attributes` (readonly, hidden, system, archive, temporary, offline, encrypted), `win_fs_get_dates` / `win_fs_set_dates` (created, modified, accessed as RFC 3339 UTC) |
| **Archive extract / compress** | `win_fs_archive_extract` (ZIP natively with path-traversal guard + overwrite; RAR/7z/tar via `7z.exe` when installed, else Windows `tar.exe` bsdtar; `confirm=true`), `win_fs_compress` (compress/decompress `zip`, `tar`, `gztar`) |
| **WinOps parity: queries & processes** | `win_sys_query` (info, memory, network, performance, health, test_port, wmi_query), `win_proc_mgmt` (info, resources, kill), `win_fs_hash` algorithms sha256 / sha1 / md5 |
| **WinOps parity: system admin** | `win_env_vars` (list/get/set/delete user or machine scope), `win_firewall` (list/add/delete + diag), `win_acl` (icacls get/grant/revoke/inheritance), `win_task_admin` (create/delete/run), `win_reg_admin` (list_keys/delete/export/import), `win_event_admin` (query/list_channels/export/clear), `win_apps` (list/uninstall), `win_accounts` (users, groups, add/remove/password/membership) |
| **JSON utilities** | `win_json` (read, validate, format, write, patch RFC 7386, extract_from_text) |
| **File Ops (filesystem-mcp port)** | `win_fs_file` (operation: read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit, lock_status), `win_fs_dir` (list_directory, create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory), `win_fs_search` (count_pattern, grep_regex, search_files, compare_files, extract_log_lines, find_todos, find_symbols, validate_json, validate_config, run_linter, analyze_project) |
| **FAR-derived ops** | `win_fs_link` (create_link hard/symlink/junction, read_link, delete_link, link_info, find_hardlinked), `win_fs_multi_rename` (rule or explicit pairs, prefix/suffix/case/folders, undo, dry_run preview), `win_fs_split` (split/combine `.partNNN`), `win_fs_hex` (hex + ASCII dump), `win_fs_compare_trees` (size / mtime / hash, filters, slack, newer/orphan), `win_fs_sync` (update / mirror / two_way, dry-run); `fs_list` entries carry `nlink`, `is_symlink`, `link_target` |

## Feature matrix

| Area | Status | Notes |
|---|---|---|
| CLI (`wincraft` verbs for every tool, Cards/List/JSON, filter/sort/page/export) | Implemented | `cargo run -p wincraft-mcp --bin wincraft -- --help` |
| MCP stdio (`wincraft mcp`, 60 tools) | Implemented | `initialize` to `tools/list` to `tools/call`, stdout pure JSON-RPC |
| FAR-derived backend (`win_fs_link`, `win_fs_multi_rename`, `win_fs_split`, `win_fs_hex`, `win_fs_compare_trees`, `win_fs_sync`) | Implemented | Links (hard, symlink, NTFS junction; `delete_link` removes the link only), `nlink`/`link_target` in info and `fs_list`, hard-link groups, multi-rename with dry-run plan, folder/prefix/suffix/case/tokens and undo sidecar, split/combine with `.partNNN`, hex dump, tree compare by size/mtime/SHA-256 with filters and slack, folder sync update/mirror/two-way with dry-run; CLI `link`, `rename`, `split`, `hex`, `compare-trees`, `sync` |
| FAR Commander (page 13) + Editor & Viewer (page 14) | Implemented | Commander: per-pane **tabs** (+/x), **sortable columns** (Name/Size/Modified/Links), **multi-select marks** (Ctrl+click, Mark all/Clear) and mark-all, link dialog (Alt+F6), attribute/dates **get and set** (confirm-gated), multi-rename preview + Apply, **split/combine** panel, hex viewer, compare folders with **copy-left/right sync** (confirm-gated, auto re-compare). Editor & Viewer: F3-style viewer with line numbers, Hex mode (window 256 B / 1-16 KB, First/Prev/Next paging, streamed byte find with Find next, Copy hex), F4-style editor with local find/replace, Save (atomic `.bak`, confirm-gated) and Undo last save, UTF-8. Not built: temporary panel, column presets, FAR keyboard shortcuts beyond palette, regex/mask multi-rename, non-UTF-8 encodings |
| Archive extract / compress | Implemented | `win_fs_archive_extract`: ZIP native (path-traversal guard, overwrite/skip), RAR/7z/tar via `7z.exe` or Windows `tar.exe`; CLI `fs-archive-extract`; `win_fs_compress` + CLI `compress --op compress|decompress --archive-format zip|tar|gztar`; hash algorithms sha256/sha1/md5 (`fs-hash --algorithm`) |
| FAR rounds 2-3 (Processes/Ports split, encodings, regex/counters, persistence) | Implemented | Processes and Ports are separate pages (2 and 3; 15 pages total). Commander: quick filters, view presets full/compact/links, multi-rule highlight (`glob=colour;...`), Temporary panel pins with copy to left/right, Archive browser (list + extract all or named entries), command line dock with persisted history, multi-rename regex + `{n}`/`{n:03}` counters, split with human sizes (700M) and `.sha256` manifest verification, compare copy queue (one file per frame while Confirm is armed), Jump L/R, Open selected; UI state persisted in `commander.json`. Editor: encodings (utf-8, cp1252, latin-1, utf-16le, utf-16be), regex replace, Undo edit history, syntax-coloured viewer. Tools: `win_fs_archive_list` (59), `win_fs_file encoding/regex`, `win_fs_archive_extract entries[]`, `grep_regex`, sha1/md5 hashing. Not built: FAR keyboard map, viewer highlighting in edit mode, drive switch, true type-ahead |
| WinOps parity batch (`win_sys_query`, `win_proc_mgmt`, `win_env_vars`, `win_firewall`, `win_acl`, `win_task_admin`, `win_reg_admin`, `win_event_admin`, `win_apps`, `win_accounts`, `win_json`) | Implemented | PowerShell CIM/Get-*/cmdlets and native exes (icacls, schtasks, reg, wevtutil, net); read-only ops free, mutating ops confirm-gated and read-only blocked; CLI `admin --area <area> --op <op> ...` and `json --op ...`. Not ported from winops: Docker container exec/cp (docker-mcp), LLM `agentic_*` workflows, `expand_cab` (use `win_fs_archive_extract` on cab via tar.exe when libarchive supports it, untested) |
| File/dir/search ops from filesystem-mcp (`win_fs_file`, `win_fs_dir`, `win_fs_search`) | Implemented | Read/write/edit/delete/move/copy/info/lines/head/tail/read_multiple/append/touch/undo_edit/lock_status; list/create/remove/tree/find_empty/copy_tree/move_directory; count_pattern/grep_regex/search_files/compare_files (unified diff)/extract_log_lines/find_todos/find_symbols/validate_json/validate_config/run_linter/analyze_project. Atomic LF writes (temp + rename), per-path lock, `.bak` before write/edit; mutating ops confirm-gated; CLI `wincraft file|dir|search --op ...`; `fs-grep --regex` |
| FileOps UI + remaining filesystem-mcp ops (compress/decompress, run_linter, validate_config) | Partial | File/dir/search ops reachable through Ctrl+K palette forms. `win_fs_compress` covers compress/decompress. `validate_config` handles `.json` and `.toml`; YAML returns explicit unsupported. `run_linter` runs ruff/py_compile for `.py` and biome for `.ts`/`.js` when those tools are on PATH; `.rs` is skipped so the op stays read-only. FileOps Search Text has a Regex checkbox. |
| Shell console (`win_shell_powershell`, `win_shell_cmd`) | Implemented | Page 12 Shell Console (ported from winops `winops_cmd`: PowerShell or cmd, working dir, timeout 1-300 s, Run locked until Confirm is armed), CLI `wincraft shell --shell powershell|cmd --command ... --confirm`, timeout kill, truncated stdout/stderr, exit code (PowerShell or cmd, working dir, timeout 1-300 s, Run locked until Confirm is armed), CLI `wincraft shell --shell powershell|cmd --command ... --confirm`, timeout kill, truncated stdout/stderr, exit code |
| File metadata (`win_fs_get/set_attributes`, `win_fs_get/set_dates`) | Implemented | Win32 attributes and created/modified/accessed timestamps (RFC 3339), CLI `fs-attributes` / `fs-dates`, mutating forms confirm-gated; UI via Ctrl+K palette forms |
| L3 egui 18-page workstation on `craft-biz-ui` suite shell | Implemented | `SuiteApp` frame: collapsible sidebar groups (Overview, Host, Files, System, Workstation), Button bar / None switch, 11 interface themes (skins), menu bar with Commands + Safety menus, tabbed Help Center (embedded HELP.md + docs), Ctrl+K palette with tool forms, shared chat dock, Ctrl+wheel zoom, persisted `ui.json` settings; Cards default, List / JSON, Dashboard (Page 1: hero, KPIs, action buttons), Host & Disks (Page 2), MFT Treemap (Page 12), Shell Console (Page 13), Settings (Page 14), FAR Commander (Page 15), Folder Rename (Page 16), Folder Sync (Page 17), Editor & Viewer (Page 18); every MCP tool mapped in `COVERAGE` (tested) |
| Welcome overlay + Settings view | Implemented | First-run welcome (3 starter actions, persisted startup preference in `welcome.json`); Page 13 Settings (safety toggles, default view, folders, LLM/MCP facts, startup) is the Edit > Preferences target |
| App language (DE/EN) | Partial | Suite chrome and WinCraft nav, menus, top bar, settings, welcome are German/English; the 7-locale `craft-i18n` TSV catalogs (`i18n/*.tsv`, craft-gates `i18n`) are not cut yet - remaining view body labels are English |
| CPU audit + thermals | Implemented | v0.2.0: `win_cpu_audit`, `win_thermal_status`, Page 3 |
| MFT Treemap & Fast Search | Implemented | Sub-second MFT search, hierarchical enveloping cushion treemap with breadcrumb drill-down |
| FileOps LF writes + `.bak` | Implemented | `fs_backup_write` LF-normalized, mandatory `.bak` |
| Light theme contrast + Ctrl+wheel zoom | Implemented | Suite shell themes are contrast-tested in `craft-biz-ui`; Cards palette follows the active light/dark theme; zoom 0.6x to 2.5x |
| NSIS installer + portable exes | Partial | `scripts/release.ps1` stages `dist/`; no tag published yet |

## Safety Invariants

1. **Confirmation Gate:** Every mutating verb (`weeder_reap`, `fs_backup_write`, `fs_undo_backup`, `fs_archive_create`, `svc_control`, `reg_write`) requires `confirm: true` (or `--confirm`).
2. **Read-Only Switch:** `--read-only` or `WINCRAFT_READ_ONLY=1` blocks all mutations across CLI, MCP, and GUI.
3. **Backup-Before-Write:** `fs_backup_write` creates a timestamped `.bak` copy before modifying an existing file; `reg_write` exports a timestamped `.reg` snapshot to `%LOCALAPPDATA%\wincraft\backups\` before writing to `HKCU`.
4. **Protected Process Allowlist:** `weeder_reap` refuses to terminate system/host processes (`csrss.exe`, `lsass.exe`, `svchost.exe`, `explorer.exe`, `nssm.exe`, `pwsh.exe`, `code.exe`, `claude.exe`).
5. **NSSM Service Rule:** `svc_control` inspects `sc.exe qc` for NSSM wrappers and always uses `sc.exe stop`/`sc.exe start` rather than killing child processes.

## Lineage -- the Storytold craft-app pattern

Storytold ArtCraft ([storytold/artcraft](https://github.com/storytold/artcraft) -- "the IDE for artists") was the starting point. The 16 craft apps in the Storytold stable each ship one binary that is both the human CLI and the agent MCP server (stdio), headless-first, with deterministic JSON output and an in-process native GUI. That modus operandi and harness is what this repo implements; the code here is independent, the pattern is shared.
