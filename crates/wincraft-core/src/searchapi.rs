//! Search operations ported from `filesystem-mcp` (`search_ops`) into the
//! WinCraft command bus: count_pattern, search_files, compare_files,
//! extract_log_lines, find_todos, find_symbols, validate_json, validate_config,
//! run_linter, analyze_project.

use crate::dirapi::walk_files;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::time::{Duration, Instant};

/// Argument bundle for `Command::FsSearch`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchOpArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    pub path2: Option<PathBuf>,
    pub search_pattern: Option<String>,
    pub case_sensitive: bool,
    pub recursive: bool,
    pub include_hidden: bool,
    pub max_results: usize,
    pub max_matches: usize,
    pub max_lines: usize,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub log_levels: Vec<String>,
    pub exclude_log_levels: Vec<String>,
    /// count_pattern / grep_regex: interpret search_pattern as a regular expression.
    #[serde(default)]
    pub regex: bool,
}

fn read_lossy(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

fn is_binary_file(path: &Path) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return true;
    };
    use std::io::Read;
    let mut buf = [0u8; 8192];
    let n = f.read(&mut buf).unwrap_or(0);
    looks_binary(&buf[..n])
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[idx])
    }
}

fn count_pattern(
    path: &Path,
    pattern: &str,
    case_sensitive: bool,
    regex_mode: bool,
) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    if pattern.is_empty() {
        return Err("search_pattern must be non-empty".to_string());
    }
    let text = read_lossy(path)?;
    if regex_mode {
        let pat = if case_sensitive {
            pattern.to_string()
        } else {
            format!("(?i){pattern}")
        };
        let re = regex::Regex::new(&pat).map_err(|e| format!("Invalid regex '{pattern}': {e}"))?;
        let count = re.find_iter(&text).count();
        let lines_matched = text.lines().filter(|l| re.is_match(l)).count();
        return Ok(json!({
            "path": path.display().to_string(),
            "pattern": pattern,
            "regex": true,
            "case_sensitive": case_sensitive,
            "count": count,
            "lines_matched": lines_matched,
        }));
    }
    let (haystack, needle) = if case_sensitive {
        (text.clone(), pattern.to_string())
    } else {
        (text.to_lowercase(), pattern.to_lowercase())
    };
    let count = haystack.matches(&needle).count();
    let lines_matched = haystack.lines().filter(|l| l.contains(&needle)).count();
    Ok(json!({
        "path": path.display().to_string(),
        "pattern": pattern,
        "case_sensitive": case_sensitive,
        "count": count,
        "lines_matched": lines_matched,
    }))
}

/// Regex content search across files (FAR "find in files" core): returns
/// `{file, line, text}` matches, skipping binary files and build dirs.
fn grep_regex(
    root: &Path,
    pattern: &str,
    case_sensitive: bool,
    recursive: bool,
    include_hidden: bool,
    max_matches: usize,
) -> Result<Value, String> {
    if pattern.is_empty() {
        return Err("search_pattern must be non-empty for grep_regex".to_string());
    }
    let pat = if case_sensitive {
        pattern.to_string()
    } else {
        format!("(?i){pattern}")
    };
    let re = regex::Regex::new(&pat).map_err(|e| format!("Invalid regex '{pattern}': {e}"))?;
    let cap = if max_matches == 0 { 100 } else { max_matches };
    let files = if root.is_file() {
        vec![root.to_path_buf()]
    } else if root.is_dir() {
        crate::dirapi::walk_files(root, recursive, include_hidden, true)
    } else {
        return Err(format!("Path does not exist: {}", root.display()));
    };
    let mut matches: Vec<Value> = Vec::new();
    let mut total = 0usize;
    for file in files {
        if is_binary_file(&file) {
            continue;
        }
        let Ok(text) = read_lossy(&file) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            if re.is_match(line) {
                total += 1;
                if matches.len() < cap {
                    let snippet: String = line.trim().chars().take(300).collect();
                    matches.push(json!({
                        "file": file.display().to_string(),
                        "line": idx + 1,
                        "text": snippet,
                    }));
                }
            }
        }
    }
    Ok(json!({
        "root": root.display().to_string(),
        "pattern": pattern,
        "regex": true,
        "count": total,
        "truncated": total > matches.len(),
        "matches": matches,
    }))
}

