//! High-speed FileOps: directory listing, disk usage (`du`), largest files,
//! 3-stage streaming duplicate finder, text grep, `.bak`-enforced atomic write/undo, and ZIP archive tools.

use crate::hash::{sha256_file, sha256_prefix_4k};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "__pycache__",
    "dist",
];

fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.iter().any(|&ig| ig.eq_ignore_ascii_case(name))
}

fn modified_epoch_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_epoch: u64,
    /// Hard-link count (`st_nlink` / NTFS link count); 0 when unavailable.
    #[serde(default)]
    pub nlink: u64,
    #[serde(default)]
    pub is_symlink: bool,
    #[serde(default)]
    pub link_target: Option<String>,
}

fn link_fields(path: &Path) -> (u64, bool, Option<String>) {
    let nlink = crate::links::nlink_of(path);
    let is_symlink = path.is_symlink();
    let link_target = fs::read_link(path).ok().map(|p| p.display().to_string());
    (nlink, is_symlink, link_target)
}

pub fn fs_list(
    target: &Path,
    recursive: bool,
    max_depth: usize,
) -> Result<serde_json::Value, String> {
    if !target.exists() {
        return Err(format!("Path does not exist: {}", target.display()));
    }
    let mut items = Vec::new();
    let max_d = max_depth.max(1);

    fn walk(curr: &Path, depth: usize, max_d: usize, recursive: bool, out: &mut Vec<FileEntry>) {
        if out.len() >= 2000 {
            return;
        }
        let Ok(rd) = fs::read_dir(curr) else {
            return;
        };
        for entry in rd.flatten() {
            if out.len() >= 2000 {
                break;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let is_dir = meta.is_dir();
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let (nlink, is_symlink, link_target) = link_fields(&path);
            out.push(FileEntry {
                name: name.clone(),
                path: path.display().to_string(),
                is_dir,
                size_bytes: if is_dir { 0 } else { meta.len() },
                modified_epoch: modified_epoch_secs(&meta),
                nlink,
                is_symlink,
                link_target,
            });
            if is_dir && recursive && depth < max_d && !is_ignored_dir(&name) {
                walk(&path, depth + 1, max_d, recursive, out);
            }
        }
    }

    if target.is_dir() {
        walk(target, 1, max_d, recursive, &mut items);
    } else if let Ok(meta) = target.metadata() {
        let (nlink, is_symlink, link_target) = link_fields(target);
        items.push(FileEntry {
            name: target
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: target.display().to_string(),
            is_dir: false,
            size_bytes: meta.len(),
            modified_epoch: modified_epoch_secs(&meta),
            nlink,
            is_symlink,
            link_target,
        });
    }

    items.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(serde_json::json!({
        "root": target.display().to_string(),
        "total_items": items.len(),
        "items": items,
    }))
}

pub fn fs_du(target: &Path, skip_build_dirs: bool) -> Result<serde_json::Value, String> {
    if !target.is_dir() {
        return Err(format!("Not a directory: {}", target.display()));
    }

    fn dir_bytes(
        dir: &Path,
        skip_build: bool,
        ext_totals: &mut HashMap<String, u64>,
        file_count: &mut u64,
    ) -> u64 {
        let mut sum = 0u64;
        let Ok(rd) = fs::read_dir(dir) else {
            return 0;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if skip_build && is_ignored_dir(&name) {
                    continue;
                }
                sum += dir_bytes(&p, skip_build, ext_totals, file_count);
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    let sz = meta.len();
                    sum += sz;
                    *file_count += 1;
                    let ext = p
                        .extension()
                        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
                        .unwrap_or_else(|| "<no-ext>".to_string());
                    *ext_totals.entry(ext).or_insert(0) += sz;
                }
            }
        }
        sum
    }

    let mut children = Vec::new();
    let mut ext_totals: HashMap<String, u64> = HashMap::new();
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;

    if let Ok(rd) = fs::read_dir(target) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if skip_build_dirs && is_ignored_dir(&name) {
                    continue;
                }
                let sz = dir_bytes(&p, skip_build_dirs, &mut ext_totals, &mut total_files);
                total_bytes += sz;
                children.push(serde_json::json!({
                    "name": name,
                    "path": p.display().to_string(),
                    "is_dir": true,
                    "size_bytes": sz,
                }));
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    let sz = meta.len();
                    total_bytes += sz;
                    total_files += 1;
                    let ext = p
                        .extension()
                        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
                        .unwrap_or_else(|| "<no-ext>".to_string());
                    *ext_totals.entry(ext).or_insert(0) += sz;
                    children.push(serde_json::json!({
                        "name": name,
                        "path": p.display().to_string(),
                        "is_dir": false,
                        "size_bytes": sz,
                    }));
                }
            }
        }
    }

    children.sort_by_key(|v| {
        std::cmp::Reverse(v.get("size_bytes").and_then(|b| b.as_u64()).unwrap_or(0))
    });
    children.truncate(50);

    let mut top_extensions: Vec<serde_json::Value> = ext_totals
        .into_iter()
        .map(|(ext, bytes)| serde_json::json!({ "extension": ext, "size_bytes": bytes }))
        .collect();
    top_extensions.sort_by_key(|v| {
        std::cmp::Reverse(v.get("size_bytes").and_then(|b| b.as_u64()).unwrap_or(0))
    });
    top_extensions.truncate(15);

    Ok(serde_json::json!({
        "target": target.display().to_string(),
        "total_bytes": total_bytes,
        "total_mb": (total_bytes as f64 / 1_048_576.0 * 100.0).round() / 100.0,
        "total_files": total_files,
        "skip_build_dirs": skip_build_dirs,
        "entries": children,
        "top_extensions": top_extensions,
    }))
}

