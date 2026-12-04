// The settings file: config.json in the data folder. Loaded once into a shared value and reloaded
// whenever the file changes. Extensions own keys `Config` does not name, read via `raw()`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, RwLock, mpsc};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};

fn default_hotkey() -> String {
    // Not Option+Space, which other launchers often take.
    "ctrl+alt+space".to_string()
}

#[derive(Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub app_dirs: Vec<String>,
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    #[serde(default)]
    pub hidden: Vec<String>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub hotkeys: BTreeMap<String, Hotkey>,
    #[serde(default)]
    pub size: Size,
    #[serde(default)]
    pub keep_query_seconds: u64,
    #[serde(default)]
    pub disabled: Vec<String>,
    #[serde(default)]
    pub window_mode: WindowMode,
    #[serde(default)]
    pub launch_at_login: bool,
    #[serde(default)]
    pub drag_to_move: bool,
}

impl Default for Config {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

/// `"clip "` opens the launcher with that search; `{ "run": "lock screen" }` runs its top row.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Hotkey {
    Search(String),
    Run { run: String },
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMode {
    #[default]
    Expanded,
    Compact,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    #[default]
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

struct Loaded {
    config: Arc<Config>,
    raw: Arc<Raw>,
}

static CURRENT: LazyLock<RwLock<Loaded>> = LazyLock::new(|| RwLock::new(load()));
static WATCHERS: Mutex<Vec<Box<dyn Fn() + Send>>> = Mutex::new(Vec::new());

pub fn current() -> Arc<Config> {
    CURRENT.read().unwrap().config.clone()
}

pub fn raw() -> Arc<Raw> {
    CURRENT.read().unwrap().raw.clone()
}

/// Sets one field in the config file and applies it at once. Bad types and unparseable files are left alone.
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
    *CURRENT.write().unwrap() = Loaded { config: Arc::new(config), raw: Arc::new(file.clone()) };
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n");
}

/// Watches `dir` and forwards every touched path to `tx`.
pub fn watch_dir(dir: &Path, recursive: bool, tx: mpsc::Sender<PathBuf>) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event {
            event.paths.into_iter().for_each(|path| _ = tx.send(path));
        }
    })?;
    let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
    watcher.watch(dir, mode)?;
    Ok(watcher)
}

/// Waits for one item on `rx` and collects any more arriving within 50 ms.
pub fn debounce<T>(rx: &mpsc::Receiver<T>) -> Option<Vec<T>> {
    let mut items = vec![rx.recv().ok()?];
    while let Ok(item) = rx.recv_timeout(Duration::from_millis(50)) {
        items.push(item);
    }
    Some(items)
}

/// Calls `changed` now, then reloads on every change to `config.json`.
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
                WATCHERS.lock().unwrap().iter().for_each(|changed| changed());
            }
        }
    });
}

/// Writes the file with the defaults when it is missing, and says whether it was.
pub fn create() -> bool {
    let path = path();
    if path.exists() {
        return false;
    }
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&Config::default()).unwrap());
    true
}

fn load() -> Loaded {
    let raw: Raw = std::fs::read(path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let config = serde_json::from_value(raw.clone().into()).unwrap_or_default();
    Loaded { config: Arc::new(config), raw: Arc::new(raw) }
}

pub fn path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
}
