//! Generic file operations ported from `filesystem-mcp` (`file_ops`) into the
//! WinCraft command bus: read, write, edit, delete, move, copy, exists, info,
//! lines, head, tail, read_multiple, append, touch, undo_edit.
//!
//! Writes are atomic (temp file in the same directory + `fs::rename`), LF
//! normalised, serialised per path by an in-process lock, and always create a
//! timestamped `.bak` sibling before touching an existing file.

use crate::fileops;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Argument bundle for `Command::FsFile`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileOpArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    pub destination_path: Option<PathBuf>,
    pub content: Option<String>,
    pub old_string: Option<String>,
    pub new_string: Option<String>,
    pub paths: Vec<PathBuf>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
    pub lines: usize,
    pub replace_all: bool,
    pub overwrite: bool,
    pub create_parents: bool,
    pub ensure_newline: bool,
    pub max_file_size_mb: f64,
    /// Text encoding: utf-8 (default), latin-1, cp1252, utf-16le, utf-16be.
    #[serde(default)]
    pub encoding: Option<String>,
    /// edit_file: treat old_string as a regex (replacement supports $1 etc.).
    #[serde(default)]
    pub regex_edit: bool,
    pub confirm: bool,
}

pub fn normalize_to_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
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

static LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

/// Per-path process-wide lock (case-insensitive key for Windows paths).
fn lock_for(path: &Path) -> Arc<Mutex<()>> {
    let map = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = path.display().to_string().to_lowercase();
    let mut guard = match map.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    Arc::clone(guard.entry(key).or_insert_with(|| Arc::new(Mutex::new(()))))
}

/// Paths currently held in the in-process lock map (filesystem-mcp `get_lock_status`).
/// Entries whose `Arc` is only owned by the map (`strong_count == 1`) are pruned.
pub fn lock_status() -> Value {
    let map = LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = match map.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.retain(|_, lock| Arc::strong_count(lock) > 1);
    let mut paths: Vec<String> = guard.keys().cloned().collect();
    paths.sort();
    json!({
        "count": paths.len(),
        "paths": paths,
        "note": "In-process write locks only. Idle entries are pruned when no operation holds them.",
    })
}

fn cp1252_char(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => b as char,
    }
}

fn cp1252_byte(c: char) -> u8 {
    match c {
        '\u{20AC}' => 0x80,
        '\u{201A}' => 0x82,
        '\u{0192}' => 0x83,
        '\u{201E}' => 0x84,
        '\u{2026}' => 0x85,
        '\u{2020}' => 0x86,
        '\u{2021}' => 0x87,
        '\u{02C6}' => 0x88,
        '\u{2030}' => 0x89,
        '\u{0160}' => 0x8A,
        '\u{2039}' => 0x8B,
        '\u{0152}' => 0x8C,
        '\u{017D}' => 0x8E,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201C}' => 0x93,
        '\u{201D}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        '\u{02DC}' => 0x98,
        '\u{2122}' => 0x99,
        '\u{0161}' => 0x9A,
        '\u{203A}' => 0x9B,
        '\u{0153}' => 0x9C,
        '\u{017E}' => 0x9E,
        '\u{0178}' => 0x9F,
        other if (other as u32) <= 0xFF => other as u8,
        _ => b'?',
    }
}

fn decode_utf16(bytes: &[u8], le: bool) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err("UTF-16 data has an odd byte length".to_string());
    }
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        let pair = [bytes[i], bytes[i + 1]];
        units.push(if le {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        });
        i += 2;
    }
    String::from_utf16(&units).map_err(|_| "Invalid UTF-16 sequence".to_string())
}

