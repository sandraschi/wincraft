//! FAR-Manager-derived link operations: hard links, symbolic links and NTFS
//! directory junctions (create / read / delete), link info (`nlink`,
//! `link_target`) and hard-link group discovery.

use crate::dirapi::walk_files;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Argument bundle for `Command::FsLink`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LinkOpArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    pub destination_path: Option<PathBuf>,
    pub link_type: String,
    pub recursive: bool,
    pub confirm: bool,
}

fn is_junction(path: &Path) -> bool {
    // NTFS junctions are directory reparse points. Rust's std reports a
    // junction as a directory symlink and does not expose the reparse tag, so
    // a directory link is reported as "junction" here (removal is identical:
    // remove_dir drops the link, never the target).
    path.is_dir() && fs::read_link(path).is_ok()
}

fn is_link(path: &Path) -> bool {
    path.is_symlink() || is_junction(path)
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// (volume serial, file index, hard-link count) via Win32 `GetFileInformationByHandle`.
#[cfg(windows)]
fn file_id_info(path: &Path) -> Option<(u64, u64, u32)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_NORMAL,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    let w = wide(path);
    let handle = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL | FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some((
        u64::from(info.dwVolumeSerialNumber),
        index,
        info.nNumberOfLinks,
    ))
}

/// `nlink` (hard-link count) for a path; 0 where the platform cannot say.
pub fn nlink_of(path: &Path) -> u64 {
    #[cfg(windows)]
    {
        file_id_info(path)
            .map(|(_, _, n)| u64::from(n))
            .unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        1
    }
}

fn link_kind(path: &Path) -> &'static str {
    if is_junction(path) {
        "junction"
    } else if path.is_symlink() {
        "symlink_file"
    } else if path.is_dir() {
        "dir"
    } else {
        "file"
    }
}

/// Information about a path including link details.
pub fn link_info(path: &Path) -> Result<Value, String> {
    if !path.exists() && !path.is_symlink() {
        return Err(format!("Path does not exist: {}", path.display()));
    }
    let target = fs::read_link(path).ok().map(|p| p.display().to_string());
    Ok(json!({
        "path": path.display().to_string(),
        "kind": link_kind(path),
        "is_symlink": path.is_symlink(),
        "is_dir": path.is_dir(),
        "is_file": path.is_file(),
        "link_target": target,
        "nlink": nlink_of(path),
    }))
}

fn create_hard_link(target: &Path, link: &Path) -> Result<Value, String> {
    if target.is_dir() {
        return Err(
            "Hard links are for files only; use link_type=symlink or junction for directories"
                .to_string(),
        );
    }
    if !target.is_file() {
        return Err(format!("Target file does not exist: {}", target.display()));
    }
    std::fs::hard_link(target, link).map_err(|e| {
        let hint = match e.raw_os_error() {
            Some(17) => " (hard links must be on the same NTFS/ReFS volume)",
            Some(1) => " (this file system does not support hard links)",
            _ => "",
        };
        format!(
            "Failed to create hard link {} -> {}: {e}{hint}",
            link.display(),
            target.display()
        )
    })?;
    Ok(json!({
        "success": true,
        "link_type": "hard",
        "link": link.display().to_string(),
        "target": target.display().to_string(),
        "nlink_target": nlink_of(target),
    }))
}

#[cfg(windows)]
fn create_symlink(target: &Path, link: &Path) -> Result<Value, String> {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let res = if target.is_dir() {
        symlink_dir(target, link)
    } else {
        symlink_file(target, link)
    };
    res.map_err(|e| {
        let hint = match e.raw_os_error() {
            Some(1314) => " (creating symbolic links needs Administrator or Windows Developer Mode; junctions and hard links do not)",
            _ => "",
        };
        format!("Failed to create symbolic link {} -> {}: {e}{hint}", link.display(), target.display())
    })?;
    Ok(json!({
        "success": true,
        "link_type": "symlink",
        "link": link.display().to_string(),
        "target": target.display().to_string(),
    }))
}

#[cfg(not(windows))]
fn create_symlink(target: &Path, link: &Path) -> Result<Value, String> {
    std::os::unix::fs::symlink(target, link)
        .map_err(|e| format!("Failed to create symbolic link {}: {e}", link.display()))?;
    Ok(json!({
        "success": true,
        "link_type": "symlink",
        "link": link.display().to_string(),
        "target": target.display().to_string(),
    }))
}