fn search_files(
    root: &Path,
    pattern: Option<&str>,
    recursive: bool,
    include_hidden: bool,
    max_results: usize,
) -> Result<Value, String> {
    let pattern = pattern.unwrap_or("*");
    let cap = if max_results == 0 { 100 } else { max_results };
    let files = if root.is_dir() {
        walk_files(root, recursive, include_hidden, false)
    } else if root.is_file() {
        vec![root.to_path_buf()]
    } else {
        return Err(format!("Path does not exist: {}", root.display()));
    };
    let mut matches: Vec<String> = Vec::new();
    let mut total = 0usize;
    for f in files {
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if crate::dirapi::glob_match(pattern, &name) {
            total += 1;
            if matches.len() < cap {
                matches.push(f.display().to_string());
            }
        }
    }
    Ok(json!({
        "root": root.display().to_string(),
        "pattern": pattern,
        "recursive": recursive,
        "count": total,
        "truncated": total > matches.len(),
        "matches": matches,
    }))
}

/// Simple LCS-based unified diff for comparable files; falls back to a block
/// replacement when the differing middle is too large for the DP table.
fn diff_lines(a: &str, b: &str, max_out: usize) -> (String, usize, usize, Option<usize>) {
    let la: Vec<&str> = a.lines().collect();
    let lb: Vec<&str> = b.lines().collect();
    let mut prefix = 0usize;
    while prefix < la.len() && prefix < lb.len() && la[prefix] == lb[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix < la.len() - prefix
        && suffix < lb.len() - prefix
        && la[la.len() - 1 - suffix] == lb[lb.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let ma = &la[prefix..la.len() - suffix];
    let mb = &lb[prefix..lb.len() - suffix];
    let first_diff = if ma.is_empty() && mb.is_empty() {
        None
    } else {
        Some(prefix + 1)
    };
    let mut out: Vec<String> = Vec::new();
    if prefix > 0 {
        out.push(format!(
            "@@ context line {} (first {} lines equal)",
            1, prefix
        ));
    }
    let mut added = 0usize;
    let mut removed = 0usize;
    if ma.len().saturating_mul(mb.len()) <= 2_000_000 {
        let n = ma.len();
        let m = mb.len();
        let mut dp = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i][j] = if ma[i] == mb[j] {
                    dp[i + 1][j + 1] + 1
                } else {
                    dp[i + 1][j].max(dp[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < n && j < m {
            if ma[i] == mb[j] {
                out.push(format!(" {}", ma[i]));
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                out.push(format!("-{}", ma[i]));
                removed += 1;
                i += 1;
            } else {
                out.push(format!("+{}", mb[j]));
                added += 1;
                j += 1;
            }
        }
        while i < n {
            out.push(format!("-{}", ma[i]));
            removed += 1;
            i += 1;
        }
        while j < m {
            out.push(format!("+{}", mb[j]));
            added += 1;
            j += 1;
        }
    } else {
        for line in ma {
            out.push(format!("-{line}"));
            removed += 1;
        }
        for line in mb {
            out.push(format!("+{line}"));
            added += 1;
        }
    }
    if suffix > 0 {
        out.push(format!(
            "@@ context line {} ({suffix} trailing lines equal)",
            la.len() - suffix + 1
        ));
    }
    let truncated = out.len() > max_out;
    out.truncate(max_out);
    if truncated {
        out.push("[DIFF TRUNCATED]".to_string());
    }
    (out.join("\n"), added, removed, first_diff)
}

fn compare_files(a: &Path, b: &Path, max_out: usize) -> Result<Value, String> {
    if !a.is_file() {
        return Err(format!("Not a file: {}", a.display()));
    }
    if !b.is_file() {
        return Err(format!("Not a file: {}", b.display()));
    }
    let ta = read_lossy(a)?;
    let tb = read_lossy(b)?;
    let identical = ta == tb;
    let mut diff = String::new();
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut first_diff = None;
    if !identical {
        let cap = if max_out == 0 { 200 } else { max_out };
        let (d, add, rem, fd) = diff_lines(&ta, &tb, cap);
        diff = d;
        added = add;
        removed = rem;
        first_diff = fd;
    }
    Ok(json!({
        "file1": a.display().to_string(),
        "file2": b.display().to_string(),
        "identical": identical,
        "lines_file1": ta.lines().count(),
        "lines_file2": tb.lines().count(),
        "lines_added": added,
        "lines_removed": removed,
        "first_diff_line": first_diff,
        "diff": diff,
    }))
}

fn extract_log_lines(path: &Path, args: &SearchOpArgs) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let cap = if args.max_lines == 0 {
        100
    } else {
        args.max_lines
    };
    let text = read_lossy(path)?;
    let levels: Vec<String> = args.log_levels.iter().map(|l| l.to_uppercase()).collect();
    let excludes: Vec<String> = args
        .exclude_log_levels
        .iter()
        .map(|l| l.to_uppercase())
        .collect();
    let mut matched: Vec<&str> = Vec::new();
    let mut total_lines = 0usize;
    for line in text.lines() {
        total_lines += 1;
        let upper = line.to_uppercase();
        if !levels.is_empty() && !levels.iter().any(|lv| upper.contains(lv.as_str())) {
            continue;
        }
        if excludes.iter().any(|lv| upper.contains(lv.as_str())) {
            continue;
        }
        let stamp = line.get(..19).unwrap_or("");
        if let Some(start) = args.start_time.as_deref() {
            if !stamp.is_empty() && stamp < start {
                continue;
            }
        }
        if let Some(end) = args.end_time.as_deref() {
            if !stamp.is_empty() && stamp > end {
                continue;
            }
        }
        matched.push(line);
    }
    let truncated = matched.len() > cap;
    let selected: Vec<&str> = matched.iter().take(cap).copied().collect();
    Ok(json!({
        "path": path.display().to_string(),
        "total_lines": total_lines,
        "matched_lines": matched.len(),
        "returned_lines": selected.len(),
        "truncated": truncated,
        "content": selected.join("\n"),
    }))
}

fn target_files(
    root: &Path,
    recursive: bool,
    include_hidden: bool,
) -> Result<Vec<PathBuf>, String> {
    if root.is_file() {
        Ok(vec![root.to_path_buf()])
    } else if root.is_dir() {
        Ok(walk_files(root, recursive, include_hidden, true))
    } else {
        Err(format!("Path does not exist: {}", root.display()))
    }
}

fn find_todos(root: &Path, args: &SearchOpArgs) -> Result<Value, String> {
    const MARKERS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];
    let cap = if args.max_results == 0 {
        200
    } else {
        args.max_results
    };
    let recursive = args.recursive || root.is_dir();
    let files = target_files(root, recursive, args.include_hidden)?;
    let mut items: Vec<Value> = Vec::new();
    let mut total = 0usize;
    'outer: for file in files {
        if is_binary_file(&file) {
            continue;
        }
        let Ok(text) = read_lossy(&file) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            let upper = line.to_uppercase();
            if let Some(marker) = MARKERS.iter().find(|m| upper.contains(**m)) {
                total += 1;
                if items.len() < cap {
                    let trimmed: String = line.trim().chars().take(300).collect();
                    items.push(json!({
                        "file": file.display().to_string(),
                        "line": idx + 1,
                        "marker": marker,
                        "text": trimmed,
                    }));
                }
                if items.len() >= cap && total >= cap {
                    break 'outer;
                }
            }
        }
    }
    Ok(json!({
        "root": root.display().to_string(),
        "count": total,
        "truncated": total > items.len(),
        "items": items,
    }))
}

