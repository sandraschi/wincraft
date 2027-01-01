# WinCraft Help & Operator Guide

**Parent Hub:** `mcp-central-docs/standards/rust-artcraft/RUST_ARTCRAFT_STANDARD.md`  
**Standard Reference:** `mcp-central-docs/standards/rust-artcraft/CRAFT_MENU_BAR_STANDARD.md`

---

## 1. Get Started (5-Step Tour)

1. **Launch the Workstation**: Run `cargo run -p wincraft-app` or start `wincraft-app.exe` from your Start Menu.
2. **Review Host Metrics**: On Workspace 1 (**Dashboard**), read the live KPI tiles, then open **Host & Disks** for volume free space and storage health.
3. **Elevate for MFT Access**: If running as a standard user, click **Relaunch as Admin** in the top bar to restart via UAC and unlock raw NTFS direct-read access.
4. **Scan Storage with Treemaps**: Navigate to Workspace 12 (**MFT Cushion Treemap**), select a fixed drive, and click **Scan MFT Drive** for instant sub-second cushion treemap visualization. Click any tile to drill down into folders.
5. **Clean Orphaned Test Processes**: Navigate to Workspace 6 (**RAM Weeder**), inspect zombie dev processes, arm the confirmation gate (`Alt+A` or `Edit -> Arm Confirm Gate`), and safely reclaim RAM.

---

## 2. Functions & Engine Capabilities

- **WizTree NTFS MFT Direct Engine**: Bypasses the Windows Win32 API to parse NTFS `$MFT` directly in sub-seconds, generating space metrics, extension distributions, and hierarchical enveloping cushion treemaps.
- **RAM Working Set Weeder**: Scans running processes for abandoned engines, orphan `cargo test` runners, and memory leaks. Employs a protected system allowlist (`csrss.exe`, `lsass.exe`, `svchost.exe`, `explorer.exe`, `nssm.exe`, `pwsh.exe`) that can never be terminated.
- **Restart Manager File-Lock Inspector**: FFI bridge into native `rstrtmgr.dll` (`RmStartSession`, `RmRegisterResources`, `RmGetList`) to pinpoint which processes hold open handles on any file or directory.
- **High-Speed FileOps**: 3-stage streaming SHA-256 duplicate detection (quick size pre-filter -> 4KB prefix hash -> full cryptographic SHA-256), fast regex grep, and mandatory `.bak` backups before modifying files.
- **Services & SysAdmin Studio**: NSSM-safe Windows service management (`sc.exe stop/start`), scheduled task inspection, and HKCU registry editor with automated `.reg` snapshot exports.

---

## 3. Usage (GUI, CLI & MCP)

### Workstation (GUI)
- Native pure-Rust immediate-mode desktop application (`egui 0.37` + `eframe`).
- Zero webview, zero Node/Bun runtime, zero open ports.
- Cards default view switchable to List/Table or raw JSON.
- Runs on the shared `craft-biz-ui` suite shell: nav rail (Sidebar / Button bar / None), 11 skins plus Dark/Light, DE/EN shell chrome, menu bar, tabbed Help Center, Ctrl+K palette, chat dock, `Ctrl+Wheel` UI zoom (0.6x to 2.5x) and persisted `ui.json` settings.
- 18 pages in collapsible sidebar groups (Overview, Host, Files, System, Workstation): Dashboard (welcome hero, live KPIs, quick-start buttons, live auto-refresh + CPU/RAM sparklines), Host & Disks, Processes, Ports, CPU Audit & Thermals, RAM Weeder, High-Speed FileOps, Who Locks This File?, Services & NSSM, Startup & Registry, Doctor Tools & Brochure, MFT Cushion Treemap, Shell Console, Settings, FAR Commander (dual panes with tabs, sortable columns, marks, F3-F8 function keys, Alt+F1/Alt+F2 drive switchers, link dialog Alt+F6, attributes/dates get+set, multi-rename preview, split/combine, hex viewer, folder compare with copy sync), Folder Rename (preview-first batch rename with prefix/suffix/case/folders/undo), Folder Sync (compare then update/mirror/two-way, deletions listed first), Editor & Viewer (line-number viewer, editor with find/replace, Save and Undo last save). First run shows a welcome overlay with 3 starter actions.