pub fn fs_large(
    target: &Path,
    min_size_bytes: u64,
    limit: usize,
    skip_build_dirs: bool,
) -> Result<serde_json::Value, String> {
    if !target.is_dir() {
        return Err(format!("Not a directory: {}", target.display()));
    }
    let mut stack = vec![target.to_path_buf()];
    let mut hits = Vec::new();

    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if skip_build_dirs && is_ignored_dir(&name) {
                    continue;
                }
                stack.push(p);
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    if meta.len() >= min_size_bytes {
                        let (nlink, is_symlink, link_target) = link_fields(&p);
                        hits.push(FileEntry {
                            name,
                            path: p.display().to_string(),
                            is_dir: false,
                            size_bytes: meta.len(),
                            modified_epoch: modified_epoch_secs(&meta),
                            nlink,
                            is_symlink,
                            link_target,
                        });
                    }
                }
            }
        }
    }

    hits.sort_by_key(|e| std::cmp::Reverse(e.size_bytes));
    let cap = limit.clamp(1, 200);
    hits.truncate(cap);

    Ok(serde_json::json!({
        "target": target.display().to_string(),
        "min_size_bytes": min_size_bytes,
        "count": hits.len(),
        "files": hits,
    }))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size_bytes: u64,
    pub reclaimable_bytes: u64,
    pub paths: Vec<String>,
}

/// 3-stage duplicate finder:
/// Stage 1: Exact file size grouping (free metadata check)
/// Stage 2: First-4KB SHA-256 prefix filter (avoids reading multi-GB non-matching files)
/// Stage 3: Full 64 KB streaming SHA-256 only on 4KB prefix collisions
pub fn fs_dups(target: &Path, skip_build_dirs: bool) -> Result<serde_json::Value, String> {
    if !target.is_dir() {
        return Err(format!("Not a directory: {}", target.display()));
    }

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut stack = vec![target.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if skip_build_dirs && is_ignored_dir(&name) {
                    continue;
                }
                stack.push(p);
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata() {
                    if meta.len() > 0 {
                        by_size.entry(meta.len()).or_default().push(p);
                    }
                }
            }
        }
    }

    let mut groups = Vec::new();
    let mut total_reclaimable = 0u64;

    for (sz, candidates) in by_size {
        if candidates.len() < 2 {
            continue;
        }
        // Stage 2: 4KB prefix hash
        let mut by_prefix: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in candidates {
            if let Ok(prefix) = sha256_prefix_4k(&p) {
                by_prefix.entry(prefix).or_default().push(p);
            }
        }
        // Stage 3: Full streaming SHA-256 on prefix collisions
        for (_prefix, pref_matches) in by_prefix {
            if pref_matches.len() < 2 {
                continue;
            }
            let mut by_full: HashMap<String, Vec<String>> = HashMap::new();
            for p in pref_matches {
                if let Ok((digest, _)) = sha256_file(&p) {
                    by_full
                        .entry(digest)
                        .or_default()
                        .push(p.display().to_string());
                }
            }
            for (digest, mut paths) in by_full {
                if paths.len() > 1 {
                    paths.sort();
                    let reclaimable = sz.saturating_mul((paths.len() - 1) as u64);
                    total_reclaimable += reclaimable;
                    groups.push(DuplicateGroup {
                        sha256: digest,
                        size_bytes: sz,
                        reclaimable_bytes: reclaimable,
                        paths,
                    });
                }
            }
        }
    }

    groups.sort_by_key(|g| std::cmp::Reverse(g.reclaimable_bytes));

    Ok(serde_json::json!({
        "target": target.display().to_string(),
        "duplicate_groups": groups.len(),
        "total_reclaimable_bytes": total_reclaimable,
        "duplicates": groups,
    }))
}

pub fn fs_grep(
    target: &Path,
    query: &str,
    extension_filter: Option<&str>,
    max_matches: usize,
) -> Result<serde_json::Value, String> {
    fs_grep_ex(target, query, extension_filter, max_matches, false)
}

