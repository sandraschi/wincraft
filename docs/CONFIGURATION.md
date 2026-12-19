# WinCraft Configuration

WinCraft has no config file of its own for the CLI or MCP server: behaviour is controlled by
environment variables, CLI flags and (for the desktop window) the suite shell settings files.

## Environment variables

| Variable | Default | Effect |
|---|---|---|
| `WINCRAFT_READ_ONLY` | unset | When `1`/`true`, every mutating command is refused before dispatch (same as `--read-only`). Applies to CLI, MCP and the window process. |
| `WINCRAFT_PORTS_DOC` | unset | Path to a `WEBAPP_PORTS.md` registry. When set, `win_port_map` correlates listening ports with the fleet port table. |
| `LOCALAPPDATA` | Windows standard | Anchor for all runtime state (`%LOCALAPPDATA%\wincraft\...`) and backups. Falls back to the temp directory when unset (tests, CI). |
| `CRAFT_BIZ_BUS` | `%LOCALAPPDATA%\craft-biz\bus` | Where the suite shell's cross-app bus looks for inbox/outbox events. WinCraft declares no consumed or emitted event kinds; the dock simply stays empty. |

## CLI flags (`wincraft`)

Global flags on every verb:

| Flag | Default | Effect |
|---|---|---|
| `--read-only` | off | Refuse mutating verbs |
| `--root PATH` | unset | Confine filesystem, lock and archive paths to this directory |
| `--format cards\|list\|json\|csv\|md\|txt` | `cards` | Output format |
| `--json` | off | Shorthand for `--format json` |
| `--query-filter TEXT` | empty | Case-insensitive row filter |
| `--sort-col N` / `--desc` | off | Column sort |
| `--page N` / `--page-size N` | `1` / `25` | Pagination (`0` page size = all rows) |
| `--export PATH` | unset | Write the formatted output to a file |
| `--smoke` | off | Deterministic self-test and exit |

Mutating verbs take `--confirm`; without it they return a structured refusal rather than acting.

### Shell and file-metadata verbs

| Verb | Options | Notes |
|---|---|---|
| `shell` | `--shell powershell\|cmd` (default `powershell`), `--command TEXT`, `--cwd PATH`, `--timeout SECONDS` (1-300, default 30), `--max-output CHARS` (default 10000), `--stdin TEXT`, `--confirm` | Runs through `win_shell_powershell` / `win_shell_cmd`. Refused when `--read-only` or without `--confirm`. Timeout kills the process and reports `timed_out: true`. Output is UTF-8 (PowerShell forces UTF-8 streams) truncated at `--max-output` characters with `[OUTPUT TRUNCATED]`. |
| `fs-attributes` | `--path PATH`, optional repeated `--set NAME=true\|false` (`readonly`, `hidden`, `system`, `archive`, `temporary`, `offline`, `encrypted`), `--confirm` | Without `--set` it reads attributes; with `--set` it applies only the named changes and requires `--confirm`. |
| `fs-dates` | `--path PATH`, optional `--created T`, `--modified T`, `--accessed T`, `--confirm` | Without timestamps it reads created/modified/accessed (RFC 3339 UTC). With timestamps it sets them; values are RFC 3339 (`2026-12-17T01:00:00Z`) or naive `YYYY-MM-DD HH:MM:SS` read as local time. Setting requires `--confirm`. |

### Portmanteau file / dir / search verbs (filesystem-mcp port)

Each portmanteau MCP tool has one generic CLI verb taking `--op <operation>` plus the flags that fit the operation:

| Verb | Tool | Operations | Flags |
|---|---|---|---|
| `file` | `win_fs_file` | `read_file`, `write_file`, `edit_file`, `delete_file`, `move_file`, `copy_file`, `file_exists`, `get_file_info`, `read_file_lines`, `read_multiple_files`, `head_file`, `tail_file`, `append_file`, `touch_file`, `undo_edit` | `--path`, `--destination-path`, `--content`, `--old-string`, `--new-string`, `--paths a,b`, `--offset`, `--limit`, `--lines`, `--replace-all`, `--overwrite`, `--no-create-parents`, `--no-ensure-newline`, `--max-file-size-mb`, `--confirm` |
| `dir` | `win_fs_dir` | `list_directory`, `create_directory`, `remove_directory`, `directory_tree`, `find_empty_directories`, `copy_tree`, `move_directory` | `--path`, `--destination-path`, `--recursive`, `--include-hidden`, `--no-create-parents`, `--no-exist-ok`, `--max-depth`, `--pattern`, `--exclude a,b`, `--overwrite`, `--confirm` |
| `search` | `win_fs_search` | `count_pattern`, `search_files`, `compare_files`, `extract_log_lines`, `find_todos`, `find_symbols`, `validate_json`, `analyze_project` | `--path`, `--path2`, `--pattern`, `--case-sensitive`, `--recursive`, `--include-hidden`, `--max-results`, `--max-matches`, `--max-lines`, `--start-time`, `--end-time`, `--log-levels A,B`, `--exclude-log-levels A,B` |

### FAR-derived verbs

| Verb | Tool | Flags |
|---|---|---|
| `link` | `win_fs_link` | `--op create_link\|read_link\|delete_link\|link_info\|find_hardlinked`, `--path`, `--destination-path` (new link name), `--link-type hard\|symlink\|junction` (default hard), `--recursive`, `--confirm` (`create_link`/`delete_link` need it) |
| `rename` | `win_fs_multi_rename` | `--path`, `--find`, `--replace`, `--filter GLOB`, `--rename from=to[,from2=to2]`, `--recursive`, `--case-sensitive`, `--include-dirs`, `--prefix`, `--suffix`, `--case lower\|upper\|title`, `--undo`, `--apply` (without it: dry-run preview; applying also needs `--confirm`) |
| `split` | `win_fs_split` | `--op split\|combine`, `--path`, `--destination-path`, `--part-size BYTES` (default 10 MB), `--overwrite`, `--confirm` (both operations are mutating) |
| `hex` | `win_fs_hex` | `--path`, `--offset` (default 0), `--length` (default 256, max 65536), `--find TEXT` (streamed byte search from offset; dump starts at the match) |
| `compare-trees` | `win_fs_compare_trees` | `--path A`, `--path2 B`, `--mode size\|mtime\|hash` (default size), `--max-results`, `--include GLOB`, `--exclude GLOB`, `--slack-secs N`, `--no-recursive` |
| `sync` | `win_fs_sync` | `--path A`, `--path2 B`, `--sync-mode update\|mirror\|two_way` (default update), `--mode size\|mtime\|hash` (default mtime), `--include`, `--exclude`, `--slack-secs`, `--no-recursive`, `--apply` (without it: dry-run; applying also needs `--confirm`) |
| `fs-archive-extract` | `win_fs_archive_extract` | `--archive FILE` (`.zip` native; `.rar`/`.7z`/tar via `7z.exe` if installed else Windows `tar.exe`), `--destination DIR`, `--entries a,b` (extract only named entries), `--overwrite` (native zip), `--confirm` (required) |
| `fs-archive-list` | `win_fs_archive_list` | `--archive FILE` (zip native; rar/7z via `7z l -slt`, else `tar -tf` names only) |
| `compress` | `win_fs_compress` | `--op compress\|decompress`, `--archive-format zip\|tar\|gztar` (default inferred from extension), `--source S`, `--destination D`, `--overwrite`, `--confirm` |
| `fs-hash` | `win_fs_hash` | `--path FILE`, `--algorithm sha256\|sha1\|md5` (default sha256) |
| `json` | `win_json` | `--op read\|validate\|format\|write\|patch\|extract_from_text`, `--path FILE`, `--value '<json>'`, `--patch '<json>'`, `--text STRING`, `--compact`, `--confirm` (write/patch) |
| `admin` | one of the 10 `win_*` admin tools | `--area sys_query\|proc_mgmt\|env_vars\|firewall\|acl\|task_admin\|reg_admin\|event_admin\|apps\|accounts --op OP` plus the flag set of that area (`--query --channel --key --name --value --scope --path --destination --host --port --pid --timeout-ms --limit --level --provider --action --spec --direction --protocol --local-port --schedule --command --start-time --start-date --password --group --user --confirm`). Read-only ops run without `--confirm`; mutating ops need it and are refused under `--read-only`. |

