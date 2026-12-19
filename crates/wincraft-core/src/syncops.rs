//! Folder/disk sync planned from a tree compare: update, mirror, two-way.
//! Dry-run is the default at the MCP/CLI boundary; applying copies with a
//! timestamped `.bak` of any overwritten file and lists mirror deletions first.

use crate::farops::{
    collect_tree_filtered, entries_differ, mtime_secs, newer_side, normalize_compare_mode,
    CompareTreesArgs,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncArgs {
    pub path: Option<PathBuf>,
    pub path2: Option<PathBuf>,
    /// `update` | `mirror` | `two_way`
    pub sync_mode: String,
    /// Compare criterion: `size` | `mtime` | `hash`
    pub mode: String,
    pub recursive: bool,
    pub include: Option<String>,
    pub exclude: Option<String>,
    pub slack_secs: u64,
    pub dry_run: bool,
    pub confirm: bool,
}

impl Default for SyncArgs {
    fn default() -> Self {
        Self {
            path: None,
            path2: None,
            sync_mode: "update".to_string(),
            mode: "mtime".to_string(),
            recursive: true,
            include: None,
            exclude: None,
            slack_secs: 0,
            dry_run: true,
            confirm: false,
        }
    }
}

fn require_dir<'a>(p: &'a Option<PathBuf>, what: &str) -> Result<&'a Path, String> {
    let path = p.as_deref().ok_or_else(|| format!("Missing '{what}'"))?;
    if !path.is_dir() {
        return Err(format!("Not a directory: {}", path.display()));
    }
    Ok(path)
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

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

fn copy_path(src: &Path, dest: &Path) -> Result<u64, String> {
    if src.is_dir() {
        fs::create_dir_all(dest)
            .map_err(|e| format!("Failed to create {}: {e}", dest.display()))?;
        return Ok(0);
    }
    if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let _ = backup_existing(dest)?;
    fs::copy(src, dest).map_err(|e| {
        format!(
            "Failed to copy {} -> {}: {e}",
            src.display(),
            dest.display()
        )
    })
}

fn delete_path(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| format!("Failed to delete {}: {e}", path.display()))
    } else if path.exists() {
        let _ = backup_existing(path)?;
        fs::remove_file(path).map_err(|e| format!("Failed to delete {}: {e}", path.display()))
    } else {
        Ok(())
    }
}

fn depth_of(rel: &str) -> usize {
    Path::new(rel).components().count()
}

