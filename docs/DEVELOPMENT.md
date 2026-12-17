# WinCraft Development

## Toolchain

- Rust 1.90+ stable, edition 2021, workspace resolver 2.
- Windows 10/11 host: the MFT reader, Restart Manager lock inspector, service controller and
  registry tools are native Windows APIs (`windows-sys`); non-Windows builds compile but the
  Windows-only commands return explicit errors.
- Default renderer is wgpu via `eframe 0.37`; `WINCRAFT_RENDER_MODE` selects a fallback where the
  egui renderer exposes one.

## Build and run

```powershell
cargo check -p wincraft-core -p wincraft-mcp -p wincraft-app
cargo run -p wincraft-mcp --bin wincraft -- --help
cargo run -p wincraft-mcp --bin wincraft -- status --format list
cargo run -p wincraft-app
cargo run -p wincraft-app -- --smoke
cargo run -p wincraft-app -- --screenshot docs\screenshots\wincraft-dashboard.png --size 1440x900
```

Never run `cargo build` across many repos at once; `cargo check`/`clippy` is the normal loop.

## Workspace layout

- `crates/wincraft-core` -- L1 command bus, modules listed in `docs/ARCHITECTURE.md`.
- `crates/wincraft-mcp` -- L2 `src/main.rs` (CLI + MCP stdio). Tool parsing and schema live
  in `wincraft_core::mcp_tools`, not here.
- `crates/wincraft-app` -- L3 `src/lib.rs` (app state, pages, `SuiteApp` impl), `src/main.rs`
  (thin `craft_biz_ui::app::main_with` entry), `src/welcome.rs` (first-run overlay + preference).
- `crates/cushion-treemap` -- treemap layout crate.

## Gates (all must pass before commit)

1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo run -p wincraft-app -- --smoke` -- prints status JSON, menu parity for de/en (no duplicate
   shortcuts) and the tofu guard (no missing glyphs). Exit code 0 required.
5. `cargo run -p wincraft-app -- --screenshot <png>` when window chrome changed; look at the image.
6. Commit with 10 files max, LF line endings only, `Cargo.lock` committed, `CHANGELOG.md` line added.

Workspace lints deny `unwrap_used`, `expect_used`, `panic`, `todo` and `unimplemented` in
production and test code alike (use `assert!`, `?`, `unwrap_or` / `unwrap_or_else`).

## Suite shell dependency

`wincraft-app` depends on `craft-biz-ui` and `craft-biz` pinned to the git tag `v0.3.7`:

```toml
craft-biz = { git = "https://github.com/sandraschi/craft-biz", tag = "v0.3.7" }
craft-biz-ui = { git = "https://github.com/sandraschi/craft-biz", tag = "v0.3.7", default-features = false }
```

- `default-features = false` keeps the optional Gantt dependency out; WinCraft has no Gantt view.
- `craft-i18n` (transitive via `craft-biz-ui`) requires `icu_* ~2.3`. `Cargo.lock` must keep the
  `icu_*` crates at `2.3.x`; if a lock refresh moves them to 2.4 the resolver fails with
  `failed to select a version for icu_locale_core`. Fix by downgrading with
  `cargo update -p icu_locale_core --precise 2.3.0` (and the other `icu_*` crates).
- The shell owns chrome, skins, i18n chrome, menu bar, Help Center, palette, chat and settings.
  Do not add per-app chrome back into `wincraft-app`; extend `SuiteApp` methods instead.
- `SuiteApp::call` must stay on `wincraft_core::mcp_tools::parse_mcp_tool_call` + `dispatch`; the
  CLI, MCP and window are not allowed to diverge.

## Adding a tool

1. Add the `Command` variant in `wincraft-core/src/lib.rs`, handle it in `dispatch`, add it to
   `tools_catalog`.
2. Add the name/argument mapping in `wincraft-core/src/mcp_tools.rs` and the schema properties in
   `tools_json`.
3. Add a CLI verb in `wincraft-mcp/src/main.rs` if it needs one.
4. Add a `COVERAGE` row in `wincraft-app/src/lib.rs` pointing at the window place (use
   "Ctrl+K command palette form" only when no dedicated control exists) -- the coverage test fails
   otherwise.
5. Update `docs/TOOLS.md`, `mcpb/manifest.json` if the tool list changes, and `CHANGELOG.md`.

## Known traps

- The suite shell `--smoke` fails on duplicate keyboard shortcuts across app menus and shell
  menus (e.g. Ctrl+Q is the shell's Quit; do not add a second Quit item). Add items without a key
  or a non-conflicting one.
- Cards in the dataset views must use `card_colors(ui)` (theme-aware), not hardcoded greys; a
  light theme turns hardcoded dark-theme text unreadable.
- `wincraft-app.exe` cannot be rebuilt while a previous screenshot process is still alive; check
  `Get-Process wincraft-app` if the linker reports access denied.
- Do not write em dashes in code, docs or commit messages; `ascii_hygiene_zero_em_dashes_in_source`
  checks the app sources and `craft-gates` checks the rest of the repo.