fn symbol_kind(line: &str) -> Option<(&'static str, String)> {
    let trimmed = line.trim_start();
    let table: [(&str, &str); 12] = [
        ("pub async fn ", "fn"),
        ("pub fn ", "fn"),
        ("async fn ", "fn"),
        ("fn ", "fn"),
        ("pub struct ", "struct"),
        ("struct ", "struct"),
        ("pub enum ", "enum"),
        ("enum ", "enum"),
        ("pub trait ", "trait"),
        ("trait ", "trait"),
        ("def ", "def"),
        ("class ", "class"),
    ];
    for (prefix, kind) in table {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return Some((kind, name));
            }
        }
    }
    None
}

fn find_symbols(root: &Path, args: &SearchOpArgs) -> Result<Value, String> {
    let cap = if args.max_results == 0 {
        200
    } else {
        args.max_results
    };
    let recursive = args.recursive || root.is_dir();
    let files = target_files(root, recursive, args.include_hidden)?;
    let filter = args.search_pattern.as_deref().map(|s| s.to_lowercase());
    let mut symbols: Vec<Value> = Vec::new();
    let mut total = 0usize;
    for file in files {
        if is_binary_file(&file) {
            continue;
        }
        let Ok(text) = read_lossy(&file) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            if let Some((kind, name)) = symbol_kind(line) {
                if let Some(f) = &filter {
                    if !name.to_lowercase().contains(f.as_str())
                        && !line.to_lowercase().contains(f.as_str())
                    {
                        continue;
                    }
                }
                total += 1;
                if symbols.len() < cap {
                    symbols.push(json!({
                        "file": file.display().to_string(),
                        "line": idx + 1,
                        "kind": kind,
                        "name": name,
                    }));
                }
            }
        }
    }
    Ok(json!({
        "root": root.display().to_string(),
        "count": total,
        "truncated": total > symbols.len(),
        "symbols": symbols,
    }))
}

