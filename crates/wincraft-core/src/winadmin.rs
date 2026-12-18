//! Windows administration operations ported from `windows-operations-mcp`
//! (system management, process management, environment, firewall/network,
//! permissions, task scheduler, registry admin, event logs, apps, accounts).
//! Read-only probes use PowerShell CIM/Get-* or native Win32; mutations use
//! `icacls.exe`, `schtasks.exe`, `net.exe`, `reg.exe`, `wevtutil.exe` or
//! PowerShell cmdlets, and are confirm-gated by `dispatch`.

use crate::shell::{run_shell, ShellRequest};
use crate::sysadmin;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command as ProcessCommand;
use std::time::Instant;

/// Shared argument bundle for the `WinAdmin` command family.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WinAdminArgs {
    pub operation: String,
    pub query: Option<String>,
    pub channel: Option<String>,
    pub key: Option<String>,
    pub name: Option<String>,
    pub value: Option<String>,
    pub scope: Option<String>,
    pub path: Option<PathBuf>,
    pub destination: Option<PathBuf>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub pid: Option<u32>,
    pub timeout_ms: Option<u64>,
    pub limit: Option<usize>,
    pub level: Option<String>,
    pub provider: Option<String>,
    pub action: Option<String>,
    pub spec: Option<String>,
    pub direction: Option<String>,
    pub protocol: Option<String>,
    pub local_port: Option<String>,
    pub schedule: Option<String>,
    pub command: Option<String>,
    pub start_time: Option<String>,
    pub start_date: Option<String>,
    pub password: Option<String>,
    pub group: Option<String>,
    pub user: Option<String>,
    pub confirm: bool,
}

/// Tool area names (`Command::WinAdmin { area }`).
pub const AREAS: [&str; 10] = [
    "sys_query",
    "proc_mgmt",
    "env_vars",
    "firewall",
    "acl",
    "task_admin",
    "reg_admin",
    "event_admin",
    "apps",
    "accounts",
];

/// True when the area/operation pair mutates system state.
pub fn is_mutating(area: &str, op: &str) -> bool {
    match area {
        "proc_mgmt" => op == "kill",
        "env_vars" => matches!(op, "set" | "delete"),
        "firewall" => matches!(op, "add" | "delete"),
        "acl" => matches!(op, "grant" | "revoke" | "inheritance"),
        "task_admin" => matches!(op, "create" | "delete" | "run"),
        "reg_admin" => matches!(op, "delete" | "import" | "export"),
        "event_admin" => matches!(op, "export" | "clear"),
        "apps" => op == "uninstall",
        "accounts" => matches!(
            op,
            "add_user" | "remove_user" | "set_password" | "manage_group"
        ),
        _ => false,
    }
}

/// Validate area name against the supported list.
pub fn check_area(area: &str) -> Result<(), String> {
    if AREAS.contains(&area) {
        Ok(())
    } else {
        Err(format!(
            "Unknown admin area '{area}' (one of: {})",
            AREAS.join(", ")
        ))
    }
}

fn q(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn require(args: &WinAdminArgs, value: &Option<String>, what: &str) -> Result<String, String> {
    value
        .clone()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing '{what}' for {}", args.operation))
}

fn safe_token(text: &str, what: &str) -> Result<String, String> {
    let ok = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | ':' | '/'));
    if ok {
        Ok(text.to_string())
    } else {
        Err(format!("Invalid characters in {what}: {text:?}"))
    }
}

fn ps_with_timeout(script: &str, timeout_seconds: u64) -> Result<String, String> {
    let command = format!(
        "{}\nif ($LASTEXITCODE -ne $null -and $LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}",
        script
    );
    let out = run_shell(&ShellRequest {
        shell: "powershell",
        command: &command,
        working_directory: None,
        timeout_seconds,
        max_output_size: 200_000,
        stdin_data: None,
    })?;
    let ok = out
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let stdout = out.get("stdout").and_then(|v| v.as_str()).unwrap_or("");
    let stderr = out.get("stderr").and_then(|v| v.as_str()).unwrap_or("");
    if ok {
        Ok(stdout.to_string())
    } else {
        Err(format!(
            "PowerShell failed (exit {}): {}",
            out.get("exit_code").and_then(|v| v.as_i64()).unwrap_or(-1),
            if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            }
        ))
    }
}

fn ps(script: &str) -> Result<String, String> {
    ps_with_timeout(script, 60)
}

fn ps_json(script: &str) -> Result<Value, String> {
    let out = ps(script)?;
    let text = out.trim();
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(text).map_err(|e| {
        format!(
            "PowerShell JSON parse failed: {e}; output: {}",
            &text[..text.len().min(200)]
        )
    })
}

