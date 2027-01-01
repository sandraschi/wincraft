# `wincraft-app` (L3 Native egui Desktop Workstation)

Native pure-Rust Windows desktop studio (`eframe`/`egui` `0.37`) calling `wincraft_core::dispatch` in-process with zero webview, zero Node/Bun runtime, and zero open ports.

The window runs on the shared `craft-biz-ui` suite shell (`SuiteApp`): nav rail with Sidebar / Button bar / None modes, skins + Dark/Light, DE/EN chrome, menu bar, tabbed Help Center (embedded `HELP.md` + `docs/`), Ctrl+K command palette, shared chat dock, Ctrl+wheel zoom and `ui.json` settings. First run shows the welcome overlay (`src/welcome.rs`).

## 18 Workstation Pages

Sidebar groups collapse: Overview, Host, Files, System, Workstation.

1. **Dashboard** - Welcome hero, live KPI tiles (volumes, processes, weeder, dead PATH, tool count), quick-start buttons, and a disk snapshot.
2. **Host & Disks** - Volume overview, memory telemetry, and quick-jump drive action pills.
3. **Processes** - Process table with filter (page 3).
4. **Ports** - Listening TCP/UDP port map correlated with `WEBAPP_PORTS.md` (page 4).
5. **CPU Audit & Thermals** - Per-core load audit and host thermal telemetry.
6. **RAM Weeder** - Zombie/orphan dev-process scanner with protected system allowlist and confirm-gated reap.
7. **High-Speed FileOps** - Directory browser (with `nlink`/`is_symlink`/`link_target` columns), disk usage, large files, 3-stage SHA-256 duplicates, grep, `.bak` writes, archives; other file/dir/search/link/FAR operations via Ctrl+K palette forms.
8. **Who Locks This File?** - Native `rstrtmgr.dll` Restart Manager handle inspection.
9. **Services & NSSM** - NSSM-safe Windows service controller and scheduled tasks.
10. **Startup & Registry** - HKCU registry inspector/editor (with auto `.reg` snapshots), startup autoruns and Windows event log tail.
11. **Doctor, Tools & Brochure** - Environment doctor, 60-tool catalog, brochure launcher.
12. **MFT Cushion Treemap** - Sub-second WizTree NTFS `$MFT` scanner, hierarchical cushion treemap with breadcrumb drill-down, interactive D3 browser export, and in-app **Relaunch as Admin** elevation.
13. **Shell Console** - PowerShell or cmd.exe command runner through `win_shell_*`: working dir, timeout, Run locked until the Confirm gate is armed, stdout/stderr/exit-code/timeout output pane.
14. **Settings** (Edit > Preferences target) - Read-Only and Confirm toggles, default view mode, export/brochure folders, treemap drive, LLM/MCP facts, welcome startup preference.
15. **FAR Commander** - Tabbed dual panes with sortable columns (Name/Size/Modified/Links), quick filters + view presets (full/compact/links), `L<n>` hard-link count, link target, multi-rule highlight (`glob=colour;...`); Ctrl+click marks + Mark all/Clear; link dialog (Alt+F6: hard/symlink/junction); attribute and date get/set controls (confirm-gated); multi-rename with regex/counter tokens, preview and confirm-gated Apply; split/combine panel (human sizes, checksum-verified combine); hex viewer with paging + byte find; compare folders with per-row copy sync and a frame-driven copy queue; Temporary panel (pins); Archive browser (list + extract all/selected); command line dock with persisted history; Jump L/R and Open selected; buttons to the Folder Rename and Folder Sync pages; state persisted in `commander.json`.
16. **Folder Rename** - Batch rename with find/replace, regex, prefix/suffix, case, recursive, folders, `{n}`/`{date}`/`{time}`/`{parent}` tokens, preview plan, confirm-gated Apply and Undo last.
17. **Folder Sync** - Compare two folders (size/mtime/hash, include/exclude, slack, recursive), then preview/apply `update` / `mirror` / `two_way` sync. Mirror lists deletions first. Apply is confirm-gated.
18. **Editor & Viewer** - Syntax-coloured line-number viewer, Hex mode (paging, byte find, copy), editor with find/replace (regex option), encoding selector (utf-8, cp1252, latin-1, utf-16le, utf-16be), confirm-gated Save (atomic `.bak`), Undo last save and Undo edit (buffer history).

## Menu Bar & Shortcuts

- Top menu bar: `File`, `Edit`, `View`, `Commands`, `Window`, `Help`
- `Ctrl+K` - Command Palette
- `F1` - Keyboard Shortcuts
- `Alt+A` - Arm Confirm Gate
- `Ctrl+MouseWheel` / `Ctrl+1` - UI zoom (`0.6x` to `2.5x`) and reset to `100%`
- Built-in Light/Dark theme switcher with high-contrast styling.

### What is "FAR Commander"?

**FAR** stands for **File and ARchive Manager** (Eugene Roshal's classic 1996 Norton Commander-style dual-pane file manager for Windows). In an orthodox dual-pane manager, one pane is your source folder and the other is your destination, so copying, moving, comparing, and syncing folders takes single keystrokes:

- `Tab` (switch active pane), `Up`/`Down` (move selection), `Enter` (enter folder / view file), `Backspace` (parent folder), `Space`/`Insert` (mark/unmark)
- `F3` View, `F4` Edit, `F5` Copy to opposite pane, `F6` Move to opposite pane, `F7` New Folder, `F8` Delete (mutating ops require Confirm gate armed)
- `Alt+F1` / `Alt+F2` cycle drives in the Left / Right pane (or click the drive pills)

## Running

```powershell
cargo run -p wincraft-app
```
