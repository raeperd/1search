// The settings file: config.json in the data folder, or the file NATIVECAST_CONFIG_FILE names.
// Loaded once into a shared value and loaded again whenever the file changes. Any module
// reads it with `config::current()`; to add a setting, add a field to `Config` with its
// default in `Default` and read it there. A missing file, a missing field or a file
// that does not parse all mean the defaults. Extensions own keys `Config` does not name;
// they read the file as written through `raw()`, which `onesearch.config` shows them.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, RwLock, mpsc};
use std::time::Duration;

use notify::Watcher;
use serde::{Deserialize, Serialize};

use crate::opener::{self, How};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The global shortcut that shows and hides the launcher.
    pub hotkey: String,
    pub theme: Theme,
    /// Folders or single `.app` bundles searched for apps, besides the default ones; `~/` is the home folder.
    pub app_dirs: Vec<String>,
    /// A short alias per app name, such as `{"Visual Studio Code": "vs"}`.
    pub aliases: BTreeMap<String, String>,
    /// App names that never appear in results.
    pub hidden: Vec<String>,
    /// App names shown first, in this order, on an empty search.
    pub favorites: Vec<String>,
    /// Global shortcuts that open the launcher with a search typed, from accelerator to text.
    pub hotkeys: BTreeMap<String, Hotkey>,
    /// How big the launcher window and its text are.
    pub size: Size,
    /// Reopening within this many seconds of closing keeps the last search; 0 always starts empty.
    pub keep_query_seconds: u64,
    /// Extensions, bundled or user, that are not loaded, by folder or file name: `calculator`, `stock.lua`.
    pub disabled: Vec<String>,
    /// Whether the launcher opens with its list, or as just the search field until there is text.
    pub window_mode: WindowMode,
    /// Whether macOS starts 1search when the user logs in.
    pub launch_at_login: bool,
    /// Whether dragging the search bar moves the launcher, which then opens where it was left.
    pub drag_to_move: bool,
}

impl Default for Config {
    fn default() -> Self {
        // Not Option+Space, which other launchers often take.
        Self {
            hotkey: "ctrl+alt+space".to_string(),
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

/// What a global shortcut in `hotkeys` does: `"clip "` shows the launcher with that search,
/// `{ "run": "lock screen" }` runs that search's top row without showing it.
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

pub fn current() -> Arc<Config> {
    CURRENT.read().unwrap().config.clone()
}

/// The file as written, with the keys `Config` does not name; empty when it is missing or not a JSON object.
pub fn raw() -> Arc<Raw> {
    CURRENT.read().unwrap().raw.clone()
}

pub type Raw = serde_json::Map<String, serde_json::Value>;

/// Sets one field in the config file and applies it at once, without waiting for the watcher. The other fields stay as they
/// were, in their order; only the layout is redone, as two-space indented JSON.
pub fn set(field: &str, value: impl serde::Serialize) {
    let path = path();
    // A file that exists but does not parse is left alone rather than replaced by one field.
    let mut file: Raw = match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(file) => file,
            Err(_) => return,
        },
        Err(_) => Raw::new(),
    };
    file.insert(field.to_string(), serde_json::to_value(value).unwrap());
    // A value of the wrong type is refused, rather than saved as a file that would read as the defaults.
    let Ok(config) = serde_json::from_value(file.clone().into()) else { return };
    // Applied before it is saved, so whoever sees the file change sees the setting too.
    *CURRENT.write().unwrap() = Loaded { config: Arc::new(config), raw: Arc::new(file.clone()) };
    _ = std::fs::create_dir_all(path.parent().unwrap());
    _ = std::fs::write(&path, serde_json::to_string_pretty(&file).unwrap() + "\n");
}

/// Calls `changed` now, then reloads on every change to the file and calls it again. One thread
/// watches for every caller. It watches the folder, since editors often save by replacing the file.
pub fn watch(changed: impl Fn() + Send + 'static) {
    let mut watchers = WATCHERS.lock().unwrap();
    changed();
    watchers.push(Box::new(changed));
    if watchers.len() > 1 {
        return;
    }
    std::thread::spawn(|| {
        let path = path();
        let (events, received) = mpsc::channel();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event {
                _ = events.send(event);
            }
        });
        let watching = watcher.and_then(|mut watcher| {
            let dir = path.parent().unwrap();
            _ = std::fs::create_dir_all(dir);
            watcher.watch(dir, notify::RecursiveMode::NonRecursive).map(|()| watcher)
        });
        let Ok(_watcher) = watching else { return };
        let touches = |event: notify::Event| event.paths.iter().any(|changed| changed.file_name() == path.file_name());
        while let Ok(event) = received.recv() {
            let mut touched = touches(event);
            while let Ok(event) = received.recv_timeout(Duration::from_millis(50)) {
                touched |= touches(event);
            }
            if touched {
                *CURRENT.write().unwrap() = load();
                WATCHERS.lock().unwrap().iter().for_each(|changed| changed());
            }
        }
    });
}

static WATCHERS: Mutex<Vec<Box<dyn Fn() + Send>>> = Mutex::new(Vec::new());

/// Opens the file in the default text editor, first writing the defaults when it is missing.
pub fn edit() {
    create();
    opener::open_without_waiting(path().to_string_lossy().into_owned(), How::Editor);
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

static CURRENT: LazyLock<RwLock<Loaded>> = LazyLock::new(|| RwLock::new(load()));

/// One reading of the file, typed and as written.
struct Loaded {
    config: Arc<Config>,
    raw: Arc<Raw>,
}

fn load() -> Loaded {
    let raw: Raw = std::fs::read(path()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    // A field of the wrong type means the defaults for `Config`; extensions still read their own keys.
    let config = serde_json::from_value(raw.clone().into()).unwrap_or_default();
    Loaded { config: Arc::new(config), raw: Arc::new(raw) }
}

pub fn path() -> PathBuf {
    std::env::var_os("NATIVECAST_CONFIG_FILE").map(PathBuf::from).unwrap_or_else(|| data_dir().join("config.json"))
}

/// The folder 1search keeps its data in, `onesearch.dir` to extensions: `~/.1search`, or the folder
/// NATIVECAST_DATA_DIR names. Each file in it that has a variable of its own, such as
/// NATIVECAST_CONFIG_FILE, is there unless that variable names another place.
pub fn data_dir() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
}