fn run_exe(exe: &str, args: &[String]) -> Result<String, String> {
    let out = ProcessCommand::new(exe)
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run {exe}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if out.status.success() {
        Ok(stdout.trim().to_string())
    } else {
        Err(format!(
            "{exe} failed (exit {}): {}",
            out.status.code().unwrap_or(-1),
            if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            }
        ))
    }
}

fn ok_text(output: String) -> Value {
    json!({ "success": true, "output": output })
}

fn to_array(v: Value) -> Value {
    match v {
        Value::Array(_) => v,
        Value::Null => json!([]),
        other => json!([other]),
    }
}

// ---------- sys_query ----------

fn sys_info() -> Result<Value, String> {
    ps_json(
        "$os=Get-CimInstance Win32_OperatingSystem; $cs=Get-CimInstance Win32_ComputerSystem; $cpu=Get-CimInstance Win32_Processor | Select-Object -First 1; \
         [pscustomobject]@{hostname=$env:COMPUTERNAME; user=$env:USERNAME; os_caption=$os.Caption; os_version=$os.Version; build=$os.BuildNumber; \
           uptime_seconds=[int64]((Get-Date)-$os.LastBootUpTime).TotalSeconds; manufacturer=$cs.Manufacturer; model=$cs.Model; \
           cpu=$cpu.Name; cores=$cpu.NumberOfCores; logical_processors=$cpu.NumberOfLogicalProcessors; \
           total_ram_bytes=[int64]$cs.TotalPhysicalMemory; free_ram_bytes=[int64]$os.FreePhysicalMemory*1024} | ConvertTo-Json -Compress",
    )
}

fn sys_memory() -> Result<Value, String> {
    let v = ps_json(
        "$os=Get-CimInstance Win32_OperatingSystem; $t=[int64]$os.TotalVisibleMemorySize*1024; $f=[int64]$os.FreePhysicalMemory*1024; \
         [pscustomobject]@{total_bytes=$t; free_bytes=$f; used_bytes=$t-$f; percent_used=[math]::Round((1-($os.FreePhysicalMemory/$os.TotalVisibleMemorySize))*100,1)} | ConvertTo-Json -Compress",
    )?;
    Ok(v)
}

fn sys_network() -> Result<Value, String> {
    let v = ps_json(
        "Get-CimInstance Win32_NetworkAdapterConfiguration -Filter 'IPEnabled=True' | Select-Object Description, MACAddress, IPAddress, DefaultIPGateway, DNSServerSearchOrder, DHCPEnabled | ConvertTo-Json -Depth 5 -Compress",
    )?;
    Ok(json!({ "adapters": to_array(v) }))
}

fn sys_performance() -> Result<Value, String> {
    ps_json(
        "$cpu=(Get-CimInstance Win32_Processor | Measure-Object LoadPercentage -Average).Average; $os=Get-CimInstance Win32_OperatingSystem; \
         [pscustomobject]@{cpu_load_percent=$cpu; free_ram_mb=[math]::Round($os.FreePhysicalMemory/1024,1); total_ram_mb=[math]::Round($os.TotalVisibleMemorySize/1024,1); process_count=@(Get-Process).Count} | ConvertTo-Json -Compress",
    )
}

fn sys_wmi(query: &str, limit: usize) -> Result<Value, String> {
    let script = format!(
        "$r = @(Get-CimInstance -Query {} -Namespace root/cimv2 -ErrorAction Stop); $r | Select-Object -First {} | ConvertTo-Json -Depth 5 -Compress",
        q(query),
        limit.clamp(1, 2000)
    );
    let v = ps_json(&script)?;
    Ok(
        json!({ "query": query, "count": v.as_array().map(|a| a.len()).unwrap_or(usize::from(!v.is_null())), "rows": to_array(v) }),
    )
}

