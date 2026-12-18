//! Directory operations ported from `filesystem-mcp` (`dir_ops`) into the
//! WinCraft command bus: list, create, remove, tree, find_empty_directories,
//! copy_tree, move_directory, plus shared walk/glob helpers.

use crate::fileops;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Argument bundle for `Command::FsDir`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DirOpArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    pub destination_path: Option<PathBuf>,
    pub recursive: bool,
    pub include_hidden: bool,
    pub create_parents: bool,
    pub exist_ok: bool,
    pub max_depth: usize,
    pub pattern: Option<String>,
    pub exclude_patterns: Vec<String>,
    pub overwrite: bool,
    pub confirm: bool,
}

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

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

/// Case-insensitive wildcard match: `*` any run, `?` one char.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let mut dp = vec![vec![false; t.len() + 1]; p.len() + 1];
    dp[0][0] = true;
    for i in 1..=p.len() {
        if p[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=p.len() {
        for j in 1..=t.len() {
            dp[i][j] = if p[i - 1] == '*' {
                dp[i - 1][j] || dp[i][j - 1]
            } else if p[i - 1] == '?' || p[i - 1] == t[j - 1] {
                dp[i - 1][j - 1]
            } else {
                false
            };
        }
    }
    dp[p.len()][t.len()]
}

/// Collect files under `root`. Does not follow directory symlinks.
pub fn walk_files(
    root: &Path,
    recursive: bool,
    include_hidden: bool,
    skip_ignored: bool,
) -> Vec<PathBuf> {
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
            if !include_hidden && is_hidden_name(&name) {
                continue;
            }
            let ft = entry.file_type().ok();
            let is_symlink_dir = ft.as_ref().is_some_and(|t| t.is_symlink()) && path.is_dir();
            if path.is_dir() {
                if !recursive || is_symlink_dir || (skip_ignored && is_ignored_dir(&name)) {
                    continue;
                }
                children.push(path);
            } else {
                out.push(path);
            }
        }
        // Deterministic order (stack is LIFO, so push in reverse).
        children.sort_by(|a, b| b.cmp(a));
        stack.extend(children);
    }
    out.sort();
    out
}

fn dir_entry(path: &Path, depth: usize, max_depth: usize) -> Value {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    if path.is_dir() {
        let mut children = Vec::new();
        let mut truncated = false;
        if depth < max_depth {
            if let Ok(entries) = fs::read_dir(path) {
                let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                paths.sort();
                for child in paths {
                    if child.is_dir() && child.is_symlink() {
                        continue;
                    }
                    if child.is_dir() {
                        children.push(dir_entry(&child, depth + 1, max_depth));
                    } else {
                        let size = fs::metadata(&child).map(|m| m.len()).unwrap_or(0);
                        children.push(json!({
                            "name": child.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                            "path": child.display().to_string(),
                            "type": "file",
                            "size_bytes": size,
                        }));
                    }
                }
            }
        } else if fs::read_dir(path)
            .map(|mut it| it.next().is_some())
            .unwrap_or(false)
        {
            truncated = true;
        }
        json!({
            "name": name,
            "path": path.display().to_string(),
            "type": "directory",
            "truncated": truncated,
            "children": children,
        })
    } else {
        let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        json!({
            "name": name,
            "path": path.display().to_string(),
            "type": "file",
            "size_bytes": size,
        })
    }
}

fn directory_tree(
    root: &Path,
    max_depth: usize,
    pattern: Option<&str>,
    exclude: &[String],
) -> Result<Value, String> {
    if !root.is_dir() {
        return Err(format!("Not a directory: {}", root.display()));
    }
    let mut tree = dir_entry(root, 0, max_depth);
    if pattern.is_some() || !exclude.is_empty() {
        prune_tree(&mut tree, pattern, exclude);
    }
    Ok(json!({
        "root": root.display().to_string(),
        "max_depth": max_depth,
        "tree": tree,
    }))
}

fn keep(path: &str, name: &str, pattern: Option<&str>, exclude: &[String]) -> bool {
    if exclude
        .iter()
        .any(|e| glob_match(e, name) || glob_match(e, path))
    {
        return false;
    }
    match pattern {
        Some(p) => glob_match(p, name),
        None => true,
    }
}

fn prune_tree(node: &mut Value, pattern: Option<&str>, exclude: &[String]) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    let is_dir = obj.get("type").and_then(|v| v.as_str()) == Some("directory");
    if let Some(children) = obj.get_mut("children").and_then(|v| v.as_array_mut()) {
        for child in children.iter_mut() {
            prune_tree(child, pattern, exclude);
        }
        if is_dir {
            children.retain(|c| {
                let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let path = c.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let has_children = c
                    .get("children")
                    .and_then(|v| v.as_array())
                    .map(|a| !a.is_empty())
                    .unwrap_or(false);
                has_children || keep(path, name, pattern, exclude)
            });
        }
    }
}

