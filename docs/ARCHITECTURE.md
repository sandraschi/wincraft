# WinCraft Architecture

WinCraft is a Pure-Rust ArtCraft 3-tier workspace. Every operation is a `wincraft_core::Command`;
the CLI, the MCP server and the desktop window all route through `wincraft_core::dispatch`.

## Crates

| Crate | Layer | Owns |
|---|---|---|
| `crates/wincraft-core` | L1 | `Command` enum, `dispatch(cmd, opts)`, `ExecOptions` (read-only, confirmation, confinement root), tool catalog (`tools_catalog`, `mcp_tools::tools_json`, `mcp_tools::parse_mcp_tool_call`), tabular export engine (`export.rs`), and the domain modules below. No egui, no clap, no ports. |
| `crates/wincraft-mcp` | L2 | `wincraft` binary: clap CLI (a verb per tool, generic `file`/`dir`/`search`/`link --op` portmanteau verbs, Cards/List/JSON/CSV/MD/TXT, filter/sort/page/export) and `wincraft mcp` stdio JSON-RPC 2.0 server (`initialize`, `tools/list`, `tools/call`, `prompts/list`, `resources/list`; 60 tools). |
| `crates/wincraft-app` | L3 | `wincraft-app` binary + `wincraft_app` library: the desktop window on `craft_biz_ui::app::Shell` (`impl SuiteApp for WinCraftApp`), the 18 workspace pages, welcome overlay (`welcome.rs`), and the `COVERAGE` table mapping all 60 MCP tools to window places. |
| `crates/cushion-treemap` | lib | Squarified hierarchical cushion treemap layout engine, shared with the MFT treemap page. |

## Core modules (`wincraft-core/src`)

- `lib.rs` -- `Command`, `ExecOptions`, `dispatch`, `tools_catalog`, `WinError`.
- `mcp_tools.rs` -- MCP tool name/argument mapping (`parse_mcp_tool_call`, long and short aliases such as `win_fs_list` / `fs_list`) and the public tool schema (`tools_json`). Shared by L2 and L3 so the surfaces cannot drift.
- `fileops.rs` -- `fs_list`, `fs_du`, `fs_large`, `fs_dups` (3-stage streaming SHA-256), `fs_hash`, `fs_grep`, `fs_backup_write` (LF-normalised, mandatory `.bak`), `fs_undo_backup`, `fs_archive_inspect`, `fs_archive_create`.
- `filemeta.rs` -- NTFS attributes (`GetFileAttributesW`/`SetFileAttributesW`: readonly, hidden, system, archive, temporary, offline, encrypted) and created/modified/accessed timestamps (`GetFileTime`/`SetFileTime`, RFC 3339 UTC in and out). Ported from winops `attributes.py` + `dates.py`.
- `shell.rs` -- `powershell.exe` and `cmd.exe` execution with working directory, hard timeout 1-300 s (process killed on expiry), piped stdin, separate stdout/stderr capture, truncation and exit code. Ported from winops `winops_cmd/powershell` and `winops_cmd/cmd` (`command_execution.py`); the same `run_shell` helper also drives the `winadmin` PowerShell probes. App surfaces: `win_shell_powershell` / `win_shell_cmd`, CLI `shell`, Shell Console page (Page 12) and the Commander command-line dock.
- `fileapi.rs` -- `file_ops` port: read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit. Atomic writes (temp sibling + rename), per-path in-process lock, LF normalisation, `.bak` before write/edit; UTF-8 text.
- `dirapi.rs` -- `dir_ops` port: list_directory (delegates `fs_list`), create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory; shared `walk_files` and case-insensitive `glob_match`.
- `searchapi.rs` -- `search_ops` port: count_pattern, search_files (filename glob), compare_files (LCS unified diff), extract_log_lines (levels + ISO time bounds), find_todos, find_symbols (declaration scanner), validate_json, analyze_project.
- `links.rs` -- FAR-derived links: create_link (hard via `fs::hard_link`, symlink via `std::os::windows::fs::symlink_*`, junction via `mklink /J`), read_link, delete_link (removes the link only; never real files), link_info (`nlink`, `link_target`, kind), find_hardlinked (Win32 `GetFileInformationByHandle`: volume serial + file index + nNumberOfLinks).
- `farops.rs` -- FAR-derived ops: multi_rename (rule or explicit pairs, prefix/suffix/case/folders, `{date}`/`{time}`/`{parent}` tokens, dry_run preview, undo sidecar, two-phase staging for swaps, conflict refusal), hex_dump, split/combine (`<name>.partNNN`, atomic combine), compare_trees (size / mtime / SHA-256, include/exclude, slack, newer/older/orphan).
- `syncops.rs` -- `win_fs_sync`: update / mirror / two_way plans from the same tree walk; dry-run default; apply copies with `.bak` and lists mirror deletions first.
- `fileops.rs` `FileEntry` carries `nlink`, `is_symlink` and `link_target` alongside name/size/date. Archive extract/compress live here too (`fs_archive_extract`, `fs_compress`).
- `jsonops.rs` -- JSON utilities (`win_json`): read/validate/format/write, RFC 7386 merge patch, extract JSON from text.
- `winadmin.rs` -- winops parity: `sys_query` (CIM/WMI, performance, health, test_port), `proc_mgmt` (info, resources, kill via weeder allowlist), `env_vars`, `firewall` + diag, `acl` (icacls), `task_admin` (schtasks), `reg_admin` (list/delete/export/import), `event_admin` (Get-WinEvent/wevtutil), `apps` (uninstall keys), `accounts` (net.exe). One `Command::WinAdmin { area, args }` variant with `is_mutating(area, op)` gating.
- `hash.rs` carries sha256 (own FIPS implementation), plus sha1 and md5 (digest crates) for `win_fs_hash --algorithm`.
- `sysadmin.rs` -- service list/control (NSSM-safe `sc.exe`), startup items, scheduled tasks, registry read/write (`.reg` backup), event log tail, environment audit.
- `proc_ports.rs` -- process list and TCP/UDP port map correlated with the fleet `WEBAPP_PORTS.md` when `WINCRAFT_PORTS_DOC` points at it.
- `locks.rs` -- Windows Restart Manager (`rstrtmgr.dll`) file-lock inspector.
- `cpu_audit.rs` -- CPU hogger audit and thermal readings.
- `wiztree/` -- vendored NTFS MFT reader (direct MFT scan with a PowerShell fallback), disk usage summaries, D3 treemap HTML.
- `hash.rs` -- streaming hash helpers.
- `export.rs` -- `OutputFormat` (`Cards` default), `payload_to_tabular`, `filter_sort_paginate`, `render_tabular`.