fn sys_health() -> Result<Value, String> {
    let mut checks: Vec<Value> = Vec::new();
    let disks = sysadmin::disk_list().unwrap_or_else(|_| json!({}));
    let volumes = disks
        .get("volumes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let low: Vec<String> = volumes
        .iter()
        .filter(|d| {
            d.get("used_percent")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                >= 90.0
        })
        .map(|d| {
            format!(
                "{} ({})",
                d.get("mount").and_then(|v| v.as_str()).unwrap_or("?"),
                d.get("used_percent")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
            )
        })
        .collect();
    checks.push(json!({"name":"volumes_present","ok":!volumes.is_empty(),"detail":format!("{} volumes", volumes.len())}));
    checks.push(json!({"name":"disk_headroom","ok":low.is_empty(),"detail": if low.is_empty() { "all volumes below 90%".to_string() } else { format!(">=90% used: {}", low.join(", ")) }}));
    let procs = crate::proc_ports::enumerate_processes().unwrap_or_default();
    checks.push(json!({"name":"processes_visible","ok":!procs.is_empty(),"detail":format!("{} processes", procs.len())}));
    let env = sysadmin::env_audit().unwrap_or_else(|_| json!({}));
    let dead = env
        .get("dead_directory_count")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    checks.push(
        json!({"name":"path_health","ok":dead == 0,"detail":format!("{dead} dead PATH entries")}),
    );
    let all_ok = checks
        .iter()
        .all(|c| c.get("ok").and_then(|v| v.as_bool()).unwrap_or(false));
    Ok(json!({
        "status": if all_ok { "ok" } else { "attention" },
        "checks": checks,
    }))
}

fn sys_test_port(host: &str, port: u16, timeout_ms: u64) -> Value {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms.clamp(100, 30_000));
    let target = (host, port);
    let addrs = match target.to_socket_addrs() {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(e) => {
            return json!({
                "host": host, "port": port, "open": false,
                "error": format!("resolve failed: {e}"),
            })
        }
    };
    let mut last_err = String::new();
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(_) => {
                return json!({
                    "host": host, "port": port, "open": true,
                    "latency_ms": start.elapsed().as_millis() as u64,
                    "address": addr.to_string(),
                })
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    json!({
        "host": host, "port": port, "open": false,
        "latency_ms": start.elapsed().as_millis() as u64,
        "error": last_err,
    })
}

// ---------- proc_mgmt ----------

fn proc_info(pid: u32) -> Result<Value, String> {
    ps_json(&format!(
        "$p = Get-CimInstance Win32_Process -Filter 'ProcessId={pid}' -ErrorAction SilentlyContinue; if ($p) {{ $p | Select-Object ProcessId, ParentProcessId, Name, CommandLine, ExecutablePath, WorkingSetSize, CreationDate | ConvertTo-Json -Compress }} else {{ '{{}}' }}"
    ))
}

fn proc_resources(limit: usize) -> Result<Value, String> {
    let v = ps_json(&format!(
        "Get-Process -ErrorAction SilentlyContinue | Sort-Object CPU -Descending | Select-Object -First {} Id, ProcessName, CPU, WorkingSet64, StartTime | ConvertTo-Json -Compress",
        limit.clamp(1, 500)
    ))?;
    Ok(json!({ "processes": to_array(v) }))
}

// ---------- env_vars ----------

fn scope_ps(scope: Option<&str>) -> Result<&'static str, String> {
    match scope.unwrap_or("user").to_ascii_lowercase().as_str() {
        "user" | "currentuser" => Ok("User"),
        "machine" | "system" | "localmachine" => Ok("Machine"),
        other => Err(format!("Unknown scope '{other}' (use user or machine)")),
    }
}

fn env_op(args: &WinAdminArgs) -> Result<Value, String> {
    let scope = scope_ps(args.scope.as_deref())?;
    let scope_lit = q(scope);
    match args.operation.as_str() {
        "list" => {
            let v = ps_json(&format!(
                "[Environment]::GetEnvironmentVariables({scope_lit}) | ConvertTo-Json -Compress"
            ))?;
            Ok(
                json!({ "scope": scope.to_lowercase(), "variables": v, "count": v.as_object().map(|o| o.len()).unwrap_or(0) }),
            )
        }
        "get" => {
            let name = require(args, &args.name, "name")?;
            ps_json(&format!(
                "[pscustomobject]@{{name={}; scope={}; value=[Environment]::GetEnvironmentVariable({}, {scope_lit})}} | ConvertTo-Json -Compress",
                q(&name),
                q(&scope.to_lowercase()),
                q(&name)
            ))
        }
        "set" => {
            let name = require(args, &args.name, "name")?;
            let value = args.value.clone().unwrap_or_default();
            ps_json(&format!(
                "[Environment]::SetEnvironmentVariable({}, {}, {scope_lit}); [pscustomobject]@{{name={}; scope={}; updated=$true}} | ConvertTo-Json -Compress",
                q(&name),
                q(&value),
                q(&name),
                q(&scope.to_lowercase())
            ))
        }
        "delete" => {
            let name = require(args, &args.name, "name")?;
            ps_json(&format!(
                "[Environment]::SetEnvironmentVariable({}, $null, {scope_lit}); [pscustomobject]@{{name={}; scope={}; deleted=$true}} | ConvertTo-Json -Compress",
                q(&name),
                q(&name),
                q(&scope.to_lowercase())
            ))
        }
        other => Err(format!(
            "Unknown env_vars operation '{other}' (list, get, set, delete)"
        )),
    }
}