/// Decode bytes using an encoding name (utf-8 default; BOM sniffing for auto/utf-8).
pub fn decode_text(bytes: &[u8], encoding: Option<&str>) -> Result<String, String> {
    let enc = encoding.unwrap_or("utf-8").trim().to_ascii_lowercase();
    match enc.as_str() {
        "" | "utf-8" | "utf8" | "auto" => {
            if bytes.starts_with(&[0xFF, 0xFE]) {
                return decode_utf16(&bytes[2..], true);
            }
            if bytes.starts_with(&[0xFE, 0xFF]) {
                return decode_utf16(&bytes[2..], false);
            }
            let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            String::from_utf8(body.to_vec()).map_err(|_| {
                "file is not valid UTF-8 (pass encoding: latin-1, cp1252, utf-16le or utf-16be)"
                    .to_string()
            })
        }
        "latin-1" | "latin1" | "iso-8859-1" => Ok(bytes.iter().map(|&b| b as char).collect()),
        "cp1252" | "windows-1252" => Ok(bytes.iter().map(|&b| cp1252_char(b)).collect()),
        "utf-16le" | "utf16le" | "unicode" => {
            decode_utf16(bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes), true)
        }
        "utf-16be" | "utf16be" | "bigendianunicode" => {
            decode_utf16(bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes), false)
        }
        other => Err(format!(
            "Unknown encoding '{other}' (use utf-8, latin-1, cp1252, utf-16le, utf-16be)"
        )),
    }
}

/// Encode text using an encoding name (utf-8 default; UTF-16 outputs carry a BOM).
pub fn encode_text(text: &str, encoding: Option<&str>) -> Result<Vec<u8>, String> {
    let enc = encoding.unwrap_or("utf-8").trim().to_ascii_lowercase();
    match enc.as_str() {
        "" | "utf-8" | "utf8" | "auto" => Ok(text.as_bytes().to_vec()),
        "latin-1" | "latin1" | "iso-8859-1" => Ok(text
            .chars()
            .map(|c| if (c as u32) <= 0xFF { c as u8 } else { b'?' })
            .collect()),
        "cp1252" | "windows-1252" => Ok(text.chars().map(cp1252_byte).collect()),
        "utf-16le" | "utf16le" | "unicode" => {
            let mut out = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            Ok(out)
        }
        "utf-16be" | "utf16be" | "bigendianunicode" => {
            let mut out = vec![0xFE, 0xFF];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_be_bytes());
            }
            Ok(out)
        }
        other => Err(format!(
            "Unknown encoding '{other}' (use utf-8, latin-1, cp1252, utf-16le, utf-16be)"
        )),
    }
}

fn read_text(path: &Path, encoding: Option<&str>) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    decode_text(&bytes, encoding)
}

/// Write bytes atomically: temp sibling + rename.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&parent)
        .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let tmp = parent.join(format!(".{name}.{}.tmp", now_ms()));
    {
        let mut f = fs::File::create(&tmp)
            .map_err(|e| format!("Failed to create temp file {}: {e}", tmp.display()))?;
        f.write_all(bytes)
            .map_err(|e| format!("Failed to write temp file: {e}"))?;
        f.sync_all().ok();
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Atomic replace of {} failed: {e}", path.display()));
    }
    Ok(())
}

/// Copy an existing file to `<name>.<epoch_ms>.bak` beside it.
fn backup_existing(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let bak = path.with_file_name(format!("{name}.{}.bak", now_ms()));
    fs::copy(path, &bak).map_err(|e| format!("Failed to create pre-write backup: {e}"))?;
    Ok(Some(bak))
}

fn require_path<'a>(path: &'a Option<PathBuf>, op: &str) -> Result<&'a Path, String> {
    path.as_deref()
        .ok_or_else(|| format!("Missing 'path' for {op}"))
}

fn require_file(path: &Path, op: &str) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("File does not exist: {}", path.display()));
    }
    if !path.is_file() {
        return Err(format!("Path is not a file ({op}): {}", path.display()));
    }
    Ok(())
}

fn read_file(path: &Path, encoding: Option<&str>) -> Result<Value, String> {
    require_file(path, "read_file")?;
    let text = read_text(path, encoding)?;
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let line_count = text.lines().count();
    Ok(json!({
        "path": path.display().to_string(),
        "content": text,
        "encoding": encoding.unwrap_or("utf-8"),
        "size_bytes": size,
        "human_size": human(size),
        "line_count": line_count,
    }))
}