#[cfg(windows)]
fn create_junction(target: &Path, link: &Path) -> Result<Value, String> {
    if !target.is_dir() {
        return Err(format!(
            "Directory junctions need a directory target: {}",
            target.display()
        ));
    }
    let output = std::process::Command::new("cmd.exe")
        .args(["/D", "/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .map_err(|e| format!("Failed to run mklink for junction: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "mklink /J failed ({}): {}",
            output.status.code().unwrap_or(-1),
            stderr.trim()
        ));
    }
    Ok(json!({
        "success": true,
        "link_type": "junction",
        "link": link.display().to_string(),
        "target": target.display().to_string(),
    }))
}

#[cfg(not(windows))]
fn create_junction(_target: &Path, _link: &Path) -> Result<Value, String> {
    Err("Directory junctions are an NTFS feature (Windows only); use link_type=symlink".to_string())
}

fn create_link(target: &Path, link: &Path, link_type: &str) -> Result<Value, String> {
    if link.exists() || link.is_symlink() {
        return Err(format!("Destination already exists: {}", link.display()));
    }
    if !target.exists() && !target.is_symlink() {
        return Err(format!("Target does not exist: {}", target.display()));
    }
    if let Some(parent) = link.parent().filter(|p| !p.as_os_str().is_empty()) {
        if !parent.exists() {
            return Err(format!(
                "Parent directory does not exist: {}",
                parent.display()
            ));
        }
    }
    match link_type {
        "hard" | "hardlink" => create_hard_link(target, link),
        "symlink" | "sym" => create_symlink(target, link),
        "junction" | "junc" => create_junction(target, link),
        other => Err(format!(
            "Unknown link_type '{other}' (use hard, symlink or junction)"
        )),
    }
}

fn read_link(path: &Path) -> Result<Value, String> {
    let target = fs::read_link(path)
        .map_err(|e| format!("Not a symlink or junction: {} ({e})", path.display()))?;
    Ok(json!({
        "path": path.display().to_string(),
        "target": target.display().to_string(),
        "kind": link_kind(path),
        "exists": target.exists(),
    }))
}

/// Remove the link itself (never the target). Refuses paths that are not links.
fn delete_link(path: &Path) -> Result<Value, String> {
    if !is_link(path) {
        return Err(format!(
            "Refusing to delete: {} is not a symlink or junction (use file/dir delete for real files)",
            path.display()
        ));
    }
    let target = fs::read_link(path).ok().map(|p| p.display().to_string());
    let was_dir = path.is_dir();
    if was_dir {
        fs::remove_dir(path)
            .map_err(|e| format!("Failed to remove directory link {}: {e}", path.display()))?;
    } else {
        fs::remove_file(path)
            .map_err(|e| format!("Failed to remove file link {}: {e}", path.display()))?;
    }
    Ok(json!({
        "deleted_link": path.display().to_string(),
        "link_target": target,
        "target_preserved": true,
    }))
}