fn which_on_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.BAT;.CMD;.COM".to_string())
            .split(';')
            .map(|s| s.to_string())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if cfg!(windows) {
            for ext in &exts {
                let with_ext = dir.join(format!("{name}{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext);
                }
            }
        }
    }
    None
}

fn run_with_timeout(
    program: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    timeout_secs: u64,
) -> Result<Value, String> {
    let mut cmd = ProcessCommand::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {}: {e}", program.display()))?;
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
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.clamp(1, 120));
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
            Err(e) => return Err(format!("Failed to wait for {}: {e}", program.display())),
        }
    }
    let stdout = String::from_utf8_lossy(&out_reader.join().unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).to_string();
    Ok(json!({
        "program": program.display().to_string(),
        "args": args,
        "exit_code": exit_code,
        "timed_out": timed_out,
        "stdout": stdout,
        "stderr": stderr,
    }))
}

fn validate_config(path: &Path) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let text = read_lossy(path)?;
    match ext.as_str() {
        "json" => {
            let inner = validate_json(path)?;
            Ok(json!({
                "path": path.display().to_string(),
                "format": "json",
                "valid": inner.get("valid").cloned().unwrap_or(json!(false)),
                "error": inner.get("error").cloned().unwrap_or(Value::Null),
                "kind": inner.get("kind").cloned().unwrap_or(Value::Null),
            }))
        }
        "toml" => match toml::from_str::<toml::Table>(&text) {
            Ok(_) => Ok(json!({
                "path": path.display().to_string(),
                "format": "toml",
                "valid": true,
                "error": Value::Null,
            })),
            Err(e) => Ok(json!({
                "path": path.display().to_string(),
                "format": "toml",
                "valid": false,
                "error": e.to_string(),
            })),
        },
        "yaml" | "yml" => Ok(json!({
            "path": path.display().to_string(),
            "format": ext,
            "valid": false,
            "error": "YAML validation is not implemented; convert the file to JSON or TOML",
            "unsupported": true,
        })),
        other => Err(format!(
            "validate_config supports .json and .toml (got .{other}); YAML is reported as unsupported"
        )),
    }
}

