---
created: 2026-12-18T11:53:00+01:00
agent: opencode
model: deepseek-flash
status: in-progress
tags: [wincraft, rust, handover, consolidation, fileops, winops, far]
pinned_head: 5a59798
pinned_dirty: 0
supersedes: HANDOVER_2026-12-16_2300_opencode_wincraft-holdall-merge.md
---

# Handover

## What's happening right now

Phases A, B, C and the Phase D backend of the wincraft holdall plan are landed and the repo docs are
synced with them. Sandra confirmed two open points: "windows-administration-mcp" means
`system-admin-mcp` (alias sysadminops), and no React frontend is wanted in wincraft (egui only).
Next work per the plan is Phase E (archive `filesystem-mcp` + `windows-operations-mcp` with README
pointers, repoint `fileops`/`winops` MCP configs, update FLEET_INDEX / WEBAPP_PORTS), optionally
after the Phase D FAR UI modes.

## Last concrete action

Commits on `wincraft` main (all pushed? NOT pushed yet - `git push` pending):
- a20abb2, 543d515, 5973f16 - Phase A: `SuiteApp` on `craft-biz-ui` shell (`craft-biz-ui`/`craft-biz`
  git tag v0.3.7), welcome overlay (`src/welcome.rs`), Settings page (view 11 / 1-based Page 12),
  DE/EN labels, `COVERAGE` table, README stack + docs + screenshots.
- e2b4ed1, 40114ec, 4348387 - Phase B: `shell.rs` (`win_shell_powershell`, `win_shell_cmd`),
  `filemeta.rs` (`win_fs_get/set_attributes`, `win_fs_get/set_dates`), CLI `shell`/`fs-attributes`/
  `fs-dates`, Shell Console page (view 10 / Page 11).
- 1cadf66, df3c71e, 6dad15e - Phase C: `fileapi.rs`, `dirapi.rs`, `searchapi.rs`
  (`win_fs_file`, `win_fs_dir`, `win_fs_search`), CLI `file|dir|search --op`, 32 MB CLI thread.
- e466bd0, f3637b7, 837c95a - Phase D backend: `links.rs` (`win_fs_link`), `farops.rs`
  (`win_fs_multi_rename`, `win_fs_split`, `win_fs_hex`, `win_fs_compare_trees`), `nlink`/
  `is_symlink`/`link_target` in `FileEntry`, CLI `link|rename|split|hex|compare-trees`.
- 5daed09, 5a59798 - docs sync (PRD section 5, PARITY, UI_PARITY, SAFETY, TIERED_PLAN,
  ARCHITECTURE, crate READMEs, HELP/README 12 pages / 45 tools).
- Session log entries: `mcp-central-docs/operations/session-log/2026-12-17.md` and `2026-12-18.md`.

## Next step

Phase E: add a deprecation pointer at the top of `filesystem-mcp/README.md` and
`windows-operations-mcp/README.md` naming wincraft as the successor (content preserved, add only),
commit each repo, then archive them on GitHub (precedent: `filecraft -> wincraft`, 2026-11-17),
repoint `fileops`/`winops` MCP registrations to the wincraft binary, and update
`mcp-central-docs/projects/FLEET_INDEX.md` + `operations/WEBAPP_PORTS.md`.

## Blockers

None for Phase A-D. Phase E: confirm with Sandra before clicking GitHub archive if `gh` is
not authenticated; `system-admin-mcp` (Phase F) still awaits her fold-in decision.

## Open items from earlier handovers

From HANDOVER_2026-12-16_2300_opencode_wincraft-holdall-merge.md:
- "Sandra to confirm windows-administration-mcp" - answered 2026-12-17: it is `system-admin-mcp`
  (sysadminops). Closed.
- "Sandra to confirm UI track (egui only?)" - answered: no React frontend necessary. Closed.
- Phases B, C, D backend, docs stack - done as listed above.
- Still open: Phase D FAR UI modes, Phase E archive, Phase F sysadminops decision.

## Context the next agent needs

- Tool count is 45 (`tools_catalog()`); tests asserting it: `wincraft-core` unit test
  `catalog_40/45_tools...`, `t2_floor.rs::tools_catalog_has_45_confirm_gated_mutations`,
  `wincraft-mcp` test `mcp_initialize_and_tools_list_roundtrip` (asserts 45), and the app
  `COVERAGE` test (must cover every tool name). Add a COVERAGE row for every new tool.
- `Cargo.lock` `icu_*` must stay at 2.3.x (craft-i18n ~2.3). See docs/DEVELOPMENT.md.
- The CLI (`wincraft-mcp/src/main.rs`) runs `cli_main` on a 32 MB thread; clap's 45-verb tree
  overflows the 1 MB main-thread stack in debug builds.
- `std::os::windows::fs::MetadataExt::number_of_links/volume_serial_number/file_index` are still
  unstable on this toolchain (`windows_by_handle`); `links.rs` uses windows-sys
  `GetFileInformationByHandle` instead. Rust reports NTFS junctions as directory symlinks, so
  `link_kind` labels directory links "junction".
- Gates: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (94 tests at 5a59798), `cargo run -p wincraft-app -- --smoke` (menu
  parity de/en + tofu guard), `--screenshot` when chrome changed.
- Not ported from filesystem-mcp: `run_linter`, `validate_config`, generic `compress`/`decompress`,
  `agentic_file_workflow` (stated in PRD section 5 and PARITY.md).
- Phase D UI (FAR pages/dialogs) NOT built: dual-pane commander, Alt+F6-style link dialog,
  multi-rename dialog with live preview, hex viewer mode, folder-compare view, colour highlight
  rules. Backend is reachable via Ctrl+K palette forms; `docs/UI_PARITY.md` says so.
- Do not write em dashes in code, docs or commit messages; LF only; max 10 files per commit;
  commit attribution `-c user.name="Sandra Schipal (opencode)"`.
- Nothing has been pushed to origin since a20abb2? Check `git log origin/main..main` before
  assuming; last known unpushed range starts at a20abb2.
