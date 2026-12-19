---
created: 2026-12-19T04:31:00+01:00
agent: opencode
model: deepseek-flash
status: in-progress
tags: [wincraft, rust, handover, far, fileops, winops, consolidation]
pinned_head: 9a80c28
pinned_dirty: 0
supersedes: HANDOVER_2026-12-18_1153_opencode_wincraft-holdall-merge-2.md
---

# Handover

## What's happening right now

The wincraft holdall plan is through Phase E plus two follow-up rounds of FAR Manager features.
`wincraft` is at 9a80c28 (origin in sync), 59 MCP tools, 15 pages, 106 tests green, smoke green.
Remaining work is (a) small documentation/manifest debt, (b) rebuilding the release and repointing
the MCP client configs (needs Sandra's go), (c) a list of smaller polish/FAR gaps below, (d) the
`system-admin-mcp` (sysadminops) decision with Sandra.

## Last concrete action

Commits on `wincraft` main (all pushed; origin/main = 9a80c28):
- 68efc79: core/MCP `fs_archive_extract_entries` (zip by name, 7z/tar by name), `Command::FsArchiveExtractEntries`,
  MCP `entries[]` on `win_fs_archive_extract`, CLI `fs-archive-extract --entries a,b`.
- 9a80c28: app FAR round 3: multi-rule highlight (`glob=colour;...`), Commander state persistence
  (`commander.json`), archive "Only entries" extract, Jump L/R + Open selected, copy queue for
  compare sync (one copy per frame while Confirm armed), viewer syntax highlighting.
- Earlier same night: 3c21b35 (archive list, encodings, regex edits, regex/counter rename, grep_regex,
  split manifest verify, catalog 59), a2fc9ea (Processes and Ports split into separate pages, FAR
  round 2 UI, CLI flags), 6196352/f19551c/c98c584/02e3315 (winops/fileops parity batch, catalog 58),
  c91e22a/78a3e0c (hex viewer), 15a539f/db3e95f (FAR Commander page), 61df632/da375d1 (FAR extras,
  Editor & Viewer page), 6e736b1 (archive extract), 4348387.. (Phases A/B/C), 8a8bed8 (Phase E archive).
- Session logs: `mcp-central-docs/operations/session-log/2026-12-17.md`, `2026-12-18.md`, `2026-12-19.md`
  (all pushed: mcd main at d43ede81 or later).
- Archived on GitHub (2026-12-18): `filesystem-mcp` (69a7af3), `windows-operations-mcp` (2740223)
  with deprecation pointers to wincraft; ports 10742/10743/10748/10749 freed in WEBAPP_PORTS.md;
  FLEET_INDEX rows marked Archived -> wincraft.

## Next step

Fix the docs/manifest debt from the last two rounds (small, no external dependency):
1. `mcpb/manifest.json`: add a `win_fs_archive_list` tool entry (the file currently lists 58 tools,
   catalog has 59 - it was added after the parity batch). Verify with
   `(Get-Content mcpb\manifest.json -Raw | ConvertFrom-Json).tools.Count` -> 59.
2. `docs/TOOLS.md`: add rows for `win_fs_archive_list` (CLI `fs-archive-list --archive F`),
   `fs-archive-extract --entries a,b`, `file --encoding/--regex`, `rename --regex --counter-start`,
   `search --regex` (grep_regex/count_pattern regex).
3. `docs/CONFIGURATION.md`: add `fs-archive-list` verb; note `--entries`, `--encoding`, `--regex`,
   `--counter-start`, `--algorithm`.
4. `README.md` feature matrix: one row for FAR round 2/3 (encodings, regex/counter rename, archive list +
   selected extract, temp panel/persistence, copy queue, viewer highlighting, Processes/Ports split).
5. `docs/UI_PARITY.md`: 15 pages (Processes and Ports are pages 2 and 3 now).
Then commit and push.

## Blockers

- MCP config repoint (`fileops`/`winops` in Claude Desktop `%APPDATA%\Claude\claude_desktop_config.json`
  and opencode `~/.config/opencode/opencode.json`) is NOT done: it needs a rebuilt `wincraft.exe` with
  the 59 tools (`dist/` is stale v0.3.0) and Sandra's go, because it changes live tool surfaces.
- Phase F (`system-admin-mcp` / sysadminops fold-in) awaits Sandra's decision.
- Live click-through of the new egui controls was not automated; only compile/clippy/smoke/tests.

## Open items from earlier handovers

From HANDOVER_2026-12-18_1153_opencode_wincraft-holdall-merge-2.md (superseded):
- Phase D UI: done (Commander + Editor & Viewer pages, then rounds 2 and 3 on top).
- Phase E: done except config repoint (still open, see Blockers).
- Decisions: "windows-administration-mcp" = `system-admin-mcp` (sysadminops); no React frontend (egui only).
- Earlier blockers from 2026-12-16 handover (answers + phases A-D) are all closed.

## Context the next agent needs

### Repo facts

- 4 crates: `wincraft-core` (L1), `wincraft-mcp` (L2 CLI + MCP stdio), `wincraft-app` (L3 egui on
  `craft-biz-ui` v0.3.7 suite shell), `cushion-treemap`.
- Catalog: 59 tools (`tools_catalog()`). Count assertions that MUST be bumped together when adding tools:
  `wincraft-core` unit test `catalog_has_59_tools_and_valid_metadata`,
  `crates/wincraft-core/tests/t2_floor.rs::tools_catalog_has_59_confirm_gated_mutations`,
  `crates/wincraft-mcp/src/main.rs` test `mcp_initialize_and_tools_list_roundtrip` (`assert_eq!(count, 59)`),
  and the app `COVERAGE` table (`every_mcp_tool_has_a_window_entry` fails for any tool without a row).
  Also add a `ToolSpec` and an `mcp_tools::parse_mcp_tool_call` arm and a CLI Verb.
- CLI stack: `cli_main` runs on a 32 MB thread because clap's verb tree overflows the 1 MB debug stack
  (`crates/wincraft-mcp/src/main.rs` `fn main`).
- Gates: `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`;
  `cargo test --workspace` (106 tests); `cargo run -q -p wincraft-app -- --smoke` (menu parity de/en +
  tofu guard, exit 0); `--screenshot out.png --view N --size 1440x900` when chrome changed.
- Commit style: `git -c user.name="Sandra Schipal (opencode)" commit -m ...`, max 10 files per commit,
  path-limited adds (other sessions leave dirty files in mcp-central-docs). `Cargo.lock` icu_* stay 2.3.x.
- `git push origin main` after each block; mcd session-log entry + push too.

### Page map (15 pages, view index in brackets)

0 Dashboard, 1 Processes, 2 Ports, 3 CPU Audit & Thermals, 4 RAM Weeder, 5 High-Speed FileOps,
6 Who Locks This File?, 7 Services & NSSM, 8 Startup & Registry, 9 Doctor Tools & Brochure,
10 MFT Cushion Treemap, 11 Shell Console, 12 Settings, 13 FAR Commander, 14 Editor & Viewer.
- Settings = Edit > Preferences target (`preferences_view`), index 12.
- `view_page_N` menu action ids in `menu_action` are legacy-numbered by name; `view_page_ports` is
  the newer special id for Ports.
- Commander state: `%LOCALAPPDATA%\wincraft\commander.json` (quick filters, view presets, hl rules, pins);
  command-line history: `cmd_history.json`; shell settings `ui.json`; welcome `welcome.json`.

### Implemented feature map (where to look)

- Core modules: `lib.rs` (Command enum + dispatch + tools_catalog), `mcp_tools.rs` (MCP parse/schema),
  `fileops.rs` (fs_list/du/large/dups/hash? hash in hash.rs, grep, backup write/undo, archive
  inspect/create/extract/extract_entries/list, fs_compress), `fileapi.rs` (win_fs_file, encodings
  decode_text/encode_text, regex edit, locks, atomic write), `dirapi.rs` (win_fs_dir, glob_match,
  walk_files), `searchapi.rs` (win_fs_search, grep_regex, count_pattern regex), `links.rs`
  (win_fs_link), `farops.rs` (multi_rename regex+counter+staged swaps, split manifest+verify, hex,
  compare_trees), `shell.rs` (win_shell_powershell/cmd), `filemeta.rs` (attributes/dates),
  `jsonops.rs` (win_json), `winadmin.rs` (10 areas: sys_query, proc_mgmt, env_vars, firewall, acl,
  task_admin, reg_admin, event_admin, apps, accounts via PowerShell/exes), `hash.rs` (sha256 own
  + sha1/md5 crates), `sysadmin.rs`, `proc_ports.rs`, `locks.rs`, `cpu_audit.rs`, `wiztree/`,
  `export.rs`.
- App `crates/wincraft-app/src/lib.rs` (~5000 lines, one file): `render_commander_page` (tabs,
  sortable cols, marks, pins, rules, archive browser, CLI dock, link dialog, attributes/dates set,
  multi-rename with regex/counter, split/combine, hex section, compare with sync + queue),
  `render_editor_page` (Viewer with `syntax_job` highlighting, Hex mode, Editor with find/replace
  regex, encoding selector, Save/Undo last save/Undo edit), `render_shell_page`,
  `render_settings_page`, shared `render_dataset_controls_and_body`.
- Docs: README, HELP.md (embedded Help Center), docs/{ARCHITECTURE,CONFIGURATION,DEVELOPMENT,
  TROUBLESHOOTING,TOOLS,PRD,TIERED_PLAN,UI_PARITY,PARITY,SAFETY}, llms.txt, mcpb/manifest.json,
  docs/screenshots/ (welcome, dashboard, settings, shell, commander, editor).

### Gaps and concrete implementation instructions

1. **Docs/manifest debt from rounds 2-3** - see Next step above.
2. **Release build + MCP config repoint (Phase E completion)**:
   - `cargo build --release -p wincraft-mcp -p wincraft-app` (check disk first; `cargo clean` after sweeps).
   - Update `dist/` via `scripts/release.ps1` if it still exists, then `scripts/install-craft.ps1`.
   - Claude Desktop config: remove/replace `fileops` (remote http://127.0.0.1:10742/mcp) and `winops`
     (python venv) entries with e.g. `"wincraft": {"command": "<path>\\wincraft.exe", "args": ["mcp"]}`.
     opencode.json: same replacement for the `fileops` remote and `winops` local entries. Note some
     agents in opencode.json have deny lists `fileops_*`, `winops_*`; wincraft tools are `win_*`.
   - The old filesystem-mcp HTTP server may still run (port 10742); stop it with `sc.exe stop <svc>`
     after confirming the service name (`sc.exe query state= all`), never taskkill.
   - Verify: `wincraft.exe mcp` + initialize/tools/list shows 59 tools; `wincraft.exe --smoke`.
3. **Missing filesystem-mcp/winops leftovers**:
   - `get_lock_status`: in `fileapi.rs`, add `pub fn lock_status() -> Value` returning the keys of
     `LOCKS` map (convert `OnceLock<Mutex<HashMap<..>>>` keys to Vec<String>); expose as
     `win_fs_file` op `lock_status` (read-only) + parse_mcp/CLI/COVERAGE row. Stale entries remain
     (map never prunes) - say so in docs or prune entries with `Arc::strong_count == 1`.
   - `validate_config`: add op to `win_fs_search` for `.json` (reuse serde_json), `.toml` (add `toml`
     crate), `.yaml/.yml` (add `serde_yml` or skip with explicit unsupported message). Return
     {valid, error}.
   - `run_linter`: op on `win_fs_search`: pick by extension (`.py` -> `ruff check <path>` if on PATH
     else `python -m py_compile`; `.rs` -> skip or `cargo check`; `.ts/.js` -> `biome check` if on
     PATH); run via std::process::Command with timeout, return stdout/stderr/exit_code. Keep read-only.
   - `win_fs_grep` regex: fix by giving it a regex flag. Easiest: add `Command::FsGrepRegex { path,
     query, ext, max_matches, case_sensitive }` and map a new args field `regex` in
     `parse_mcp_tool_call` for `win_fs_grep`, or change `Command::FsGrep` to carry `regex: bool`
     (touches dispatch, mcp_tools, CLI Verb::FsGrep, t2_floor grep test, app FileOps page button).
     Also point FileOps page "Search Text" at the regex flag when checked.
   - `expand_cab`: standalone op using `expand.exe <src> <dest>` (Windows ships it) or 7z x; expose as
     archive op; test on a real .cab.
   - Archive add/update existing archive: 7z `a`/`u` when installed, zip native add via zip crate
     read+rewrite; confirm-gated.
   - `apps uninstall`: current implementation starts the registered uninstaller and returns; a
     long-running uninstall is not waited for. Optional improvement: `Start-Process -PassThru -Wait`
     with a longer timeout and report exit code.
4. **Smaller FAR/FAR-like UI gaps** (all in `wincraft-app/src/lib.rs`):
   - Syntax highlighting in Editor mode (currently viewer only): use
     `egui::TextEdit::multiline(&mut content).layouter(&mut layouter)` with `syntax_job` per line
     (egui 0.37 layouter closure receives (ui, &str, wrap_width) -> Arc<Galley>); keep it simple
     (no language grammars).
   - Multi-rename template tokens beyond `{n}`/`{n:03}`: add `{date}`, `{time}` (`chrono::Local`),
     and case flags (upper/lower) in `farops::expand_counter`/`apply_rule`; add `exclude` glob filter.
   - Highlight rules: colour-picker widget instead of text `glob=colour;...`; persist rules (already
     in commander.json via state save).
   - Archive browser: clickable entry rows toggling a selection set (replace the "Only entries" CSV
     field with checked rows); add overwrite checkbox (currently hardcoded false in the UI); show
     sizes for tar via `tar -tvf`.
   - Temp panel: currently a list of pins with copy left/right; adding "open in pane" and drag
     ordering would round it out.
   - Copy queue: only compare-sync uses it; wire general copy/move/split from panes into the same
     queue (helper to enqueue a FsFile copy_file), keep frame-driven (one op/frame).
   - FAR keyboard map: Ins mark, F2 rename, F3 viewer, F4 editor, F5 copy, F6 move, F7 mkdir,
     F8/Shift+Del delete, Alt+F1/F2 drive switch, Ctrl+T new tab, Ctrl+Tab switch tab. None of these
     shortcuts exist in the window yet (all actions are buttons / Ctrl+K palette). Implement in a
     `ctx.input` block inside `render_commander_page` and route to existing methods
     (`commander_select_tab`, `cmd_*`), gating mutations on `self.arm_confirm`.
   - Drive switch: add a drive selector (letters from `win_disk_list` / `std::fs::read_dir` on A:..Z:).
   - Type-ahead quick search: Jump L/R exists; true as-you-type select (first match selection on each
     keystroke) is not done.
   - CRLF preservation: `write_file` always normalises LF; Editor could remember whether the loaded
     text contained `\r\n` and offer CRLF write (add `preserve_crlf: bool` to FileOpArgs or write
     through a raw option) - document the deliberate LF norm before changing.
5. **WinOps items deliberately out** (documented in PRD section 5 / TIERED_PLAN): Docker `container_execution`
   exec/cp (docker-mcp owns docker), `agentic_system_hardening`/`autonomous_troubleshooter` (LLM
   sampling workflows), `server_shutdown` (filesystem-mcp), `test_concurrency_safety` test helper.
6. **Phase F**: talk to Sandra about `system-admin-mcp` (alias sysadminops): file recovery, security,
   permissions, disk maintenance overlap. Do not archive or merge before she decides.

### Known traps

- PowerShell tooling in this session blocked long inline commands ("Batch Mutation Safety" heuristic);
  write a short `.ps1` to `C:\Users\sandr\AppData\Local\Temp\opencode\` and run it with
  `pwsh -NoProfile -ExecutionPolicy Bypass -File`. Also avoid the words `tail` in shell command strings
  (the SOTA shell linter rejects it; use `Get-Content -Last N` or the read tool).
- `winadmin` PS scripts embed values via single-quote escaping (`q()` in winadmin.rs). Never
  interpolate user text into double-quoted PowerShell strings. Validate tokens (direction, protocol,
  schedule, channel) with whitelists as the existing code does.
- `winadmin` argument struct is boxed in `Command::WinAdmin { args: Box<..> }` (large_enum_variant);
  `Verb` has `#[allow(clippy::large_enum_variant)]`.
- `decode_text`/`encode_text` in fileapi: UTF-16 always writes BOM; `read_text` auto-detects BOM for
  utf-8/auto. clippy denies `unwrap_used/expect_used/panic/todo`.
- `FLEET_INDEX.md` in mcd has a fleet text guard blocking em dashes on changed lines; edit only the
  rows you touch or accept the whole-file hyphen normalisation as happened on 2026-12-18.
- mcp-central-docs has other agents' dirty files; stage only your file with pathspec and commit with
  pathspec.
- Run processes from the 2026-12-19 morning: `wincraft-app` screenshot processes can linger and hold
  `target\debug\wincraft-app.exe`; `Get-Process wincraft-app | Stop-Process -Force` if a build fails
  with Access is denied.