fn create_directory(path: &Path, create_parents: bool, exist_ok: bool) -> Result<Value, String> {
    if path.exists() {
        if path.is_dir() {
            if exist_ok {
                return Ok(json!({
                    "path": path.display().to_string(),
                    "created": false,
                    "existed": true,
                }));
            }
            return Err(format!("Directory already exists: {}", path.display()));
        }
        return Err(format!(
            "Path exists and is not a directory: {}",
            path.display()
        ));
    }
    let result = if create_parents {
        fs::create_dir_all(path)
    } else {
        fs::create_dir(path)
    };
    result.map_err(|e| format!("Failed to create {}: {e}", path.display()))?;
    Ok(json!({
        "path": path.display().to_string(),
        "created": true,
        "existed": false,
    }))
}

fn remove_directory(path: &Path, recursive: bool) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("Directory does not exist: {}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!(
            "Path is not a directory (use file_ops delete for files): {}",
            path.display()
        ));
    }
    let result = if recursive {
        fs::remove_dir_all(path)
    } else {
        fs::remove_dir(path)
    };
    result.map_err(|e| {
        if recursive {
            format!("Failed to remove {}: {e}", path.display())
        } else {
            format!(
                "Failed to remove {} (directory not empty? pass recursive=true): {e}",
                path.display()
            )
        }
    })?;
    Ok(json!({
        "path": path.display().to_string(),
        "removed": true,
        "recursive": recursive,
    }))
}

fn is_empty_dir(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false)
}

fn collect_empty_dirs(root: &Path, recursive: bool, include_hidden: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if is_empty_dir(&dir) {
            out.push(dir.clone());
        }
        if !recursive {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !include_hidden && is_hidden_name(&name) {
                continue;
            }
            if path.is_dir() && !path.is_symlink() {
                stack.push(path);
            }
        }
    }
    out.sort();
    out
}

struct CopyStats {
    files_copied: usize,
    dirs_created: usize,
    bytes_copied: u64,
}

fn copy_tree_inner(
    src: &Path,
    dst: &Path,
    overwrite: bool,
    stats: &mut CopyStats,
) -> Result<(), String> {
    if src.is_symlink() && src.is_dir() {
        return Ok(());
    }
    if !dst.exists() {
        fs::create_dir_all(dst).map_err(|e| format!("Failed to create {}: {e}", dst.display()))?;
        stats.dirs_created += 1;
    }
    for entry in fs::read_dir(src)
        .map_err(|e| format!("Failed to read {}: {e}", src.display()))?
        .flatten()
    {
        let from = entry.path();
        let name = entry.file_name();
        let to = dst.join(&name);
        if from.is_dir() && !from.is_symlink() {
            copy_tree_inner(&from, &to, overwrite, stats)?;
        } else {
            if to.exists() && !overwrite {
                return Err(format!(
                    "Destination file exists (overwrite=false): {}",
                    to.display()
                ));
            }
            let bytes = fs::copy(&from, &to).map_err(|e| {
                format!("Failed to copy {} -> {}: {e}", from.display(), to.display())
            })?;
            stats.files_copied += 1;
            stats.bytes_copied += bytes;
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path, overwrite: bool) -> Result<Value, String> {
    if !src.is_dir() {
        return Err(format!("Source is not a directory: {}", src.display()));
    }
    if dst.exists() && !dst.is_dir() {
        return Err(format!("Destination is not a directory: {}", dst.display()));
    }
    let mut stats = CopyStats {
        files_copied: 0,
        dirs_created: 0,
        bytes_copied: 0,
    };
    copy_tree_inner(src, dst, overwrite, &mut stats)?;
    Ok(json!({
        "source": src.display().to_string(),
        "destination": dst.display().to_string(),
        "files_copied": stats.files_copied,
        "dirs_created": stats.dirs_created,
        "bytes_copied": stats.bytes_copied,
    }))
}

fn move_directory(src: &Path, dst: &Path, overwrite: bool) -> Result<Value, String> {
    if !src.is_dir() {
        return Err(format!("Source is not a directory: {}", src.display()));
    }
    if dst.exists() {
        if !overwrite {
            return Err(format!("Destination exists: {}", dst.display()));
        }
        if dst.is_dir() {
            fs::remove_dir_all(dst)
                .map_err(|e| format!("Failed to replace {}: {e}", dst.display()))?;
        } else {
            fs::remove_file(dst)
                .map_err(|e| format!("Failed to replace {}: {e}", dst.display()))?;
        }
    }
    if let Some(parent) = dst.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(json!({
            "source": src.display().to_string(),
            "destination": dst.display().to_string(),
            "moved": true,
            "method": "rename",
        })),
        Err(_) => {
            let mut stats = CopyStats {
                files_copied: 0,
                dirs_created: 0,
                bytes_copied: 0,
            };
            copy_tree_inner(src, dst, true, &mut stats)?;
            fs::remove_dir_all(src)
                .map_err(|e| format!("Copied but failed to remove source: {e}"))?;
            Ok(json!({
                "source": src.display().to_string(),
                "destination": dst.display().to_string(),
                "moved": true,
                "method": "copy+remove",
                "files_copied": stats.files_copied,
            }))
        }
    }
}

fn require_dir(path: &Path, op: &str) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!("Not a directory ({op}): {}", path.display()));
    }
    Ok(())
}