fn run_linter(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("Path does not exist: {}", path.display()));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let path_s = path.display().to_string();
    match ext.as_str() {
        "py" => {
            if let Some(ruff) = which_on_path("ruff") {
                let mut result = run_with_timeout(&ruff, &["check", &path_s], None, 30)?;
                result["linter"] = json!("ruff");
                result["path"] = json!(path_s);
                Ok(result)
            } else if let Some(python) = which_on_path("python").or_else(|| which_on_path("py")) {
                let mut result =
                    run_with_timeout(&python, &["-m", "py_compile", &path_s], None, 30)?;
                result["linter"] = json!("py_compile");
                result["path"] = json!(path_s);
                result["note"] = json!("ruff was not on PATH; py_compile may write __pycache__");
                Ok(result)
            } else {
                Err("Neither ruff nor python is on PATH".to_string())
            }
        }
        "rs" => Ok(json!({
            "path": path_s,
            "linter": "skipped",
            "skipped": true,
            "reason": "cargo check writes target/; WinCraft run_linter stays read-only for Rust",
        })),
        "ts" | "js" | "tsx" | "jsx" => {
            if let Some(biome) = which_on_path("biome") {
                let mut result = run_with_timeout(&biome, &["check", &path_s], None, 30)?;
                result["linter"] = json!("biome");
                result["path"] = json!(path_s);
                Ok(result)
            } else {
                Ok(json!({
                    "path": path_s,
                    "linter": "skipped",
                    "skipped": true,
                    "reason": "biome is not on PATH",
                }))
            }
        }
        other => Err(format!(
            "run_linter supports .py, .rs, .ts, .js, .tsx, .jsx (got .{other})"
        )),
    }
}

fn validate_json(path: &Path) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let text = read_lossy(path)?;
    match serde_json::from_str::<Value>(&text) {
        Ok(value) => {
            let kind = match &value {
                Value::Object(_) => "object",
                Value::Array(_) => "array",
                Value::String(_) => "string",
                Value::Number(_) => "number",
                Value::Bool(_) => "boolean",
                Value::Null => "null",
            };
            Ok(json!({
                "path": path.display().to_string(),
                "valid": true,
                "kind": kind,
            }))
        }
        Err(e) => Ok(json!({
            "path": path.display().to_string(),
            "valid": false,
            "error": e.to_string(),
            "line": e.line(),
            "column": e.column(),
        })),
    }
}

fn analyze_project(root: &Path, max_results: usize) -> Result<Value, String> {
    if !root.is_dir() {
        return Err(format!("Not a directory: {}", root.display()));
    }
    let top = if max_results == 0 { 10 } else { max_results };
    let files = walk_files(root, true, false, true);
    let mut by_ext: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut sizes: Vec<(u64, PathBuf)> = Vec::new();
    let mut total_bytes = 0u64;
    for f in &files {
        let size = fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        total_bytes += size;
        let ext = f
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
            .unwrap_or_else(|| "(none)".to_string());
        let entry = by_ext.entry(ext).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += size;
        sizes.push((size, f.clone()));
    }
    sizes.sort_by_key(|s| std::cmp::Reverse(s.0));
    let largest: Vec<Value> = sizes
        .iter()
        .take(top)
        .map(|(size, p)| {
            json!({
                "path": p.display().to_string(),
                "size_bytes": size,
                "human_size": human(*size),
            })
        })
        .collect();
    let mut ext_list: Vec<(&String, &(u64, u64))> = by_ext.iter().collect();
    ext_list.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
    let extensions: Vec<Value> = ext_list
        .into_iter()
        .take(15)
        .map(|(ext, (count, bytes))| {
            json!({
                "extension": ext,
                "count": count,
                "bytes": bytes,
                "human_size": human(*bytes),
            })
        })
        .collect();
    Ok(json!({
        "root": root.display().to_string(),
        "file_count": files.len(),
        "total_bytes": total_bytes,
        "human_size": human(total_bytes),
        "extensions": extensions,
        "largest_files": largest,
    }))
}

