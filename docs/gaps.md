# WinCraft - Known Gaps & Open Items

Last reviewed: 2026-12-26

Honest record of what is partial, planned, or intentionally out of scope. Entries are removed only when fixed and verified by tests.

## Platform Scope

- **Windows-only by design (2026-12-26):** Core diagnostics rely on Win32 FFI (`GetDiskFreeSpaceExW`, `rstrtmgr.dll`, `Get/SetFileAttributesW`, `Get/SetFileTime`), NTFS MFT scanning, HKCU registry, Windows Services/NSSM, and `schtasks`/`wevtutil`. macOS and Linux are not targeted.

## Partial or Planned Features

- **RAR creation & `.cab` extraction (2026-12-26):** Native Rust archive creation covers `.zip` and `.tar`/`.tar.gz`; `.rar` creation and `expand_cab` rely on external `Rar.exe`/`7z.exe`/`tar.exe` (`win_doctor` probes them) and `.cab` extraction is untested.
- **FAR Commander keyboard & UX extras (2026-12-26):** Full FAR keyboard map, viewer syntax highlighting while in edit mode, drive-switch shortcut, and true type-ahead quick search are not built yet.
- **Raw NTFS MFT undelete / `system-admin-mcp` Phase F (2026-12-26):** Raw volume (`\\.\C:`) elevated undelete remains in `system-admin-mcp` pending a consolidation decision.
- **Standalone 7-locale i18n catalog & Tofu Guard gate (2026-12-26):** Chrome i18n is inherited from `craft-biz-ui` (`craft-i18n`), and WinCraft pages support EN/DE toggles, but a standalone per-repo `i18n/en.tsv` + `en-XA`/`ar-XB` catalog and `craft-gates.toml` are not yet scaffolded.
- **Live interactive click-testing of Dec 19+ UI additions (2026-12-26):** Dashboard (`dashboard_page.rs` with volume progress bars) and collapsible sidebar groups (`craft-biz-ui` `v0.3.11`) pass `cargo test` and `--smoke`, and should be interactively click-tested in the desktop window before cutting a public `v0.4.0` release.