/// True when the operation mutates the filesystem (needs confirm + write mode).
pub fn is_mutating(op: &str) -> bool {
    matches!(
        op,
        "create_directory"
            | "mkdir"
            | "remove_directory"
            | "rmdir"
            | "copy_tree"
            | "move_directory"
            | "move"
    )
}

/// Dispatch one `dir_ops`-style operation. Confirm/read-only gates live in `dispatch`.
pub fn run(op: &str, args: &DirOpArgs) -> Result<Value, String> {
    let path = args
        .path
        .as_deref()
        .ok_or_else(|| format!("Missing 'path' for {op}"))?;
    match op {
        "list_directory" | "list" => {
            let depth = if args.max_depth == 0 { 2 } else { args.max_depth };
            fileops::fs_list(path, args.recursive, depth)
        }
        "create_directory" | "mkdir" => {
            create_directory(path, args.create_parents, args.exist_ok)
        }
        "remove_directory" | "rmdir" => remove_directory(path, args.recursive),
        "directory_tree" | "tree" => {
            let depth = if args.max_depth == 0 { 3 } else { args.max_depth };
            directory_tree(path, depth, args.pattern.as_deref(), &args.exclude_patterns)
        }
        "find_empty_directories" | "find_empty" => {
            require_dir(path, op)?;
            let dirs = collect_empty_dirs(path, args.recursive, args.include_hidden);
            Ok(json!({
                "path": path.display().to_string(),
                "count": dirs.len(),
                "empty_directories": dirs.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            }))
        }
        "copy_tree" => {
            let dst = args
                .destination_path
                .as_deref()
                .ok_or_else(|| "Missing 'destination_path' for copy_tree".to_string())?;
            copy_tree(path, dst, args.overwrite)
        }
        "move_directory" | "move" => {
            let dst = args
                .destination_path
                .as_deref()
                .ok_or_else(|| "Missing 'destination_path' for move_directory".to_string())?;
            move_directory(path, dst, args.overwrite)
        }
        other => Err(format!(
            "Unknown directory operation '{other}' (list_directory, create_directory, remove_directory, directory_tree, find_empty_directories, copy_tree, move_directory)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_match_supports_star_and_question() {
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "main.py"));
        assert!(glob_match("test_?", "test_a"));
        assert!(glob_match("*", "anything"));
    }

    #[test]
    fn tree_empty_dirs_and_copy_move_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let root = tmp.path().join("proj");
        assert!(fs::create_dir_all(root.join("sub/empty")).is_ok());
        assert!(fs::write(root.join("a.txt"), b"hello").is_ok());
        assert!(fs::write(root.join("sub/b.txt"), b"world").is_ok());

        let tree = run(
            "directory_tree",
            &DirOpArgs {
                operation: "directory_tree".into(),
                path: Some(root.clone()),
                max_depth: 3,
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| json!({}));
        assert_eq!(tree["tree"]["type"], json!("directory"));

        let empty = run(
            "find_empty_directories",
            &DirOpArgs {
                operation: "find_empty_directories".into(),
                path: Some(root.clone()),
                recursive: true,
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| json!({}));
        assert_eq!(empty["count"], json!(1));

        let dst = tmp.path().join("copied");
        let copied = run(
            "copy_tree",
            &DirOpArgs {
                operation: "copy_tree".into(),
                path: Some(root.clone()),
                destination_path: Some(dst.clone()),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| json!({}));
        assert_eq!(copied["files_copied"], json!(2));
        assert!(dst.join("sub/b.txt").is_file());

        let moved = tmp.path().join("moved");
        let mv = run(
            "move_directory",
            &DirOpArgs {
                operation: "move_directory".into(),
                path: Some(dst.clone()),
                destination_path: Some(moved.clone()),
                ..Default::default()
            },
        )
        .unwrap_or_else(|_| json!({}));
        assert_eq!(mv["moved"], json!(true));
        assert!(moved.join("a.txt").is_file());
        assert!(!dst.exists());
    }
}