/// Dispatch one `search_ops`-style operation (read-only).
pub fn run(op: &str, args: &SearchOpArgs) -> Result<Value, String> {
    let path = args
        .path
        .as_deref()
        .ok_or_else(|| format!("Missing 'path' for {op}"))?;
    match op {
        "count_pattern" => count_pattern(
            path,
            args.search_pattern
                .as_deref()
                .ok_or_else(|| "Missing 'search_pattern' for count_pattern".to_string())?,
            args.case_sensitive,
            args.regex,
        ),
        "grep_regex" => grep_regex(
            path,
            args.search_pattern
                .as_deref()
                .ok_or_else(|| "Missing 'search_pattern' for grep_regex".to_string())?,
            args.case_sensitive,
            args.recursive,
            args.include_hidden,
            args.max_matches,
        ),
        "search_files" => search_files(
            path,
            args.search_pattern.as_deref(),
            args.recursive,
            args.include_hidden,
            args.max_results,
        ),
        "compare_files" | "compare" => {
            let path2 = args
                .path2
                .as_deref()
                .ok_or_else(|| "Missing 'path2' for compare_files".to_string())?;
            compare_files(path, path2, args.max_matches)
        }
        "extract_log_lines" | "log_lines" => extract_log_lines(path, args),
        "find_todos" => find_todos(path, args),
        "find_symbols" => find_symbols(path, args),
        "validate_json" => validate_json(path),
        "validate_config" => validate_config(path),
        "run_linter" => run_linter(path),
        "analyze_project" => analyze_project(path, args.max_results),
        other => Err(format!(
            "Unknown search operation '{other}' (count_pattern, grep_regex, search_files, compare_files, extract_log_lines, find_todos, find_symbols, validate_json, validate_config, run_linter, analyze_project)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(op: &str, path: &Path) -> SearchOpArgs {
        SearchOpArgs {
            operation: op.to_string(),
            path: Some(path.to_path_buf()),
            recursive: true,
            ..Default::default()
        }
    }

    #[test]
    fn compare_and_validate_and_count() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        assert!(fs::write(&a, "one\ntwo\nthree\n").is_ok());
        assert!(fs::write(&b, "one\n2\nthree\nfour\n").is_ok());
        let cmp = compare_files(&a, &b, 100).unwrap_or_else(|_| json!({}));
        assert_eq!(cmp["identical"], json!(false));
        assert_eq!(cmp["first_diff_line"], json!(2));
        assert_eq!(cmp["lines_added"], json!(2));
        assert_eq!(cmp["lines_removed"], json!(1));

        let mut ca = args("count_pattern", &a);
        ca.search_pattern = Some("t".into());
        let counted = count_pattern(&a, "t", true, false).unwrap_or_else(|_| json!({}));
        assert_eq!(counted["count"], json!(2));
        let _ = ca;

        let j = tmp.path().join("ok.json");
        assert!(fs::write(&j, r#"{"a": 1}"#).is_ok());
        let v = validate_json(&j).unwrap_or_else(|_| json!({}));
        assert_eq!(v["valid"], json!(true));
        assert!(fs::write(&j, "{bad").is_ok());
        let bad = validate_json(&j).unwrap_or_else(|_| json!({}));
        assert_eq!(bad["valid"], json!(false));

        let toml_ok = tmp.path().join("ok.toml");
        assert!(fs::write(&toml_ok, "name = \"wincraft\"\n").is_ok());
        let cfg = validate_config(&toml_ok).unwrap_or_else(|_| json!({}));
        assert_eq!(cfg["valid"], json!(true));
        assert_eq!(cfg["format"], json!("toml"));
        let yaml = tmp.path().join("x.yaml");
        assert!(fs::write(&yaml, "a: 1\n").is_ok());
        let y = validate_config(&yaml).unwrap_or_else(|_| json!({}));
        assert_eq!(y["unsupported"], json!(true));
    }

    #[test]
    fn todos_symbols_and_search_files_find_things() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let sub = tmp.path().join("src");
        assert!(fs::create_dir_all(&sub).is_ok());
        let code = sub.join("lib.rs");
        assert!(fs::write(
            &code,
            "pub fn alpha() {}\n// TODO: beta work\nstruct Gamma;\n"
        )
        .is_ok());
        let todos =
            run("find_todos", &args("find_todos", tmp.path())).unwrap_or_else(|_| json!({}));
        assert_eq!(todos["count"], json!(1));
        assert_eq!(todos["items"][0]["marker"], json!("TODO"));
        let syms =
            run("find_symbols", &args("find_symbols", tmp.path())).unwrap_or_else(|_| json!({}));
        assert!(syms["count"].as_u64().unwrap_or(0) >= 2);
        let mut sf = args("search_files", tmp.path());
        sf.search_pattern = Some("*.rs".into());
        let found = run("search_files", &sf).unwrap_or_else(|_| json!({}));
        assert_eq!(found["count"], json!(1));
        let analysis = run("analyze_project", &args("analyze_project", tmp.path()))
            .unwrap_or_else(|_| json!({}));
        assert_eq!(analysis["file_count"], json!(1));
    }
}