/// Plan and optionally apply a folder sync.
pub fn sync_trees(args: &SyncArgs) -> Result<Value, String> {
    let left = require_dir(&args.path, "path")?;
    let right = require_dir(&args.path2, "path2")?;
    let sync_mode = match args.sync_mode.as_str() {
        "" | "update" => "update",
        "mirror" => "mirror",
        "two_way" | "two-way" | "twoway" => "two_way",
        other => {
            return Err(format!(
                "Unknown sync mode '{other}' (update, mirror, two_way)"
            ))
        }
    };
    let compare_mode = normalize_compare_mode(&args.mode)?;
    let include = args.include.as_deref();
    let exclude = args.exclude.as_deref();
    let lmap = collect_tree_filtered(left, args.recursive, include, exclude);
    let rmap = collect_tree_filtered(right, args.recursive, include, exclude);

    let mut deletes: Vec<Value> = Vec::new();
    let mut copies: Vec<Value> = Vec::new();
    let mut skips: Vec<Value> = Vec::new();

    let mut rels: Vec<String> = lmap.keys().chain(rmap.keys()).cloned().collect();
    rels.sort();
    rels.dedup();

    for rel in &rels {
        match (lmap.get(rel), rmap.get(rel)) {
            (Some(lentry), None) => {
                copies.push(json!({
                    "action": "copy",
                    "direction": "left_to_right",
                    "path": rel,
                    "is_dir": lentry.is_dir,
                    "reason": "only_in_left",
                }));
            }
            (None, Some(rentry)) => match sync_mode {
                "mirror" => {
                    deletes.push(json!({
                        "action": "delete",
                        "side": "right",
                        "path": rel,
                        "is_dir": rentry.is_dir,
                        "reason": "only_in_right",
                    }));
                }
                "two_way" => {
                    copies.push(json!({
                        "action": "copy",
                        "direction": "right_to_left",
                        "path": rel,
                        "is_dir": rentry.is_dir,
                        "reason": "only_in_right",
                    }));
                }
                _ => {
                    skips.push(json!({
                        "action": "skip",
                        "path": rel,
                        "reason": "only_in_right_kept_by_update",
                    }));
                }
            },
            (Some(lentry), Some(rentry)) => {
                if !entries_differ(
                    compare_mode,
                    left,
                    right,
                    rel,
                    lentry,
                    rentry,
                    args.slack_secs,
                ) {
                    continue;
                }
                let side = newer_side(
                    mtime_secs(&lentry.meta),
                    mtime_secs(&rentry.meta),
                    args.slack_secs,
                );
                match sync_mode {
                    "update" | "mirror" => {
                        if sync_mode == "update" && side == "newer_right" {
                            skips.push(json!({
                                "action": "skip",
                                "path": rel,
                                "reason": "newer_right",
                            }));
                        } else {
                            copies.push(json!({
                                "action": "copy",
                                "direction": "left_to_right",
                                "path": rel,
                                "is_dir": lentry.is_dir,
                                "reason": if side == "newer_left" { "newer_left" } else { "different" },
                            }));
                        }
                    }
                    _ => match side {
                        "newer_left" => copies.push(json!({
                            "action": "copy",
                            "direction": "left_to_right",
                            "path": rel,
                            "is_dir": lentry.is_dir,
                            "reason": "newer_left",
                        })),
                        "newer_right" => copies.push(json!({
                            "action": "copy",
                            "direction": "right_to_left",
                            "path": rel,
                            "is_dir": rentry.is_dir,
                            "reason": "newer_right",
                        })),
                        _ => skips.push(json!({
                            "action": "skip",
                            "path": rel,
                            "reason": "conflict_same_time",
                        })),
                    },
                }
            }
            (None, None) => {}
        }
    }

    // Mirror deletions listed first so a dry-run shows destructive steps up front.
    let mut plan: Vec<Value> = Vec::new();
    plan.extend(deletes.iter().cloned());
    plan.extend(copies.iter().cloned());
    plan.extend(skips.iter().cloned());

    let summary = json!({
        "left": left.display().to_string(),
        "right": right.display().to_string(),
        "sync_mode": sync_mode,
        "mode": compare_mode,
        "dry_run": args.dry_run,
        "delete_count": deletes.len(),
        "copy_count": copies.len(),
        "skip_count": skips.len(),
        "deletes": deletes,
        "copies": copies,
        "skips": skips,
        "plan": plan,
    });

    if args.dry_run {
        return Ok(summary);
    }

    let mut copied = 0usize;
    let mut deleted = 0usize;
    // Copies first (dirs shallow-to-deep), then deletes (deep-to-shallow).
    let mut copy_ops = copies.clone();
    copy_ops.sort_by(|a, b| {
        let pa = a.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let pb = b.get("path").and_then(|v| v.as_str()).unwrap_or("");
        depth_of(pa).cmp(&depth_of(pb)).then(pa.cmp(pb))
    });
    for item in &copy_ops {
        let rel = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let dir = item.get("direction").and_then(|v| v.as_str()).unwrap_or("");
        let (src_root, dst_root) = if dir == "right_to_left" {
            (right, left)
        } else {
            (left, right)
        };
        copy_path(&src_root.join(rel), &dst_root.join(rel))?;
        copied += 1;
    }
    let mut del_ops = deletes.clone();
    del_ops.sort_by(|a, b| {
        let pa = a.get("path").and_then(|v| v.as_str()).unwrap_or("");
        let pb = b.get("path").and_then(|v| v.as_str()).unwrap_or("");
        depth_of(pb).cmp(&depth_of(pa)).then(pa.cmp(pb))
    });
    for item in &del_ops {
        let rel = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
        delete_path(&right.join(rel))?;
        deleted += 1;
    }

    Ok(json!({
        "left": left.display().to_string(),
        "right": right.display().to_string(),
        "sync_mode": sync_mode,
        "mode": compare_mode,
        "dry_run": false,
        "copied": copied,
        "deleted": deleted,
        "skipped": skips.len(),
        "delete_count": deletes.len(),
        "copy_count": copies.len(),
        "skip_count": skips.len(),
        "plan": summary.get("plan").cloned().unwrap_or(json!([])),
    }))
}

/// Compare args helper so callers can reuse the same filter set.
pub fn compare_args_from_sync(args: &SyncArgs) -> CompareTreesArgs {
    CompareTreesArgs {
        path: args.path.clone(),
        path2: args.path2.clone(),
        mode: args.mode.clone(),
        recursive: args.recursive,
        max_results: 500,
        include: args.include.clone(),
        exclude: args.exclude.clone(),
        slack_secs: args.slack_secs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_update_dry_run_then_apply_and_mirror_lists_deletes() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let l = tmp.path().join("L");
        let r = tmp.path().join("R");
        assert!(fs::create_dir_all(&l).is_ok());
        assert!(fs::create_dir_all(&r).is_ok());
        assert!(fs::write(l.join("keep.txt"), b"same").is_ok());
        assert!(fs::write(r.join("keep.txt"), b"same").is_ok());
        assert!(fs::write(l.join("new.txt"), b"from-left").is_ok());
        assert!(fs::write(r.join("extra.txt"), b"right-only").is_ok());

        let mut args = SyncArgs {
            path: Some(l.clone()),
            path2: Some(r.clone()),
            sync_mode: "update".into(),
            mode: "size".into(),
            dry_run: true,
            ..Default::default()
        };
        let preview = sync_trees(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(preview["copy_count"], json!(1));
        assert_eq!(preview["delete_count"], json!(0));
        assert!(!r.join("new.txt").exists());
        assert!(r.join("extra.txt").is_file());

        args.dry_run = false;
        args.confirm = true;
        let applied = sync_trees(&args).unwrap_or_else(|_| json!({}));
        assert_eq!(applied["copied"], json!(1));
        assert_eq!(
            fs::read(r.join("new.txt")).unwrap_or_default(),
            b"from-left"
        );
        assert!(r.join("extra.txt").is_file(), "update keeps right orphans");

        let mirror = SyncArgs {
            path: Some(l),
            path2: Some(r.clone()),
            sync_mode: "mirror".into(),
            mode: "size".into(),
            dry_run: true,
            ..Default::default()
        };
        let plan = sync_trees(&mirror).unwrap_or_else(|_| json!({}));
        assert_eq!(plan["delete_count"], json!(1));
        assert_eq!(plan["plan"][0]["action"], json!("delete"));
        assert!(
            r.join("extra.txt").is_file(),
            "mirror dry-run deletes nothing"
        );
    }
}