### What is "FAR" in FAR Commander?

**FAR** stands for **File and ARchive Manager** (originally written by Eugene Roshal in 1996, in the lineage of Norton Commander and Midnight Commander). It is the classic Windows "orthodox" dual-pane file manager: two side-by-side folder panels where you navigate and act mostly from the keyboard instead of dragging windows around.

- `Tab` - switch focus between the Left and Right panes
- `Up` / `Down` - move the cursor; `Enter` opens a folder or views a file; `Backspace` goes up one folder
- `Space` / `Insert` - mark or unmark files for batch operations
- `F3` View / `F4` Edit - open the selected file in WinCraft's Editor & Viewer
- `F5` Copy / `F6` Move - copy or move marked (or selected) items to the opposite pane (requires Confirm gate)
- `F7` New Folder / `F8` Delete - create a folder or delete marked items (requires Confirm gate)
- `Alt+F1` / `Alt+F2` - switch drives in the Left or Right pane (or click the drive pills above each pane)
- Every F-key is also a clickable button on the bar at the top of the FAR Commander page.

### Command-Line Interface (CLI)
Run any of the verbs directly with structured formatting:
```powershell
# Status overview in default Cards format
cargo run -p wincraft-mcp --bin wincraft -- status

# Process list in tabular format
cargo run -p wincraft-mcp --bin wincraft -- proc-list --format list --page-size 20

# Scan disk usage and export to CSV
cargo run -p wincraft-mcp --bin wincraft -- disk-list --export exports\disks.csv

# Find which processes lock a file
cargo run -p wincraft-mcp --bin wincraft -- lock-inspect --path D:\Dev\repos\wincraft\Cargo.toml

# Fast MFT search for files larger than 1 GB
cargo run -p wincraft-mcp --bin wincraft -- mft-search --drive C:\ --filter *.iso --min-size-mb 1000

# Run a shell command (requires --confirm; PowerShell by default, or --shell cmd)
cargo run -p wincraft-mcp --bin wincraft -- shell --shell cmd --command "echo hi" --confirm

# Read or set file attributes and timestamps
cargo run -p wincraft-mcp --bin wincraft -- fs-attributes --path README.md
cargo run -p wincraft-mcp --bin wincraft -- fs-dates --path README.md --modified "2026-01-02T03:04:05Z" --confirm

# Full file/dir/search operations (filesystem-mcp port; mutating ops need --confirm)
cargo run -p wincraft-mcp --bin wincraft -- file --op read_file --path README.md
cargo run -p wincraft-mcp --bin wincraft -- file --op edit_file --path notes.txt --old-string old --new-string new --confirm
cargo run -p wincraft-mcp --bin wincraft -- dir --op directory_tree --path . --max-depth 3
cargo run -p wincraft-mcp --bin wincraft -- search --op find_todos --path crates
cargo run -p wincraft-mcp --bin wincraft -- search --op compare_files --path a.txt --path2 b.txt

# FAR-derived ops: links, multi-rename preview/apply, hex, split/combine, tree compare
cargo run -p wincraft-mcp --bin wincraft -- link --op create_link --path orig.txt --destination-path copy.txt --link-type hard --confirm
cargo run -p wincraft-mcp --bin wincraft -- link --op find_hardlinked --path . --recursive
cargo run -p wincraft-mcp --bin wincraft -- rename --path . --recursive --find ".txt" --replace ".log"          # preview
cargo run -p wincraft-mcp --bin wincraft -- rename --path . --recursive --find ".txt" --replace ".log" --apply --confirm
cargo run -p wincraft-mcp --bin wincraft -- hex --path Cargo.toml --offset 0 --length 64
cargo run -p wincraft-mcp --bin wincraft -- compare-trees --path old --path2 new --mode hash --include *.txt --slack-secs 2
cargo run -p wincraft-mcp --bin wincraft -- sync --path old --path2 new --sync-mode update
cargo run -p wincraft-mcp --bin wincraft -- sync --path old --path2 new --sync-mode mirror --apply --confirm
cargo run -p wincraft-mcp --bin wincraft -- rename --path . --prefix "{date}_" --include-dirs
```

