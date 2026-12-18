# WinCraft — Product Requirements Document (PRD)

**Status:** v0.1.0 shipped (2026-11-09); consolidation Phases A-D landed 2026-12-18 (see section 5)  
**Architecture:** Pure-Rust ArtCraft 3-tier (`wincraft-core`, `wincraft-mcp`, `wincraft-app`), stdio MCP, zero network ports.

## 1. Purpose & Consolidation Scope

Windows host diagnostics, file operations, and system administration were previously fragmented across five Python MCP servers (`windows-operations-mcp`, `system-admin-mcp`, `sysinternals-mcp`, `filesystem-mcp`, `winrar-mcp`) plus the retired Python `filecraft` scaffold. Running five Python virtual environments and four React webapps to inspect and clean up the Windows host consumed hundreds of MB of RAM.

**WinCraft** unifies these capabilities into one native Rust binary (`wincraft.exe` / `wincraft-app.exe`):
1. **Processes, Ports & RAM Weeder** (`system-admin-mcp` + `sysinternals-mcp`)
2. **High-Speed FileOps, Archives & Restart Manager Lock Inspection** (`filesystem-mcp` + `winrar-mcp` + `handle64`)
3. **NSSM-Safe Services, Autoruns, Scheduled Tasks, Registry & Event Logs** (`windows-operations-mcp`)

## 2. Core Model & Single Dispatch Bus

All operations route through `wincraft_core::dispatch(&Command, &ExecOptions) -> Result<Value, WinError>`.
- CLI (`wincraft <verb>`), MCP (`wincraft mcp`), and L3 GUI (`wincraft-app`) call the exact same `dispatch` function.
- `app_dispatch_matches_core_dispatch` verifies L1/L3 parity in CI.

## 3. Non-Goals

- **No kernel driver installation:** File-lock inspection uses the official Win32 Restart Manager (`rstrtmgr.dll`), not unsigned kernel drivers.
- **No HKLM / system-hive destruction:** `win_reg_write` is confined to `HKCU` by default and exports a `.reg` backup before every write.
- **No direct NSSM child-process killing:** `win_svc_control` uses `sc.exe stop/start` and respects NSSM service wrappers.

## 4. UI/UX Architecture & Menu Bar Standard

In accordance with [`CRAFT_MENU_BAR_STANDARD.md`](../../mcp-central-docs/standards/rust-artcraft/CRAFT_MENU_BAR_STANDARD.md):
- **Pattern 2 (Viewport-Centric Host Workstation):** Persistent process/port telemetry stage and lock inspection canvas. For service/system daemons where `File` is session-based, the menu bar implements the mandatory 5+ bookends (`Session`, `Edit`, `View`, `Insert`, `Commands`, `Window`, `Help`). Top quick button row acts as accelerators into the `View` menu. To add a new system inspector:
  1. Register a visibility toggle in the `View` or `Window` menu.
  2. Add an entry in the sidebar System / Diagnostics toolbox.
  3. Wire the action directly into the universal `Command::dispatch` bus.
- **Top Menu Bar Hierarchy:**
  - `Session`: Refresh Host Snapshot (`Ctrl+R`), Export System Diagnostics (`Ctrl+E`), Preferences (`Ctrl+,`), Quit (`Ctrl+Q`).
  - `Edit`: Copy Row / Telemetry, Select All, Search / Filter (`Ctrl+F`).
  - `View`: Process Manager, Port & Network Socket Matrix, Restart Manager File Locks, NSSM Services, Event Viewer, Theme (`Dark`/`Light`).
  - `Insert`: Add Scheduled Task, Create Service Entry, Register Environment Variable.
  - `Commands`: Kill Process Tree, Restart NSSM Service, Terminate Locking Processes, Flush Standby RAM, Query Event Logs.
  - `Window`: Reset Layout, Telemetry Viewport, Service Inspector, Diagnostics Log Dock.
  - `Help` (Mandatory 5-Dialog Suite): `Command Palette...` (`Ctrl+K`), `Keyboard Shortcuts...` (`F1`), `Project Files & Docs...`, `Licenses & Notices...`, `About WinCraft`.
- **Behavioral Mechanics:** Smooth `switch_on_hover` between top-level menus, zero-unsafe immediate-mode rendering, and headless `--smoke` parity.

## 5. Consolidation status (2026-12-18)

