// The scopes are read on every search, so an app installed while the launcher
// runs shows up at once.

use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::config::{self, Config};
use crate::extensions::{Action, RowAction};

const MAX_RESULTS: usize = 8;
// Three recent opens lift a mid-word match over an unused prefix match.
const USAGE_BONUS_PER_OPEN: f64 = 10.;
const USAGE_BONUS_MAX: f64 = 30.;
// One recent pick for a text lifts a prefix match over an app opened more often from other searches.
const PICK_BONUS_PER_OPEN: f64 = 25.;
const PICK_BONUS_MAX: f64 = 50.;
const HALF_LIFE_MS: f64 = 10. * 24. * 60. * 60. * 1000.;

pub struct App {
    pub name: String,
    pub path: String,
    /// The alias the config gives this app's name.
    alias: Option<String>,
    /// How well the latest search matched, with the usage bonus; 0 for a suggestion.
    pub score: f64,
    bundle: Bundle,
    /// Whether the config lists the app among its favorites.
    favorite: bool,
    /// Whether any opens or picks are remembered for the app.
    learned: bool,
    /// Whether the bundle's Date Added, which macOS sets when it is created in or moved into its folder,
    /// is within the last five minutes.
    new: bool,
    /// Whether another listed copy has the same name, so the subtitle tells them apart by version.
    duplicate: bool,
}

impl App {
    /// Show in Finder, Copy Path, Copy Bundle Identifier; Quit, Restart and Force Quit while it runs;
    /// then the favorite actions, Hide from Search, and Reset Ranking once something was learned.
    /// Actions that only `Apps::open` can do are encoded as `<verb>:<path>` in an `Action::Open`.
    pub fn actions(&self) -> Vec<RowAction> {
        let action = |title: &str, action| RowAction { title: title.to_string(), action };
        let mut actions = vec![
            action("Show in Finder", Action::Open(format!("reveal:{}", self.path))),
            action("Copy Path", Action::Copy(self.path.clone())),
        ];
        if let Some(id) = &self.bundle.id {
            actions.push(action("Copy Bundle Identifier", Action::Copy(id.clone())));
        }
        if running_app(&self.path).is_some() {
            for (title, verb) in [("Quit", "quit"), ("Restart", "restart"), ("Force Quit", "force-quit")] {
                actions.push(action(title, Action::Open(format!("{verb}:{}", self.path))));
            }
        }
        let more: &[(&str, &str)] = match self.favorite {
            false => &[("Add to Favorites", "favorite")],
            true => &[
                ("Remove from Favorites", "unfavorite"),
                ("Move Favorite Up", "favorite-up"),
                ("Move Favorite Down", "favorite-down"),
            ],
        };
        let reset: &[(&str, &str)] = if self.learned { &[("Reset Ranking", "reset")] } else { &[] };
        for (title, verb) in more.iter().chain(&[("Hide from Search", "hide")]).chain(reset) {
            actions.push(action(title, Action::Open(format!("{verb}:{}", self.path))));
        }
        actions
    }

    /// The path, after the alias when there is one and the version when another copy has the same name.
    pub fn subtitle(&self) -> String {
        let version = self.bundle.version.as_ref().filter(|_| self.duplicate);
        self.alias.iter().chain(version).chain([&self.path]).map(String::as_str).collect::<Vec<_>>().join(" · ")
    }
}

/// What an app's `Info.plist` says about it, as of the bundle's modification time.
#[derive(Clone)]
struct Bundle {
    modified: Option<SystemTime>,
    id: Option<String>,
    /// `CFBundleDisplayName` and `CFBundleName`, where they differ from the file name.
    names: Vec<String>,
    /// `CFBundleShortVersionString`.
    version: Option<String>,
}

/// `count` is the decayed number of opens as of `at`, in milliseconds since the epoch.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Usage {
    count: f64,
    at: f64,
}

pub struct Apps {
    /// Each scope is a folder, searched one level of subfolders deep, or a single `.app`.
    /// The config's `app_dirs` are added to these.
    scopes: Vec<PathBuf>,
    home: PathBuf,
    usage_file: PathBuf,
    picks_file: PathBuf,
    state: Mutex<State>,
    /// Read once per app path; reading every `Info.plist` on every keystroke is too slow.
    bundles: Mutex<HashMap<PathBuf, Bundle>>,
}

struct State {
    /// Opens per app path, whatever was typed.
    usage: HashMap<String, Usage>,
    /// Opens per lowercased search text, then per app path.
    picks: HashMap<String, HashMap<String, Usage>>,
    /// The text of the latest search, which an open is learned for, and that search's seq.
    query: String,
    seq: u64,
}

