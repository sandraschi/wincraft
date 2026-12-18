# WinCraft — Tiered Execution Plan

**Parent Standard:** [`RUST_ARTCRAFT_STANDARD.md`](../../mcp-central-docs/standards/RUST_ARTCRAFT_STANDARD.md)  
**Menu Bar Standard:** [`CRAFT_MENU_BAR_STANDARD.md`](../../mcp-central-docs/standards/rust-artcraft/CRAFT_MENU_BAR_STANDARD.md)  
**Architecture Model:** 4-Tier ArtCraft Incremental Delivery  
**Status:** Active  

---

## Architecture Flow

```
Tier 1: Core Engine ──> Tier 2: MCP / CLI ──> Tier 3: Desktop UI ──> Tier 4: Menu Bar, Help & Packaging
(wincraft-core)        (wincraft-mcp)        (wincraft-app)        (Hardened Workstation)
```

---

## Tier Specifications

### Tier 1 — Core Host Diagnostics & Win32 Engine (`wincraft-core`)
- [x] L1 `Command::dispatch` universal system execution bus.
- [x] Windows process, port, and RAM inspection engine (`Toolhelp32`, `IPHLPAPI`).
- [x] Win32 Restart Manager file-lock inspection (`rstrtmgr.dll`).
- [x] NSSM-safe service lifecycle control via `sc.exe`.
- [x] HKCU registry operations with pre-mutation `.reg` backups.
- [x] `#![forbid(unsafe_code)]` or strictly audited Win32 FFI containment.

### Tier 2 — Headless Driver & FastMCP (`wincraft-mcp`)
- [x] Unified CLI `wincraft` with `--json` output.
- [x] FastMCP stdio server communicating over JSON-RPC 2.0 (17 tools).
- [x] Zero network port footprint.
- [x] Headless `--smoke` verification without window initialization.

### Tier 3 — Desktop Workstation UI (`wincraft-app`)
- [x] Immediate-mode `egui` 0.37 / `wgpu` workstation.
- [x] Live process monitor with CPU/RAM metrics and port matrix.
- [x] File lock unlocker HUD and NSSM service control board.

### Tier 4 — Craft Menu Bar Standard, Help Suite & Hardened Verification
- [ ] Universal 8-menu bar (`Session`/`File`, `Edit`, `View`, `Insert`, `Commands`, `Window`, `Help`) with `switch_on_hover`.
- [ ] Mandatory 5-dialog Help suite (`Command Palette...`, `Keyboard Shortcuts...`, `Project Files & Docs...`, `Licenses & Notices...`, `About WinCraft`).
- [ ] Fleet UI/UX Pattern 2 adherence: viewport-centric navigation, top button row mapped to View toggles, panel visibility managed via `View` / `Window`.
- [ ] Tofu Guard verification (100% font glyph coverage, zero tofu placeholder boxes).
- [ ] Headless `--smoke` parity validation.
- [ ] Standalone release binary packaging and NSIS installer.

## Consolidation road (2026-12-16..18) — the holdall plan

Tracks `mcp-central-docs/projects/wincraft/HANDOVER_2026-12-16_2300_opencode_wincraft-holdall-merge.md` (Phases A-F).

- [x] **Phase A** (2026-12-17, a20abb2 + 543d515 + 5973f16): suite shell (`SuiteApp` on `craft-biz-ui`): nav rail Sidebar/Button bar/None, skins, i18n chrome, Help Center from HELP.md + docs, Ctrl+K palette, chat dock, welcome overlay, Settings page, DE/EN labels, COVERAGE for every tool, docs stack + screenshots.
- [x] **Phase B** (2026-12-17, e2b4ed1 + 40114ec + 4348387): winops payload — `win_shell_powershell`, `win_shell_cmd`, `win_fs_get/set_attributes`, `win_fs_get/set_dates`; CLI `shell`, `fs-attributes`, `fs-dates`; Shell Console page (view 11).
- [x] **Phase C** (2026-12-18, 1cadf66 + df3c71e + 6dad15e): filesystem-mcp payload — `win_fs_file`, `win_fs_dir`, `win_fs_search`; atomic LF writes, per-path lock, `.bak`; CLI `file`, `dir`, `search`.
- [x] **Phase D backend** (2026-12-18, e466bd0 + f3637b7 + 837c95a): FAR-derived `win_fs_link`, `win_fs_multi_rename`, `win_fs_split`, `win_fs_hex`, `win_fs_compare_trees`; `nlink`/`is_symlink`/`link_target` in `fs_list`; CLI `link`, `rename`, `split`, `hex`, `compare-trees`.
- [x] **Phase D UI** (2026-12-18): FAR Commander page (Page 13): dual panes with `L<n>`/link target columns and highlight toggle, link dialog (Alt+F6), attributes/dates of the selection, multi-rename with preview plan + confirm-gated Apply, hex viewer, compare folders (size/mtime/hash). Not built: per-pane tabs, temporary panel, column presets/sorting, extra keyboard shortcuts.
- [x] **Phase E** (2026-12-18): `filesystem-mcp` (69a7af3) and `windows-operations-mcp` (2740223) got deprecation pointers, pushed, and archived on GitHub; ports 10742/10743/10748/10749 freed in WEBAPP_PORTS.md; FLEET_INDEX rows marked Archived -> wincraft.
- [ ] **Phase E config repoint**: `fileops` / `winops` entries in Claude Desktop and opencode still launch the Python servers; switch them to the rebuilt `wincraft.exe mcp` after building the Phase B-D binary (not done - live tool surfaces change).
- [ ] **Phase F**: `system-admin-mcp` (sysadminops) fold-in decision with Sandra.
- [x] **FAR extras follow-up** (2026-12-18): archive extract tool (ZIP native; RAR/7z/tar via 7z.exe/tar.exe); Commander per-pane tabs, sortable columns (Name/Size/Modified/Links), Ctrl+click marks + Mark all/Clear, attribute/date set controls, split/combine panel, interactive compare copy sync; new Editor & Viewer page (Page 14: line-number viewer, editor with find/replace, confirm-gated Save, Undo last save).
- [x] **WinOps / FileOps parity batch** (2026-12-19): 12 new tools (`win_fs_compress`, `win_json`, `win_sys_query`, `win_proc_mgmt`, `win_env_vars`, `win_firewall`, `win_acl`, `win_task_admin`, `win_reg_admin`, `win_event_admin`, `win_apps`, `win_accounts`) + `fs-hash --algorithm sha1|md5`; catalog 58 tools; CLI `admin --area`, `json`, `compress`; hash crates md-5/sha1.
- [ ] Not ported from filesystem-mcp: `run_linter`, `validate_config`, `agentic_file_workflow` (generic compress/decompress now done for zip/tar/gztar).
- [ ] Not ported from winops: Docker container exec/cp (docker-mcp owns docker), `agentic_system_hardening` / `autonomous_troubleshooter` (LLM sampling), `server_shutdown` (filesystem-mcp), `expand_cab` standalone (cab via tar.exe/7z untested), `test_concurrency_safety` helper, `get_lock_status` diagnostics (locks exist internally, no tool surface).
- [ ] Not built from FAR: temporary panel, column presets, FAR keyboard macro set, regex/mask multi-rename, non-UTF-8 encodings, archive panel browsing.