// ---------- firewall ----------

fn firewall_op(args: &WinAdminArgs) -> Result<Value, String> {
    match args.operation.as_str() {
        "list" => {
            let limit = args.limit.unwrap_or(200).clamp(1, 2000);
            let filter = args.query.clone().unwrap_or_default();
            let filter_ps = if filter.is_empty() {
                String::new()
            } else {
                format!(
                    "$rules = $rules | Where-Object {{ $_.DisplayName -like {} }};",
                    q(&format!("*{}*", filter.replace(['\'', '"'], "")))
                )
            };
            let v = ps_json(&format!(
                "$rules = Get-NetFirewallRule -ErrorAction Stop; {filter_ps} $rules | Select-Object -First {limit} | ForEach-Object {{ [pscustomobject]@{{display_name=$_.DisplayName; name=$_.Name; enabled=[string]$_.Enabled; direction=[string]$_.Direction; action=[string]$_.Action}} }} | ConvertTo-Json -Compress"
            ))?;
            Ok(json!({ "rules": to_array(v), "limit": limit }))
        }
        "add" => {
            let name = require(args, &args.name, "name")?;
            let direction = match args
                .direction
                .as_deref()
                .unwrap_or("inbound")
                .to_ascii_lowercase()
                .as_str()
            {
                "inbound" | "in" => "Inbound",
                "outbound" | "out" => "Outbound",
                other => return Err(format!("Invalid direction '{other}' (inbound/outbound)")),
            };
            let action = match args
                .action
                .as_deref()
                .unwrap_or("allow")
                .to_ascii_lowercase()
                .as_str()
            {
                "allow" => "Allow",
                "block" => "Block",
                other => return Err(format!("Invalid action '{other}' (allow/block)")),
            };
            let protocol = match args
                .protocol
                .as_deref()
                .unwrap_or("TCP")
                .to_ascii_uppercase()
                .as_str()
            {
                "TCP" => "TCP",
                "UDP" => "UDP",
                "ANY" => "Any",
                other => return Err(format!("Invalid protocol '{other}' (TCP/UDP/Any)")),
            };
            let port = require(args, &args.local_port, "local_port")?;
            if !port
                .chars()
                .all(|c| c.is_ascii_digit() || c == ',' || c == '-')
            {
                return Err(format!("Invalid local_port '{port}' (digits, comma, dash)"));
            }
            ps_json(&format!(
                "New-NetFirewallRule -DisplayName {} -Direction {direction} -Action {action} -Protocol {protocol} -LocalPort {port} -ErrorAction Stop | ForEach-Object {{ [pscustomobject]@{{display_name=$_.DisplayName; name=$_.Name; direction=[string]$_.Direction; action=[string]$_.Action}} }} | ConvertTo-Json -Compress",
                q(&name)
            ))
        }
        "delete" => {
            let name = require(args, &args.name, "name")?;
            let v = ps_json(&format!(
                "Remove-NetFirewallRule -DisplayName {} -ErrorAction Stop; [pscustomobject]@{{display_name={}; removed=$true}} | ConvertTo-Json -Compress",
                q(&name),
                q(&name)
            ))?;
            Ok(v)
        }
        "diag" => {
            let out = ps_with_timeout(
                "Write-Output '=== ipconfig ==='; ipconfig /all | Out-String; Write-Output '=== route (IPv4) ==='; route print -4 | Out-String; Write-Output '=== DNS servers ==='; (Get-DnsClientServerAddress -AddressFamily IPv4 | Where-Object { $_.ServerAddresses } | ForEach-Object { \"$($_.InterfaceAlias): $($_.ServerAddresses -join ', ')\" }) | Out-String",
                30,
            )?;
            Ok(json!({ "diag": out.trim() }))
        }
        other => Err(format!(
            "Unknown firewall operation '{other}' (list, add, delete, diag)"
        )),
    }
}

// ---------- acl ----------

