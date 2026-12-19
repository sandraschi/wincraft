//! FAR-Manager-derived operations: multi-rename with dry-run preview, hex
//! dump, file split/combine, and directory-tree comparison (size / mtime / hash).

use crate::dirapi::{glob_match, walk_files};
use crate::hash::sha256_file;
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Sidecar written after a successful multi-rename so `undo` can reverse it.
pub const RENAME_UNDO_FILE: &str = ".wincraft-rename-undo.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenamePair {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenameArgs {
    pub path: Option<PathBuf>,
    pub renames: Vec<RenamePair>,
    pub find: Option<String>,
    pub replace: Option<String>,
    pub filter: Option<String>,
    pub recursive: bool,
    pub case_sensitive: bool,
    /// Treat `find` as a regular expression (replacement supports `$1` etc.).
    #[serde(default)]
    pub regex: bool,
    /// Starting number for `{n}` counter tokens in `replace` (0/absent = 1).
    #[serde(default)]
    pub counter_start: u64,
    /// Also rename directories (deepest first so nested paths stay valid).
    #[serde(default)]
    pub include_dirs: bool,
    /// Case transform after find/replace: `lower`, `upper`, or `title`.
    #[serde(default)]
    pub case: Option<String>,
    /// Prefix inserted at the start of the name (tokens allowed).
    #[serde(default)]
    pub prefix: Option<String>,
    /// Suffix inserted before the extension (tokens allowed).
    #[serde(default)]
    pub suffix: Option<String>,
    /// Reverse the last successful rename recorded in the undo sidecar.
    #[serde(default)]
    pub undo: bool,
    pub dry_run: bool,
    pub confirm: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SplitArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    pub destination_path: Option<PathBuf>,
    pub part_size_bytes: u64,
    pub overwrite: bool,
    pub confirm: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HexArgs {
    pub path: Option<PathBuf>,
    pub offset: u64,
    pub length: usize,
    /// Optional byte text to find (from `offset` onwards); the dump then starts at the match.
    #[serde(default)]
    pub find: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareTreesArgs {
    pub path: Option<PathBuf>,
    pub path2: Option<PathBuf>,
    pub mode: String,
    pub recursive: bool,
    pub max_results: usize,
    /// Glob on file/dir names or relative paths (e.g. `*.txt`).
    #[serde(default)]
    pub include: Option<String>,
    /// Glob to skip (name or relative path).
    #[serde(default)]
    pub exclude: Option<String>,
    /// Seconds of mtime slack treated as equal (mtime mode and newer/older).
    #[serde(default)]
    pub slack_secs: u64,
}

impl Default for CompareTreesArgs {
    fn default() -> Self {
        Self {
            path: None,
            path2: None,
            mode: "size".to_string(),
            recursive: true,
            max_results: 500,
            include: None,
            exclude: None,
            slack_secs: 0,
        }
    }
}

/// One collected tree node (file or directory).
#[derive(Debug, Clone)]
pub(crate) struct TreeEntry {
    pub meta: fs::Metadata,
    pub is_dir: bool,
}

fn require_path<'a>(p: &'a Option<PathBuf>, what: &str) -> Result<&'a Path, String> {
    p.as_deref().ok_or_else(|| format!("Missing '{what}'"))
}

/// Replace every occurrence; case-insensitive mode folds only the comparison.
fn replace_rule(name: &str, find: &str, replace: &str, case_sensitive: bool) -> String {
    if find.is_empty() {
        return name.to_string();
    }
    if case_sensitive {
        return name.replace(find, replace);
    }
    let lower_name = name.to_lowercase();
    let lower_find = find.to_lowercase();
    let mut out = String::new();
    let mut cursor = 0usize;
    while let Some(pos) = lower_name[cursor..].find(&lower_find) {
        let start = cursor + pos;
        out.push_str(&name[cursor..start]);
        out.push_str(replace);
        cursor = start + lower_find.len();
    }
    out.push_str(&name[cursor..]);
    out
}