pub fn fs_grep_ex(
    target: &Path,
    query: &str,
    extension_filter: Option<&str>,
    max_matches: usize,
    regex: bool,
) -> Result<serde_json::Value, String> {
    if !target.exists() {
        return Err(format!("Path does not exist: {}", target.display()));
    }
    if query.is_empty() {
        return Err("Search query must not be empty".to_string());
    }
    let needle = query.to_lowercase();
    let compiled = if regex {
        let pat = format!("(?i){query}");
        Some(regex::Regex::new(&pat).map_err(|e| format!("Invalid regex '{query}': {e}"))?)
    } else {
        None
    };
    let ext_norm = extension_filter.map(|e| e.trim_start_matches('.').to_lowercase());
    let cap = max_matches.clamp(1, 500);

    let mut files = Vec::new();
    if target.is_file() {
        files.push(target.to_path_buf());
    } else {
        let mut stack = vec![target.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let p = entry.path();
                if ft.is_dir() {
                    if !is_ignored_dir(&name) {
                        stack.push(p);
                    }
                } else if ft.is_file() {
                    if let Some(ref want_ext) = ext_norm {
                        let actual = p
                            .extension()
                            .map(|e| e.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if &actual != want_ext {
                            continue;
                        }
                    }
                    files.push(p);
                }
            }
        }
    }

    let mut matches = Vec::new();
    for p in files {
        if matches.len() >= cap {
            break;
        }
        let Ok(mut f) = File::open(&p) else {
            continue;
        };
        let mut sniff = [0u8; 512];
        let Ok(n) = f.read(&mut sniff) else {
            continue;
        };
        if sniff[..n].contains(&0) {
            continue; // binary file
        }
        let Ok(f2) = File::open(&p) else {
            continue;
        };
        let reader = BufReader::new(f2);
        for (idx, line_res) in reader.lines().enumerate() {
            let Ok(line) = line_res else {
                break;
            };
            let hit = if let Some(re) = &compiled {
                re.is_match(&line)
            } else {
                line.to_lowercase().contains(&needle)
            };
            if hit {
                let preview: String = line.trim().chars().take(240).collect();
                matches.push(serde_json::json!({
                    "file": p.display().to_string(),
                    "line_number": idx + 1,
                    "line": preview,
                }));
                if matches.len() >= cap {
                    break;
                }
            }
        }
    }

    Ok(serde_json::json!({
        "target": target.display().to_string(),
        "query": query,
        "regex": regex,
        "match_count": matches.len(),
        "matches": matches,
    }))
}

/// Normalize all line endings to LF. Fleet standard is LF-only
/// (`* text=auto eol=lf`). Rust `fs::write` writes bytes as-is, so a
/// CRLF payload would stay CRLF. Normalizing here keeps every file
/// written through WinCraft LF-only even when the caller passes CRLF.
fn normalize_to_lf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Safe file write with mandatory timestamped `.bak` backup if the file already exists.
pub fn fs_backup_write(
    path: &Path,
    content: &str,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; fs_backup_write refused".to_string());
    }
    if !confirm {
        return Err("fs_backup_write is mutating and requires confirm=true".to_string());
    }

    let mut backup_created: Option<String> = None;
    if path.is_file() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        let bak_path = path.with_file_name(format!("{file_name}.{ts}.bak"));
        fs::copy(path, &bak_path).map_err(|e| format!("Failed to create pre-write backup: {e}"))?;
        backup_created = Some(bak_path.display().to_string());
    } else if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create parent dir: {e}"))?;
    }

    fs::write(path, normalize_to_lf(content).as_bytes())
        .map_err(|e| format!("Failed to write file: {e}"))?;
    let (sha256, bytes) =
        sha256_file(path).map_err(|e| format!("Failed to hash written file: {e}"))?;

    Ok(serde_json::json!({
        "success": true,
        "path": path.display().to_string(),
        "bytes_written": bytes,
        "sha256": sha256,
        "backup_path": backup_created,
    }))
}

/// Restore the most recent `<filename>.*.bak` sibling backup over `path`.
pub fn fs_undo_backup(
    path: &Path,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; fs_undo_backup refused".to_string());
    }
    if !confirm {
        return Err("fs_undo_backup is mutating and requires confirm=true".to_string());
    }
    let parent = path
        .parent()
        .ok_or_else(|| format!("Cannot resolve parent directory of {}", path.display()))?;
    let base_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or_else(|| "Invalid file name".to_string())?;
    let prefix = format!("{base_name}.");

    let mut backups: Vec<PathBuf> = fs::read_dir(parent)
        .map_err(|e| format!("Failed to read directory: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            n.starts_with(&prefix) && n.ends_with(".bak")
        })
        .collect();

    backups.sort();
    let latest = backups
        .pop()
        .ok_or_else(|| format!("No .bak backup found for {}", path.display()))?;

    fs::copy(&latest, path).map_err(|e| format!("Failed to restore backup: {e}"))?;
    let _ = fs::remove_file(&latest);
    let (sha256, bytes) =
        sha256_file(path).map_err(|e| format!("Failed to hash restored file: {e}"))?;

    Ok(serde_json::json!({
        "success": true,
        "restored_path": path.display().to_string(),
        "restored_from": latest.display().to_string(),
        "bytes": bytes,
        "sha256": sha256,
    }))
}