fn acl_op(args: &WinAdminArgs) -> Result<Value, String> {
    let path = args
        .path
        .as_deref()
        .ok_or_else(|| format!("Missing 'path' for acl {}", args.operation))?;
    let p = path.display().to_string();
    let mut argv: Vec<String> = vec![p.clone()];
    match args.operation.as_str() {
        "get" => {}
        "grant" | "revoke" => {
            let spec = require(args, &args.spec, "spec")?;
            argv.push(if args.operation == "grant" {
                "/grant".to_string()
            } else {
                "/remove".to_string()
            });
            argv.push(spec);
        }
        "inheritance" => {
            let mode = match args
                .action
                .as_deref()
                .unwrap_or("enable")
                .to_ascii_lowercase()
                .as_str()
            {
                "enable" | "e" => "e",
                "disable" | "d" => "d",
                "remove" | "r" => "r",
                other => {
                    return Err(format!(
                        "Invalid inheritance action '{other}' (enable/disable/remove)"
                    ))
                }
            };
            argv.push(format!("/inheritance:{mode}"));
        }
        other => {
            return Err(format!(
                "Unknown acl operation '{other}' (get, grant, revoke, inheritance)"
            ))
        }
    }
    let out = run_exe("icacls.exe", &argv)?;
    Ok(json!({ "path": p, "operation": args.operation, "output": out }))
}

// ---------- task_admin ----------

fn task_op(args: &WinAdminArgs) -> Result<Value, String> {
    let name = require(args, &args.name, "name")?;
    match args.operation.as_str() {
        "create" => {
            let command = require(args, &args.command, "command")?;
            let schedule = args
                .schedule
                .clone()
                .unwrap_or_else(|| "ONCE".to_string())
                .to_ascii_uppercase();
            let allowed = [
                "ONCE", "DAILY", "WEEKLY", "MONTHLY", "HOURLY", "ONLOGON", "ONSTART", "ONIDLE",
            ];
            if !allowed.contains(&schedule.as_str()) {
                return Err(format!(
                    "Invalid schedule '{schedule}' (one of: {})",
                    allowed.join(", ")
                ));
            }
            let mut argv = vec![
                "/Create".to_string(),
                "/TN".to_string(),
                name.clone(),
                "/TR".to_string(),
                command,
                "/SC".to_string(),
                schedule.clone(),
                "/F".to_string(),
            ];
            if matches!(schedule.as_str(), "ONCE" | "DAILY" | "WEEKLY" | "MONTHLY") {
                let st = args
                    .start_time
                    .clone()
                    .unwrap_or_else(|| "09:00".to_string());
                argv.push("/ST".to_string());
                argv.push(st);
            }
            if matches!(schedule.as_str(), "ONCE" | "DAILY" | "WEEKLY") {
                if let Some(sd) = &args.start_date {
                    argv.push("/SD".to_string());
                    argv.push(sd.clone());
                }
            }
            let out = run_exe("schtasks.exe", &argv)?;
            Ok(json!({ "name": name, "schedule": schedule, "created": true, "output": out }))
        }
        "delete" => {
            let out = run_exe(
                "schtasks.exe",
                &["/Delete".into(), "/TN".into(), name.clone(), "/F".into()],
            )?;
            Ok(json!({ "name": name, "deleted": true, "output": out }))
        }
        "run" => {
            let out = run_exe("schtasks.exe", &["/Run".into(), "/TN".into(), name.clone()])?;
            Ok(json!({ "name": name, "started": true, "output": out }))
        }
        other => Err(format!(
            "Unknown task_admin operation '{other}' (create, delete, run)"
        )),
    }
}

// ---------- reg_admin ----------

fn ps_reg_path(key: &str) -> Result<String, String> {
    let key = key.trim().trim_end_matches('\\');
    let mut parts = key.splitn(2, '\\');
    let hive = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let hive_full = match hive.to_ascii_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => "HKCU:",
        "HKLM" | "HKEY_LOCAL_MACHINE" => "HKLM:",
        "HKCR" | "HKEY_CLASSES_ROOT" => "HKCR:",
        "HKU" | "HKEY_USERS" => "HKU:",
        "HKCC" | "HKEY_CURRENT_CONFIG" => "HKCC:",
        other => return Err(format!("Unknown registry hive '{other}'")),
    };
    if rest.is_empty() {
        Ok(hive_full.to_string())
    } else {
        Ok(format!("{hive_full}\\{rest}"))
    }
}