impl Apps {
    pub fn from_env(home: &Path) -> Self {
        let scopes = match std::env::var("NATIVECAST_APP_DIRS") {
            Ok(scopes) => scopes.split(':').map(PathBuf::from).collect(),
            Err(_) => vec![
                "/Applications".into(),
                "/System/Applications".into(),
                home.join("Applications"),
                "/System/Library/CoreServices/Applications".into(),
                "/System/Library/CoreServices/Finder.app".into(),
                // Safari lives here; /Applications/Safari.app is a link to it.
                "/System/Cryptexes/App/System/Applications".into(),
            ],
        };
        let usage_file = std::env::var_os("NATIVECAST_USAGE_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".1search/usage.json"));
        let picks_file = usage_file.with_file_name("picks.json");
        let state =
            State { usage: read_json(&usage_file), picks: read_json(&picks_file), query: String::new(), seq: 0 };
        Self {
            scopes,
            home: home.to_path_buf(),
            usage_file,
            picks_file,
            state: Mutex::new(state),
            bundles: Mutex::default(),
        }
    }

    /// `seq` orders searches, whose threads may finish out of order.
    pub fn search(&self, seq: u64, query: &str) -> Vec<App> {
        let mut state = self.state.lock().unwrap();
        let needle = query.to_lowercase();
        let picked: Vec<&HashMap<String, Usage>> =
            state.picks.iter().filter(|(text, _)| text.starts_with(&needle)).map(|(_, picks)| picks).collect();
        let mut ranked: Vec<(f64, App)> = self
            .list(&config::current(), &state)
            .into_iter()
            .filter_map(|app| {
                let used = (USAGE_BONUS_PER_OPEN * decayed_opens(&state.usage, &app.path)).min(USAGE_BONUS_MAX);
                let picks = picked.iter().map(|picks| decayed_opens(picks, &app.path)).sum::<f64>();
                let learned = (PICK_BONUS_PER_OPEN * picks).min(PICK_BONUS_MAX);
                app_score(query, &app).map(|score| (score + used + learned, app))
            })
            .collect();
        ranked.sort_by(|(a_score, a), (b_score, b)| {
            b_score.total_cmp(a_score).then(a.name.len().cmp(&b.name.len())).then(a.name.cmp(&b.name))
        });
        if seq >= state.seq {
            (state.query, state.seq) = (needle, seq);
        }
        ranked.into_iter().take(MAX_RESULTS).map(|(score, app)| App { score, ..app }).collect()
    }

    pub fn suggested(&self, seq: u64) -> Vec<App> {
        let mut state = self.state.lock().unwrap();
        if seq >= state.seq {
            (state.query, state.seq) = (String::new(), seq);
        }
        let config = config::current();
        let favorites = &config.favorites;
        let (mut favored, rest): (Vec<App>, Vec<App>) = self
            .list(&config, &state)
            .into_iter()
            .filter(|app| app.favorite || state.usage.contains_key(&app.path) || app.new)
            .partition(|app| app.favorite);
        // An app added in the last five minutes and not opened yet comes before the opened ones,
        // so it shows however many apps were opened.
        let (mut used, fresh): (Vec<App>, Vec<App>) =
            rest.into_iter().partition(|app| state.usage.contains_key(&app.path));
        favored.sort_by_key(|app| favorites.iter().position(|name| *name == app.name));
        used.sort_by(|a, b| decayed_opens(&state.usage, &b.path).total_cmp(&decayed_opens(&state.usage, &a.path)));
        favored.extend(fresh);
        favored.extend(used);
        favored.truncate(MAX_RESULTS);
        favored
    }

    /// Opens the app at `target` and counts the open, or does one of the actions `App::actions` encodes.
    pub fn open(&self, target: &str) {
        match target.split_once(':') {
            Some(("reveal", path)) => _ = std::process::Command::new("open").args(["-R", path]).status(),
            Some(("quit", path)) => _ = running_app(path).map(|app| app.terminate()),
            Some(("force-quit", path)) => _ = running_app(path).map(|app| app.forceTerminate()),
            Some(("restart", path)) => {
                let Some(app) = running_app(path).filter(|app| app.terminate()) else { return };
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while !app.isTerminated() && std::time::Instant::now() < deadline {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if app.isTerminated() {
                    _ = std::process::Command::new("open").arg(path).status();
                }
            }
            Some(("favorite", path)) => {
                let mut favorites = config::current().favorites.clone();
                favorites.push(app_name(Path::new(path)));
                config::set("favorites", favorites);
            }
            Some(("unfavorite", path)) => {
                let mut favorites = config::current().favorites.clone();
                favorites.retain(|name| *name != app_name(Path::new(path)));
                config::set("favorites", favorites);
            }
            Some((verb @ ("favorite-up" | "favorite-down"), path)) => {
                let mut favorites = config::current().favorites.clone();
                let Some(at) = favorites.iter().position(|name| *name == app_name(Path::new(path))) else { return };
                let to = if verb == "favorite-up" { at.saturating_sub(1) } else { (at + 1).min(favorites.len() - 1) };
                favorites.swap(at, to);
                config::set("favorites", favorites);
            }
            Some(("hide", path)) => {
                let mut hidden = config::current().hidden.clone();
                hidden.push(app_name(Path::new(path)));
                config::set("hidden", hidden);
            }
            Some(("reset", path)) => {
                let mut state = self.state.lock().unwrap();
                state.usage.remove(path);
                for picks in state.picks.values_mut() {
                    picks.remove(path);
                }
                state.picks.retain(|_, picks| !picks.is_empty());
                _ = std::fs::write(&self.picks_file, serde_json::to_vec(&state.picks).unwrap());
                _ = std::fs::write(&self.usage_file, serde_json::to_vec(&state.usage).unwrap());
            }
            _ => {
                _ = std::process::Command::new("open").arg(target).status();
                self.record_open(target);
            }
        }
    }

    /// Counts the open for the app, and, after a non-empty search, for the text searched.
    fn record_open(&self, path: &str) {
        let mut state = self.state.lock().unwrap();
        let State { usage, picks, query, .. } = &mut *state;
        if let Some(dir) = self.usage_file.parent() {
            _ = std::fs::create_dir_all(dir);
        }
        // Picks are saved first, so once usage.json shows the open, picks.json is final.
        if !query.is_empty() {
            count_open(picks.entry(query.clone()).or_default(), path);
            _ = std::fs::write(&self.picks_file, serde_json::to_vec(picks).unwrap());
        }
        count_open(usage, path);
        _ = std::fs::write(&self.usage_file, serde_json::to_vec(usage).unwrap());
    }

    /// An app reachable through two scopes, or through a link, is listed once, under the first path found.
    fn list(&self, config: &Config, state: &State) -> Vec<App> {
        let configured = config.app_dirs.iter().map(|dir| match dir.strip_prefix("~/") {
            Some(inside) => self.home.join(inside),
            None => PathBuf::from(dir),
        });
        let mut found = Vec::new();
        let is_app = |path: &Path| path.extension().is_some_and(|ext| ext == "app");
        for scope in self.scopes.iter().cloned().chain(configured) {
            if is_app(&scope) {
                found.push(scope);
                continue;
            }
            for path in children(&scope) {
                if is_app(&path) {
                    found.push(path);
                } else {
                    found.extend(children(&path).into_iter().filter(|inner| is_app(inner)));
                }
            }
        }
        let mut seen = HashSet::new();
        let mut bundles = self.bundles.lock().unwrap();
        let mut apps: Vec<App> = found
            .into_iter()
            .filter(|path| std::fs::canonicalize(path).is_ok_and(|real| seen.insert(real)))
            .filter_map(|path| {
                let name = app_name(&path);
                if config.hidden.contains(&name) {
                    return None;
                }
                let modified = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok();
                let new = added_secs(&path).is_some_and(|added| now_ms() / 1000. - (added as f64) < 5. * 60.);
                let bundle = match bundles.get(&path) {
                    Some(bundle) if bundle.modified == modified => bundle.clone(),
                    _ => {
                        let bundle = read_bundle(&path, &name, modified);
                        bundles.insert(path.clone(), bundle.clone());
                        bundle
                    }
                };
                let alias = config.aliases.get(&name).cloned();
                let path = path.to_string_lossy().into_owned();
                let learned =
                    state.usage.contains_key(&path) || state.picks.values().any(|picks| picks.contains_key(&path));
                let favorite = config.favorites.contains(&name);
                Some(App { favorite, name, path, alias, score: 0., bundle, learned, new, duplicate: false })
            })
            .collect();
        let mut names: HashMap<String, usize> = HashMap::new();
        for app in &apps {
            *names.entry(app.name.clone()).or_default() += 1;
        }
        for app in &mut apps {
            app.duplicate = names[&app.name] > 1;
        }
        apps
    }
}

/// The Date Added of `path`, in seconds since the epoch, as Finder shows it.
fn added_secs(path: &Path) -> Option<i64> {
    #[repr(C, packed(4))]
    struct Reply {
        length: u32,
        added: libc::timespec,
    }
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut wanted = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_ADDEDTIME,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut reply = Reply { length: 0, added: libc::timespec { tv_sec: 0, tv_nsec: 0 } };
    // SAFETY: both pointers are to live values, and the buffer size is the reply's size.
    let status = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut wanted).cast(),
            (&raw mut reply).cast(),
            std::mem::size_of::<Reply>(),
            0,
        )
    };
    (status == 0 && reply.length as usize == std::mem::size_of::<Reply>()).then_some(reply.added.tv_sec)
}