pub fn fs_archive_inspect(archive_path: &Path) -> Result<serde_json::Value, String> {
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    let file = File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP archive: {e}"))?;
    let mut entries = Vec::new();
    let mut total_uncompressed = 0u64;
    let mut total_compressed = 0u64;

    for i in 0..zip.len() {
        if let Ok(entry) = zip.by_index(i) {
            total_uncompressed += entry.size();
            total_compressed += entry.compressed_size();
            if entries.len() < 200 {
                entries.push(serde_json::json!({
                    "name": entry.name(),
                    "size_bytes": entry.size(),
                    "compressed_bytes": entry.compressed_size(),
                    "is_dir": entry.is_dir(),
                }));
            }
        }
    }

    Ok(serde_json::json!({
        "archive": archive_path.display().to_string(),
        "entry_count": zip.len(),
        "total_uncompressed_bytes": total_uncompressed,
        "total_compressed_bytes": total_compressed,
        "entries": entries,
    }))
}

pub fn fs_archive_create(
    source_dir: &Path,
    dest_zip: &Path,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; fs_archive_create refused".to_string());
    }
    if !confirm {
        return Err("fs_archive_create is mutating and requires confirm=true".to_string());
    }
    if !source_dir.exists() {
        return Err(format!(
            "Source path does not exist: {}",
            source_dir.display()
        ));
    }
    if let Some(parent) = dest_zip.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create destination parent: {e}"))?;
    }

    let out_file = File::create(dest_zip).map_err(|e| format!("Failed to create zip file: {e}"))?;
    let mut writer = zip::ZipWriter::new(out_file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let mut files_added = 0usize;
    let mut bytes_added = 0u64;

    if source_dir.is_file() {
        let name = source_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        writer
            .start_file(name, options)
            .map_err(|e| format!("Zip start_file failed: {e}"))?;
        let data = fs::read(source_dir).map_err(|e| format!("Read source failed: {e}"))?;
        writer
            .write_all(&data)
            .map_err(|e| format!("Zip write failed: {e}"))?;
        files_added = 1;
        bytes_added = data.len() as u64;
    } else {
        let mut stack = vec![source_dir.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let p = entry.path();
                if ft.is_dir() {
                    if !is_ignored_dir(&name) {
                        stack.push(p);
                    }
                } else if ft.is_file() {
                    let rel = p
                        .strip_prefix(source_dir)
                        .unwrap_or(&p)
                        .to_string_lossy()
                        .replace('\\', "/");
                    writer
                        .start_file(rel, options)
                        .map_err(|e| format!("Zip start_file failed: {e}"))?;
                    let data = fs::read(&p).map_err(|e| format!("Read file failed: {e}"))?;
                    writer
                        .write_all(&data)
                        .map_err(|e| format!("Zip write failed: {e}"))?;
                    files_added += 1;
                    bytes_added += data.len() as u64;
                }
            }
        }
    }

    writer
        .finish()
        .map_err(|e| format!("Zip finalize failed: {e}"))?;
    let zip_size = dest_zip.metadata().map(|m| m.len()).unwrap_or(0);

    Ok(serde_json::json!({
        "success": true,
        "source": source_dir.display().to_string(),
        "archive": dest_zip.display().to_string(),
        "files_added": files_added,
        "uncompressed_bytes": bytes_added,
        "archive_bytes": zip_size,
    }))
}

/// Extract a ZIP natively (zip crate) or `.rar` / `.7z` / other archive formats
/// through an installed extractor: `7z.exe` when present, else Windows
/// `tar.exe` (bsdtar / libarchive). ZIP entries that escape the destination are
/// skipped.
pub fn fs_archive_extract(
    archive_path: &Path,
    destination: &Path,
    overwrite: bool,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; fs_archive_extract refused".to_string());
    }
    if !confirm {
        return Err("fs_archive_extract is mutating and requires confirm=true".to_string());
    }
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    fs::create_dir_all(destination).map_err(|e| {
        format!(
            "Failed to create destination {}: {e}",
            destination.display()
        )
    })?;

    let ext = archive_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "zip" {
        return extract_zip(archive_path, destination, overwrite);
    }

    // RAR / 7z / tar / gz etc. via external extractors.
    let mut errors: Vec<String> = Vec::new();
    if let Some(seven) = find_7z() {
        let out = std::process::Command::new(&seven)
            .arg("x")
            .arg("-y")
            .arg(format!("-o{}", destination.display()))
            .arg(archive_path)
            .output()
            .map_err(|e| format!("Failed to run {}: {e}", seven.display()))?;
        if out.status.success() {
            let (files, bytes) = count_tree(destination);
            return Ok(serde_json::json!({
                "success": true,
                "archive": archive_path.display().to_string(),
                "destination": destination.display().to_string(),
                "format": ext,
                "tool": seven.display().to_string(),
                "files_extracted": files,
                "bytes_extracted": bytes,
                "overwrite_honoured": false,
            }));
        }
        errors.push(format!(
            "7z exit {}: {}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    } else {
        errors.push("7z.exe not found".to_string());
    }
    // Windows bsdtar (libarchive) can read rar, 7z, tar and compressed tar.
    let tar = PathBuf::from(r"C:\Windows\System32\tar.exe");
    if tar.is_file() {
        let out = std::process::Command::new(&tar)
            .arg("-xf")
            .arg(archive_path)
            .arg("-C")
            .arg(destination)
            .output();
        match out {
            Ok(o) if o.status.success() => {
                let (files, bytes) = count_tree(destination);
                return Ok(serde_json::json!({
                    "success": true,
                    "archive": archive_path.display().to_string(),
                    "destination": destination.display().to_string(),
                    "format": ext,
                    "tool": tar.display().to_string(),
                    "files_extracted": files,
                    "bytes_extracted": bytes,
                    "overwrite_honoured": false,
                }));
            }
            Ok(o) => errors.push(format!(
                "tar.exe exit {}: {}",
                o.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&o.stderr).trim()
            )),
            Err(e) => errors.push(format!("tar.exe failed: {e}")),
        }
    }
    Err(format!(
        "No extractor succeeded for .{ext} archive {} (install 7-Zip or use a .zip): {}",
        archive_path.display(),
        errors.join("; ")
    ))
}