### Model Context Protocol (MCP) Server
WinCraft exposes 60 native tools over `stdio` for agent integration:
```powershell
cargo run -p wincraft-mcp --bin wincraft -- mcp
```
Configure in Claude Desktop (`claude_desktop_config.json`) or Antigravity:
```json
{
  "mcpServers": {
    "wincraft": {
      "command": "D:\\Dev\\repos\\wincraft\\target\\release\\wincraft.exe",
      "args": ["mcp"]
    }
  }
}
```

---

## 4. Tips & Tricks

- **Command Palette (`Ctrl+K`)**: Instantly execute any menu command or tool by fuzzy-searching in the Command Palette.
- **Interactive D3 Treemap**: Click **Open Interactive D3 in Browser** on Page 10 to inspect an interactive zoomable D3 sunburst/treemap in your default web browser.
- **Card Action Pills**: On Page 1 (**Host & Disks**), click the quick action pills on any drive card to jump directly to FileOps browse, large files, or duplicate scans for that volume.
- **Reset Zoom**: Press `Ctrl+1` or click the zoom percentage badge in the top bar to instantly reset UI zoom to 100%.
- **Export before you clean**: `wincraft disk-list --export exports\disks.csv` keeps a record of
  disk usage to compare after a clean-up.
- **Backups are automatic**: file writes leave a timestamped `.bak`, registry changes a `.reg`
  under `%LOCALAPPDATA%\wincraft\backups\`; that is where to look when something must go back.

---

## 5. Common Pitfalls & Safety Invariants

1. **Confirmation Gate Required**: All mutating actions (`weeder_reap`, `fs_backup_write`, `fs_undo_backup`, `fs_archive_create`, `svc_control`, `reg_write`) fail immediately unless explicitly armed via `Arm Confirm Gate` or `--confirm`.
2. **Read-Only Guard**: Toggling `Read-Only Guard` (`WINCRAFT_READ_ONLY=1`) blocks all write actions fleet-wide across CLI, GUI, and MCP.
3. **Protected Process Immunity**: System-critical processes (`csrss`, `lsass`, `svchost`, `explorer`, `nssm`, `pwsh`, `code`, `claude`) are protected by hardcoded safety predicates and cannot be killed.
4. **NSSM Service Restart Rule**: NSSM-managed services are restarted strictly via `sc.exe stop` and `sc.exe start`. Never terminate child service processes directly.
5. **Mandatory Backups**: File writes automatically create timestamped `.bak` files; registry modifications export a `.reg` file to `%LOCALAPPDATA%\wincraft\backups\` prior to writing.

---

## 6. Planned Extensions

- **Volume Shadow Copy (VSS) Browser**: Snapshot traversal for point-in-time file recovery.
- **Network Adapter & Packet Inspection**: Real-time throughput metrics correlated with process PIDs.
- **Fleet Worktree Health Monitor**: Direct integration with DevCraft worktrees.

---

## 7. Ecosystem & Other Crafts

WinCraft coordinates with the wider Storytold Craft ecosystem:

| Craft | Relationship to WinCraft |
|---|---|
| **DevCraft** | Fleet repo management, worktree checkpoints, and service port coordination. |
| **Containercraft** | Docker and Podman container lifecycle management on Windows hosts. |
| **Deskcraft** | Virtual desktop and multi-monitor workspace layout automation. |
| **Taskcraft** | Background task orchestration and job scheduling. |