fn write_file(
    path: &Path,
    content: &str,
    create_parents: bool,
    encoding: Option<&str>,
) -> Result<Value, String> {
    let lock = lock_for(path);
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    if create_parents {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    let backup = backup_existing(path)?;
    let normalized = normalize_to_lf(content);
    let bytes = encode_text(&normalized, encoding)?;
    atomic_write(path, &bytes)?;
    Ok(json!({
        "path": path.display().to_string(),
        "bytes_written": bytes.len(),
        "encoding": encoding.unwrap_or("utf-8"),
        "atomic": true,
        "line_endings": "LF",
        "backup_path": backup.map(|p| p.display().to_string()),
    }))
}

fn edit_file(
    path: &Path,
    old_string: &str,
    new_string: &str,
    replace_all: bool,
    encoding: Option<&str>,
    regex: bool,
) -> Result<Value, String> {
    require_file(path, "edit_file")?;
    let old_norm = normalize_to_lf(old_string);
    let new_norm = normalize_to_lf(new_string);
    if old_norm.is_empty() {
        return Err("old_string must be non-empty".to_string());
    }
    let lock = lock_for(path);
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    let original = read_text(path, encoding)?;
    let current = normalize_to_lf(&original);
    let (updated, replaced, occurrences) = if regex {
        let re = regex::Regex::new(&old_norm)
            .map_err(|e| format!("Invalid regex in old_string: {e}"))?;
        let occurrences = re.find_iter(&current).count();
        if occurrences == 0 {
            return Err(format!(
                "Pattern '{old_norm}' not found in {}",
                path.display()
            ));
        }
        let replaced = if replace_all { occurrences } else { 1 };
        let updated = if replace_all {
            re.replace_all(&current, new_norm.as_str()).to_string()
        } else {
            re.replace(&current, new_norm.as_str()).to_string()
        };
        (updated, replaced, occurrences)
    } else {
        let occurrences = current.matches(&old_norm).count();
        if occurrences == 0 {
            return Err(format!(
                "Text not found in {}: {old_norm:?}",
                path.display()
            ));
        }
        let replaced = if replace_all { occurrences } else { 1 };
        let updated = if replace_all {
            current.replace(&old_norm, &new_norm)
        } else {
            current.replacen(&old_norm, &new_norm, 1)
        };
        (updated, replaced, occurrences)
    };
    let backup = backup_existing(path)?;
    let bytes = encode_text(&updated, encoding)?;
    atomic_write(path, &bytes)?;
    let verified = fs::read(path).map(|b| b == bytes).unwrap_or(false);
    if !verified {
        if let Some(b) = &backup {
            let _ = fs::copy(b, path);
        }
        return Err("Verification failed after write; original restored from backup".to_string());
    }
    Ok(json!({
        "path": path.display().to_string(),
        "occurrences_replaced": replaced,
        "total_occurrences": occurrences,
        "old_length": original.len(),
        "new_length": updated.len(),
        "verification": "passed",
        "backup_path": backup.map(|p| p.display().to_string()),
    }))
}

fn delete_file(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("File does not exist: {}", path.display()));
    }
    if !path.is_file() {
        return Err(format!(
            "Path is not a file (use dir_ops remove for directories): {}",
            path.display()
        ));
    }
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    fs::remove_file(path).map_err(|e| format!("Failed to delete {}: {e}", path.display()))?;
    Ok(json!({
        "deleted": path.display().to_string(),
        "file_name": name,
        "size_bytes": size,
        "human_size": human(size),
    }))
}

fn move_file(path: &Path, dest: &Path, overwrite: bool) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("Source does not exist: {}", path.display()));
    }
    if dest.exists() && !overwrite {
        return Err(format!("Destination exists: {}", dest.display()));
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let guard_a = lock_for(path);
    let guard_b = lock_for(dest);
    let _ga = guard_a.lock().unwrap_or_else(|p| p.into_inner());
    let _gb = guard_b.lock().unwrap_or_else(|p| p.into_inner());
    if dest.exists() && overwrite {
        fs::remove_file(dest).map_err(|e| format!("Failed to replace {}: {e}", dest.display()))?;
    }
    match fs::rename(path, dest) {
        Ok(()) => {}
        Err(_) => {
            fs::copy(path, dest).map_err(|e| format!("Failed to move file: {e}"))?;
            fs::remove_file(path)
                .map_err(|e| format!("Copied but failed to remove source: {e}"))?;
        }
    }
    Ok(json!({
        "source": path.display().to_string(),
        "destination": dest.display().to_string(),
        "moved": true,
    }))
}