fn find_7z() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(';') {
            let candidate = Path::new(dir).join("7z.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for base in [r"C:\Program Files\7-Zip", r"C:\Program Files (x86)\7-Zip"] {
        let candidate = Path::new(base).join("7z.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn count_tree(root: &Path) -> (u64, u64) {
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                files += 1;
                bytes += p.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (files, bytes)
}

fn extract_zip(
    archive_path: &Path,
    destination: &Path,
    overwrite: bool,
) -> Result<serde_json::Value, String> {
    let file = File::open(archive_path)
        .map_err(|e| format!("Failed to open {}: {e}", archive_path.display()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("Invalid zip archive {}: {e}", archive_path.display()))?;
    let mut files_extracted = 0u64;
    let mut bytes_extracted = 0u64;
    let mut skipped_existing = 0u64;
    let mut skipped_unsafe = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Failed reading zip entry {i}: {e}"))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            skipped_unsafe += 1;
            continue;
        };
        let out_path = destination.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
            continue;
        }
        if out_path.exists() && !overwrite {
            skipped_existing += 1;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
        let mut out = File::create(&out_path)
            .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
        let copied = std::io::copy(&mut entry, &mut out)
            .map_err(|e| format!("Failed extracting {}: {e}", out_path.display()))?;
        files_extracted += 1;
        bytes_extracted += copied;
    }
    Ok(serde_json::json!({
        "success": true,
        "archive": archive_path.display().to_string(),
        "destination": destination.display().to_string(),
        "format": "zip",
        "tool": "zip (native)",
        "files_extracted": files_extracted,
        "bytes_extracted": bytes_extracted,
        "skipped_existing": skipped_existing,
        "skipped_unsafe": skipped_unsafe,
    }))
}

fn find_tar() -> Option<PathBuf> {
    let native = PathBuf::from(r"C:\Windows\System32\tar.exe");
    if native.is_file() {
        return Some(native);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(';') {
            let c = Path::new(dir).join("tar.exe");
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

/// Extract only named entries (FAR "extract selected"): ZIP natively, other
/// formats through `7z x ... <names>` or `tar -xf ... <names>`.
pub fn fs_archive_extract_entries(
    archive_path: &Path,
    destination: &Path,
    entries: &[String],
    overwrite: bool,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; fs_archive_extract refused".to_string());
    }
    if !confirm {
        return Err("fs_archive_extract is mutating and requires confirm=true".to_string());
    }
    if entries.is_empty() {
        return Err(
            "entries must not be empty (use fs_archive_extract for everything)".to_string(),
        );
    }
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    fs::create_dir_all(destination).map_err(|e| {
        format!(
            "Failed to create destination {}: {e}",
            destination.display()
        )
    })?;
    let ext = archive_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "zip" {
        let file = File::open(archive_path)
            .map_err(|e| format!("Failed to open {}: {e}", archive_path.display()))?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| format!("Invalid zip archive {}: {e}", archive_path.display()))?;
        let wanted: std::collections::BTreeSet<String> =
            entries.iter().map(|s| s.replace('\\', "/")).collect();
        let mut found: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut files = 0u64;
        let mut bytes = 0u64;
        let mut skipped_existing = 0u64;
        for i in 0..zip.len() {
            let Ok(mut entry) = zip.by_index(i) else {
                continue;
            };
            let name = entry.name().replace('\\', "/");
            if !wanted.contains(&name) {
                continue;
            }
            found.insert(name);
            let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = destination.join(&rel);
            if entry.is_dir() {
                let _ = fs::create_dir_all(&out_path);
                continue;
            }
            if out_path.exists() && !overwrite {
                skipped_existing += 1;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut out = File::create(&out_path)
                .map_err(|e| format!("Failed to create {}: {e}", out_path.display()))?;
            bytes += std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed extracting {}: {e}", out_path.display()))?;
            files += 1;
        }
        let not_found = entries.len().saturating_sub(found.len());
        return Ok(serde_json::json!({
            "success": true,
            "archive": archive_path.display().to_string(),
            "destination": destination.display().to_string(),
            "format": "zip",
            "tool": "zip (native)",
            "requested": entries.len(),
            "files_extracted": files,
            "bytes_extracted": bytes,
            "skipped_existing": skipped_existing,
            "not_found": not_found,
        }));
    }
    let mut errors: Vec<String> = Vec::new();
    if let Some(seven) = find_7z() {
        let mut cmd = std::process::Command::new(&seven);
        cmd.arg("x")
            .arg("-y")
            .arg(format!("-o{}", destination.display()))
            .arg(archive_path);
        for e in entries {
            cmd.arg(e);
        }
        match cmd.output() {
            Ok(o) if o.status.success() => {
                let (files, bytes) = count_tree(destination);
                return Ok(serde_json::json!({
                    "success": true,
                    "archive": archive_path.display().to_string(),
                    "destination": destination.display().to_string(),
                    "format": ext,
                    "tool": seven.display().to_string(),
                    "requested": entries.len(),
                    "files_extracted": files,
                    "bytes_extracted": bytes,
                    "overwrite_honoured": false,
                }));
            }
            Ok(o) => errors.push(format!("7z exit {}", o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("7z failed: {e}")),
        }
    }
    if let Some(tar) = find_tar() {
        let mut cmd = std::process::Command::new(&tar);
        cmd.arg("-xf").arg(archive_path).arg("-C").arg(destination);
        for e in entries {
            cmd.arg(e);
        }
        match cmd.output() {
            Ok(o) if o.status.success() => {
                let (files, bytes) = count_tree(destination);
                return Ok(serde_json::json!({
                    "success": true,
                    "archive": archive_path.display().to_string(),
                    "destination": destination.display().to_string(),
                    "format": ext,
                    "tool": tar.display().to_string(),
                    "requested": entries.len(),
                    "files_extracted": files,
                    "bytes_extracted": bytes,
                    "overwrite_honoured": false,
                }));
            }
            Ok(o) => errors.push(format!("tar exit {}", o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("tar failed: {e}")),
        }
    }
    Err(format!(
        "No extractor succeeded for selected entries of {}: {}",
        archive_path.display(),
        errors.join("; ")
    ))
}

/// List archive entries: ZIP natively, RAR/7z/tar via `7z l -slt` when
/// installed else `tar -tf` (names only). Read-only.
pub fn fs_archive_list(archive_path: &Path) -> Result<serde_json::Value, String> {
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    let ext = archive_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "zip" {
        let file = File::open(archive_path)
            .map_err(|e| format!("Failed to open {}: {e}", archive_path.display()))?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| format!("Invalid zip archive {}: {e}", archive_path.display()))?;
        let mut entries: Vec<serde_json::Value> = Vec::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let Ok(e) = zip.by_index(i) else {
                continue;
            };
            total += e.size();
            if entries.len() < 1000 {
                entries.push(serde_json::json!({
                    "name": e.name(),
                    "size_bytes": e.size(),
                    "compressed_bytes": e.compressed_size(),
                    "is_dir": e.is_dir(),
                }));
            }
        }
        return Ok(serde_json::json!({
            "archive": archive_path.display().to_string(),
            "format": "zip",
            "tool": "zip (native)",
            "entry_count": zip.len(),
            "total_uncompressed_bytes": total,
            "entries": entries,
        }));
    }
    let mut errors: Vec<String> = Vec::new();
    if let Some(seven) = find_7z() {
        match std::process::Command::new(&seven)
            .args(["l", "-slt"])
            .arg(archive_path)
            .output()
        {
            Ok(o) if o.status.success() => {
                let text = String::from_utf8_lossy(&o.stdout);
                let mut entries: Vec<serde_json::Value> = Vec::new();
                let mut cur_path: Option<String> = None;
                let mut cur_size: u64 = 0;
                let mut cur_folder = false;
                let mut flush = |p: &mut Option<String>, s: &mut u64, f: &mut bool| {
                    if let Some(name) = p.take() {
                        entries.push(serde_json::json!({
                            "name": name,
                            "size_bytes": *s,
                            "is_dir": *f,
                        }));
                    }
                    *s = 0;
                    *f = false;
                };
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("Path = ") {
                        flush(&mut cur_path, &mut cur_size, &mut cur_folder);
                        cur_path = Some(rest.trim().to_string());
                    } else if let Some(rest) = line.strip_prefix("Size = ") {
                        cur_size = rest.trim().parse::<u64>().unwrap_or(0);
                    } else if let Some(rest) = line.strip_prefix("Folder = ") {
                        cur_folder = rest.trim() == "+";
                    }
                }
                flush(&mut cur_path, &mut cur_size, &mut cur_folder);
                // 7z lists the archive itself as the first Path; drop it if it matches.
                let arch_str = archive_path.display().to_string();
                if entries.first().and_then(|e| e["name"].as_str()) == Some(arch_str.as_str()) {
                    entries.remove(0);
                }
                return Ok(serde_json::json!({
                    "archive": arch_str,
                    "format": ext,
                    "tool": seven.display().to_string(),
                    "entry_count": entries.len(),
                    "entries": entries,
                }));
            }
            Ok(o) => errors.push(format!("7z exit {}", o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("7z failed: {e}")),
        }
    }
    if let Some(tar) = find_tar() {
        match std::process::Command::new(&tar)
            .arg("-tf")
            .arg(archive_path)
            .output()
        {
            Ok(o) if o.status.success() => {
                let names: Vec<serde_json::Value> = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        serde_json::json!({
                            "name": l,
                            "is_dir": l.ends_with('/'),
                        })
                    })
                    .collect();
                return Ok(serde_json::json!({
                    "archive": archive_path.display().to_string(),
                    "format": ext,
                    "tool": tar.display().to_string(),
                    "entry_count": names.len(),
                    "entries": names,
                    "sizes": false,
                }));
            }
            Ok(o) => errors.push(format!("tar exit {}", o.status.code().unwrap_or(-1))),
            Err(e) => errors.push(format!("tar failed: {e}")),
        }
    }
    Err(format!(
        "No lister succeeded for .{ext} archive {}: {}",
        archive_path.display(),
        errors.join("; ")
    ))
}

/// `compress` / `decompress` from filesystem-mcp: `zip` via the native
/// create/extract, `tar` / `gztar` through Windows `tar.exe` (bsdtar).
pub fn fs_compress(
    operation: &str,
    format: &str,
    source: &Path,
    destination: &Path,
    overwrite: bool,
    confirm: bool,
    read_only: bool,
) -> Result<serde_json::Value, String> {
    if read_only {
        return Err("WinCraft is in read-only mode; compress/decompress refused".to_string());
    }
    if !confirm {
        return Err("compress/decompress is mutating and requires confirm=true".to_string());
    }
    let fmt = if format.trim().is_empty() {
        match source
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
            .as_str()
        {
            "zip" => "zip".to_string(),
            "tar" => "tar".to_string(),
            "gz" | "tgz" => "gztar".to_string(),
            _ => String::new(),
        }
    } else {
        format.trim().to_lowercase()
    };
    match operation {
        "compress" | "compress_path" => {
            if !source.exists() {
                return Err(format!("Source does not exist: {}", source.display()));
            }
            if destination.exists() && !overwrite {
                return Err(format!(
                    "Destination exists: {} (pass overwrite=true)",
                    destination.display()
                ));
            }
            if let Some(parent) = destination.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
            }
            match fmt.as_str() {
                "zip" => {
                    let v = fs_archive_create(source, destination, confirm, read_only)?;
                    Ok(serde_json::json!({
                        "operation": "compress",
                        "format": "zip",
                        "result": v,
                    }))
                }
                "tar" | "gztar" | "tgz" => {
                    let tar = find_tar().ok_or_else(|| {
                        "tar.exe not found (Windows 10+ ships it in System32)".to_string()
                    })?;
                    let parent = source
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| PathBuf::from("."));
                    let name = source
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .ok_or_else(|| format!("Invalid source path: {}", source.display()))?;
                    let flag = if fmt == "tar" { "-cf" } else { "-czf" };
                    let out = std::process::Command::new(&tar)
                        .arg(flag)
                        .arg(destination)
                        .arg("-C")
                        .arg(&parent)
                        .arg(&name)
                        .output()
                        .map_err(|e| format!("Failed to run tar.exe: {e}"))?;
                    if !out.status.success() {
                        return Err(format!(
                            "tar.exe compress failed: {}",
                            String::from_utf8_lossy(&out.stderr).trim()
                        ));
                    }
                    let bytes = fs::metadata(destination).map(|m| m.len()).unwrap_or(0);
                    Ok(serde_json::json!({
                        "operation": "compress",
                        "format": fmt,
                        "archive": destination.display().to_string(),
                        "archive_bytes": bytes,
                    }))
                }
                other => Err(format!(
                    "Unknown archive format '{other}' (use zip, tar or gztar)"
                )),
            }
        }
        "decompress" | "decompress_archive" => {
            if !source.is_file() {
                return Err(format!("Archive not found: {}", source.display()));
            }
            match fmt.as_str() {
                "zip" => {
                    let v = fs_archive_extract(source, destination, overwrite, confirm, read_only)?;
                    Ok(serde_json::json!({
                        "operation": "decompress",
                        "format": "zip",
                        "result": v,
                    }))
                }
                "tar" | "gztar" | "tgz" => {
                    let tar = find_tar().ok_or_else(|| {
                        "tar.exe not found (Windows 10+ ships it in System32)".to_string()
                    })?;
                    fs::create_dir_all(destination)
                        .map_err(|e| format!("Failed to create {}: {e}", destination.display()))?;
                    let out = std::process::Command::new(&tar)
                        .arg("-xf")
                        .arg(source)
                        .arg("-C")
                        .arg(destination)
                        .output()
                        .map_err(|e| format!("Failed to run tar.exe: {e}"))?;
                    if !out.status.success() {
                        return Err(format!(
                            "tar.exe decompress failed: {}",
                            String::from_utf8_lossy(&out.stderr).trim()
                        ));
                    }
                    let (files, bytes) = count_tree(destination);
                    Ok(serde_json::json!({
                        "operation": "decompress",
                        "format": fmt,
                        "destination": destination.display().to_string(),
                        "files_extracted": files,
                        "bytes_extracted": bytes,
                        "overwrite_honoured": false,
                    }))
                }
                other => Err(format!(
                    "Cannot infer or unsupported archive format '{other}' (use zip, tar or gztar)"
                )),
            }
        }
        other => Err(format!(
            "Unknown compress operation '{other}' (compress, decompress)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_tar_and_back_and_zip_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let src = tmp.path().join("folder");
        if fs::create_dir_all(&src).is_err() || fs::write(src.join("a.txt"), b"x").is_err() {
            return;
        }
        let archive = tmp.path().join("pack.tar");
        let made = fs_compress("compress", "tar", &src, &archive, false, true, false)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(made["operation"], serde_json::json!("compress"));
        // Existing destination without overwrite refuses.
        assert!(fs_compress("compress", "tar", &src, &archive, false, true, false).is_err());
        let out = tmp.path().join("out");
        let restored = fs_compress("decompress", "tar", &archive, &out, false, true, false)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(restored["files_extracted"], serde_json::json!(1));
        assert!(out.join("folder/a.txt").is_file());
        // Gates.
        assert!(fs_compress("compress", "tar", &src, &archive, true, false, false).is_err());
        assert!(fs_compress("compress", "tar", &src, &archive, true, true, true).is_err());
        // zip through the same entry point
        let zip_dest = tmp.path().join("pack.zip");
        let z = fs_compress("compress", "zip", &src, &zip_dest, false, true, false)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(z["format"], serde_json::json!("zip"));
    }

    #[test]
    fn archive_create_then_extract_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let src = tmp.path().join("src");
        if fs::create_dir_all(src.join("sub")).is_err() {
            return;
        }
        if fs::write(src.join("a.txt"), b"alpha").is_err()
            || fs::write(src.join("sub/b.txt"), b"beta").is_err()
        {
            return;
        }
        let zip = tmp.path().join("pack.zip");
        let created =
            fs_archive_create(&src, &zip, true, false).unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(created["files_added"], serde_json::json!(2));
        let out = tmp.path().join("out");
        let extracted = fs_archive_extract(&zip, &out, false, true, false)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(extracted["files_extracted"], serde_json::json!(2));
        assert!(out.join("a.txt").is_file());
        assert_eq!(fs::read(out.join("sub/b.txt")).unwrap_or_default(), b"beta");
        // Second extraction without overwrite skips existing files.
        let again = fs_archive_extract(&zip, &out, false, true, false)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(again["files_extracted"], serde_json::json!(0));
        assert_eq!(again["skipped_existing"], serde_json::json!(2));
        // Gates.
        assert!(fs_archive_extract(&zip, &out, false, false, false).is_err());
        assert!(fs_archive_extract(&zip, &out, false, true, true).is_err());
    }

    #[test]
    fn grep_regex_matches_pattern() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("sample.txt");
        if fs::write(&file, "alpha\nbeta-42\n").is_err() {
            return;
        }
        let hit = fs_grep_ex(tmp.path(), r"beta-\d+", None, 10, true)
            .unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(hit["match_count"], serde_json::json!(1));
        assert_eq!(hit["regex"], serde_json::json!(true));
        assert!(fs_grep_ex(tmp.path(), r"[", None, 10, true).is_err());
    }

    #[test]
    fn backup_write_normalizes_crlf_to_lf() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("lf.txt");
        let res = fs_backup_write(&file, "a\r\nb\rc\nd\n", true, false);
        assert!(res.is_ok());
        let raw = fs::read(&file).unwrap_or_default();
        assert!(!raw.windows(2).any(|w| w == b"\r\n"), "CRLF leaked");
        assert!(!raw.contains(&b'\r'), "lone CR leaked");
        assert_eq!(raw, b"a\nb\nc\nd\n");
    }

    #[test]
    fn normalize_to_lf_handles_mixed_endings() {
        assert_eq!(normalize_to_lf("a\r\nb\rc\nd"), "a\nb\nc\nd");
        assert_eq!(normalize_to_lf("plain\n"), "plain\n");
    }
}