Extra flags (FAR round 2/3): `file` takes `--encoding utf-8|latin-1|cp1252|utf-16le|utf-16be` and `--regex` (edit_file regex replace, `$1` groups); `file --op lock_status` lists in-process write locks; `rename` takes `--regex` and `--counter-start N` (templates support `{n}`, `{n:03}`, `{date}`, `{time}`, `{parent}`); `search` takes `--regex` (`count_pattern` regex mode, plus ops `grep_regex`, `validate_config`, `run_linter`); `fs-grep` takes `--regex`.

Mutating operations (`write_file`, `edit_file`, `delete_file`, `move_file`, `copy_file`, `append_file`, `touch_file`, `undo_edit`, `create_directory`, `remove_directory`, `copy_tree`, `move_directory`, `create_link`, `delete_link`, `rename --apply`, `sync --apply`, `split`, `combine`) require `--confirm` (MCP `confirm=true`) and are refused under `--read-only`. Writes are atomic (temp sibling + rename), LF-normalised, and create a timestamped `.bak` beside an existing target; `undo_edit` restores the newest `.bak` sibling (same mechanism as `fs_undo_backup`). `dir` operations exclude `.git`, `target`, `node_modules`, `.venv`, `__pycache__`, `dist` when walking; `find_symbols` is a declaration scanner (`fn`, `struct`, `enum`, `trait`, `def`, `class`), not a full parser.

## Desktop window flags (`wincraft-app`)

| Flag | Effect |
|---|---|
| `--db PATH` | Settings anchor file (default `%LOCALAPPDATA%\wincraft\wincraft.state`); the shell stores `ui.json` beside it |
| `--view N` | Start in view N (0 = Host & Disks, 10 = Settings) |
| `--skin NAME` | Pick a skin from View > Interface Theme (e.g. `DaylightStudio`, `BattleConsole`) |
| `--dark` / `--light` | Colour scheme for this run |
| `--lang de\|en` | Shell language for this run |
| `--zoom F` | Zoom factor (0.6 to 2.5); Ctrl+wheel changes it live |
| `--size WxH` | Window size, e.g. `1440x900` |
| `--open-help TAB` | Open the Help Center at a tab (`getting_started`, `functions`, `usage`, `tips_tricks`, `pitfalls_safety`, `planned_extensions`, `skills`, `other_crafts`, `docs`) |
| `--chat` | Open the chat dock at start (also Window > Chat, Ctrl+J) |
| `--screenshot PATH` | Render one frame, save a PNG, exit |
| `--smoke` | Print the status tool result, menu parity (de/en) and tofu check, exit |

## Settings files

| File | Written by | Contents |
|---|---|---|
| `%LOCALAPPDATA%\wincraft\ui.json` | `craft-biz-ui` shell | `dark`, `skin`, `zoom`, `lang`, `layout` (nav/detail/status/quick), `recent` |
| `%LOCALAPPDATA%\wincraft\welcome.json` | WinCraft welcome overlay | `{"show_on_startup": true\|false}`; file absent = first run shows the welcome |

Delete both files to return the window to first-run state (welcome overlay, default light theme,
Deutsch shell chrome with WinCraft's German navigation).

## Shell scripts

`start.ps1` accepts `-Release`, `-NoBuild`, `-New`, `-Smoke`, `-Mcp`, `-Cli` and stages the built
binaries; see `HELP.md` section 3 for the day-to-day commands.
