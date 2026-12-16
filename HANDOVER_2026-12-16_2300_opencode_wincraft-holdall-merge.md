---
created: 2026-12-16T23:00:00+01:00
agent: opencode
model: deepseek-flash
status: in-progress
tags: [wincraft, rust, handover, consolidation, fileops, winops, far]
pinned_head: 76b6487
pinned_dirty: 0
---

# Handover

## What's happening right now

Decided that `wincraft` is the holdall for Windows file/system operations: vendors in
`filesystem-mcp` (the `fileops` server), `windows-operations-mcp` (the `winops` server),
the shell/exec tools, and new FAR-Manager-derived file operations (links, multi-rename,
hex view, compare trees). Agreed with Sandra to bring `wincraft` up to craft app standards
FIRST, then vendor the operations in. No code has been changed yet; this handover records
the plan and the surveyed ground truth.

## Last concrete action

Surveyed (read-only) on 2026-12-16, evening:

- `wincraft` @ `76b6487`, clean tree, v0.3.0, 4 crates (`cushion-treemap`, `wincraft-core`,
  `wincraft-mcp`, `wincraft-app`), 31 MCP tools.
- `filesystem-mcp` @ D:\Dev\repos\filesystem-mcp (Python FastMCP, port 10742/10743,
  webapp has `file-browser.tsx`).
- `windows-operations-mcp` @ D:\Dev\repos\windows-operations-mcp (Python FastMCP,
  `web_sota/` React app, 14 routes).
- Wrote `HANDOVER_2026-12-16_2300_opencode_wincraft-holdall-merge.md` in `wincraft` root,
  mirrored to `mcp-central-docs/projects/wincraft/`.

## Next step

Phase A1: adopt the shared `craft-biz-ui` crate in `wincraft-app` (skins, theme, i18n,
`skin_toolbar_controls`, `locale_selector`) per `standards/rust-artcraft/CRAFT_ONE_SHOT_SCAFFOLD_STANDARD.md`
section 1 - this single change covers "no skinning", "no i18n", "no crate library usage"
and the sidebar/button-bar chrome. Prove with `cargo test -p wincraft-app` + a screenshot.

## Blockers

- Sandra to confirm what "windows-administration-mcp" refers to. No repo of that name exists
  under D:\Dev\repos. Nearest: `system-admin-mcp` (MCP alias `sysadminops`, Python + React
  dashboard, README claims file recovery / security / disk maintenance / diagnostics / services /
  processes). `wincraft` README already lists `system-admin-mcp` in its subsumption line.
- Sandra to confirm UI track: `wincraft-app` is egui-only. The React `web_sota` / `webapp`
  pages of the two Python repos are retired by `RUST_ARTCRAFT_STANDARD` unless a web frontend
  is explicitly wanted for wincraft.

## Open items from earlier handovers

None. No `HANDOVER_*.md` existed in `wincraft` root or `mcp-central-docs/projects/wincraft/`
before this file.

## Context the next agent needs

### The merge is already declared but not executed

`wincraft` README (v0.3.0) says it "Subsumes windows-operations-mcp, system-admin-mcp (RAM
Weeder), sysinternals-mcp, filesystem-mcp, winrar-mcp, the retired Python filecraft scaffold".
`filecraft` was archived to wincraft on 2026-11-17 (craft consolidation plan). But
`filesystem-mcp` and `windows-operations-mcp` were still committed to on 2026-12-14/15 and are
still registered as `fileops` and `winops` in MCP configs. Three overlapping surfaces.

### wincraft gap list vs craft app standards (Sandra's list, verified in source)

`wincraft-app/src/main.rs` is one ~145 KB file. 10 `Page` enum pages (Dashboard, ProcsAndPorts,
CpuAuditAndThermals, RamWeeder, FileOps, LockInspector, ServicesNssm, StartupAndRegistry,
DoctorAndHelp, DiskTreemap) with emoji labels. Hardcoded obsidian/cyan/emerald theme plus a
light/dark toggle only. Missing: sidebar/button-bar switch, skins, i18n, dashboard/kanban,
welcome modal, shared crate usage (no `craft-biz-ui` / `craft-i18n` in Cargo.toml), chat/LLM
page, README/HELP stack. `docs/` has brochure, PARITY, PRD, SAFETY, TIERED_PLAN, TOOLS,
UI_PARITY; root has HELP.md.

Standards to conform (all under `mcp-central-docs/standards/`):

- `RUST_ARTCRAFT_STANDARD.md`
- `rust-artcraft/CRAFT_ONE_SHOT_SCAFFOLD_STANDARD.md` (skin/i18n crate, section 1)
- `rust-artcraft/CRAFT_MENU_BAR_STANDARD.md` (top menu bar + 5-dialog Help suite)
- `rust-artcraft/EGUI_DESKTOP_UI_AND_PARITY.md` (zoom, theme, UI_PARITY goldens, LLM card)
- `CRAFT_I18N_STANDARD.md` (7 locales en/de/fr/es/ja/ko/zh)
- `rust-artcraft/CRAFT_LLM_PROVIDER_STANDARD.md`
- `rust-artcraft/CRAFT_SKILLS_AND_CHAT_STANDARD.md`
- `rust-artcraft/CRAFT_README_STACK_STANDARD.md`
- `rust-artcraft/CRAFT_SHARED_CRATES.md` (adopted revs: craft-i18n @ 249a41bd...)
- `rust-artcraft/CRAFT_COMMAND_BUS.md`, `rust-artcraft/CRAFT_QUALITY_GATES.md`
- `CRAFT_FLEET_RULES.md`, `CRAFT_BROCHURE_STANDARD.md`