fn copy_file(
    path: &Path,
    dest: &Path,
    overwrite: bool,
    create_parents: bool,
) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("Source does not exist: {}", path.display()));
    }
    if dest.exists() && !overwrite {
        return Err(format!("Destination exists: {}", dest.display()));
    }
    if create_parents {
        if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    let bytes = fs::copy(path, dest).map_err(|e| format!("Failed to copy file: {e}"))?;
    Ok(json!({
        "source": path.display().to_string(),
        "destination": dest.display().to_string(),
        "bytes_copied": bytes,
    }))
}

fn file_exists(path: &Path) -> Value {
    let exists = path.exists();
    json!({
        "path": path.display().to_string(),
        "exists": exists,
        "is_file": path.is_file(),
        "is_dir": path.is_dir(),
        "is_symlink": path.is_symlink(),
        "type_matches": if exists { Some(path.is_file()) } else { None },
    })
}

fn rfc3339(time: std::io::Result<SystemTime>) -> String {
    use chrono::{DateTime, Utc};
    match time {
        Ok(t) => {
            let dt: DateTime<Utc> = t.into();
            dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
        }
        Err(_) => "unknown".to_string(),
    }
}

fn file_info(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("Path does not exist: {}", path.display()));
    }
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
    let size = meta.len();
    Ok(json!({
        "path": path.display().to_string(),
        "name": path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        "size_bytes": size,
        "human_size": human(size),
        "created": rfc3339(meta.created()),
        "modified": rfc3339(meta.modified()),
        "accessed": rfc3339(meta.accessed()),
        "readonly": meta.permissions().readonly(),
        "is_file": path.is_file(),
        "is_dir": path.is_dir(),
        "is_symlink": path.is_symlink(),
    }))
}

fn read_lines(
    path: &Path,
    offset: usize,
    limit: Option<usize>,
    encoding: Option<&str>,
) -> Result<Value, String> {
    require_file(path, "read_file_lines")?;
    let text = read_text(path, encoding)?;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let total = lines.len();
    let end = match limit {
        Some(n) => offset.saturating_add(n).min(total),
        None => total,
    };
    let (selected, end): (Vec<&str>, usize) = if offset >= total {
        (Vec::new(), offset)
    } else {
        (lines[offset..end].to_vec(), end)
    };
    Ok(json!({
        "path": path.display().to_string(),
        "content": selected.concat(),
        "offset": offset,
        "limit": limit,
        "first_line_number": if selected.is_empty() { None } else { Some(offset + 1) },
        "lines_returned": selected.len(),
        "total_lines": total,
        "next_offset": if end < total { Some(end) } else { None },
    }))
}

fn read_multiple(paths: &[PathBuf], max_mb: f64, encoding: Option<&str>) -> Value {
    let max_mb = if max_mb <= 0.0 { 10.0 } else { max_mb };
    let max_bytes = (max_mb * 1024.0 * 1024.0) as u64;
    let mut results = serde_json::Map::new();
    let (mut ok, mut skipped) = (0u64, 0u64);
    for p in paths {
        let key = p.display().to_string();
        if !p.is_file() {
            results.insert(key, json!({"success": false, "error": "File not found"}));
            continue;
        }
        let size = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if size > max_bytes {
            results.insert(
                key,
                json!({"success": false, "error": format!("File too large: {} (max: {max_mb} MB)", human(size))}),
            );
            skipped += 1;
            continue;
        }
        match read_text(p, encoding) {
            Ok(text) => {
                results.insert(key, json!({"success": true, "content": text, "size": size}));
                ok += 1;
            }
            Err(e) => {
                results.insert(key, json!({"success": false, "error": e}));
            }
        }
    }
    json!({
        "total_files": paths.len(),
        "successful_reads": ok,
        "skipped_large_files": skipped,
        "max_file_size_mb": max_mb,
        "results": Value::Object(results),
    })
}

fn head_file(path: &Path, lines: usize) -> Result<Value, String> {
    require_file(path, "head_file")?;
    let count = if lines == 0 { 10 } else { lines };
    let file =
        fs::File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let reader = BufReader::new(file);
    let mut out = String::new();
    let mut returned = 0usize;
    let mut truncated = false;
    for line in reader.lines() {
        if returned >= count {
            truncated = true;
            break;
        }
        let line = line.unwrap_or_default();
        out.push_str(&line);
        out.push('\n');
        returned += 1;
    }
    Ok(json!({
        "path": path.display().to_string(),
        "content": out,
        "lines_requested": count,
        "lines_returned": returned,
        "truncated": truncated,
    }))
}

