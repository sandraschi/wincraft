# WinCraft 0.4.0 - 60-tool holdall consolidation & workstation redesign

v0.4.0 completes the consolidation of `filesystem-mcp` and
`windows-operations-mcp` into WinCraft, expands the desktop studio to 18
pages on the `craft-biz-ui v0.3.11` suite shell, and adds full 60-tool
MCP JSON-RPC test coverage.

## Highlights

- **60 MCP tools on stdio (`wincraft mcp`):** full parity ports of
  `filesystem-mcp` (`win_fs_file`, `win_fs_dir`, `win_fs_search`),
  `windows-operations-mcp` (`win_shell_powershell`, `win_shell_cmd`,
  `win_fs_get/set_attributes`, `win_fs_get/set_dates`, `win_sys_query`,
  `win_proc_mgmt`, `win_env_vars`, `win_firewall`, `win_acl`,
  `win_task_admin`, `win_reg_admin`, `win_event_admin`, `win_apps`,
  `win_accounts`, `win_json`, `win_fs_compress`), plus FAR-derived
  tools (`win_fs_link`, `win_fs_multi_rename`, `win_fs_split`,
  `win_fs_hex`, `win_fs_compare_trees`, `win_fs_sync`,
  `win_fs_archive_list`, `win_fs_archive_extract`).
- **18-page native egui workstation (`wincraft-app`):** new Dashboard
  landing page with hero status pills, live KPI tiles, 3 workstation
  launch cards, and color-coded Disk Snapshot progress bars; 5
  collapsible sidebar groups (`Overview`, `Host`, `Files`, `System`,
  `Workstation`); 3-3-1 Welcome overlay with live host readiness pills;
  FAR Commander, Folder Rename, Folder Sync, Editor & Viewer (with Hex
  mode), Shell Console, and Settings.
- **Hardened verification:** 116 passing tests (`cargo test --workspace`),
  including end-to-end JSON-RPC tests for all 60 catalog schemas, parser
  wiring, sandboxed file/dir/search/json roundtrips, and confirm-gate /
  `--read-only` refusals. Zero Clippy warnings (`-D warnings`).
- **Honesty & docs:** added `docs/gaps.md` and refreshed headless
  screenshots (`wincraft-dashboard.png`, `wincraft-welcome.png`).

## Verify

```powershell
wincraft --smoke
wincraft status
wincraft-app --smoke
```

Artifacts: `wincraft.exe`, `wincraft-app.exe`,
`wincraft-0.4.0-setup.exe` (per-user NSIS installer),
`wincraft-0.4.0-windows-x64-portable.zip`,
`wincraft-v0.4.0.mcpb`, `SHA256SUMS.txt`.