### What the old servers hold that wincraft lacks (vendoring payload)

`filesystem-mcp` (alias `fileops`):

- `file_ops` (18 ops): read_file, write_file, edit_file, delete_file, move_file, copy_file,
  read_file_lines, read_multiple_files, file_exists, get_file_info, head_file, tail_file,
  undo_edit, get_file_hash, append_file, touch_file, compress, decompress.
- `dir_ops` (8 ops): list_directory, create_directory, remove_directory, directory_tree,
  calculate_directory_size, find_empty_directories, copy_tree, move_directory.
- `search_ops` (13 ops): grep_file, count_pattern, search_files, extract_log_lines,
  compare_files, find_duplicate_files, find_large_files, find_todos, find_symbols,
  validate_json, analyze_project, run_linter, validate_config.
- Concurrency-safe writes: per-path asyncio lock + atomic `os.replace()`; edit undo snapshot.

`windows-operations-mcp` (alias `winops`):

- `tools/file_operations/attributes.py`: get/set_file_attributes.
- `tools/file_operations/dates.py`: get/set_file_dates.
- Shell tools (Sandra: "extremely important"): `portmanteau/command_execution.py`,
  `powershell_tools.py`, `utils/command_executor.py`, `extended_command_executor.py`.
- Also: windows_permissions, registry, services, event logs, apps, network, performance,
  accounts, archive_management, windows_automation.
- `web_sota/` React app, 14 routes.

`wincraft` already has (do not re-port): `fs_list`, `fs_du`, `fs_large`, `fs_dups` (3-stage
SHA-256), `fs_hash`, `fs_grep`, `fs_backup_write`, `fs_undo_backup`, `fs_archive_inspect`,
`fs_archive_create`; MFT search + cushion treemap; lock inspect (Restart Manager); services,
startup, tasks, registry, event tail; RAM weeder; cpu/thermal; export CSV/MD/TXT/JSON;
CLI + MCP parity; confirm gates, `--read-only`, `.bak` backups.
wincraft has NO shell/command-execution tool and NO link/hardlink/symlink/junction code
(only `is_symlink` checks inside walks in `crates/wincraft-core/src/fileops.rs`).

### FAR-derived backlog (new, after conformance + core vendoring)

Backend ops in `wincraft-core`:

- `create_link` (hard / symlink / junction; destination_path = new name), `read_link`,
  `delete_link`; `nlink`, `is_symlink`, `link_target` in `fs_list`/info; `find_hardlinked`
  grouped by (st_dev, st_ino). Windows caveats: symlink needs admin or Developer Mode;
  hardlink same volume + NTFS/ReFS files only; junction local dirs only.
- `multi_rename` with regex/pattern + `dry_run` preview table.
- `read_hex` (offset, length, printable dump).
- `split_file` / `combine_files`; `compare_directory_trees` (size/mtime/hash modes).
- `set_file_attributes` / `set_file_dates` (ported from winops); preserve/follow symlink
  semantics in tree walks (loop guard when follow=false).

FAR UI concepts for `wincraft-app` egui (Sandra: the webapp/UI layer CAN replicate these):

- dual-pane commander view with per-pane tabs and column presets; temporary panel;
  hardlink count column sortable + highlight >1; Alt+F6 link dialog; attributes/timestamps
  dialog; multi-rename dialog with live preview; hex viewer mode; folder compare view;
  colour highlight rules (client setting).

### Agreed order (answer to Sandra's "standards first?")

1. Phase A - conform `wincraft` to craft app standards (crates/chrome/i18n/skins/kanban/
   welcome/LLM chat/help+README stack). Do this first: every vendored feature gets wired into
   this chrome, and retrofitting three tool surfaces later costs more.
2. Phase B - vendor `winops` payload: attributes, dates, shell/exec (priority 1).
3. Phase C - vendor `filesystem-mcp` payload: full file_ops/dir_ops/search_ops gaps incl.
   concurrency-safe atomic write.
4. Phase D - FAR additions (links, multi-rename, hex, compare trees, split/combine) backend,
   then the egui pages/modes.
5. Phase E - archive `filesystem-mcp` + `windows-operations-mcp` with README pointers to
   wincraft (precedent: `filecraft -> wincraft`, 2026-11-17); repoint MCP configs
   (`fileops`, `winops`) to wincraft; update FLEET_INDEX / WEBAPP_PORTS / session log.
6. Phase F - decide on `system-admin-mcp` (if that is what Sandra meant by
   windows-administration-mcp): vendor remaining unique ops or leave standalone with pointer.

### Gotchas

- Tool names in wincraft are `win_*` (e.g. `win_fs_list`); the Python servers' tool names were
  `file_ops`, `dir_ops`, `search_ops`, `container_ops`... Keeping dual aliases in the MCP
  dispatcher is how existing configs survive the switch.
- Fleet FakeFind rule: no dead buttons in the UI; a link dialog cannot ship before
  `create_link` exists, hardlink-count column before entries carry `nlink`.
- Never modify `_upstream/craft-libs`; the i18n rev is pinned in CRAFT_SHARED_CRATES.md.
- 10-file max per commit; .bak before batch edits; LF only.