/// The file name without `.app`, by which the config names apps.
fn app_name(path: &Path) -> String {
    // macOS stores Hangul file names decomposed (NFD); the search text is composed.
    path.file_stem().unwrap_or_default().to_string_lossy().nfc().collect()
}

/// The running app whose bundle is at `path`, following links; AppKit reports real paths.
fn running_app(path: &str) -> Option<Retained<NSRunningApplication>> {
    let real = std::fs::canonicalize(path).ok()?;
    objc2::rc::autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace().runningApplications().iter().find(|app| {
            app.bundleURL().and_then(|url| url.path()).is_some_and(|bundle| Path::new(&bundle.to_string()) == real)
        })
    })
}

fn read_bundle(path: &Path, name: &str, modified: Option<SystemTime>) -> Bundle {
    let info = plist::Value::from_file(path.join("Contents/Info.plist")).ok();
    let info = info.as_ref().and_then(|info| info.as_dictionary());
    let string =
        |key: &str| info.and_then(|info| info.get(key)?.as_string()).map(|value| value.nfc().collect::<String>());
    let mut names: Vec<String> = ["CFBundleDisplayName", "CFBundleName"].into_iter().filter_map(string).collect();
    names.retain(|other| !other.eq_ignore_ascii_case(name));
    names.dedup();
    Bundle { modified, id: string("CFBundleIdentifier"), names, version: string("CFBundleShortVersionString") }
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(|entry| Some(entry.ok()?.path())).collect())
        .unwrap_or_default()
}

