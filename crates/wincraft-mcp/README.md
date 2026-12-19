# `wincraft-mcp` (L2 Dual-Mode CLI & MCP Stdio Server)

Single binary (`wincraft`) serving both human/script CLI workflows and the Model Context Protocol (MCP) JSON-RPC 2.0 `stdio` server (60 tools). Portmanteau tools (`win_fs_file`, `win_fs_dir`, `win_fs_search`, `win_fs_link`) are driven from the CLI through generic `file --op`, `dir --op`, `search --op` and `link --op` verbs; `rename`, `split`, `hex`, `compare-trees`, `sync`, `shell`, `fs-attributes` and `fs-dates` round out the Phase B-D surface. The CLI runs on a 32 MB stack thread because the clap command tree for 60 tools overflows the default debug stack. WinOps parity verbs: `admin --area sys_query|proc_mgmt|env_vars|firewall|acl|task_admin|reg_admin|event_admin|apps|accounts --op ...`, `json --op ...`, `compress --op compress|decompress --archive-format zip|tar|gztar`, `fs-hash --algorithm sha256|sha1|md5`.

## CLI Usage

Every collection command defaults to **Cards** view and supports `--format <cards|list|json|csv|md|txt>`, `--query-filter <TEXT>`, `--sort-col <N> [--desc]`, `--page <N> --page-size <N>`, and `--export <path>`:

```powershell
wincraft --smoke
wincraft status
wincraft proc-list --page-size 10
wincraft svc-list --format list --sort-col 1 --page-size 15
wincraft disk-list --format md --export exports\disks.csv
wincraft lock-inspect --path D:\Dev\repos\wincraft\Cargo.toml
wincraft cpu-audit --page-size 10
wincraft thermal
wincraft weeder-scan
wincraft port-map
wincraft mft-search --drive C:\ --filter *.iso --min-size-mb 1000
```

## MCP Stdio Server

Run `wincraft mcp` (stdout is reserved strictly for JSON-RPC 2.0 frames; diagnostics go to stderr):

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

## Safety Flags

- `--confirm` — Required on all mutating verbs (`weeder-reap`, `fs-backup-write`, `fs-undo-backup`, `fs-archive-create`, `svc-control`, `reg-write`).
- `--read-only` / `WINCRAFT_READ_ONLY=1` — Globally blocks all mutations.

## Verification

```powershell
cargo test -p wincraft-mcp
cargo run -p wincraft-mcp --bin wincraft -- --smoke
```
