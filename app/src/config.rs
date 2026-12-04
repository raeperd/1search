// Settings in <data dir>/config.json: loaded once and reloaded on file changes. Extensions own
// keys `Config` does not name and read/write the raw JSON map via `raw()` / `set()`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, RwLock, mpsc};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hotkey: String,
    pub theme: Theme,
    pub app_dirs: Vec<String>,
    pub aliases: BTreeMap<String, String>,
    pub hidden: Vec<String>,
    pub favorites: Vec<String>,
    pub hotkeys: BTreeMap<String, Hotkey>,
    pub size: Size,
    pub keep_query_seconds: u64,
    pub disabled: Vec<String>,
    pub window_mode: WindowMode,
    pub launch_at_login: bool,
    pub drag_to_move: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "ctrl+alt+space".into(),
            theme: Theme::Dark,
            app_dirs: Vec::new(),
            aliases: BTreeMap::new(),
            hidden: Vec::new(),
            favorites: Vec::new(),
            hotkeys: BTreeMap::new(),
            size: Size::Default,
            keep_query_seconds: 0,
            disabled: Vec::new(),
            window_mode: WindowMode::Expanded,
            launch_at_login: false,
            drag_to_move: false,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Hotkey {
    Search(String),
    Run { run: String },
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    Expanded,
    Compact,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Default,
    Large,
    Larger,
}

impl Size {
    pub fn scale(self) -> f32 {
        match self {
            Size::Default => 1.,
            Size::Large => 1.1,
            Size::Larger => 1.2,
        }
    }
}

pub type Raw = serde_json::Map<String, serde_json::Value>;

static CURRENT: LazyLock<RwLock<(Arc<Config>, Arc<Raw>)>> = LazyLock::new(|| RwLock::new(load()));
static WATCHERS: Mutex<Vec<Box<dyn Fn() + Send>>> = Mutex::new(Vec::new());

pub fn current() -> Arc<Config> {
    CURRENT.read().unwrap().0.clone()
}

pub fn raw() -> Arc<Raw> {
    CURRENT.read().unwrap().1.clone()
}

/// Sets one field in config.json and applies it immediately; invalid types or broken files are untouched.
pub fn set(field: &str, value: impl serde::Serialize) {
    let path = path();
    let mut file: Raw = match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(file) => file,
            Err(_) => return,
        },
        Err(_) => Raw::new(),
    };
    file.insert(field.to_string(), serde_json::to_value(value).unwrap());
    let Ok(config) = serde_json::from_value(file.clone().into()) else { return };
    *CURRENT.write().unwrap() = (Arc::new(config), Arc::new(file.clone()));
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
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&Config::default()).unwrap());
    true
}

fn load() -> (Arc<Config>, Arc<Raw>) {
    let raw: Raw = std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let config = serde_json::from_value(raw.clone().into()).unwrap_or_default();
    (Arc::new(config), Arc::new(raw))
}

pub fn path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
}