/// Expand FAR-style counter tokens in a rename replacement: `{n}` or `{n:03}`
/// (zero-padded to the given width).
pub fn expand_counter(template: &str, n: u64) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(pos) = rest.find("{n") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 2..];
        if let Some(end) = after.find('}') {
            let spec = &after[..end];
            let width = spec
                .strip_prefix(':')
                .and_then(|w| w.parse::<usize>().ok())
                .unwrap_or(0);
            out.push_str(&format!("{:0width$}", n, width = width));
            rest = &after[end + 1..];
        } else {
            out.push_str("{n");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Expand `{n}` / `{n:03}`, `{date}`, `{time}` and `{parent}` in a template.
pub fn expand_tokens(template: &str, n: u64, parent: &str, date: &str, time: &str) -> String {
    let with_n = expand_counter(template, n);
    with_n
        .replace("{date}", date)
        .replace("{time}", time)
        .replace("{parent}", parent)
}

fn apply_case(name: &str, case: &str) -> String {
    match case {
        "lower" => name.to_lowercase(),
        "upper" => name.to_uppercase(),
        "title" => {
            let (stem, ext) = split_stem_ext(name);
            let titled = stem
                .split([' ', '_', '-'])
                .map(|w| {
                    let mut cs = w.chars();
                    match cs.next() {
                        Some(f) => {
                            let mut s = f.to_uppercase().collect::<String>();
                            s.push_str(&cs.as_str().to_lowercase());
                            s
                        }
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            // Restore original separators by walking the stem; fall back to titled stem.
            let restored = restore_separators(stem, &titled);
            match ext {
                Some(e) => format!("{restored}.{e}"),
                None => restored,
            }
        }
        _ => name.to_string(),
    }
}

fn split_stem_ext(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], Some(&name[i + 1..])),
        _ => (name, None),
    }
}

fn restore_separators(original_stem: &str, titled_words: &str) -> String {
    let words: Vec<&str> = titled_words.split(' ').collect();
    let mut out = String::new();
    let mut wi = 0usize;
    let mut cur = String::new();
    for ch in original_stem.chars() {
        if ch == ' ' || ch == '_' || ch == '-' {
            if wi < words.len() {
                out.push_str(words[wi]);
                wi += 1;
            } else {
                out.push_str(&cur);
            }
            cur.clear();
            out.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if wi < words.len() {
        out.push_str(words[wi]);
    } else if !cur.is_empty() {
        out.push_str(&cur);
    }
    out
}

fn insert_prefix_suffix(name: &str, prefix: &str, suffix: &str) -> String {
    let with_prefix = if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}{name}")
    };
    if suffix.is_empty() {
        return with_prefix;
    }
    let (stem, ext) = split_stem_ext(&with_prefix);
    match ext {
        Some(e) => format!("{stem}{suffix}.{e}"),
        None => format!("{with_prefix}{suffix}"),
    }
}

fn rule_is_active(args: &RenameArgs) -> bool {
    args.find.as_deref().is_some_and(|s| !s.is_empty())
        || args.prefix.as_deref().is_some_and(|s| !s.is_empty())
        || args.suffix.as_deref().is_some_and(|s| !s.is_empty())
        || args
            .case
            .as_deref()
            .is_some_and(|s| !s.is_empty() && s != "none")
}

/// Apply find/replace, case, prefix and suffix (with tokens) to one name.
fn apply_rule(
    name: &str,
    parent: &str,
    args: &RenameArgs,
    ordinal: u64,
    date: &str,
    time: &str,
) -> Result<String, String> {
    let find = args.find.as_deref().unwrap_or("");
    let template = args.replace.as_deref().unwrap_or("");
    let start = if args.counter_start == 0 {
        1
    } else {
        args.counter_start
    };
    let n = start + ordinal;
    let replace = expand_tokens(template, n, parent, date, time);
    let mut next = if find.is_empty() {
        name.to_string()
    } else if args.regex {
        let pattern = if args.case_sensitive {
            find.to_string()
        } else {
            format!("(?i){find}")
        };
        let re = regex::Regex::new(&pattern).map_err(|e| format!("Invalid regex '{find}': {e}"))?;
        if !re.is_match(name) {
            name.to_string()
        } else {
            re.replace_all(name, replace.as_str()).to_string()
        }
    } else {
        replace_rule(name, find, &replace, args.case_sensitive)
    };
    if let Some(case) = args.case.as_deref() {
        if !case.is_empty() && case != "none" {
            next = apply_case(&next, case);
        }
    }
    let prefix = args
        .prefix
        .as_deref()
        .map(|p| expand_tokens(p, n, parent, date, time))
        .unwrap_or_default();
    let suffix = args
        .suffix
        .as_deref()
        .map(|s| expand_tokens(s, n, parent, date, time))
        .unwrap_or_default();
    Ok(insert_prefix_suffix(&next, &prefix, &suffix))
}

fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.eq_ignore_ascii_case(".")
        && !name.eq_ignore_ascii_case("..")
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

fn walk_dirs(root: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.')
                || matches!(
                    name.to_ascii_lowercase().as_str(),
                    "target" | "node_modules" | ".venv" | "__pycache__" | "dist"
                )
            {
                continue;
            }
            let ft = entry.file_type().ok();
            let is_symlink_dir = ft.as_ref().is_some_and(|t| t.is_symlink()) && path.is_dir();
            if path.is_dir() && !is_symlink_dir {
                if path != root {
                    out.push(path.clone());
                }
                if recursive {
                    children.push(path);
                }
            }
        }
        children.sort_by(|a, b| b.cmp(a));
        stack.extend(children);
    }
    out.sort();
    out
}

fn collect_rename_sources(base: &Path, args: &RenameArgs) -> Result<Vec<PathBuf>, String> {
    let mut sources = if args.recursive {
        walk_files(base, true, false, true)
    } else {
        let mut v: Vec<PathBuf> = fs::read_dir(base)
            .map_err(|e| format!("Failed to read {}: {e}", base.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && !p.is_symlink())
            .collect();
        v.sort();
        v
    };
    sources.retain(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_none_or(|n| n != RENAME_UNDO_FILE)
    });
    if args.include_dirs {
        sources.extend(walk_dirs(base, args.recursive));
        sources.sort();
    }
    Ok(sources)
}

