//! JSON utilities ported from `windows-operations-mcp` (`json_operations`):
//! read, validate, format, write, patch (RFC 7386 merge patch) and extract a
//! JSON value from arbitrary text.

use crate::fileapi::{self, FileOpArgs};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JsonOpArgs {
    pub operation: String,
    pub path: Option<PathBuf>,
    /// Value for `write` (raw JSON value) or `patch` (merge patch object).
    pub value: Option<Value>,
    pub patch: Option<Value>,
    pub text: Option<String>,
    pub compact: bool,
    pub confirm: bool,
}

fn read_json(path: &Path) -> Result<(String, Value), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Invalid JSON in {}: {e}", path.display()))?;
    Ok((text, value))
}

fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Object(_) => "object",
        Value::Array(_) => "array",
        Value::String(_) => "string",
        Value::Number(_) => "number",
        Value::Bool(_) => "boolean",
        Value::Null => "null",
    }
}

/// RFC 7386 JSON merge patch.
pub fn merge_patch(target: &Value, patch: &Value) -> Value {
    match patch {
        Value::Object(patch_obj) => {
            let mut out = match target {
                Value::Object(o) => o.clone(),
                _ => serde_json::Map::new(),
            };
            for (k, v) in patch_obj {
                if v.is_null() {
                    out.remove(k);
                } else {
                    let current = out.get(k).cloned().unwrap_or(Value::Null);
                    out.insert(k.clone(), merge_patch(&current, v));
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// Scan `text` for the first complete JSON object or array (string-aware).
pub fn extract_json_from_text(text: &str) -> Option<Value> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' || bytes[i] == b'[' {
            if let Some(end) = balanced_end(bytes, i) {
                if let Ok(v) = serde_json::from_str::<Value>(&text[i..=end]) {
                    return Some(v);
                }
            }
        }
        i += 1;
    }
    None
}

fn balanced_end(bytes: &[u8], start: usize) -> Option<usize> {
    let open = bytes[start];
    let close = if open == b'{' { b'}' } else { b']' };
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            x if x == open => depth += 1,
            x if x == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn summarize(value: &Value) -> Value {
    let mut out = json!({ "kind": kind_of(value) });
    if let Some(obj) = value.as_object() {
        out["key_count"] = json!(obj.len());
        out["keys"] = json!(obj.keys().take(50).collect::<Vec<_>>());
    }
    if let Some(arr) = value.as_array() {
        out["length"] = json!(arr.len());
    }
    if let Some(s) = value.as_str() {
        out["string_length"] = json!(s.len());
    }
    out
}

/// Dispatch one JSON operation. Mutating ops (write, patch) have already been
/// confirm-gated by `dispatch`.
pub fn run(args: &JsonOpArgs) -> Result<Value, String> {
    let op = args.operation.as_str();
    let path = args
        .path
        .as_deref()
        .ok_or_else(|| format!("Missing 'path' for {op}"))?;
    match op {
        "read" | "read_json" => {
            let (text, value) = read_json(path)?;
            let mut out = summarize(&value);
            out["path"] = json!(path.display().to_string());
            out["bytes"] = json!(text.len());
            // Include the parsed value when small enough to be useful inline.
            if text.len() <= 4096 {
                out["value"] = value;
            }
            Ok(out)
        }
        "validate" | "validate_json" => match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(v) => Ok(json!({
                    "path": path.display().to_string(),
                    "valid": true,
                    "kind": kind_of(&v),
                })),
                Err(e) => Ok(json!({
                    "path": path.display().to_string(),
                    "valid": false,
                    "error": e.to_string(),
                    "line": e.line(),
                    "column": e.column(),
                })),
            },
            Err(e) => Ok(json!({
                "path": path.display().to_string(),
                "valid": false,
                "error": format!("Failed to read file: {e}"),
            })),
        },
        "format" | "format_json" => {
            let (_, value) = read_json(path)?;
            let formatted = if args.compact {
                serde_json::to_string(&value)
            } else {
                serde_json::to_string_pretty(&value)
            }
            .map_err(|e| format!("Serialize failed: {e}"))?;
            Ok(json!({
                "path": path.display().to_string(),
                "bytes": formatted.len(),
                "formatted": formatted,
            }))
        }
        "write" | "write_json" => {
            let value = args
                .value
                .as_ref()
                .ok_or_else(|| "Missing 'value' for json write".to_string())?;
            let body = if args.compact {
                serde_json::to_string(value)
            } else {
                serde_json::to_string_pretty(value)
            }
            .map_err(|e| format!("Serialize failed: {e}"))?;
            let fargs = FileOpArgs {
                operation: "write_file".to_string(),
                path: Some(path.to_path_buf()),
                content: Some(body),
                create_parents: true,
                confirm: args.confirm,
                ..Default::default()
            };
            fileapi::run("write_file", &fargs)
        }
        "patch" | "patch_json" => {
            let patch = args
                .error_patch()
                .ok_or_else(|| "Missing 'patch' value".to_string())?;
            let (_, current) = read_json(path)?;
            let updated = merge_patch(&current, patch);
            let body = if args.compact {
                serde_json::to_string(&updated)
            } else {
                serde_json::to_string_pretty(&updated)
            }
            .map_err(|e| format!("Serialize failed: {e}"))?;
            let fargs = FileOpArgs {
                operation: "write_file".to_string(),
                path: Some(path.to_path_buf()),
                content: Some(body),
                create_parents: true,
                confirm: args.confirm,
                ..Default::default()
            };
            let result = fileapi::run("write_file", &fargs)?;
            Ok(json!({
                "path": path.display().to_string(),
                "patched": true,
                "write": result,
            }))
        }
        "extract_from_text" | "extract" => {
            let text = args
                .text
                .as_deref()
                .ok_or_else(|| "Missing 'text' for extract_from_text".to_string())?;
            match extract_json_from_text(text) {
                Some(v) => Ok(json!({ "found": true, "value": v, "kind": kind_of(&v) })),
                None => Ok(json!({ "found": false })),
            }
        }
        other => Err(format!(
            "Unknown JSON operation '{other}' (read, validate, format, write, patch, extract_from_text)"
        )),
    }
}

impl JsonOpArgs {
    fn error_patch(&self) -> Option<&Value> {
        self.patch.as_ref().or(self.value.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_patch_is_rfc7386() {
        let target = json!({"a": "b", "c": {"d": "e", "f": "g"}});
        let patch = json!({"a": "z", "c": {"f": null}, "h": 1});
        let out = merge_patch(&target, &patch);
        assert_eq!(out, json!({"a": "z", "c": {"d": "e"}, "h": 1}));
    }

    #[test]
    fn extract_finds_json_in_prose_and_handles_braces_in_strings() {
        let text = "log line\nresult: {\"a\": \"}\", \"b\": [1,2]} trailing";
        let v = extract_json_from_text(text).unwrap_or(Value::Null);
        assert_eq!(v["a"], json!("}"));
        assert_eq!(v["b"][1], json!(2));
        assert!(extract_json_from_text("no json here").is_none());
    }

    #[test]
    fn validate_read_format_write_patch_roundtrip() {
        let Ok(tmp) = tempfile::tempdir() else {
            return;
        };
        let file = tmp.path().join("data.json");
        assert!(std::fs::write(&file, r#"{"a":1,"b":{"c":2}}"#).is_ok());
        let read = run(&JsonOpArgs {
            operation: "read".into(),
            path: Some(file.clone()),
            ..Default::default()
        })
        .unwrap_or_else(|_| json!({}));
        assert_eq!(read["kind"], json!("object"));
        let formatted = run(&JsonOpArgs {
            operation: "format".into(),
            path: Some(file.clone()),
            ..Default::default()
        })
        .unwrap_or_else(|_| json!({}));
        assert!(formatted["formatted"]
            .as_str()
            .unwrap_or("")
            .contains("\n  \"a\""));
        let patched = run(&JsonOpArgs {
            operation: "patch".into(),
            path: Some(file.clone()),
            patch: Some(json!({"b": {"c": null, "d": 3}})),
            confirm: true,
            ..Default::default()
        })
        .unwrap_or_else(|_| json!({}));
        assert_eq!(patched["patched"], json!(true));
        let after: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap_or_default())
                .unwrap_or(Value::Null);
        assert_eq!(after, json!({"a": 1, "b": {"d": 3}}));
        // Write a fresh document.
        let new_file = tmp.path().join("new.json");
        let written = run(&JsonOpArgs {
            operation: "write".into(),
            path: Some(new_file.clone()),
            value: Some(json!({"x": [1, 2, 3]})),
            confirm: true,
            compact: true,
            ..Default::default()
        })
        .unwrap_or_else(|_| json!({}));
        assert!(written["bytes_written"].as_u64().unwrap_or(0) > 0);
    }
}