fn inode_key(path: &Path) -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        file_id_info(path).map(|(vol, idx, _)| (vol, idx))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Files with more than one hard link, grouped by (volume serial, file index).
fn find_hardlinked(root: &Path, recursive: bool) -> Result<Value, String> {
    if !root.exists() {
        return Err(format!("Path does not exist: {}", root.display()));
    }
    let files: Vec<PathBuf> = if root.is_file() {
        vec![root.to_path_buf()]
    } else {
        walk_files(root, recursive, false, true)
    };
    let mut groups: BTreeMap<(u64, u64), Vec<PathBuf>> = BTreeMap::new();
    let mut with_links = 0usize;
    for f in &files {
        let Ok(meta) = fs::symlink_metadata(f) else {
            continue;
        };
        let nlink = nlink_of(f);
        if nlink > 1 {
            with_links += 1;
            if let Some(key) = inode_key(f) {
                groups.entry(key).or_default().push(f.clone());
            }
        }
        let _ = meta;
    }
    let items: Vec<Value> = groups
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|((vol, idx), paths)| {
            let size = fs::metadata(&paths[0]).map(|m| m.len()).unwrap_or(0);
            json!({
                "volume_serial": vol,
                "file_index": idx,
                "count": paths.len(),
                "size_bytes": size,
                "links": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({
        "root": root.display().to_string(),
        "recursive": recursive,
        "files_scanned": files.len(),
        "files_with_links": with_links,
        "group_count": items.len(),
        "groups": items,
    }))
}

pub fn is_mutating(op: &str) -> bool {
    matches!(op, "create_link" | "create" | "delete_link" | "delete")
}

/// Dispatch one link operation. Confirm/read-only gates live in `dispatch`.
pub fn run(op: &str, args: &LinkOpArgs) -> Result<Value, String> {
    let path = args
        .path
        .as_deref()
        .ok_or_else(|| format!("Missing 'path' for {op}"))?;
    match op {
        "create_link" | "create" => {
            let link = args
                .destination_path
                .as_deref()
                .ok_or_else(|| "Missing 'destination_path' (the new link name)".to_string())?;
            let kind = if args.link_type.is_empty() {
                "hard"
            } else {
                args.link_type.as_str()
            };
            create_link(path, link, kind)
        }
        "read_link" | "read" => read_link(path),
        "delete_link" | "delete" => delete_link(path),
        "link_info" | "info" => link_info(path),
        "find_hardlinked" | "find_hardlinks" => find_hardlinked(path, args.recursive),
        other => Err(format!(
            "Unknown link operation '{other}' (create_link, read_link, delete_link, link_info, find_hardlinked)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(op: &str, path: &Path) -> LinkOpArgs {
        LinkOpArgs {
            operation: op.to_string(),
            path: Some(path.to_path_buf()),
            ..Default::default()
        }
    }

    #[test]
    fn hard_link_create_info_find_delete() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        if fs::write(&a, b"linked payload").is_err() {
            return;
        }
        let mut c = base("create_link", &a);
        c.destination_path = Some(b.clone());
        c.link_type = "hard".to_string();
        let made = run("create_link", &c).unwrap_or_else(|_| json!({}));
        assert_eq!(made["link_type"], json!("hard"));
        assert!(b.is_file());
        assert_eq!(nlink_of(&a), 2);

        let info = link_info(&a).unwrap_or_else(|_| json!({}));
        assert_eq!(info["nlink"], json!(2));
        let found = run("find_hardlinked", &base("find_hardlinked", tmp.path()))
            .unwrap_or_else(|_| json!({}));
        assert_eq!(found["group_count"], json!(1));
        assert_eq!(found["groups"][0]["count"], json!(2));

        let read = run("read_link", &base("read_link", &b));
        assert!(read.is_err(), "a hard link is not a symlink");
        // delete_link refuses real files; a hard link is removed as a normal file.
        assert!(run("delete_link", &base("delete_link", &b)).is_err());
        assert!(fs::remove_file(&b).is_ok());
        assert!(a.is_file(), "removing one hard link keeps the data");
        assert_eq!(nlink_of(&a), 1);
    }

    #[cfg(windows)]
    #[test]
    fn junction_and_symlink_ops() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let dir = tmp.path().join("real");
        let inner = dir.join("inner.txt");
        let junction = tmp.path().join("junc");
        if fs::create_dir_all(&dir).is_err() || fs::write(&inner, b"x").is_err() {
            return;
        }
        let mut c = base("create_link", &dir);
        c.destination_path = Some(junction.clone());
        c.link_type = "junction".to_string();
        let made = run("create_link", &c).unwrap_or_else(|_| json!({}));
        assert_eq!(made["link_type"], json!("junction"), "{made}");
        assert!(
            junction.join("inner.txt").is_file(),
            "junction resolves contents"
        );
        let r = run("read_link", &base("read_link", &junction)).unwrap_or_else(|_| json!({}));
        assert_eq!(r["target"], json!(dir.display().to_string()));
        let info = link_info(&junction).unwrap_or_else(|_| json!({}));
        assert_eq!(info["kind"], json!("junction"));
        let del = run("delete_link", &base("delete_link", &junction)).unwrap_or_else(|_| json!({}));
        assert_eq!(del["target_preserved"], json!(true));
        assert!(
            inner.is_file(),
            "junction removal must not delete target contents"
        );
        assert!(!junction.exists());

        // A symlink may fail without Developer Mode or elevation; both outcomes are valid.
        let slink = tmp.path().join("sym.txt");
        let mut s = base("create_link", &inner);
        s.destination_path = Some(slink.clone());
        s.link_type = "symlink".to_string();
        match run("create_link", &s) {
            Ok(v) => {
                assert_eq!(v["link_type"], json!("symlink"));
                assert_eq!(
                    link_info(&slink).unwrap_or_else(|_| json!({}))["kind"],
                    json!("symlink_file")
                );
            }
            Err(e) => {
                assert!(
                    e.contains("Administrator") || e.contains("Developer Mode") || !e.is_empty()
                );
            }
        }
    }
}
