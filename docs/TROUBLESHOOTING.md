# WinCraft Troubleshooting

## Window

| Symptom | Cause | Fix |
|---|---|---|
| Text in cards is nearly invisible on a light background | Old hardcoded dark-theme card palette | Fixed since the suite shell cut: cards use `card_colors(ui)`. If it reappears, check the card renderer uses `cc` fields, not literal `Color32` greys. |
| `--smoke` fails with `KeyboardShortcut ... used by "Quit" and ...` | An app menu item reuses a shortcut the shell already owns (e.g. Ctrl+Q) | Remove the shortcut or the duplicate item; the shell's File > Quit already handles Ctrl+Q. |
| `--smoke` reports `tofu in ... missing glyphs` | A menu or nav label uses a glyph the shipped fonts lack | Use a glyph from the proven set (e.g. U+25C9, U+25A6, U+2630, U+21BB, U+2709, U+2699) or plain ASCII. |
| `cargo run` fails with `failed to remove file target\debug\wincraft-app.exe: Access is denied` | A previous `wincraft-app.exe --screenshot` process is still alive | `Get-Process wincraft-app \| Stop-Process -Force`, then rerun. |
| Window starts with a light/dark theme or language you did not expect | `ui.json` persisted the last choice from View > Interface Theme / Language | Delete `%LOCALAPPDATA%\wincraft\ui.json` (or use `--dark` / `--light` / `--lang` for one run). |
| The welcome overlay does not show on start | `welcome.json` has `show_on_startup: false` | Settings page > Startup > Show welcome now, or delete `%LOCALAPPDATA%\wincraft\welcome.json`. |
| Chat dock is empty / asks for a provider | LLM providers and keys are managed by the suite shell | Window > LLM & Settings: pick a provider and model, enter the key, Test Connection. Ctrl+J toggles the dock. |
| No Gantt view | `craft-biz-ui` is built with `default-features = false` (no `gantt`) | Intentional: WinCraft has no timeline view. |

## MFT treemap and drives

| Symptom | Cause | Fix |
|---|---|---|
| MFT scan says raw MFT access is unavailable | The process is not elevated; the MFT reader needs administrator rights for direct volume reads | Click Elevate in the top bar (UAC relaunch) or run the CLI/app from an elevated shell. The fallback path lists directories via PowerShell, which is slower. |
| Treemap page is empty after selecting a drive | No scan has been run yet | Click Scan MFT Drive on the page, or File > Scan MFT Drive (Ctrl+M). |
| `Open Treemap in Browser` errors with "Scan a drive first..." | No cached scan summary in this session | Scan a drive first. |

## FileOps, Locks and SysAdmin

| Symptom | Cause | Fix |
|---|---|---|
| A mutating verb returns a refusal | `confirm: true` / `--confirm` missing, or read-only guard active | Pass `confirm=true` (the window's Confirm gate must be armed for card actions) and check Read-Only is off / `WINCRAFT_READ_ONLY` unset. |
| `access denied` or `permission denied` on services, registry or locks | Process is not elevated | Relaunch elevated (UAC). |
| `win_fs_backup_write` fails | Target directory missing or no write permission; a `.bak` cannot be created | Ensure the parent exists and is writable. The command writes a timestamped `.bak` first and never skips it. |
| Duplicate finder finds nothing on a folder full of copies | It skips build directories (`target`, `node_modules`, `.git`, ...) by design | Run it on a folder without build dirs or use `fs_hash` on the files directly. |
| Port map shows no fleet correlation | `WINCRAFT_PORTS_DOC` not set | Point it at `mcp-central-docs\operations\WEBAPP_PORTS.md`. |

## Build

| Symptom | Cause | Fix |
|---|---|---|
| Resolver error `failed to select a version for icu_locale_core` | `Cargo.lock` drifted `icu_*` to 2.4.0 while `craft-i18n` (via `craft-biz-ui`) requires `~2.3` | `cargo update -p icu_provider --precise 2.3.0` then `cargo update -p icu_locale_core --precise 2.3.0` and the other `icu_*` crates; see `docs/DEVELOPMENT.md`. |
| First build after adding the shell downloads crates and takes minutes | Fetching `craft-biz`, `aicraft` and `craft-libs` from GitHub plus egui/wgpu | Expected once per lock change. |
| Disk full during build | `target/` grew across sweeps | `cargo clean` in this repo only; do not run workspace build sweeps across repos. |