The window now runs on the shared `craft-biz-ui` suite shell (`SuiteApp`), which supersedes the hand-rolled menu bar described in section 4 for chrome, Help suite, palette and settings; the app menu keeps app-specific items in `Commands` and `Safety`.

| Phase | Scope | Status |
|---|---|---|
| A | Suite shell conformance: nav rail with Sidebar / Button bar / None, skins, i18n chrome, tabbed Help Center (HELP.md + docs), Ctrl+K palette, chat dock, welcome overlay, Settings page (12 pages), DE/EN labels for nav/top bar/menus/settings, `COVERAGE` for every tool, docs stack (`ARCHITECTURE`, `CONFIGURATION`, `DEVELOPMENT`, `TROUBLESHOOTING`, `llms.txt`, screenshots) | Done |
| B | winops payload: `win_shell_powershell`, `win_shell_cmd` (working dir, timeout 1-300 s, stdin, capture, truncation), `win_fs_get/set_attributes`, `win_fs_get/set_dates`, CLI `shell` / `fs-attributes` / `fs-dates`, Shell Console page | Done |
| C | filesystem-mcp payload: `win_fs_file`, `win_fs_dir`, `win_fs_search` portmanteau (file_ops, dir_ops, search_ops minus the gaps below) with atomic LF writes, per-path lock and `.bak`; CLI `file` / `dir` / `search` | Done |
| F-parity | winops/filesystem-mcp parity batch (2026-12-19): `win_fs_compress`, `win_json`, `win_sys_query`, `win_proc_mgmt`, `win_env_vars`, `win_firewall`, `win_acl`, `win_task_admin`, `win_reg_admin`, `win_event_admin`, `win_apps`, `win_accounts`; sha1/md5 hash algorithms; catalog 58 tools. Deliberately out: Docker container exec/cp (docker-mcp), LLM `agentic_*` workflows (no server-side sampling), `expand_cab` (tar.exe/7z extraction covers most), `test_concurrency_safety` test helper, `server_shutdown` | Done (not live-verified: firewall add/delete, task create/delete/run, acl mutations, environment set/delete, event clear/export, accounts mutations, apps uninstall, reg delete/export/import - these run confirm-gated against the live system with no automated test) |
| D+ | FAR extras follow-up (2026-12-18): `win_fs_archive_extract` (ZIP native, RAR/7z via 7z.exe or tar.exe), Commander tabs / sortable columns / multi-select marks, attribute+date set dialog, split/combine panel, compare-folders copy sync, Editor & Viewer page (viewer with line numbers, editor with find/replace, Save, Undo last save) | Done; temporary panel, column presets and regex/mask multi-rename remain |
| D | FAR-derived backend: `win_fs_link` (hard/symlink/junction, link_info, find_hardlinked), `win_fs_multi_rename` (dry-run, staged swaps), `win_fs_split` (split/combine), `win_fs_hex`, `win_fs_compare_trees`; `nlink` / `is_symlink` / `link_target` in `fs_list`; FAR Commander page (Page 13): dual panes, link dialog (Alt+F6), attributes/dates of selection, multi-rename preview/apply, hex viewer, compare folders, link highlight | Done (commander core set; per-pane tabs, temp panel and column sorting not built) |
| E | Archive `filesystem-mcp` and `windows-operations-mcp` with README pointers to wincraft; repoint `fileops` / `winops` MCP configs; update FLEET_INDEX / WEBAPP_PORTS | Done 2026-12-18: README pointers pushed (filesystem-mcp 69a7af3, windows-operations-mcp 2740223), both repos archived on GitHub (isArchived true), ports 10742/10743/10748/10749 freed in WEBAPP_PORTS, FLEET_INDEX rows marked Archived -> wincraft. MCP client configs (`fileops`/`winops` entries in Claude Desktop and opencode) still point at the old Python servers until the Phase B-D wincraft binary is built/installed there - pending Sandra's go because it changes live tool surfaces |
| F | `system-admin-mcp` (sysadminops) fold-in decision | Open with Sandra |

Known gaps from the ports (kept honest): `run_linter`, `validate_config`, `compress`/`decompress` (zip covered by `fs_archive_*`), `agentic_file_workflow`, and a dedicated FileOps manager UI beyond palette forms. `docs/PARITY.md` tracks the tool-by-tool mapping. Not ported to a React frontend by decision (egui-only window).