fn reg_op(args: &WinAdminArgs) -> Result<Value, String> {
    match args.operation.as_str() {
        "list_keys" => {
            let key = require(args, &args.key, "key")?;
            let ps_path = ps_reg_path(&key)?;
            let v = ps_json(&format!(
                "$names = @(Get-ChildItem -Path {} -ErrorAction Stop | ForEach-Object {{ $_.PSChildName }}); $names | ConvertTo-Json -Compress",
                q(&ps_path)
            ))?;
            let keys = to_array(v);
            Ok(
                json!({ "key": key, "count": keys.as_array().map(|a| a.len()).unwrap_or(0), "keys": keys }),
            )
        }
        "delete" => {
            let key = require(args, &args.key, "key")?;
            let ps_path = ps_reg_path(&key)?;
            match args.name.clone().filter(|n| !n.trim().is_empty()) {
                Some(value_name) => {
                    let v = ps_json(&format!(
                        "Remove-ItemProperty -Path {} -Name {} -ErrorAction Stop; [pscustomobject]@{{key={}; value={}; deleted=$true}} | ConvertTo-Json -Compress",
                        q(&ps_path),
                        q(&value_name),
                        q(&key),
                        q(&value_name)
                    ))?;
                    Ok(v)
                }
                None => {
                    let v = ps_json(&format!(
                        "Remove-Item -Path {} -Recurse -Force -ErrorAction Stop; [pscustomobject]@{{key={}; deleted=$true}} | ConvertTo-Json -Compress",
                        q(&ps_path),
                        q(&key)
                    ))?;
                    Ok(v)
                }
            }
        }
        "export" => {
            let key = require(args, &args.key, "key")?;
            let dest = args
                .destination
                .as_deref()
                .ok_or_else(|| "Missing 'destination' for reg export".to_string())?;
            let out = run_exe(
                "reg.exe",
                &[
                    "export".into(),
                    key.clone(),
                    dest.display().to_string(),
                    "/y".into(),
                ],
            )?;
            Ok(json!({ "key": key, "destination": dest.display().to_string(), "output": out }))
        }
        "import" => {
            let src = args
                .path
                .as_deref()
                .ok_or_else(|| "Missing 'path' (the .reg file) for reg import".to_string())?;
            if !src.is_file() {
                return Err(format!("Registry file not found: {}", src.display()));
            }
            let out = run_exe("reg.exe", &["import".into(), src.display().to_string()])?;
            Ok(json!({ "file": src.display().to_string(), "imported": true, "output": out }))
        }
        other => Err(format!(
            "Unknown reg_admin operation '{other}' (list_keys, delete, export, import)"
        )),
    }
}

// ---------- event_admin ----------

fn event_op(args: &WinAdminArgs) -> Result<Value, String> {
    let channel = args.channel.clone().unwrap_or_else(|| "System".to_string());
    let channel_token = safe_token(&channel, "channel")?;
    if !channel_token
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/')
    {
        return Err(format!("Invalid channel name '{channel}'"));
    }
    match args.operation.as_str() {
        "query" => {
            let limit = args.limit.unwrap_or(25).clamp(1, 500);
            let level = match args.level.as_deref().map(|l| l.to_ascii_lowercase()) {
                None => None,
                Some(l) => Some(match l.as_str() {
                    "critical" => 1,
                    "error" => 2,
                    "warning" | "warn" => 3,
                    "information" | "info" => 4,
                    "verbose" => 5,
                    other => {
                        return Err(format!(
                            "Invalid level '{other}' (critical/error/warning/information/verbose)"
                        ))
                    }
                }),
            };
            let level_line = level
                .map(|n| format!("$f.Level = {n};"))
                .unwrap_or_default();
            let provider_line = match args.provider.as_deref().filter(|s| !s.is_empty()) {
                Some(p) => format!("| Where-Object {{ $_.ProviderName -eq {} }}", q(p)),
                None => String::new(),
            };
            let v = ps_json(&format!(
                "$f = @{{LogName = {}}}; {level_line} Get-WinEvent -FilterHashtable $f -MaxEvents {limit} -ErrorAction Stop {provider_line} | ForEach-Object {{ $m = [string]$_.Message; if ($m.Length -gt 400) {{ $m = $m.Substring(0, 400) }}; $m = $m -replace \"[`r`n]+\", \" \"; [pscustomobject]@{{time_created=[string]$_.TimeCreated; id=$_.Id; level=[string]$_.LevelDisplayName; provider=$_.ProviderName; message=$m}} }} | ConvertTo-Json -Compress",
                q(&channel)
            ))?;
            Ok(json!({ "channel": channel, "events": to_array(v) }))
        }
        "list_channels" => {
            let v = ps_json(
                "Get-WinEvent -ListLog * -ErrorAction SilentlyContinue | Where-Object { $_.IsEnabled -or $_.RecordCount -gt 0 } | Sort-Object LogName | Select-Object -First 200 LogName, RecordCount, IsEnabled | ConvertTo-Json -Compress",
            )?;
            Ok(json!({ "channels": to_array(v) }))
        }
        "export" => {
            let dest = args
                .destination
                .as_deref()
                .ok_or_else(|| "Missing 'destination' (.evtx) for event export".to_string())?;
            let out = run_exe(
                "wevtutil.exe",
                &["epl".into(), channel.clone(), dest.display().to_string()],
            )?;
            Ok(
                json!({ "channel": channel, "destination": dest.display().to_string(), "output": out }),
            )
        }
        "clear" => {
            let mut argv = vec!["cl".to_string(), channel.clone()];
            if let Some(backup) = args.destination.as_deref() {
                argv.push(format!("/bu:{}", backup.display()));
            }
            let out = run_exe("wevtutil.exe", &argv)?;
            Ok(json!({ "channel": channel, "cleared": true, "output": out }))
        }
        other => Err(format!(
            "Unknown event_admin operation '{other}' (query, list_channels, export, clear)"
        )),
    }
}

