# WinCraft — L3 Desktop UI Parity (`wincraft-app`)

Every page in `wincraft-app` calls `wincraft_core::dispatch` in-process (verified by `suite_call_routes_through_core_dispatch` and `app_dispatch_matches_core_dispatch_and_defaults_to_cards`) and the dataset pages render through the shared `render_dataset_controls_and_body` component. Chrome (nav rail, menu bar, Help Center, palette, chat dock, skins, zoom) is the shared `craft-biz-ui` suite shell.

- **Default View Mode:** `OutputFormat::Cards`, switchable to List / Table or JSON (top bar and per-dataset controls).
- **Pagination:** `Page size` selector (`10`, `25`, `50`, `100`) + First / Prev / Next / Last.
- **Sorting & Filtering:** Live substring `Filter:` input + clickable column sort pills/headers (numeric-aware).
- **Export:** One-click `CSV`, `MD`, `TXT`, and `JSON` export buttons writing to `%LOCALAPPDATA%\wincraft\exports\<dataset>_<epoch>.<ext>`.

| L3 Page | Core `Command` Dispatched | Dataset Slug(s) |
|---|---|---|
| **1. Host & Disks** | `Command::Status`, `Command::DiskList`, `Command::EnvAudit` | `disks`, `status` |
| **2. Processes & Ports** | `Command::ProcList`, `Command::PortMap` | `ports`, `processes` |
| **3. CPU Audit & Thermals** | `Command::CpuAudit`, `Command::ThermalStatus` | `thermal`, `audit` |
| **4. RAM Weeder** | `Command::WeederScan`, `Command::WeederReap` | `weeder` |
| **5. High-Speed FileOps** | `Command::FsList` (with `nlink`/`is_symlink`/`link_target`), `FsDu`, `FsDups`, `FsLarge`, `FsGrep`; all `win_fs_*` and FAR ops via Ctrl+K palette forms | `fileops` |
| **6. Who Locks This File?** | `Command::LockInspect` (Win32 Restart Manager `rstrtmgr.dll`) | `locks` |
| **7. Services & NSSM** | `Command::SvcList`, `Command::SvcControl` | `services` |
| **8. Startup & Registry** | `Command::StartupList`, `Command::RegRead`, `Command::EventTail` | `registry`, `startup`, `events` |
| **9. Doctor, Tools & Brochure** | `Command::Doctor`, `Command::Tools` (45-tool catalog), brochure openers | `tools` |
| **10. MFT Cushion Treemap** | `Command::MftSearch`, `Command::DiskUsageMft`, `Command::TreemapHtml` + wiztree scan | (treemap UI) |
| **11. Shell Console** | `Command::ShellPowershell`, `Command::ShellCmd` (Run locked until Confirm is armed) | `shell` |
| **12. Settings** (Edit > Preferences target) | Read-Only / Confirm toggles, default view mode, folders, treemap drive, LLM/MCP facts, welcome preference | - |
| **13. FAR Commander** | `Command::FsDir` (`fs_list` with `nlink`/`link_target`), `Command::FsLink` (create_link dialog), `Command::FsGetAttributes`/`FsSetAttributes`, `Command::FsGetDates`/`FsSetDates`, `Command::FsMultiRename` (dry_run preview + apply), `Command::FsSplit` (split/combine panel), `Command::FsHex`, `Command::FsCompareTrees` + `Command::FsFile copy_file` sync | panes (tabs, sortable columns, marks) + dialogs |
| **14. Editor & Viewer** | `Command::FsFile` read_file / write_file / undo_edit | line-number viewer, editor, find/replace |

First-run welcome overlay (`welcome.rs`, 3 starter actions) appears on view 1 until dismissed or the startup preference is turned off.
