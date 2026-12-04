// Settings in <data dir>/config.json: one shared JSON map, loaded once and reloaded on file changes.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, RwLock};

use serde_json::{Map, Value};

pub type Raw = Map<String, Value>;

static CURRENT: LazyLock<RwLock<Arc<Raw>>> = LazyLock::new(|| RwLock::new(load()));

pub fn raw() -> Arc<Raw> {
    CURRENT.read().unwrap().clone()
}
pub fn reload() {
    *CURRENT.write().unwrap() = load();
}
pub fn str_or<'a>(r: &'a Raw, k: &str, d: &'a str) -> &'a str {
    r.get(k).and_then(Value::as_str).unwrap_or(d)
}
pub fn bool_or(r: &Raw, k: &str, d: bool) -> bool {
    r.get(k).and_then(Value::as_bool).unwrap_or(d)
}
pub fn u64_or(r: &Raw, k: &str, d: u64) -> u64 {
    r.get(k).and_then(Value::as_u64).unwrap_or(d)
}
pub fn scale(r: &Raw) -> f32 {
    match r.get("size").and_then(Value::as_str) {
        Some("large") => 1.1,
        Some("larger") => 1.2,
        _ => 1.,
    }
}

pub fn disabled(r: &Raw) -> Vec<String> {
    r.get("disabled")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn valid(field: &str, v: &Value) -> bool {
    match field {
        "hotkey" => v.is_string(),
        "theme" => matches!(v.as_str(), Some("dark" | "light" | "system")),
        "size" => matches!(v.as_str(), Some("default" | "large" | "larger")),
        "window_mode" => matches!(v.as_str(), Some("expanded" | "compact")),
        "keep_query_seconds" => v.as_u64().is_some(),
        "launch_at_login" | "drag_to_move" => v.is_boolean(),
        "app_dirs" | "hidden" | "favorites" | "disabled" => {
            v.as_array().is_some_and(|a| a.iter().all(Value::is_string))
        }
        "aliases" => v.as_object().is_some_and(|o| o.values().all(Value::is_string)),
        "hotkeys" => v
            .as_object()
            .is_some_and(|o| o.values().all(|v| v.is_string() || v.get("run").and_then(Value::as_str).is_some())),
        _ => true,
    }
}

pub fn set(field: &str, value: impl serde::Serialize) {
    let value = serde_json::to_value(value).unwrap();
    if !valid(field, &value) {
        return;
    }
    let path = data_dir().join("config.json");
    let mut file: Raw = match std::fs::read(&path) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(f) => f,
            Err(_) => return,
        },
        Err(_) => Raw::new(),
    };
    file.insert(field.into(), value);
    *CURRENT.write().unwrap() = Arc::new(file.clone());
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n");
}

pub fn create() -> bool {
    let path = data_dir().join("config.json");
    if path.exists() {
        return false;
    }
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, "{\n  \"hotkey\": \"ctrl+alt+space\"\n}\n");
    true
}

fn load() -> Arc<Raw> {
    let path = data_dir().join("config.json");
    Arc::new(std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
}
