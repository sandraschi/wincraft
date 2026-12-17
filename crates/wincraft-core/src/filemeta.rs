//! Windows file metadata: attributes (`GetFileAttributesW` / `SetFileAttributesW`)
//! and timestamps (`GetFileTime` / `SetFileTime`), with RFC 3339 UTC strings.
//!
//! Ported from `windows-operations-mcp` (`tools/file_operations/attributes.py`
//! and `dates.py`) into the WinCraft command bus.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Attribute names accepted by get/set, mapped to Win32 `FILE_ATTRIBUTE_*` flags.
pub const ATTRIBUTE_NAMES: [(&str, u32); 7] = [
    ("readonly", 0x0001),
    ("hidden", 0x0002),
    ("system", 0x0004),
    ("archive", 0x0020),
    ("temporary", 0x0100),
    ("offline", 0x1000),
    ("encrypted", 0x4000),
];

/// 100-nanosecond intervals between 1601-01-01 and 1970-01-01.
const FILETIME_EPOCH_OFFSET: i64 = 116_444_736_000_000_000;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0080;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const INVALID_ATTRIBUTES: u32 = u32::MAX;

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn attr_flags(raw: u32) -> Value {
    let mut map = serde_json::Map::new();
    for (name, flag) in ATTRIBUTE_NAMES {
        map.insert(name.to_string(), json!(raw & flag != 0));
    }
    Value::Object(map)
}