// ---------- apps ----------

fn apps_op(args: &WinAdminArgs) -> Result<Value, String> {
    match args.operation.as_str() {
        "list" => {
            let limit = args.limit.unwrap_or(200).clamp(1, 2000);
            let filter = args.query.clone().unwrap_or_default();
            let filter_ps = if filter.is_empty() {
                String::new()
            } else {
                format!(
                    "| Where-Object {{ $_.DisplayName -like {} }}",
                    q(&format!("*{}*", filter.replace(['\'', '"'], "")))
                )
            };
            let v = ps_json(&format!(
                "$paths='HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'; \
                 Get-ItemProperty $paths -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName }} {filter_ps} | Sort-Object DisplayName | Select-Object -First {limit} DisplayName, DisplayVersion, Publisher, InstallDate | ConvertTo-Json -Compress"
            ))?;
            Ok(json!({ "apps": to_array(v), "limit": limit }))
        }
        "uninstall" => {
            let name = require(args, &args.name, "name")?;
            let v = ps_json(&format!(
                "$paths='HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'; \
                 $app = Get-ItemProperty $paths -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -eq {} }} | Select-Object -First 1; \
                 if (-not $app) {{ [pscustomobject]@{{found=$false}} }} else {{ $cmd = if ($app.QuietUninstallString) {{ $app.QuietUninstallString }} else {{ $app.UninstallString }}; \
                 if (-not $cmd) {{ [pscustomobject]@{{found=$true; uninstallable=$false}} }} else {{ $p = Start-Process -FilePath 'cmd.exe' -ArgumentList '/c', $cmd -PassThru -WindowStyle Hidden; [pscustomobject]@{{found=$true; started=$true; command=$cmd; pid=$p.Id}} }} }} | ConvertTo-Json -Compress",
                q(&name)
            ))?;
            Ok(v)
        }
        other => Err(format!(
            "Unknown apps operation '{other}' (list, uninstall)"
        )),
    }
}

// ---------- accounts ----------

fn accounts_op(args: &WinAdminArgs) -> Result<Value, String> {
    let net = |argv: &[String]| -> Result<Value, String> {
        let mut full = vec!["net.exe".to_string()];
        full.extend_from_slice(argv);
        let out = run_exe(&full[0], &full[1..])?;
        Ok(ok_text(out))
    };
    match args.operation.as_str() {
        "list_users" => net(&["user".into()]),
        "list_groups" => net(&["localgroup".into()]),
        "group_members" => {
            let group = require(args, &args.group, "group")?;
            net(&["localgroup".into(), group])
        }
        "add_user" => {
            let name = require(args, &args.name, "name")?;
            let password = args.password.clone().unwrap_or_default();
            net(&[
                "user".into(),
                name,
                password,
                "/add".into(),
                "/Y".into(),
            ])
        }
        "remove_user" => {
            let name = require(args, &args.name, "name")?;
            net(&["user".into(), name, "/delete".into(), "/Y".into()])
        }
        "set_password" => {
            let name = require(args, &args.name, "name")?;
            let password = require(args, &args.password, "password")?;
            net(&["user".into(), name, password])
        }
        "manage_group" => {
            let group = require(args, &args.group, "group")?;
            let user = require(args, &args.user, "user")?;
            let act = match args.action.as_deref().unwrap_or("add").to_ascii_lowercase().as_str() {
                "add" => "/add",
                "remove" | "delete" => "/delete",
                other => return Err(format!("Invalid action '{other}' (add/remove)")),
            };
            net(&["localgroup".into(), group, user, act.into()])
        }
        other => Err(format!("Unknown accounts operation '{other}' (list_users, list_groups, group_members, add_user, remove_user, set_password, manage_group)")),
    }
}