fn tail_file(path: &Path, lines: usize) -> Result<Value, String> {
    require_file(path, "tail_file")?;
    let count = if lines == 0 { 10 } else { lines };
    let bytes = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let all: Vec<&str> = text.split_inclusive('\n').collect();
    let start = all.len().saturating_sub(count);
    let selected: Vec<&str> = all[start..].to_vec();
    Ok(json!({
        "path": path.display().to_string(),
        "content": selected.concat(),
        "lines_requested": count,
        "lines_returned": selected.len(),
    }))
}

fn append_file(
    path: &Path,
    content: &str,
    create_parents: bool,
    ensure_newline: bool,
    encoding: Option<&str>,
) -> Result<Value, String> {
    let lock = lock_for(path);
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    if create_parents {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    let normalized = normalize_to_lf(content);
    let mut prefix = "";
    if ensure_newline && path.is_file() {
        let existing = read_text(path, encoding).unwrap_or_default();
        if !existing.is_empty() && !existing.ends_with('\n') {
            prefix = "\n";
        }
    }
    let payload = format!("{prefix}{normalized}");
    let bytes = encode_text(&payload, encoding)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("Failed to open {} for append: {e}", path.display()))?;
    file.write_all(&bytes)
        .map_err(|e| format!("Failed to append: {e}"))?;
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "path": path.display().to_string(),
        "appended_bytes": bytes.len(),
        "encoding": encoding.unwrap_or("utf-8"),
        "size_bytes": size,
        "human_size": human(size),
        "line_endings": "LF",
    }))
}