/// Read attributes for a file or directory.
pub fn get_attributes(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetFileAttributesW;
        let w = wide(path);
        let raw = unsafe { GetFileAttributesW(w.as_ptr()) };
        if raw == INVALID_ATTRIBUTES {
            return Err(format!(
                "GetFileAttributesW failed for {}: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(attributes_payload(path, raw))
    }
    #[cfg(not(windows))]
    {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
        let mut raw = 0u32;
        if meta.permissions().readonly() {
            raw |= 0x0001;
        }
        Ok(attributes_payload(path, raw))
    }
}

fn attributes_payload(path: &Path, raw: u32) -> Value {
    let meta = std::fs::symlink_metadata(path).ok();
    json!({
        "path": path.display().to_string(),
        "exists": true,
        "is_dir": path.is_dir(),
        "is_file": path.is_file(),
        "is_symlink": path.is_symlink(),
        "size_bytes": if path.is_file() { meta.map(|m| m.len()).unwrap_or(0) } else { 0 },
        "raw_flags": raw,
        "attributes": attr_flags(raw),
    })
}

/// Apply only the attributes named in `changes` (True sets, False clears).
pub fn set_attributes(path: &Path, changes: &BTreeMap<String, bool>) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    for name in changes.keys() {
        if !ATTRIBUTE_NAMES.iter().any(|(n, _)| n == name) {
            let valid: Vec<&str> = ATTRIBUTE_NAMES.iter().map(|(n, _)| *n).collect();
            return Err(format!(
                "Unknown attribute '{name}' (valid: {})",
                valid.join(", ")
            ));
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW};
        let w = wide(path);
        let mut raw = unsafe { GetFileAttributesW(w.as_ptr()) };
        if raw == INVALID_ATTRIBUTES {
            return Err(format!(
                "GetFileAttributesW failed for {}: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        for (name, value) in changes {
            if let Some((_, flag)) = ATTRIBUTE_NAMES.iter().find(|(n, _)| n == name) {
                if *value {
                    raw |= flag;
                } else {
                    raw &= !flag;
                }
            }
        }
        if raw == 0 {
            raw = FILE_ATTRIBUTE_NORMAL;
        }
        let ok = unsafe { SetFileAttributesW(w.as_ptr(), raw) };
        if ok == 0 {
            return Err(format!(
                "SetFileAttributesW failed for {}: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        get_attributes(path)
    }
    #[cfg(not(windows))]
    {
        if let Some(ro) = changes.get("readonly") {
            let meta = std::fs::metadata(path)
                .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
            let mut perms = meta.permissions();
            perms.set_readonly(*ro);
            std::fs::set_permissions(path, perms)
                .map_err(|e| format!("Failed to set permissions: {e}"))?;
        }
        for name in changes.keys() {
            if name != "readonly" {
                return Err(format!(
                    "Attribute '{name}' is only supported on Windows NTFS"
                ));
            }
        }
        Ok(attributes_payload(path, 0))
    }
}

fn filetime_to_rfc3339(ft: u64) -> String {
    let ticks = ft as i64 - FILETIME_EPOCH_OFFSET;
    let secs = ticks.div_euclid(10_000_000);
    let nanos = (ticks.rem_euclid(10_000_000) * 100) as u32;
    match DateTime::<Utc>::from_timestamp(secs, nanos) {
        Some(dt) => dt.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        None => format!("invalid-filetime:{ft}"),
    }
}

/// Parse an RFC 3339 timestamp, or a naive `YYYY-MM-DD HH:MM:SS` / `YYYY-MM-DDTHH:MM:SS`
/// string read as local time, into a Windows FILETIME (100 ns ticks since 1601).
pub fn rfc3339_to_filetime(raw: &str) -> Result<u64, String> {
    let text = raw.trim();
    let (secs, nanos): (i64, u32) = if let Ok(dt) = DateTime::parse_from_rfc3339(text) {
        (dt.timestamp(), dt.timestamp_subsec_nanos())
    } else {
        let naive = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
            .or_else(|_| NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S"))
            .map_err(|_| {
                format!("Invalid timestamp '{raw}' (use RFC 3339 like 2026-12-17T01:00:00Z or 'YYYY-MM-DD HH:MM:SS')")
            })?;
        match Local.from_local_datetime(&naive).single() {
            Some(local) => (local.timestamp(), local.timestamp_subsec_nanos()),
            None => return Err(format!("Ambiguous local timestamp '{raw}'")),
        }
    };
    let ticks = secs
        .checked_mul(10_000_000)
        .and_then(|v| v.checked_add(i64::from(nanos) / 100))
        .and_then(|v| v.checked_add(FILETIME_EPOCH_OFFSET))
        .ok_or_else(|| format!("Timestamp out of range: {raw}"))?;
    if ticks < 0 {
        return Err(format!("Timestamp before 1601 is invalid: {raw}"));
    }
    Ok(ticks as u64)
}

/// Read created / modified / accessed timestamps as RFC 3339 UTC strings.
pub fn get_dates(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, GetFileTime, FILE_ATTRIBUTE_NORMAL, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
            FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        let w = wide(path);
        let handle = unsafe {
            CreateFileW(
                w.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_BACKUP_SEMANTICS,
                std::ptr::null_mut(),
            )
        };
        if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(format!(
                "Failed to open {} for reading dates: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        let mut created = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut accessed = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut modified = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let ok = unsafe { GetFileTime(handle, &mut created, &mut accessed, &mut modified) };
        let err = if ok == 0 {
            Some(std::io::Error::last_os_error())
        } else {
            None
        };
        unsafe { CloseHandle(handle) };
        if let Some(e) = err {
            return Err(format!("GetFileTime failed for {}: {e}", path.display()));
        }
        let joined =
            |ft: FILETIME| (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
        Ok(json!({
            "path": path.display().to_string(),
            "created": filetime_to_rfc3339(joined(created)),
            "modified": filetime_to_rfc3339(joined(modified)),
            "accessed": filetime_to_rfc3339(joined(accessed)),
        }))
    }
    #[cfg(not(windows))]
    {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
        let fmt = |t: std::io::Result<std::time::SystemTime>| {
            t.map(|s| {
                let dt: DateTime<Utc> = s.into();
                dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
            })
            .unwrap_or_else(|_| "unknown".to_string())
        };
        Ok(json!({
            "path": path.display().to_string(),
            "created": fmt(meta.created()),
            "modified": fmt(meta.modified()),
            "accessed": fmt(meta.accessed()),
        }))
    }
}

/// Set any of created / modified / accessed; `None` leaves that stamp unchanged.
pub fn set_dates(
    path: &Path,
    created: Option<&str>,
    modified: Option<&str>,
    accessed: Option<&str>,
) -> Result<Value, String> {
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    if created.is_none() && modified.is_none() && accessed.is_none() {
        return Err("Nothing to set: pass created, modified or accessed".to_string());
    }
    let want_created = created.map(rfc3339_to_filetime).transpose()?;
    let want_modified = modified.map(rfc3339_to_filetime).transpose()?;
    let want_accessed = accessed.map(rfc3339_to_filetime).transpose()?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, GetFileTime, SetFileTime, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ,
            FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES, OPEN_EXISTING,
        };
        let w = wide(path);
        let handle = unsafe {
            CreateFileW(
                w.as_ptr(),
                FILE_WRITE_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_BACKUP_SEMANTICS,
                std::ptr::null_mut(),
            )
        };
        if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(format!(
                "Failed to open {} for writing dates (readonly file or no permission?): {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        let mut current_c = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut current_a = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut current_m = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let got = unsafe { GetFileTime(handle, &mut current_c, &mut current_a, &mut current_m) };
        if got == 0 {
            let e = std::io::Error::last_os_error();
            unsafe { CloseHandle(handle) };
            return Err(format!("GetFileTime failed for {}: {e}", path.display()));
        }
        let mk = |ft: u64| FILETIME {
            dwLowDateTime: (ft & 0xFFFF_FFFF) as u32,
            dwHighDateTime: (ft >> 32) as u32,
        };
        let new_c = want_created.map_or(current_c, mk);
        let new_m = want_modified.map_or(current_m, mk);
        let new_a = want_accessed.map_or(current_a, mk);
        let ok = unsafe { SetFileTime(handle, &new_c, &new_a, &new_m) };
        let err = if ok == 0 {
            Some(std::io::Error::last_os_error())
        } else {
            None
        };
        unsafe { CloseHandle(handle) };
        if let Some(e) = err {
            return Err(format!("SetFileTime failed for {}: {e}", path.display()));
        }
        get_dates(path)
    }
    #[cfg(not(windows))]
    {
        if want_created.is_some() {
            return Err("Setting the creation date is only supported on Windows".to_string());
        }
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?;
        let mut times = std::fs::FileTimes::new();
        if let Some(ms) = modified {
            let dt = DateTime::parse_from_rfc3339(ms)
                .map_err(|_| format!("Invalid modified timestamp '{ms}'"))?;
            let st: std::time::SystemTime = dt.into();
            times = times.set_modified(st);
        }
        if let Some(as_) = accessed {
            let dt = DateTime::parse_from_rfc3339(as_)
                .map_err(|_| format!("Invalid accessed timestamp '{as_}'"))?;
            let st: std::time::SystemTime = dt.into();
            times = times.set_accessed(st);
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
        file.set_times(times)
            .map_err(|e| format!("Failed to set file times: {e}"))?;
        let _ = meta;
        get_dates(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_round_trip_epoch() {
        let ft = rfc3339_to_filetime("1970-01-01T00:00:00Z").unwrap_or(0);
        assert_eq!(ft, FILETIME_EPOCH_OFFSET as u64);
        assert_eq!(filetime_to_rfc3339(ft), "1970-01-01T00:00:00Z");
        assert!(rfc3339_to_filetime("not a date").is_err());
    }

    #[test]
    fn attributes_round_trip_on_temp_file() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("attrs.txt");
        assert!(std::fs::write(&file, b"x").is_ok());
        let before = get_attributes(&file).unwrap_or_else(|_| json!({}));
        assert_eq!(before["exists"], json!(true));
        #[cfg(windows)]
        {
            let mut changes = BTreeMap::new();
            changes.insert("hidden".to_string(), true);
            let set = set_attributes(&file, &changes).unwrap_or_else(|_| json!({}));
            assert_eq!(set["attributes"]["hidden"], json!(true));
            let mut undo = BTreeMap::new();
            undo.insert("hidden".to_string(), false);
            let cleared = set_attributes(&file, &undo).unwrap_or_else(|_| json!({}));
            assert_eq!(cleared["attributes"]["hidden"], json!(false));
        }
        let mut bad = BTreeMap::new();
        bad.insert("bogus".to_string(), true);
        assert!(set_attributes(&file, &bad).is_err());
    }

    #[test]
    fn dates_round_trip_on_temp_file() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("dates.txt");
        assert!(std::fs::write(&file, b"x").is_ok());
        let got = get_dates(&file).unwrap_or_else(|_| json!({}));
        assert!(got["modified"].as_str().is_some());
        #[cfg(windows)]
        {
            let target = "2021-03-04T05:06:07Z";
            let set = set_dates(&file, None, Some(target), None).unwrap_or_else(|_| json!({}));
            assert_eq!(set["modified"], json!(target));
        }
        assert!(set_dates(&file, None, None, None).is_err());
    }
}