/// Dispatch one admin area/operation. Confirm and read-only gates are applied
/// by the caller (`dispatch` in `lib.rs`); `read_only` is forwarded for the
/// weeder-reap guard reused by `proc_mgmt kill`.
pub fn run(area: &str, args: &WinAdminArgs, read_only: bool) -> Result<Value, String> {
    let op = args.operation.as_str();
    match area {
        "sys_query" => match op {
            "info" => sys_info(),
            "memory" => sys_memory(),
            "network" => sys_network(),
            "performance" => sys_performance(),
            "health" => sys_health(),
            "test_port" => {
                let host = require(args, &args.host, "host")?;
                let port = args.port.ok_or_else(|| "Missing 'port' for test_port".to_string())?;
                Ok(sys_test_port(&host, port, args.timeout_ms.unwrap_or(2000)))
            }
            "wmi_query" => {
                let query = require(args, &args.query, "query")?;
                sys_wmi(&query, args.limit.unwrap_or(100))
            }
            other => Err(format!(
                "Unknown sys_query operation '{other}' (info, memory, network, performance, health, test_port, wmi_query)"
            )),
        },
        "proc_mgmt" => match op {
            "info" => {
                let pid = args.pid.ok_or_else(|| "Missing 'pid' for proc_mgmt info".to_string())?;
                proc_info(pid)
            }
            "resources" | "list" => proc_resources(args.limit.unwrap_or(15)),
            "kill" => {
                let pid = args.pid.ok_or_else(|| "Missing 'pid' for proc_mgmt kill".to_string())?;
                let res = crate::proc_ports::weeder_reap(pid, args.confirm, read_only)?;
                Ok(res)
            }
            other => Err(format!(
                "Unknown proc_mgmt operation '{other}' (info, resources, kill)"
            )),
        },
        "env_vars" => env_op(args),
        "firewall" => firewall_op(args),
        "acl" => acl_op(args),
        "task_admin" => task_op(args),
        "reg_admin" => reg_op(args),
        "event_admin" => event_op(args),
        "apps" => apps_op(args),
        "accounts" => accounts_op(args),
        other => Err(format!("Unknown admin area '{other}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_and_mutation_predicates() {
        assert!(check_area("sys_query").is_ok());
        assert!(check_area("nope").is_err());
        assert!(!is_mutating("sys_query", "info"));
        assert!(is_mutating("proc_mgmt", "kill"));
        assert!(is_mutating("env_vars", "set"));
        assert!(!is_mutating("env_vars", "list"));
        assert!(is_mutating("firewall", "delete"));
        assert!(is_mutating("accounts", "add_user"));
        assert!(!is_mutating("accounts", "list_users"));
    }

    #[test]
    fn reg_hive_paths_map() {
        assert_eq!(
            ps_reg_path(r"HKCU\Environment").unwrap_or_default(),
            r"HKCU:\Environment"
        );
        assert_eq!(
            ps_reg_path(r"HKLM\SOFTWARE\Microsoft").unwrap_or_default(),
            r"HKLM:\SOFTWARE\Microsoft"
        );
        assert!(ps_reg_path(r"BOGUS\Thing").is_err());
    }

    #[test]
    fn test_port_loopback_and_closed() {
        // Connect to a port we just opened to prove open=true, then a closed one.
        let listener = std::net::TcpListener::bind("127.0.0.1:0");
        if let Ok(l) = listener {
            if let Ok(addr) = l.local_addr() {
                let open = sys_test_port("127.0.0.1", addr.port(), 1000);
                assert_eq!(open["open"], json!(true));
            }
            drop(l);
        }
        let closed = sys_test_port("127.0.0.1", 1, 300);
        assert_eq!(closed["open"], json!(false));
    }

    #[cfg(windows)]
    #[test]
    fn health_and_env_reads_work() {
        let health = sys_health().unwrap_or_else(|_| json!({}));
        assert!(health["status"].is_string());
        let env = env_op(&WinAdminArgs {
            operation: "list".into(),
            scope: Some("user".into()),
            ..Default::default()
        })
        .unwrap_or_else(|_| json!({}));
        assert!(env["count"].as_u64().unwrap_or(0) >= 1);
    }

    #[cfg(windows)]
    #[test]
    fn sys_info_and_memory_return_fields() {
        let info = sys_info().unwrap_or_else(|_| json!({}));
        assert!(info["hostname"].is_string());
        assert!(info["os_version"].is_string());
        let mem = sys_memory().unwrap_or_else(|_| json!({}));
        assert!(mem["total_bytes"].as_u64().unwrap_or(0) > 0);
    }
}