fn touch_file(path: &Path, create_parents: bool) -> Result<Value, String> {
    let lock = lock_for(path);
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    if create_parents {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    let existed = path.exists();
    if existed {
        let file = OpenOptions::new()
            .append(true)
            .open(path)
            .map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
        file.set_modified(SystemTime::now())
            .map_err(|e| format!("Failed to update mtime: {e}"))?;
    } else {
        fs::File::create(path).map_err(|e| format!("Failed to create {}: {e}", path.display()))?;
    }
    let meta = fs::metadata(path).map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
    Ok(json!({
        "path": path.display().to_string(),
        "created": !existed,
        "size_bytes": meta.len(),
        "modified": rfc3339(meta.modified()),
    }))
}

/// Dispatch one `file_ops`-style operation. Confirmation and read-only gates
/// are enforced by the caller (see `dispatch` in `lib.rs`).
pub fn run(op: &str, args: &FileOpArgs) -> Result<Value, String> {
    let enc = args.encoding.as_deref();
    match op {
        "read_file" | "read" => read_file(require_path(&args.path, op)?, enc),
        "write_file" | "write" => write_file(
            require_path(&args.path, op)?,
            args.content
                .as_deref()
                .ok_or_else(|| "Missing 'content' for write_file".to_string())?,
            args.create_parents,
            enc,
        ),
        "edit_file" | "edit" => edit_file(
            require_path(&args.path, op)?,
            args.old_string
                .as_deref()
                .ok_or_else(|| "Missing 'old_string' for edit_file".to_string())?,
            args.new_string
                .as_deref()
                .ok_or_else(|| "Missing 'new_string' for edit_file".to_string())?,
            args.replace_all,
            enc,
            args.regex_edit,
        ),
        "delete_file" | "delete" => delete_file(require_path(&args.path, op)?),
        "move_file" | "move" => move_file(
            require_path(&args.path, op)?,
            args.destination_path
                .as_deref()
                .ok_or_else(|| "Missing 'destination_path' for move_file".to_string())?,
            args.overwrite,
        ),
        "copy_file" | "copy" => copy_file(
            require_path(&args.path, op)?,
            args.destination_path
                .as_deref()
                .ok_or_else(|| "Missing 'destination_path' for copy_file".to_string())?,
            args.overwrite,
            args.create_parents,
        ),
        "file_exists" | "exists" => Ok(file_exists(require_path(&args.path, op)?)),
        "get_file_info" | "info" => file_info(require_path(&args.path, op)?),
        "read_file_lines" | "lines" => read_lines(
            require_path(&args.path, op)?,
            args.offset.unwrap_or(0),
            args.limit,
            enc,
        ),
        "read_multiple_files" | "read_multiple" => {
            Ok(read_multiple(&args.paths, args.max_file_size_mb, enc))
        }
        "head_file" | "head" => head_file(require_path(&args.path, op)?, args.lines),
        "tail_file" | "tail" => tail_file(require_path(&args.path, op)?, args.lines),
        "append_file" | "append" => append_file(
            require_path(&args.path, op)?,
            args.content
                .as_deref()
                .ok_or_else(|| "Missing 'content' for append_file".to_string())?,
            args.create_parents,
            args.ensure_newline,
            enc,
        ),
        "touch_file" | "touch" => touch_file(require_path(&args.path, op)?, args.create_parents),
        "undo_edit" | "undo" => Err("undo_edit is routed through fs_undo_backup in dispatch".to_string()),
        "lock_status" | "get_lock_status" => Ok(lock_status()),
        other => Err(format!(
            "Unknown file operation '{other}' (read_file, write_file, edit_file, delete_file, move_file, copy_file, file_exists, get_file_info, read_file_lines, read_multiple_files, head_file, tail_file, append_file, touch_file, undo_edit, lock_status)"
        )),
    }
}

/// True when the operation mutates the filesystem (needs confirm + write mode).
pub fn is_mutating(op: &str) -> bool {
    matches!(
        op,
        "write_file"
            | "write"
            | "edit_file"
            | "edit"
            | "delete_file"
            | "delete"
            | "move_file"
            | "move"
            | "copy_file"
            | "copy"
            | "append_file"
            | "append"
            | "touch_file"
            | "touch"
            | "undo_edit"
            | "undo"
    )
}

/// Delete the most recent `.bak` sibling of `path` and restore it (alias of
/// `fileops::fs_undo_backup` used by `undo_edit`).
pub fn undo_edit(path: &Path, confirm: bool, read_only: bool) -> Result<Value, String> {
    fileops::fs_undo_backup(path, confirm, read_only)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(op: &str, path: &Path) -> FileOpArgs {
        FileOpArgs {
            operation: op.to_string(),
            path: Some(path.to_path_buf()),
            create_parents: true,
            ensure_newline: true,
            lines: 10,
            max_file_size_mb: 10.0,
            ..Default::default()
        }
    }

    #[test]
    fn write_read_edit_undo_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("notes.txt");
        let mut w = base("write_file", &file);
        w.content = Some("alpha\r\nbeta\r\n".to_string());
        let written = run("write_file", &w).unwrap_or_else(|_| json!({}));
        assert_eq!(written["line_endings"], json!("LF"));
        assert_eq!(written["bytes_written"], json!(11));
        assert!(tmp.path().join("notes.txt").is_file());
        let raw = fs::read_to_string(&file).unwrap_or_default();
        assert!(!raw.contains('\r'), "LF guarantee on Windows");

        let mut e = base("edit_file", &file);
        e.old_string = Some("beta".to_string());
        e.new_string = Some("gamma".to_string());
        let edited = run("edit_file", &e).unwrap_or_else(|_| json!({}));
        assert_eq!(edited["occurrences_replaced"], json!(1));
        assert!(edited["backup_path"].as_str().is_some());
        assert_eq!(
            fs::read_to_string(&file).unwrap_or_default(),
            "alpha\ngamma\n"
        );

        let mut e2 = base("edit_file", &file);
        e2.old_string = Some("missing".to_string());
        e2.new_string = Some("x".to_string());
        assert!(run("edit_file", &e2).is_err(), "missing text must error");

        let undo = undo_edit(&file, true, false).unwrap_or_else(|_| json!({}));
        assert_eq!(undo["success"], json!(true));
        assert_eq!(
            fs::read_to_string(&file).unwrap_or_default(),
            "alpha\nbeta\n"
        );
    }

    #[test]
    fn lines_head_tail_append_touch_and_info() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("log.txt");
        let mut w = base("write_file", &file);
        w.content = Some("one\ntwo\nthree\nfour\nfive\n".to_string());
        assert!(run("write_file", &w).is_ok());

        let mut lines = base("read_file_lines", &file);
        lines.offset = Some(1);
        lines.limit = Some(2);
        let part = run("read_file_lines", &lines).unwrap_or_else(|_| json!({}));
        assert_eq!(part["content"], json!("two\nthree\n"));
        assert_eq!(part["first_line_number"], json!(2));
        assert_eq!(part["total_lines"], json!(5));

        let mut h = base("head_file", &file);
        h.lines = 2;
        let head = run("head_file", &h).unwrap_or_else(|_| json!({}));
        assert_eq!(head["content"], json!("one\ntwo\n"));
        let mut t = base("tail_file", &file);
        t.lines = 2;
        let tail = run("tail_file", &t).unwrap_or_else(|_| json!({}));
        assert_eq!(tail["content"], json!("four\nfive\n"));

        let mut a = base("append_file", &file);
        a.content = Some("six".to_string());
        let app = run("append_file", &a).unwrap_or_else(|_| json!({}));
        assert_eq!(app["appended_bytes"], json!(3));
        assert_eq!(
            fs::read_to_string(&file).unwrap_or_default(),
            "one\ntwo\nthree\nfour\nfive\nsix"
        );

        let touched = run("touch_file", &base("touch_file", &file)).unwrap_or_else(|_| json!({}));
        assert_eq!(touched["created"], json!(false));
        let new_file = tmp.path().join("fresh.txt");
        let created =
            run("touch_file", &base("touch_file", &new_file)).unwrap_or_else(|_| json!({}));
        assert_eq!(created["created"], json!(true));

        let info =
            run("get_file_info", &base("get_file_info", &file)).unwrap_or_else(|_| json!({}));
        assert_eq!(info["is_file"], json!(true));
        let ex = run("file_exists", &base("file_exists", &file)).unwrap_or_else(|_| json!({}));
        assert_eq!(ex["exists"], json!(true));
    }

    #[test]
    fn copy_move_read_multiple_and_delete() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let a = tmp.path().join("a.txt");
        let mut w = base("write_file", &a);
        w.content = Some("hello".to_string());
        assert!(run("write_file", &w).is_ok());

        let b = tmp.path().join("b.txt");
        let mut c = base("copy_file", &a);
        c.destination_path = Some(b.clone());
        let copied = run("copy_file", &c).unwrap_or_else(|_| json!({}));
        assert_eq!(copied["bytes_copied"], json!(5));
        assert!(run("copy_file", &c).is_err(), "exists without overwrite");

        let multi = FileOpArgs {
            operation: "read_multiple_files".to_string(),
            paths: vec![a.clone(), b.clone(), tmp.path().join("missing.txt")],
            max_file_size_mb: 10.0,
            ..Default::default()
        };
        let rm = run("read_multiple_files", &multi).unwrap_or_else(|_| json!({}));
        assert_eq!(rm["successful_reads"], json!(2));

        let moved = tmp.path().join("moved.txt");
        let mut m = base("move_file", &a);
        m.destination_path = Some(moved.clone());
        let mv = run("move_file", &m).unwrap_or_else(|_| json!({}));
        assert_eq!(mv["moved"], json!(true));
        assert!(moved.is_file() && !a.exists());

        let del = run("delete_file", &base("delete_file", &b)).unwrap_or_else(|_| json!({}));
        assert_eq!(del["file_name"], json!("b.txt"));
        assert!(!b.exists());
    }

    #[test]
    fn lock_status_lists_held_paths_and_prunes_idle() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("locked.txt");
        assert!(fs::write(&file, "x").is_ok());
        let held = lock_for(&file);
        let live = lock_status();
        let key = file.display().to_string().to_lowercase();
        let paths = live["paths"].as_array().cloned().unwrap_or_default();
        assert!(
            paths.iter().any(|p| p.as_str() == Some(key.as_str())),
            "held path should appear in lock_status"
        );
        drop(held);
        let idle = run(
            "lock_status",
            &FileOpArgs {
                operation: "lock_status".to_string(),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| json!({}));
        let after = idle["paths"].as_array().cloned().unwrap_or_default();
        assert!(
            !after.iter().any(|p| p.as_str() == Some(key.as_str())),
            "idle lock entries should be pruned"
        );
    }
}
