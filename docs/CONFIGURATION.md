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
