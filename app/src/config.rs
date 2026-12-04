// Settings in <data dir>/config.json: one shared JSON map, loaded once and reloaded on file changes.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, RwLock, mpsc};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{Map, Value, json};

pub type Raw = Map<String, Value>;

static CURRENT: LazyLock<RwLock<Arc<Raw>>> = LazyLock::new(|| RwLock::new(load()));
static WATCHERS: Mutex<Vec<Box<dyn Fn() + Send>>> = Mutex::new(Vec::new());

pub fn raw() -> Arc<Raw> {
    CURRENT.read().unwrap().clone()
}

pub fn str_or<'a>(raw: &'a Raw, key: &str, default: &'a str) -> &'a str {
    raw.get(key).and_then(Value::as_str).unwrap_or(default)
}

pub fn bool_or(raw: &Raw, key: &str, default: bool) -> bool {
    raw.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub fn u64_or(raw: &Raw, key: &str, default: u64) -> u64 {
    raw.get(key).and_then(Value::as_u64).unwrap_or(default)
}

pub fn scale(raw: &Raw) -> f32 {
    match raw.get("size").and_then(Value::as_str) {
        Some("large") => 1.1,
        Some("larger") => 1.2,
        _ => 1.,
    }
}

pub fn disabled(raw: &Raw) -> Vec<String> {
    raw.get("disabled")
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
    let path = path();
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

pub fn watch_dir(dir: &Path, recursive: bool, tx: mpsc::Sender<PathBuf>) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        if let Ok(ev) = ev {
            ev.paths.into_iter().for_each(|p| _ = tx.send(p));
        }
    })?;
    watcher.watch(dir, if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive })?;
    Ok(watcher)
}

pub fn debounce<T>(rx: &mpsc::Receiver<T>) -> Option<Vec<T>> {
    let mut items = vec![rx.recv().ok()?];
    while let Ok(item) = rx.recv_timeout(Duration::from_millis(50)) {
        items.push(item);
    }
    Some(items)
}

pub fn watch(changed: impl Fn() + Send + 'static) {
    let mut watchers = WATCHERS.lock().unwrap();
    changed();
    watchers.push(Box::new(changed));
    if watchers.len() > 1 {
        return;
    }
    std::thread::spawn(|| {
        let path = path();
        let dir = path.parent().unwrap();
        _ = std::fs::create_dir_all(dir);
        let (tx, rx) = mpsc::channel();
        let Ok(_watcher) = watch_dir(dir, false, tx) else { return };
        while let Some(paths) = debounce(&rx) {
            if paths.iter().any(|p| p.file_name() == path.file_name()) {
                *CURRENT.write().unwrap() = load();
                WATCHERS.lock().unwrap().iter().for_each(|f| f());
            }
        }
    });
}

pub fn create() -> bool {
    let path = path();
    if path.exists() {
        return false;
    }
    let defaults = json!({
        "hotkey": "ctrl+alt+space", "theme": "dark", "size": "default", "window_mode": "expanded",
        "keep_query_seconds": 0, "launch_at_login": false, "drag_to_move": false,
        "app_dirs": [], "aliases": {}, "hidden": [], "favorites": [], "hotkeys": {}, "disabled": []
    });
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&defaults).unwrap());
    true
}

fn load() -> Arc<Raw> {
    Arc::new(std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
}

pub fn path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
}
