//! Shell command execution: `powershell.exe` and `cmd.exe` with a hard timeout,
//! separate stdout/stderr capture and output truncation.
//!
//! Ported from `windows-operations-mcp` (`winops_cmd/powershell` and
//! `winops_cmd/cmd`) into the WinCraft command bus; both tools are gated by
//! `confirm=true` and the read-only switch.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command as ProcessCommand, Stdio};
use std::time::{Duration, Instant};

/// Default hard timeout ceiling (seconds) accepted from callers.
pub const MAX_TIMEOUT_SECONDS: u64 = 300;
/// Default stdout/stderr truncation limit (characters).
pub const DEFAULT_MAX_OUTPUT: usize = 10_000;

/// One shell execution request.
pub struct ShellRequest<'a> {
    /// `powershell` (Windows PowerShell 5.1) or `cmd` (`cmd.exe`).
    pub shell: &'a str,
    pub command: &'a str,
    pub working_directory: Option<&'a Path>,
    pub timeout_seconds: u64,
    pub max_output_size: usize,
    pub stdin_data: Option<&'a str>,
}

pub fn normalize_shell(raw: &str) -> Result<&'static str, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "powershell" | "powershell.exe" | "ps" | "pwsh" => Ok("powershell"),
        "cmd" | "cmd.exe" => Ok("cmd"),
        other => Err(format!(
            "Unsupported shell '{other}' (use powershell or cmd)"
        )),
    }
}

fn truncate(text: &str, max_chars: usize) -> (String, bool) {
    if max_chars == 0 {
        return (String::new(), !text.is_empty());
    }
    if text.chars().count() <= max_chars {
        return (text.to_string(), false);
    }
    let cut: String = text.chars().take(max_chars).collect();
    (format!("{cut}\n[OUTPUT TRUNCATED]"), true)
}

fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => String::from_utf8_lossy(bytes).to_string(),
    }
}

/// Run one command through the requested shell. The caller is responsible for
/// the read-only and `confirm` gates (see `dispatch`).
pub fn run_shell(req: &ShellRequest) -> Result<Value, String> {
    if req.command.trim().is_empty() {
        return Err("command must be non-empty".to_string());
    }
    let shell = normalize_shell(req.shell)?;
    if let Some(wd) = req.working_directory {
        if !wd.is_dir() {
            return Err(format!(
                "Working directory does not exist: {}",
                wd.display()
            ));
        }
    }
    let timeout = req.timeout_seconds.clamp(1, MAX_TIMEOUT_SECONDS);
    let max_out = if req.max_output_size == 0 {
        DEFAULT_MAX_OUTPUT
    } else {
        req.max_output_size.min(1_000_000)
    };

    let mut cmd = match shell {
        "powershell" => {
            // Force UTF-8 on the redirected streams so non-ASCII output survives.
            let script = format!(
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {}",
                req.command
            );
            let mut c = ProcessCommand::new("powershell.exe");
            c.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ]);
            c
        }
        _ => {
            let mut c = ProcessCommand::new("cmd.exe");
            c.args(["/D", "/C", req.command]);
            c
        }
    };
    if let Some(wd) = req.working_directory {
        cmd.current_dir(wd);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {shell}: {e}"))?;

    if let Some(data) = req.stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(data.as_bytes());
        }
    } else {
        drop(child.stdin.take());
    }

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = started + Duration::from_secs(timeout);
    let mut timed_out = false;
    let mut exit_code: i64 = -1;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = i64::from(status.code().unwrap_or(-1));
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Failed to wait for {shell}: {e}"));
            }
        }
    }

    let out_bytes = out_reader.join().unwrap_or_default();
    let err_bytes = err_reader.join().unwrap_or_default();
    let (stdout, out_truncated) = truncate(&decode(&out_bytes), max_out);
    let (stderr, err_truncated) = truncate(&decode(&err_bytes), max_out);
    let elapsed_ms = started.elapsed().as_millis();

    Ok(json!({
        "success": !timed_out && exit_code == 0,
        "shell": shell,
        "command": req.command,
        "exit_code": exit_code,
        "timed_out": timed_out,
        "stdout": stdout,
        "stderr": stderr,
        "truncated": out_truncated || err_truncated,
        "execution_time_ms": elapsed_ms as u64,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req<'a>(shell: &'a str, command: &'a str) -> ShellRequest<'a> {
        ShellRequest {
            shell,
            command,
            working_directory: None,
            timeout_seconds: 30,
            max_output_size: DEFAULT_MAX_OUTPUT,
            stdin_data: None,
        }
    }

    #[test]
    fn shell_names_normalize() {
        assert_eq!(normalize_shell("PowerShell"), Ok("powershell"));
        assert_eq!(normalize_shell("cmd.exe"), Ok("cmd"));
        assert!(normalize_shell("bash").is_err());
    }

    #[test]
    fn empty_command_is_refused() {
        assert!(run_shell(&req("cmd", "   ")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn cmd_captures_stdout_stderr_and_exit_code() {
        let ok = run_shell(&req("cmd", "echo hello-wincraft")).unwrap_or_else(|_| json!({}));
        assert_eq!(ok["success"], json!(true));
        assert_eq!(ok["exit_code"], json!(0));
        assert!(ok["stdout"]
            .as_str()
            .unwrap_or("")
            .contains("hello-wincraft"));
        let bad = run_shell(&req("cmd", "exit 3")).unwrap_or_else(|_| json!({}));
        assert_eq!(bad["exit_code"], json!(3));
        assert_eq!(bad["success"], json!(false));
    }

    #[cfg(windows)]
    #[test]
    fn powershell_runs_and_truncates() {
        let ok =
            run_shell(&req("powershell", "Write-Output 'ps-ok'")).unwrap_or_else(|_| json!({}));
        assert_eq!(ok["success"], json!(true));
        assert!(ok["stdout"].as_str().unwrap_or("").contains("ps-ok"));
        let mut small = req("powershell", "1..50 | ForEach-Object { 'line' }");
        small.max_output_size = 20;
        let cut = run_shell(&small).unwrap_or_else(|_| json!({}));
        assert_eq!(cut["truncated"], json!(true));
        assert!(cut["stdout"].as_str().unwrap_or("").contains("TRUNCATED"));
    }

    #[cfg(windows)]
    #[test]
    fn timeout_kills_and_reports() {
        let mut r = req("cmd", "ping -n 6 127.0.0.1 >nul");
        r.timeout_seconds = 1;
        let out = run_shell(&r).unwrap_or_else(|_| json!({}));
        assert_eq!(out["timed_out"], json!(true));
        assert_eq!(out["success"], json!(false));
    }
}