fn load_undo_pairs(base: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let log = base.join(RENAME_UNDO_FILE);
    let text = fs::read_to_string(&log)
        .map_err(|e| format!("No rename undo log at {}: {e}", log.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("Invalid undo log: {e}"))?;
    let arr = v
        .get("pairs")
        .and_then(|p| p.as_array())
        .ok_or_else(|| "Undo log has no pairs".to_string())?;
    let mut pairs = Vec::new();
    for item in arr {
        let from = item
            .get("to")
            .and_then(|x| x.as_str())
            .ok_or_else(|| "Undo pair missing 'to'".to_string())?;
        let to = item
            .get("from")
            .and_then(|x| x.as_str())
            .ok_or_else(|| "Undo pair missing 'from'".to_string())?;
        pairs.push((PathBuf::from(from), PathBuf::from(to)));
    }
    Ok(pairs)
}

fn write_undo_log(base: &Path, pairs: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let payload = json!({
        "pairs": pairs.iter().map(|(f, t)| json!({
            "from": f.display().to_string(),
            "to": t.display().to_string(),
        })).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    fs::write(base.join(RENAME_UNDO_FILE), text)
        .map_err(|e| format!("Failed to write rename undo log: {e}"))
}

fn depth_of(path: &Path) -> usize {
    path.components().count()
}

/// Plan and optionally apply a multi-rename.
pub fn multi_rename(args: &RenameArgs) -> Result<Value, String> {
    let now = Local::now();
    let date = now.format("%Y%m%d").to_string();
    let time = now.format("%H%M%S").to_string();

    let (base, mut pairs): (PathBuf, Vec<(PathBuf, PathBuf)>) = if args.undo {
        let base = require_path(&args.path, "path")?.to_path_buf();
        (base.clone(), load_undo_pairs(&base)?)
    } else if !args.renames.is_empty() {
        let base = args.path.clone().unwrap_or_else(|| PathBuf::from("."));
        (base.clone(), Vec::new())
    } else {
        let base = require_path(&args.path, "path")?.to_path_buf();
        if !base.is_dir() {
            return Err(format!("Not a directory: {}", base.display()));
        }
        if !rule_is_active(args) {
            return Err(
                "Missing 'find' (or pass prefix, suffix, case, explicit renames, or undo)"
                    .to_string(),
            );
        }
        (base.clone(), Vec::new())
    };

    if !args.undo && !args.renames.is_empty() {
        for r in &args.renames {
            let from = if Path::new(&r.from).is_absolute() {
                PathBuf::from(&r.from)
            } else {
                base.join(&r.from)
            };
            let to = if Path::new(&r.to).is_absolute() {
                PathBuf::from(&r.to)
            } else {
                from.parent().unwrap_or(&base).join(&r.to)
            };
            if !from.exists() {
                return Err(format!("Source does not exist: {}", from.display()));
            }
            if let Some(name) = to.file_name().and_then(|n| n.to_str()) {
                if !valid_file_name(name) {
                    return Err(format!("Invalid target name: {name}"));
                }
            } else {
                return Err(format!("Invalid target path: {}", to.display()));
            }
            pairs.push((from, to));
        }
    } else if !args.undo {
        let sources = collect_rename_sources(&base, args)?;
        let mut ordinal = 0u64;
        for src in &sources {
            let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(flt) = args.filter.as_deref() {
                if !glob_match(flt, name) {
                    continue;
                }
            }
            let parent_name = src
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("");
            let new_name = apply_rule(name, parent_name, args, ordinal, &date, &time)?;
            ordinal += 1;
            if new_name == name {
                continue;
            }
            if !valid_file_name(&new_name) {
                return Err(format!(
                    "Rule produces an invalid file name '{new_name}' from '{name}'"
                ));
            }
            let parent = src.parent().unwrap_or(&base).to_path_buf();
            pairs.push((src.clone(), parent.join(new_name)));
        }
    }

    if pairs.is_empty() {
        return Ok(json!({
            "dry_run": args.dry_run,
            "undo": args.undo,
            "count": 0,
            "changed": 0,
            "conflicts": 0,
            "message": "No files match the rename rule",
            "plan": [],
        }));
    }

    // Deepest first so a parent folder rename does not break child paths.
    pairs.sort_by(|a, b| depth_of(&b.0).cmp(&depth_of(&a.0)).then(a.0.cmp(&b.0)));

    let source_set: BTreeSet<PathBuf> = pairs.iter().map(|(f, _)| f.clone()).collect();
    let mut target_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut plan: Vec<Value> = Vec::new();
    let mut conflict_count = 0usize;
    for (from, to) in &pairs {
        let mut conflict = false;
        let mut reason = None;
        if from == to {
            reason = Some("unchanged");
        } else if to.exists() && !source_set.contains(to) {
            conflict = true;
            reason = Some("destination exists");
        }
        let key = to.display().to_string().to_lowercase();
        let seen = target_seen.entry(key).or_insert(0);
        *seen += 1;
        if *seen > 1 {
            conflict = true;
            reason = Some("duplicate destination");
        }
        if conflict {
            conflict_count += 1;
        }
        plan.push(json!({
            "from": from.display().to_string(),
            "to": to.display().to_string(),
            "changed": from != to,
            "conflict": conflict,
            "reason": reason,
        }));
    }

    if args.dry_run {
        return Ok(json!({
            "dry_run": true,
            "undo": args.undo,
            "count": pairs.len(),
            "changed": pairs.iter().filter(|(f, t)| f != t).count(),
            "conflicts": conflict_count,
            "conflict_free": conflict_count == 0,
            "plan": plan,
        }));
    }
    if conflict_count > 0 {
        return Err(format!(
            "Refusing to rename: {conflict_count} conflict(s); run with dry_run=true to inspect the plan"
        ));
    }

    // Two-phase rename through unique temp names so swaps (a->b, b->a) work.
    let mut temps: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (idx, (from, to)) in pairs.iter().enumerate() {
        if from == to {
            continue;
        }
        let tmp = from
            .parent()
            .unwrap_or(&base)
            .join(format!(".wincraft_rename_{}-{idx}.tmp", std::process::id()));
        fs::rename(from, &tmp)
            .map_err(|e| format!("Failed to stage rename of {}: {e}", from.display()))?;
        temps.push((tmp, to.clone()));
    }
    let mut renamed = 0usize;
    for (tmp, to) in &temps {
        fs::rename(tmp, to)
            .map_err(|e| format!("Failed to complete rename to {}: {e}", to.display()))?;
        renamed += 1;
    }
    if args.undo {
        let _ = fs::remove_file(base.join(RENAME_UNDO_FILE));
    } else {
        write_undo_log(&base, &pairs)?;
    }
    Ok(json!({
        "dry_run": false,
        "undo": args.undo,
        "count": pairs.len(),
        "renamed": renamed,
        "undo_log": base.join(RENAME_UNDO_FILE).display().to_string(),
        "plan": plan,
    }))
}

/// Largest dump window per call (bytes).
pub const HEX_MAX_LENGTH: usize = 65_536;

/// Find the first occurrence of `needle` at or after `start`, streaming in
/// 64 KiB chunks with overlap so large files are never loaded whole.
fn find_bytes_in_file(path: &Path, needle: &[u8], start: u64) -> Result<Option<u64>, String> {
    if needle.is_empty() {
        return Ok(None);
    }
    let mut file =
        File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if start >= file_size {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(start))
        .map_err(|e| format!("Seek failed: {e}"))?;
    const CHUNK: usize = 65_536;
    let overlap = needle.len().saturating_sub(1);
    let mut carry: Vec<u8> = Vec::new();
    let mut base = start;
    loop {
        let mut buf = vec![0u8; CHUNK];
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Read failed: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);
        let mut window = Vec::with_capacity(carry.len() + buf.len());
        let carry_len = carry.len();
        window.extend_from_slice(&carry);
        window.extend_from_slice(&buf);
        if let Some(pos) = window.windows(needle.len()).position(|w| w == needle) {
            return Ok(Some(base - carry_len as u64 + pos as u64));
        }
        let keep = window.len().min(overlap);
        carry = window[window.len() - keep..].to_vec();
        base += n as u64;
    }
}

/// Hex + ASCII dump of up to [`HEX_MAX_LENGTH`] bytes starting at `offset`.
/// With `find`, searches from `offset` for the byte text and dumps from the
/// match (`match_offset` is null when nothing matched; the dump then stays at
/// `offset`).
pub fn hex_dump(
    path: &Path,
    offset: u64,
    length: usize,
    find: Option<&str>,
) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let len = if length == 0 {
        256
    } else {
        length.min(HEX_MAX_LENGTH)
    };
    let mut match_offset: Option<u64> = None;
    if let Some(text) = find.filter(|s| !s.is_empty()) {
        match_offset = find_bytes_in_file(path, text.as_bytes(), offset)?;
    }
    let effective_offset = match_offset.unwrap_or(offset);
    let mut file =
        File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    file.seek(SeekFrom::Start(effective_offset))
        .map_err(|e| format!("Seek failed: {e}"))?;
    let mut buf = vec![0u8; len];
    let n = file
        .read(&mut buf)
        .map_err(|e| format!("Read failed: {e}"))?;
    buf.truncate(n);
    let mut rows: Vec<Value> = Vec::new();
    let mut text = String::new();
    for (row_idx, chunk) in buf.chunks(16).enumerate() {
        let row_offset = effective_offset + (row_idx * 16) as u64;
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let ascii: String = chunk
            .iter()
            .map(|&b| {
                if (0x20..=0x7e).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        let hex_str = hex.join(" ");
        text.push_str(&format!("{row_offset:08x}  {hex_str:<47}  {ascii}\n"));
        rows.push(json!({"offset": row_offset, "hex": hex_str, "ascii": ascii}));
    }
    let has_more = effective_offset.saturating_add(n as u64) < file_size;
    Ok(json!({
        "path": path.display().to_string(),
        "offset": effective_offset,
        "bytes_read": n,
        "file_size": file_size,
        "has_more": has_more,
        "next_offset": if has_more { Some(effective_offset + n as u64) } else { None },
        "match_offset": match_offset,
        "search": find,
        "max_length": HEX_MAX_LENGTH,
        "hex": text,
        "rows": rows,
    }))
}

fn part_path(prefix: &Path, index: usize, width: usize) -> PathBuf {
    let name = prefix
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let parent = prefix.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{name}.part{index:0width$}"))
}

fn split_file(
    path: &Path,
    prefix: &Path,
    part_size: u64,
    overwrite: bool,
) -> Result<Value, String> {
    if !path.is_file() {
        return Err(format!("Not a file: {}", path.display()));
    }
    let size = if part_size == 0 {
        10 * 1024 * 1024
    } else {
        part_size
    };
    let total = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if total <= size {
        return Err(format!(
            "File is {total} bytes, not larger than part size {size}; nothing to split"
        ));
    }
    let count = total.div_ceil(size);
    let width = count.to_string().len().max(3);
    // Pre-flight: check for existing parts.
    for i in 1..=count {
        let p = part_path(prefix, i as usize, width);
        if p.exists() && !overwrite {
            return Err(format!(
                "Part already exists: {} (pass overwrite=true)",
                p.display()
            ));
        }
    }
    let mut input =
        File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut parts: Vec<Value> = Vec::new();
    let mut remaining = total;
    for i in 1..=(count as usize) {
        let want = remaining.min(size) as usize;
        let mut buf = vec![0u8; want];
        input
            .read_exact(&mut buf)
            .map_err(|e| format!("Failed to read chunk {i}: {e}"))?;
        let p = part_path(prefix, i, width);
        let mut out =
            File::create(&p).map_err(|e| format!("Failed to create {}: {e}", p.display()))?;
        out.write_all(&buf)
            .map_err(|e| format!("Failed to write {}: {e}", p.display()))?;
        remaining -= want as u64;
        let (sha, _) = crate::hash::sha256_file(&p).map_err(|e| format!("hash failed: {e}"))?;
        let pname = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        parts.push(json!({
            "path": p.display().to_string(),
            "name": pname,
            "bytes": buf.len(),
            "sha256": sha,
        }));
    }
    // Checksum manifest for combine verification.
    let manifest_path = PathBuf::from(format!("{}.sha256", prefix.display()));
    let (source_sha, _) =
        crate::hash::sha256_file(path).map_err(|e| format!("hash failed: {e}"))?;
    let manifest = json!({
        "source_sha256": source_sha,
        "total_bytes": total,
        "parts": parts.iter().map(|p| json!({"name": p["name"], "sha256": p["sha256"]})).collect::<Vec<_>>(),
    });
    let _ = fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    );
    Ok(json!({
        "source": path.display().to_string(),
        "prefix": prefix.display().to_string(),
        "part_size_bytes": size,
        "part_count": parts.len(),
        "total_bytes": total,
        "manifest": manifest_path.display().to_string(),
        "parts": parts,
    }))
}

fn find_parts(prefix: &Path) -> Result<Vec<PathBuf>, String> {
    let parent = prefix
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = prefix
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = format!("{name}.part");
    let mut parts: Vec<PathBuf> = fs::read_dir(parent)
        .map_err(|e| format!("Failed to read {}: {e}", parent.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let fname = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            fname
                .strip_prefix(&stem)
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        })
        .collect();
    parts.sort();
    Ok(parts)
}

fn combine_parts(prefix: &Path, dest: &Path, overwrite: bool) -> Result<Value, String> {
    let parts = find_parts(prefix)?;
    if parts.is_empty() {
        return Err(format!(
            "No parts found for {} (expected {}.partNNN files)",
            prefix.display(),
            prefix.display()
        ));
    }
    if dest.exists() && !overwrite {
        return Err(format!(
            "Destination exists: {} (pass overwrite=true)",
            dest.display()
        ));
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let tmp = dest.with_extension(format!(
        "{}.wincraft_join.tmp",
        dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    // Optional checksum manifest written by `split`.
    let manifest_path = PathBuf::from(format!("{}.sha256", prefix.display()));
    let manifest: Option<Value> = fs::read(&manifest_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let mut expected: BTreeMap<String, String> = BTreeMap::new();
    if let Some(m) = &manifest {
        if let Some(arr) = m.get("parts").and_then(|v| v.as_array()) {
            for item in arr {
                if let (Some(name), Some(sha)) = (
                    item.get("name").and_then(|v| v.as_str()),
                    item.get("sha256").and_then(|v| v.as_str()),
                ) {
                    expected.insert(name.to_string(), sha.to_string());
                }
            }
        }
    }
    let mut verified = 0usize;
    let mut out = File::create(&tmp).map_err(|e| format!("Failed to create temp file: {e}"))?;
    let mut total = 0u64;
    for p in &parts {
        if let Some(sha) = expected.get(
            &p.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        ) {
            let (actual, _) =
                crate::hash::sha256_file(p).map_err(|e| format!("hash failed: {e}"))?;
            if &actual != sha {
                let _ = fs::remove_file(&tmp);
                return Err(format!(
                    "Checksum mismatch for part {} (manifest says {sha}, file is {actual})",
                    p.display()
                ));
            }
            verified += 1;
        }
        let mut f = File::open(p).map_err(|e| format!("Failed to open {}: {e}", p.display()))?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)
            .map_err(|e| format!("Failed to read {}: {e}", p.display()))?;
        out.write_all(&buf)
            .map_err(|e| format!("Failed to write joined data: {e}"))?;
        total += buf.len() as u64;
    }
    drop(out);
    if dest.exists() && overwrite {
        fs::remove_file(dest).map_err(|e| format!("Failed to replace {}: {e}", dest.display()))?;
    }
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed to finalize {}: {e}", dest.display())
    })?;
    Ok(json!({
        "destination": dest.display().to_string(),
        "parts_used": parts.len(),
        "manifest_checked": manifest.is_some(),
        "parts_verified": verified,
        "files": parts.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "total_bytes": total,
    }))
}

pub fn split_op(args: &SplitArgs) -> Result<Value, String> {
    let path = require_path(&args.path, "path")?;
    match args.operation.as_str() {
        "split" | "split_file" => {
            let prefix = args.destination_path.as_deref().unwrap_or(path);
            split_file(path, prefix, args.part_size_bytes, args.overwrite)
        }
        "combine" | "combine_files" | "join" => {
            let dest = args.destination_path.as_deref().unwrap_or(path);
            if dest == path {
                // Rebuilding in place: allow overwrite by default when dest == prefix.
                return combine_parts(path, dest, true);
            }
            combine_parts(path, dest, args.overwrite)
        }
        other => Err(format!(
            "Unknown split operation '{other}' (split, combine)"
        )),
    }
}

pub(crate) fn mtime_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn mtime_delta(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

pub(crate) fn newer_side(left_mtime: u64, right_mtime: u64, slack: u64) -> &'static str {
    if mtime_delta(left_mtime, right_mtime) <= slack {
        "same_time"
    } else if left_mtime > right_mtime {
        "newer_left"
    } else {
        "newer_right"
    }
}

fn rel_matches(rel: &str, name: &str, pattern: &str) -> bool {
    glob_match(pattern, name)
        || glob_match(pattern, rel)
        || glob_match(pattern, &rel.replace('\\', "/"))
}

fn keep_rel(rel: &str, include: Option<&str>, exclude: Option<&str>) -> bool {
    let name = Path::new(rel)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(rel);
    if name == RENAME_UNDO_FILE {
        return false;
    }
    if let Some(ex) = exclude {
        if !ex.is_empty() && rel_matches(rel, name, ex) {
            return false;
        }
    }
    if let Some(inc) = include {
        if !inc.is_empty() && !rel_matches(rel, name, inc) {
            return false;
        }
    }
    true
}

/// Collect files and directories under `root` (no symlink-dir follow).
pub(crate) fn collect_tree_filtered(
    root: &Path,
    recursive: bool,
    include: Option<&str>,
    exclude: Option<&str>,
) -> BTreeMap<String, TreeEntry> {
    let mut map = BTreeMap::new();
    for f in walk_files(root, recursive, false, true) {
        let Ok(meta) = fs::metadata(&f) else {
            continue;
        };
        if let Ok(rel) = f.strip_prefix(root) {
            let key = rel.display().to_string();
            if keep_rel(&key, include, exclude) {
                map.insert(
                    key,
                    TreeEntry {
                        meta,
                        is_dir: false,
                    },
                );
            }
        }
    }
    for d in walk_dirs(root, recursive) {
        let Ok(meta) = fs::metadata(&d) else {
            continue;
        };
        if let Ok(rel) = d.strip_prefix(root) {
            let key = rel.display().to_string();
            if keep_rel(&key, include, exclude) {
                map.insert(key, TreeEntry { meta, is_dir: true });
            }
        }
    }
    map
}

pub(crate) fn normalize_compare_mode(mode: &str) -> Result<&'static str, String> {
    match mode {
        "" | "size" => Ok("size"),
        "mtime" | "time" => Ok("mtime"),
        "hash" | "sha256" => Ok("hash"),
        other => Err(format!(
            "Unknown compare mode '{other}' (size, mtime, hash)"
        )),
    }
}

pub(crate) fn entries_differ(
    mode: &str,
    left_root: &Path,
    right_root: &Path,
    rel: &str,
    left: &TreeEntry,
    right: &TreeEntry,
    slack: u64,
) -> bool {
    if left.is_dir != right.is_dir {
        return true;
    }
    if left.is_dir {
        return false;
    }
    match mode {
        "size" => left.meta.len() != right.meta.len(),
        "mtime" => mtime_delta(mtime_secs(&left.meta), mtime_secs(&right.meta)) > slack,
        _ => {
            let lh = sha256_file(&left_root.join(rel)).ok().map(|(h, _)| h);
            let rh = sha256_file(&right_root.join(rel)).ok().map(|(h, _)| h);
            lh != rh
        }
    }
}

/// Compare two directory trees by file size, mtime or SHA-256 content hash.
pub fn compare_trees(args: &CompareTreesArgs) -> Result<Value, String> {
    let left = require_path(&args.path, "path")?;
    let right = require_path(&args.path2, "path2")?;
    if !left.is_dir() {
        return Err(format!("Not a directory: {}", left.display()));
    }
    if !right.is_dir() {
        return Err(format!("Not a directory: {}", right.display()));
    }
    let mode = normalize_compare_mode(&args.mode)?;
    let cap = if args.max_results == 0 {
        500
    } else {
        args.max_results
    };
    let include = args.include.as_deref();
    let exclude = args.exclude.as_deref();
    let lmap = collect_tree_filtered(left, args.recursive, include, exclude);
    let rmap = collect_tree_filtered(right, args.recursive, include, exclude);
    let mut only_left: Vec<String> = Vec::new();
    let mut only_right: Vec<String> = Vec::new();
    let mut different: Vec<Value> = Vec::new();
    let mut same = 0usize;
    let mut total_diff = 0usize;
    let mut newer_left = 0usize;
    let mut newer_right = 0usize;
    for (rel, lentry) in &lmap {
        match rmap.get(rel) {
            None => only_left.push(rel.clone()),
            Some(rentry) => {
                let differs =
                    entries_differ(mode, left, right, rel, lentry, rentry, args.slack_secs);
                let lm = mtime_secs(&lentry.meta);
                let rm = mtime_secs(&rentry.meta);
                let side = newer_side(lm, rm, args.slack_secs);
                if differs {
                    total_diff += 1;
                    if side == "newer_left" {
                        newer_left += 1;
                    } else if side == "newer_right" {
                        newer_right += 1;
                    }
                    if different.len() < cap {
                        different.push(json!({
                            "path": rel,
                            "is_dir": lentry.is_dir,
                            "left_size": lentry.meta.len(),
                            "right_size": rentry.meta.len(),
                            "left_mtime": lm,
                            "right_mtime": rm,
                            "newer": side,
                        }));
                    }
                } else {
                    same += 1;
                }
            }
        }
    }
    for rel in rmap.keys() {
        if !lmap.contains_key(rel) {
            only_right.push(rel.clone());
        }
    }
    let only_left_count = only_left.len();
    let only_right_count = only_right.len();
    let truncate_list = |mut v: Vec<String>| -> (Vec<String>, bool) {
        let cut = v.len() > cap;
        v.truncate(cap);
        (v, cut)
    };
    let (ol, ol_cut) = truncate_list(only_left);
    let (or, or_cut) = truncate_list(only_right);
    Ok(json!({
        "left": left.display().to_string(),
        "right": right.display().to_string(),
        "mode": mode,
        "recursive": args.recursive,
        "slack_secs": args.slack_secs,
        "include": args.include,
        "exclude": args.exclude,
        "files_left": lmap.len(),
        "files_right": rmap.len(),
        "identical": same,
        "different_count": total_diff,
        "newer_left_count": newer_left,
        "newer_right_count": newer_right,
        "only_in_left_count": only_left_count,
        "only_in_right_count": only_right_count,
        "orphan_left": only_left_count,
        "orphan_right": only_right_count,
        "truncated": ol_cut || or_cut || total_diff > different.len(),
        "only_in_left": ol,
        "only_in_right": or,
        "different": different,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_rule_is_case_insensitive_when_asked() {
        assert_eq!(
            replace_rule("My File.TXT", "file", "doc", false),
            "My doc.TXT"
        );
        assert_eq!(
            replace_rule("My File.TXT", "File", "Doc", true),
            "My Doc.TXT"
        );
        assert_eq!(replace_rule("a-a-a", "a", "b", true), "b-b-b");
    }

    #[test]
    fn multi_rename_dry_run_then_apply() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        for n in ["a.txt", "b.txt", "note.md"] {
            assert!(fs::write(tmp.path().join(n), b"x").is_ok());
        }
        let mut args = RenameArgs {
            path: Some(tmp.path().to_path_buf()),
            find: Some(".txt".to_string()),
            replace: Some(".log".to_string()),
            filter: Some("*.txt".to_string()),
            dry_run: true,
            ..Default::default()
        };
        let preview = multi_rename(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(preview["count"], json!(2));
        assert_eq!(preview["conflicts"], json!(0));
        assert!(
            tmp.path().join("a.txt").is_file(),
            "dry run changes nothing"
        );

        args.dry_run = false;
        let applied = multi_rename(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(applied["renamed"], json!(2));
        assert!(tmp.path().join("a.log").is_file());
        assert!(!tmp.path().join("a.txt").exists());

        // Explicit swap works through the two-phase staging.
        let swap = RenameArgs {
            renames: vec![
                RenamePair {
                    from: "a.log".into(),
                    to: "b.log".into(),
                },
                RenamePair {
                    from: "b.log".into(),
                    to: "a.log".into(),
                },
            ],
            path: Some(tmp.path().to_path_buf()),
            dry_run: false,
            ..Default::default()
        };
        assert!(fs::write(tmp.path().join("a.log"), b"A").is_ok());
        assert!(fs::write(tmp.path().join("b.log"), b"B").is_ok());
        let swapped = multi_rename(&swap).unwrap_or_else(|_| json!({}));
        assert_eq!(swapped["renamed"], json!(2));
        assert_eq!(fs::read(tmp.path().join("a.log")).unwrap_or_default(), b"B");
        assert_eq!(fs::read(tmp.path().join("b.log")).unwrap_or_default(), b"A");

        // Conflict: renaming onto an existing unrelated file is refused on apply.
        let conflict = RenameArgs {
            path: Some(tmp.path().to_path_buf()),
            find: Some("a.log".into()),
            replace: Some("note.md".into()),
            dry_run: false,
            ..Default::default()
        };
        assert!(multi_rename(&conflict).is_err());
    }

    #[test]
    fn hex_dump_rows_and_ascii() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let f = tmp.path().join("bin.dat");
        let data: Vec<u8> = (0u8..40).collect();
        assert!(fs::write(&f, &data).is_ok());
        let out = hex_dump(&f, 0, 16, None).unwrap_or_else(|_| json!({}));
        assert_eq!(out["bytes_read"], json!(16));
        assert_eq!(out["rows"].as_array().map(|a| a.len()), Some(1));
        let ascii = out["rows"][0]["ascii"].as_str().unwrap_or("");
        assert!(
            ascii.starts_with("................"),
            "non printables become dots"
        );
        let tail = hex_dump(&f, 32, 64, None).unwrap_or_else(|_| json!({}));
        // Paging flags: 40-byte file, reading 16 leaves more.
        assert_eq!(out["has_more"], json!(true));
        assert_eq!(out["next_offset"], json!(16));
        // Byte-text search: ' !' is 0x20 0x21 at offset 32 in the 0..40 ramp.
        let found = hex_dump(&f, 0, 8, Some(" !")).unwrap_or_else(|_| json!({}));
        assert_eq!(found["match_offset"], json!(32));
        assert_eq!(found["offset"], json!(32));
        let missing = hex_dump(&f, 0, 8, Some("zzz")).unwrap_or_else(|_| json!({}));
        assert_eq!(missing["match_offset"], Value::Null);
        // Length is clamped to HEX_MAX_LENGTH.
        let big = hex_dump(&f, 0, 1_000_000, None).unwrap_or_else(|_| json!({}));
        assert_eq!(big["bytes_read"], json!(40));
        assert_eq!(tail["bytes_read"], json!(8));
        assert_eq!(tail["rows"][0]["ascii"], json!(" !\"#$%&'"));
    }

    #[test]
    fn split_and_combine_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let src = tmp.path().join("big.bin");
        let payload: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        assert!(fs::write(&src, &payload).is_ok());
        let args = SplitArgs {
            operation: "split".into(),
            path: Some(src.clone()),
            destination_path: None,
            part_size_bytes: 300,
            overwrite: false,
            confirm: true,
        };
        let out = split_op(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(out["part_count"], json!(4));
        assert!(tmp.path().join("big.bin.part001").is_file());
        assert!(tmp.path().join("big.bin.part004").is_file());
        let dest = tmp.path().join("joined.bin");
        let comb = SplitArgs {
            operation: "combine".into(),
            path: Some(src.clone()),
            destination_path: Some(dest.clone()),
            part_size_bytes: 0,
            overwrite: false,
            confirm: true,
        };
        let joined = split_op(&comb).unwrap_or_else(|_| json!({}));
        assert_eq!(joined["parts_used"], json!(4));
        assert_eq!(joined["total_bytes"], json!(1000));
        assert_eq!(fs::read(&dest).unwrap_or_default(), payload);
    }

    #[test]
    fn compare_trees_size_and_hash_modes() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let l = tmp.path().join("L");
        let r = tmp.path().join("R");
        for d in [&l, &r] {
            assert!(fs::create_dir_all(d.join("sub")).is_ok());
        }
        assert!(fs::write(l.join("same.txt"), b"same").is_ok());
        assert!(fs::write(r.join("same.txt"), b"same").is_ok());
        assert!(fs::write(l.join("sub/diff.txt"), b"aaa").is_ok());
        assert!(fs::write(r.join("sub/diff.txt"), b"aaa").is_ok());
        assert!(fs::write(l.join("only_l.txt"), b"L").is_ok());
        assert!(fs::write(r.join("only_r.txt"), b"R").is_ok());

        let base = CompareTreesArgs {
            path: Some(l.clone()),
            path2: Some(r.clone()),
            mode: "size".into(),
            recursive: true,
            max_results: 100,
            ..Default::default()
        };
        let same = compare_trees(&base).unwrap_or_else(|_| json!({}));
        assert_eq!(same["different_count"], json!(0));
        assert_eq!(same["only_in_left"], json!(["only_l.txt"]));
        assert_eq!(same["only_in_right"], json!(["only_r.txt"]));

        assert!(fs::write(r.join("sub/diff.txt"), b"aaaa").is_ok());
        let sized = compare_trees(&base).unwrap_or_else(|_| json!({}));
        assert_eq!(sized["different_count"], json!(1));

        let mut hash_args = base.clone();
        hash_args.mode = "hash".into();
        assert!(fs::write(r.join("sub/diff.txt"), b"bbb").is_ok());
        let hashed = compare_trees(&hash_args).unwrap_or_else(|_| json!({}));
        assert_eq!(hashed["different_count"], json!(1));
        assert_eq!(hashed["different"][0]["path"], json!("sub\\diff.txt"));
        assert!(hashed["different"][0]["newer"].as_str().is_some());
    }

    #[test]
    fn compare_trees_filter_and_slack() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let l = tmp.path().join("L");
        let r = tmp.path().join("R");
        assert!(fs::create_dir_all(&l).is_ok());
        assert!(fs::create_dir_all(&r).is_ok());
        assert!(fs::write(l.join("keep.txt"), b"aa").is_ok());
        assert!(fs::write(r.join("keep.txt"), b"aa").is_ok());
        assert!(fs::write(l.join("skip.log"), b"L").is_ok());
        assert!(fs::write(r.join("skip.log"), b"RR").is_ok());
        let filtered = CompareTreesArgs {
            path: Some(l.clone()),
            path2: Some(r.clone()),
            include: Some("*.txt".into()),
            ..Default::default()
        };
        let out = compare_trees(&filtered).unwrap_or_else(|_| json!({}));
        assert_eq!(out["different_count"], json!(0));
        assert_eq!(out["only_in_left_count"], json!(0));
        assert_eq!(out["files_left"], json!(1));

        let slack = CompareTreesArgs {
            path: Some(l),
            path2: Some(r),
            mode: "mtime".into(),
            slack_secs: 5,
            include: Some("*.txt".into()),
            ..Default::default()
        };
        let timed = compare_trees(&slack).unwrap_or_else(|_| json!({}));
        assert_eq!(timed["different_count"], json!(0));
    }

    #[test]
    fn multi_rename_prefix_folder_and_undo() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let dir = tmp.path().join("Album");
        assert!(fs::create_dir_all(&dir).is_ok());
        assert!(fs::write(dir.join("shot.jpg"), b"x").is_ok());
        let args = RenameArgs {
            path: Some(tmp.path().to_path_buf()),
            prefix: Some("{parent}_".into()),
            recursive: true,
            include_dirs: false,
            dry_run: false,
            confirm: true,
            ..Default::default()
        };
        let applied = multi_rename(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(applied["renamed"], json!(1));
        assert!(tmp.path().join("Album").join("Album_shot.jpg").is_file());

        let folder = RenameArgs {
            path: Some(tmp.path().to_path_buf()),
            find: Some("Album".into()),
            replace: Some("Photos".into()),
            include_dirs: true,
            recursive: false,
            dry_run: false,
            confirm: true,
            ..Default::default()
        };
        let renamed_dir = multi_rename(&folder).unwrap_or_else(|_| json!({}));
        assert_eq!(renamed_dir["renamed"], json!(1));
        assert!(tmp.path().join("Photos").is_dir());

        let undo = RenameArgs {
            path: Some(tmp.path().to_path_buf()),
            undo: true,
            dry_run: false,
            confirm: true,
            ..Default::default()
        };
        let undone = multi_rename(&undo).unwrap_or_else(|_| json!({}));
        assert_eq!(undone["renamed"], json!(1));
        assert!(tmp.path().join("Album").is_dir());
    }
}
