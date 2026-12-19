# WinCraft — L3 Desktop UI Parity (`wincraft-app`)

Every page in `wincraft-app` calls `wincraft_core::dispatch` in-process (verified by `suite_call_routes_through_core_dispatch` and `app_dispatch_matches_core_dispatch_and_defaults_to_cards`) and the dataset pages render through the shared `render_dataset_controls_and_body` component. Chrome (nav rail, menu bar, Help Center, palette, chat dock, skins, zoom) is the shared `craft-biz-ui` suite shell.

- **Default View Mode:** `OutputFormat::Cards`, switchable to List / Table or JSON (top bar and per-dataset controls).
- **Pagination:** `Page size` selector (`10`, `25`, `50`, `100`) + First / Prev / Next / Last.
- **Sorting & Filtering:** Live substring `Filter:` input + clickable column sort pills/headers (numeric-aware).
- **Export:** One-click `CSV`, `MD`, `TXT`, and `JSON` export buttons writing to `%LOCALAPPDATA%\wincraft\exports\<dataset>_<epoch>.<ext>`.

| L3 Page | Core `Command` Dispatched | Dataset Slug(s) |
|---|---|---|
| **1. Host & Disks** | `Command::Status`, `Command::DiskList`, `Command::EnvAudit` | `disks`, `status` |
| **2. Processes** | `Command::ProcList`, `Command::FsFile` copy via pin panel | `processes` |
| **3. Ports** | `Command::PortMap` | `ports` |
| **4. CPU Audit & Thermals** | `Command::CpuAudit`, `Command::ThermalStatus` | `thermal`, `audit` |
| **5. RAM Weeder** | `Command::WeederScan`, `Command::WeederReap` | `weeder` |
| **6. High-Speed FileOps** | `Command::FsList` (with `nlink`/`is_symlink`/`link_target`), `FsDu`, `FsDups`, `FsLarge`, `FsGrep`; all `win_fs_*` and FAR ops via Ctrl+K palette forms | `fileops` |
| **7. Who Locks This File?** | `Command::LockInspect` (Win32 Restart Manager `rstrtmgr.dll`) | `locks` |
| **8. Services & NSSM** | `Command::SvcList`, `Command::SvcControl` | `services` |
| **9. Startup & Registry** | `Command::StartupList`, `Command::RegRead`, `Command::EventTail` | `registry`, `startup`, `events` |
| **10. Doctor, Tools & Brochure** | `Command::Doctor`, `Command::Tools` (60-tool catalog), brochure openers | `tools` |
| **11. MFT Cushion Treemap** | `Command::MftSearch`, `Command::DiskUsageMft`, `Command::TreemapHtml` + wiztree scan | (treemap UI) |
| **12. Shell Console** | `Command::ShellPowershell`, `Command::ShellCmd` (Run locked until Confirm is armed) | `shell` |
| **13. Settings** (Edit > Preferences target) | Read-Only / Confirm toggles, default view mode, folders, treemap drive, LLM/MCP facts, welcome preference | - |
| **14. FAR Commander** | `Command::FsDir` (`fs_list` with `nlink`/`link_target`), `Command::FsLink` (create_link + delete not in UI), `Command::FsGetAttributes`/`FsSetAttributes`, `Command::FsGetDates`/`FsSetDates`, `Command::FsMultiRename` (regex + tokens, prefix/suffix/case/folders, dry_run preview + apply + undo), `Command::FsSplit` (split/combine with manifest verification), `Command::FsHex` (offset/length/find), `Command::FsCompareTrees` + `Command::FsSync` (update/mirror/two-way dry-run then Apply) + `Command::FsFile copy_file` (queue), `Command::FsArchiveList` / `FsArchiveExtract` / `FsArchiveExtractEntries`, `Command::ShellPowershell` (command line dock) | panes (tabs, sortable columns, marks, quick filters, view presets, rules, pins) + dialogs; state in `commander.json` |
| **15. Folder Rename** | `Command::FsMultiRename` (find/replace, regex, prefix/suffix, case, recursive, folders, tokens, dry_run preview, confirm-gated Apply and Undo) | rename plan list |
| **16. Folder Sync** | `Command::FsCompareTrees` + `Command::FsSync` (size/mtime/hash, include/exclude, slack, recursive; update/mirror/two_way dry-run then Apply) | compare rows and sync plan (deletes first) |
| **17. Editor & Viewer** | `Command::FsFile` read_file / write_file / edit_file regex / undo_edit with encoding option | line-number syntax-coloured viewer, Hex mode, editor with find/replace, edit-history undo |
First-run welcome overlay (`welcome.rs`, 3 starter actions) appears on view 1 until dismissed or the startup preference is turned off.