## Data flow

```
CLI verb / MCP tool / window action
        -> wincraft_core::mcp_tools::parse_mcp_tool_call (MCP and window)
        -> wincraft_core::Command
        -> wincraft_core::dispatch(&cmd, &ExecOptions)
        -> serde_json::Value payload
        -> render (Cards / List / JSON) or export (CSV / MD / TXT / JSON)
```

Mutations require `confirm: true` at the command level; `--read-only` / `WINCRAFT_READ_ONLY=1`
rejects them before dispatch; `--root` confines filesystem, lock and archive paths.

## Desktop window (L3)

`wincraft-app` implements `craft_biz_ui::app::SuiteApp` and runs inside `craft_biz_ui::app::Shell`.
The shell supplies: navigation rail with Sidebar / Button bar / None modes, skins and Dark/Light,
language switch, top bar (search, view modes, theme, palette, signals), menu bar (`File`, `Edit`,
`View`, app middle menus `Commands` and `Safety`, `Window`, `Help`), tabbed Help Center built from
the embedded `HELP.md` plus `docs/*.md`, Ctrl+K command palette with forms generated from the MCP
tool schema, shared chat dock, Ctrl+wheel zoom and `ui.json` persistence.

The app supplies, through `SuiteApp`:

- `tools()` -> `wincraft_core::mcp_tools::tools_json()` (60 tools).
- `call(tool, args)` -> `parse_mcp_tool_call` -> `dispatch` (same path as CLI and MCP).
- `nav()` -> the 18 pages in collapsible groups: Dashboard (hero, KPIs, action buttons),
  Host & Disks, Processes, Ports, CPU Audit & Thermals, RAM Weeder,
  High-Speed FileOps, Who Locks This File?, Services & NSSM, Startup & Registry,
  Doctor Tools & Brochure, MFT Cushion Treemap, Shell Console, Settings, FAR Commander
  (tabbed dual panes, sortable columns, marks, link dialog, attribute/date get+set,
  multi-rename preview/apply, split/combine, hex viewer, folder compare with copy sync),
  Folder Rename (preview-first batch rename), Folder Sync (compare then update/mirror/two-way),
  Editor & Viewer (line-number viewer, editor with find/replace, Save, Undo last save).
- `view()` -> `render_active_page` (Cards default, List, JSON; filter/sort/pagination/export per
  dataset; quick actions call `Commands` directly) plus the welcome overlay on first run.
- `menus()` / `menu_action()` -> WinCraft-specific File, Export, Commands, Safety and help items.
- `docs()`, `info()`, `help_md()` -> Help Center content and About facts.
- `preferences_view()` -> the Settings page (view 11).
- `chat() == true` -> the shared chat dock; LLM provider settings are the shell's
  Window > LLM & Settings panel.

`COVERAGE` lists a window location for every one of the 45 tools; the test
`every_mcp_tool_has_a_window_entry` fails when a tool has no entry or an entry names a tool that
no longer exists.

## Storage locations

All runtime state lives under `%LOCALAPPDATA%\wincraft\`:

| Path | What |
|---|---|
| `ui.json` | Suite shell settings (dark/light, skin, zoom, language, layout, recent) |
| `welcome.json` | Welcome overlay preference (`show_on_startup`) |
| `exports/` | CSV/MD/TXT/JSON exports from the window |
| `brochure/` | Where the brochure openers look for the PDF/EPUB/HTML copies |
| `backups/` | Timestamped `.bak` copies from `fs_backup_write` and `.reg` snapshots from `reg_write` |

The app crate writes nothing else; exports and backups go through `ExecOptions` confinement where
a root is set.
