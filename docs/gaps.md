# WinCraft - Known Gaps & Open Items

Last reviewed: 2026-12-26

Honest record of what is partial, planned, or intentionally out of scope. Entries are removed only when fixed and verified by tests.

## Platform Scope

- **Windows-only by design (2026-12-26):** Core diagnostics rely on Win32 FFI (`GetDiskFreeSpaceExW`, `rstrtmgr.dll`, `Get/SetFileAttributesW`, `Get/SetFileTime`), NTFS MFT scanning, HKCU registry, Windows Services/NSSM, and `schtasks`/`wevtutil`. macOS and Linux are not targeted.

## Partial or Planned Features

- **RAR creation & `.cab` extraction (2026-12-26):** Native Rust archive creation covers `.zip` and `.tar`/`.tar.gz`; `.rar` creation and `expand_cab` rely on external `Rar.exe`/`7z.exe`/`tar.exe` (`win_doctor` probes them) and `.cab` extraction is untested.
- **FAR Commander keyboard & UX extras (2026-12-26):** Full FAR keyboard map, viewer syntax highlighting while in edit mode, drive-switch shortcut, and true type-ahead quick search are not built yet.
- **Raw NTFS MFT undelete / `system-admin-mcp` Phase F (2026-12-26):** Raw volume (`\\.\C:`) elevated undelete remains in `system-admin-mcp` pending a consolidation decision.
- **Full 7-locale i18n migration (2026-12-29):** `craft-gates.toml`, `docs/commands.md` (60 tools), `docs/i18n.md`, and `i18n/{en,de,en-XA,ar-XB}.tsv` now pass `just gates` (`5 passed, 0 failed`), and EN/DE Dashboard screenshots are verified. Remaining: human review of `i18n/de.tsv` (currently `machine, unreviewed`) and expanding catalogs beyond EN/DE to `fr/es/ja/ko/zh` if Storytold cross-locale submission requires them.
- **Interactive mouse click-testing of all 18 desktop pages (2026-12-29):** Headless screenshots of Dashboard (EN + DE), Welcome (3-3-1), FAR Commander, and Editor & Viewer are visually verified and `cargo test --workspace` (116 tests) + `--smoke` pass; live interactive click-through of remaining secondary dialogs can be done in a desktop session.
