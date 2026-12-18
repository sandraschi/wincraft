# `wincraft-app` (L3 Native egui Desktop Workstation)

Native pure-Rust Windows desktop studio (`eframe`/`egui` `0.37`) calling `wincraft_core::dispatch` in-process with zero webview, zero Node/Bun runtime, and zero open ports.

The window runs on the shared `craft-biz-ui` suite shell (`SuiteApp`): nav rail with Sidebar / Button bar / None modes, skins + Dark/Light, DE/EN chrome, menu bar, tabbed Help Center (embedded `HELP.md` + `docs/`), Ctrl+K command palette, shared chat dock, Ctrl+wheel zoom and `ui.json` settings. First run shows the welcome overlay (`src/welcome.rs`).

## 14 Workstation Pages

1. **Host & Disks** - Volume overview, memory telemetry, and quick-jump drive action pills.
2. **Processes & Ports** - Process table and `WEBAPP_PORTS.md`-correlated port map.
3. **CPU Audit & Thermals** - Per-core load audit and host thermal telemetry.
4. **RAM Weeder** - Zombie/orphan dev-process scanner with protected system allowlist and confirm-gated reap.
5. **High-Speed FileOps** - Directory browser (with `nlink`/`is_symlink`/`link_target` columns), disk usage, large files, 3-stage SHA-256 duplicates, grep, `.bak` writes, archives; other file/dir/search/link/FAR operations via Ctrl+K palette forms.
6. **Who Locks This File?** - Native `rstrtmgr.dll` Restart Manager handle inspection.
7. **Services & NSSM** - NSSM-safe Windows service controller and scheduled tasks.
8. **Startup & Registry** - HKCU registry inspector/editor (with auto `.reg` snapshots), startup autoruns and Windows event log tail.
9. **Doctor, Tools & Brochure** - Environment doctor, 45-tool catalog, brochure launcher.
10. **MFT Cushion Treemap** - Sub-second WizTree NTFS `$MFT` scanner, hierarchical cushion treemap with breadcrumb drill-down, interactive D3 browser export, and in-app **Relaunch as Admin** elevation.
11. **Shell Console** - PowerShell or cmd.exe command runner through `win_shell_*`: working dir, timeout, Run locked until the Confirm gate is armed, stdout/stderr/exit-code/timeout output pane.
12. **Settings** (Edit > Preferences target) - Read-Only and Confirm toggles, default view mode, export/brochure folders, treemap drive, LLM/MCP facts, welcome startup preference.
13. **FAR Commander** - Tabbed dual panes with sortable columns (Name/Size/Modified/Links), `L<n>` hard-link count, link target and highlight toggle; Ctrl+click marks + Mark all/Clear; link dialog (Alt+F6: hard/symlink/junction); attribute and date get/set controls (confirm-gated); multi-rename with preview and confirm-gated Apply; split/combine panel; hex viewer; compare folders with per-row copy sync. Temporary panel and column presets are not built.
14. **Editor & Viewer** - Line-number viewer and editor with local find/replace, confirm-gated Save (atomic `.bak`) and Undo last save; UTF-8 files.

## Menu Bar & Shortcuts

- Top menu bar: `File`, `Edit`, `View`, `Commands`, `Window`, `Help`
- `Ctrl+K` — Command Palette
- `F1` — Keyboard Shortcuts
- `Alt+A` — Arm Confirm Gate
- `Ctrl+MouseWheel` / `Ctrl+1` — UI zoom (`0.6x`–`2.5x`) and reset to `100%`
- Built-in Light/Dark theme switcher with high-contrast styling.

## Running

```powershell
cargo run -p wincraft-app
```