fn read_json<T: serde::de::DeserializeOwned + Default>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn count_open(usage: &mut HashMap<String, Usage>, path: &str) {
    let count = decayed_opens(usage, path) + 1.;
    usage.insert(path.to_string(), Usage { count, at: now_ms() });
}

fn decayed_opens(usage: &HashMap<String, Usage>, path: &str) -> f64 {
    usage.get(path).map_or(0., |used| used.count * 0.5_f64.powf((now_ms() - used.at) / HALF_LIFE_MS))
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as f64
}

/// The best of the name, the other names, the Hangul initials and the bundle identifier.
fn app_score(query: &str, app: &App) -> Option<f64> {
    let needle = query.to_lowercase();
    let id = app.bundle.id.as_deref().map(str::to_lowercase).and_then(|id| {
        [id.as_str(), id.strip_prefix("com.").unwrap_or(&id)]
            .into_iter()
            // The start of an identifier counts only once a dot is typed, so `a` does not find every `apple.` app.
            .find_map(|id| match id == needle {
                true => Some(100.),
                false => (needle.contains('.') && id.starts_with(&needle)).then_some(30.),
            })
    });
    // The whole alias outranks any name match plus every learned bonus; its start ranks just above a name prefix.
    let alias = app.alias.as_deref().map(str::to_lowercase).and_then(|alias| match alias == needle {
        true => Some(1000.),
        false => alias.starts_with(&needle).then_some(85.),
    });
    let initials: String = app.name.chars().map(hangul_initial).collect();
    let initials = (initials != app.name).then_some(initials);
    std::iter::once(&app.name)
        .chain(&app.bundle.names)
        .chain(&initials)
        .filter_map(|name| match_score(query, name))
        .chain(id)
        .chain(alias)
        .max_by(f64::total_cmp)
}

/// The initial consonant of a Hangul syllable, as typed on its own (`카` → `ㅋ`); other letters unchanged.
fn hangul_initial(letter: char) -> char {
    const INITIALS: [char; 19] = [
        'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ',
        'ㅎ',
    ];
    match letter {
        '가'..='힣' => INITIALS[(letter as usize - '가' as usize) / 588],
        _ => letter,
    }
}

fn match_score(query: &str, name: &str) -> Option<f64> {
    let needle = query.to_lowercase();
    let lower = name.to_lowercase();
    if lower == needle {
        return Some(100.);
    }
    if lower.starts_with(&needle) {
        return Some(80.);
    }
    let words = words(name);
    if words.iter().any(|word| word.starts_with(&needle)) {
        return Some(60.);
    }
    let initials: String = words.iter().filter_map(|word| word.chars().next()).collect();
    if initials.starts_with(&needle) {
        return Some(50.);
    }
    if lower.contains(&needle) {
        return Some(40.);
    }
    let mut wanted = needle.chars().peekable();
    for letter in lower.chars() {
        if wanted.peek() == Some(&letter) {
            wanted.next();
        }
    }
    wanted.peek().is_none().then_some(20.)
}

fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut previous_lower = false;
    for letter in name.chars() {
        if matches!(letter, ' ' | '-' | '_' | '.') || (previous_lower && letter.is_uppercase()) {
            words.push(String::new());
        }
        if !matches!(letter, ' ' | '-' | '_' | '.') {
            words.last_mut().unwrap().extend(letter.to_lowercase());
        }
        previous_lower = letter.is_lowercase();
    }
    words.retain(|word| !word.is_empty());
    words
}
