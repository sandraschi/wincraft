# WinCraft -- AGENTS.md

## Architecture

Pure-Rust ArtCraft 3-tier workspace:
- **L1 `crates/wincraft-core`**: Single `dispatch(cmd, opts)` bus + `export` engine (`OutputFormat::Cards` default, `TabularData`, `filter_sort_paginate`, and `CSV`/`MD`/`TXT`/`JSON` formatters). Native Win32 `rstrtmgr.dll` Restart Manager file-lock inspector, `kernel32.dll` logical volume inspector, 3-stage streaming SHA-256 duplicate finder, RAM Weeder, `WEBAPP_PORTS.md`-correlated port mapper, NSSM-safe service controller, auto-backed-up Registry operations, and vendored WizTree NTFS MFT engine (`wiztree`) for sub-second search, disk consumption summaries, and hierarchical cushion treemap layout.
- **L2 `crates/wincraft-mcp`**: Unified `wincraft` CLI (defaulting to Cards view with `--format <cards|list|json|csv|md|txt>`, `--query-filter`, `--sort-col`, `--desc`, `--page`, `--page-size`, `--export <path>`) + `wincraft-mcp` stdio JSON-RPC 2.0 server (60 tools, including `win_mft_search`, `win_disk_usage`, `win_treemap`, `win_shell_powershell`, `win_shell_cmd`, `win_fs_get/set_attributes`, `win_fs_get/set_dates`, the filesystem-mcp portmanteau tools `win_fs_file`, `win_fs_dir`, `win_fs_search`, and the FAR-derived `win_fs_link`, `win_fs_multi_rename`, `win_fs_split`, `win_fs_hex`, `win_fs_compare_trees`, `win_fs_sync`). Shell and file-metadata verbs: `shell --shell powershell|cmd --command ... [--cwd --timeout --max-output --stdin --confirm]`, `fs-attributes --path ... [--set name=true|false --confirm]`, `fs-dates --path ... [--created/--modified/--accessed --confirm]`; portmanteau verbs `file --op <op> ...`, `dir --op <op> ...`, `search --op <op> ...`, and FAR verbs `link --op <op> ...`, `rename ... [--apply --confirm]`, `split --op split|combine ...`, `hex --path ...`, `compare-trees --path A --path2 B --mode size|mtime|hash`, `sync --path A --path2 B --sync-mode update|mirror|two_way`.
- **L3 `crates/wincraft-app`**: Native `egui` 18-page Windows workstation on the shared `craft-biz-ui` suite shell (`craft_biz_ui::app::Shell`, `impl SuiteApp for WinCraftApp` in `src/lib.rs`; thin `main_with` entry in `src/main.rs`; `src/welcome.rs` first-run overlay). The shell supplies the nav rail with Sidebar / Button bar / None modes, skins and Dark/Light, i18n chrome, menu bar, tabbed Help Center (embedded `HELP.md` + `docs/*.md`), Ctrl+K palette, shared chat dock, zoom and `ui.json` settings. The app supplies 18 pages (Dashboard, Host & Disks, Processes, Ports, CPU Audit & Thermals, RAM Weeder, High-Speed FileOps, Who Locks This File?, Services & NSSM, Startup & Registry, Doctor Tools & Brochure, MFT Cushion Treemap, Shell Console, Settings, FAR Commander, Folder Rename, Folder Sync, Editor & Viewer) in collapsible sidebar groups, Cards default / List / JSON switching, live filtering, sorting, pagination, CSV/MD/TXT/JSON export, and the `COVERAGE` table mapping all 60 tools to window places. `wincraft_core::mcp_tools` holds `parse_mcp_tool_call` + `tools_json` shared with L2. Docs: `docs/ARCHITECTURE.md`, `docs/CONFIGURATION.md`, `docs/DEVELOPMENT.md`, `docs/TROUBLESHOOTING.md`, `llms.txt`.

## Hard Rules

- `unwrap_used`, `expect_used`, `panic`, `unimplemented`, and `todo` are **denied** at workspace level.
- CLI, MCP, and L3 GUI must never diverge: all commands go through `wincraft_core::dispatch`.
- Never bypass `confirm: true` on mutating verbs or remove `.bak` / `.reg` pre-write backups.
- Commit with `-c user.name="Sandra Schipal (<tool>)"` and max 10 files per commit.


## Documentation preservation and hooks

On 2026-11-20 a README "standardization" sweep across the fleet deleted project descriptions,
status sections and user warnings in nine repos. Full rules:
`mcp-central-docs/standards/CONTENT_PRESERVATION_STANDARD.md`.

- Applying any standard or template restructures; it never deletes. Move content (within the file
  or to `docs/` with a link), do not drop it. Never remove what the project is, what it is based on,
  its status (what works, what does not, what is not built) or warnings to users.
- Remove content only when Sandra explicitly asks for that removal, in this repo.
- Never add claims you have not verified (release downloads, versions, test counts, features).
- Only standards with `status: active` may be applied across repos. A change across several repos is
  done on one repo first and approved by Sandra; its commits name the tool and carry a `Sweep-Id:` line.
- `.githooks/commit-msg` blocks a commit that deletes a Markdown file, removes 20% of its lines
  (15 or more) or removes 3 or more headings. A removal Sandra asked for passes with
  `Docs-Removal-Approved: <who and why>` in the message. Enable once per clone:
  `git config core.hooksPath .githooks`. Never use `--no-verify`; if a hook blocks you, stop and ask.


## Fleet rules: line endings and branches

- Line endings are LF only (UTF-8, no BOM); only `.bat` and `.cmd` keep CRLF. The repo's
  `.gitattributes` (`* text=auto eol=lf`) and `.editorconfig` enforce this; do not remove or
  loosen them. If a tool wrote CRLF, convert your own files back to LF before committing, and
  never commit a whole-file line-ending diff.
- One trunk: work on the default branch. Do not leave `agent/*`, feature or WIP branches behind.
  If a risky change needs isolation, use a short-lived branch or worktree, rebase it onto the
  trunk, merge it and delete it before you finish.
- Before pushing, `git fetch` and rebase onto the remote trunk. Never force-push the trunk.
- Full rules: `mcp-central-docs/templates/agent_kit/AGENTS.md` and
  `mcp-central-docs/standards/GIT_AND_GITHUB.md`.
