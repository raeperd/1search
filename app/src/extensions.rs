// Each extension runs on its own thread with its own Lua state, so a slow or
// broken one leaves the others alone.
//
// Only the latest search counts. Older searches see `ctx.cancelled()` turn
// true, `onesearch.sleep` returns false, and a busy loop is stopped.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mlua::{Function, HookTriggers, Lua, LuaSerdeExt, Table, Value, VmState};
use notify::Watcher;
use unicode_normalization::UnicodeNormalization;

use crate::Event;
use crate::apps::{self, Apps};
use crate::snapshot;

const TIMEOUT: Duration = Duration::from_secs(5);
const RUN_TIMEOUT: Duration = Duration::from_secs(30);
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(50);
/// The score of an extension row that names none.
const DEFAULT_SCORE: f64 = 50.;

pub enum Action {
    Url(String),
    Copy(String),
    /// Something the applications source does with the app at this path.
    App(apps::Verb, String),
    /// The `run` callback at `index` among the rows the extension returned for search `seq`.
    Run {
        seq: u64,
        index: usize,
    },
}

pub struct Row {
    pub source: String,
    pub title: String,
    pub subtitle: String,
    pub action: Action,
    /// More things to do with the row besides `action`.
    pub actions: Vec<RowAction>,
    pub icon: Option<Icon>,
    /// How well the row answers the search; the list is sorted by it, highest first.
    pub score: f64,
}

pub enum Icon {
    /// An image file.
    File(String),
    /// The icon macOS shows for the app at this path.
    App(String),
}

pub struct RowAction {
    pub title: String,
    pub action: Action,
}

#[derive(Clone)]
struct Extension {
    jobs: mpsc::Sender<Job>,
    keyword: Option<String>,
    has_query_hook: bool,
    empty: bool,
    /// Ships with the app, rather than a user extension.
    bundled: bool,
}

/// What a loaded extension declared in the table it returned.
struct Declared {
    keyword: Option<String>,
    has_query_hook: bool,
    /// Whether `search` also runs while nothing is typed.
    empty: bool,
}

enum Job {
    Search { seq: u64, query: String, keyword: bool, rows: mpsc::Sender<Row> },
    Query { seq: u64, query: String, reply: mpsc::Sender<String> },
    Run { seq: u64, index: usize },
}

pub struct Engine {
    apps: Apps,
    dir: PathBuf,
    /// Extensions that ship with the app; a user extension with the same name replaces one.
    bundled: Option<PathBuf>,
    extensions: Mutex<BTreeMap<String, Extension>>,
    /// The seq of the latest search; anything older is cancelled.
    current: Arc<AtomicU64>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
        let dir = crate::config::data_dir().join("extensions");
        _ = std::fs::create_dir_all(&dir);
        let bundled = std::env::var_os("NATIVECAST_BUILTIN_DIR")
            .map(PathBuf::from)
            .or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("../Resources/extensions")));
        let engine = Arc::new(Self {
            apps: Apps::from_env(&home),
            dir,
            bundled,
            extensions: Mutex::default(),
            current: Arc::new(AtomicU64::new(0)),
        });
        let watcher_engine = engine.clone();
        // Taken before the first loads, so a change saved while they run is applied after them.
        let disabled = crate::config::current().disabled.clone();
        thread::spawn(move || {
            let mut names: Vec<String> = [Some(&watcher_engine.dir), watcher_engine.bundled.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(|dir| std::fs::read_dir(dir).ok())
                .flatten()
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect();
            names.sort();
            names.dedup();
            for name in names {
                watcher_engine.reload(&name);
            }
            watcher_engine.status("Ready".to_string());
            watcher_engine.watch(disabled);
        });
        engine
    }

    pub fn search(self: &Arc<Self>, seq: u64, query: String) {
        self.current.store(seq, Ordering::SeqCst);
        let engine = self.clone();
        thread::spawn(move || {
            crate::emit(Event::SearchStarted(seq));
            let extensions: Vec<(String, Extension)> =
                engine.extensions.lock().unwrap().iter().map(|(name, ext)| (name.clone(), ext.clone())).collect();
            let mut query = query;
            for (_, extension) in extensions.iter().filter(|(_, ext)| ext.has_query_hook) {
                let (reply, replies) = mpsc::channel();
                _ = extension.jobs.send(Job::Query { seq, query: query.clone(), reply });
                if let Ok(changed) = replies.recv() {
                    query = changed;
                }
            }
            let (first, rest) = query.split_once(' ').unwrap_or((&query, ""));
            let keyword = extensions.iter().any(|(_, ext)| ext.keyword.as_deref() == Some(first)).then_some(first);
            // The `q` an extension's `search` gets: without its keyword, and without spaces at either end.
            let text = if keyword.is_some() { rest.trim() } else { query.trim() };
            let (rows, results) = mpsc::channel();
            // Applications answer first, so they come before extension rows of the same score.
            if keyword.is_none() {
                engine.apps.search(seq, text).into_iter().for_each(|row| _ = rows.send(row));
            }
            for (_, extension) in &extensions {
                let runs = match keyword {
                    Some(keyword) => extension.keyword.as_deref() == Some(keyword),
                    None => !text.is_empty() || extension.empty,
                };
                if runs {
                    _ = extension.jobs.send(Job::Search {
                        seq,
                        query: text.to_string(),
                        keyword: keyword.is_some(),
                        rows: rows.clone(),
                    });
                }
            }
            drop(rows);
            for row in results {
                crate::emit(Event::Row(seq, row));
            }
            crate::emit(Event::SearchDone(seq));
        });
    }

    pub fn loaded(&self) -> Vec<snapshot::Extension> {
        let extensions = self.extensions.lock().unwrap();
        extensions.iter().map(|(name, ext)| snapshot::Extension { name: name.clone(), bundled: ext.bundled }).collect()
    }

    pub fn run_app(self: &Arc<Self>, verb: apps::Verb, path: String) {
        let engine = self.clone();
        thread::spawn(move || {
            engine.apps.run(verb, &path);
            crate::emit(Event::RunFinished);
        });
    }

    pub fn run(&self, source: &str, seq: u64, index: usize) {
        if let Some(extension) = self.extensions.lock().unwrap().get(source) {
            _ = extension.jobs.send(Job::Run { seq, index });
        }
    }

    fn status(&self, message: String) {
        crate::emit(Event::Status(message));
    }

    /// Reloads run one at a time on this thread, so a slow load cannot finish after a later removal.
    fn watch(&self, disabled: Vec<String>) {
        let (changes, paths) = mpsc::channel();
        let config_changes = changes.clone();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event {
                for path in event.paths {
                    _ = changes.send(path);
                }
            }
        })
        .expect("extension watcher");
        if let Err(error) = watcher.watch(&self.dir, notify::RecursiveMode::Recursive) {
            return self.status(format!("Error in extensions: {error}"));
        }
        // An extension added to or taken off the config's `disabled` list reloads like a changed file.
        let disabled = Mutex::new(disabled);
        let dir = self.dir.clone();
        crate::config::watch(move || {
            let now = crate::config::current().disabled.clone();
            let mut before = disabled.lock().unwrap();
            for name in now.iter().chain(before.iter()).filter(|name| now.contains(name) != before.contains(name)) {
                _ = config_changes.send(dir.join(name));
            }
            *before = now;
        });
        // Paths may come back canonical, such as /private/var for /var.
        let canonical = self.dir.canonicalize().unwrap_or_else(|_| self.dir.clone());
        let name_of = |path: PathBuf| {
            let relative = path.strip_prefix(&self.dir).or_else(|_| path.strip_prefix(&canonical)).ok()?;
            let name = relative.components().next()?.as_os_str().to_str()?.to_string();
            (!name.starts_with('.')).then_some(name)
        };
        while let Ok(path) = paths.recv() {
            let mut changed: HashSet<String> = name_of(path).into_iter().collect();
            while let Ok(path) = paths.recv_timeout(RELOAD_DEBOUNCE) {
                changed.extend(name_of(path));
            }
            for name in changed {
                self.reload(&name);
            }
        }
    }

    fn reload(&self, name: &str) {
        if crate::config::current().disabled.iter().any(|disabled| disabled == name) {
            if self.extensions.lock().unwrap().remove(name).is_some() {
                self.status(format!("Disabled {name}"));
            }
            return;
        }
        let entry = [Some(&self.dir), self.bundled.as_ref()].into_iter().flatten().find_map(|dir| {
            let path = dir.join(name);
            let entry = if path.is_dir() { path.join("init.lua") } else { path };
            (entry.is_file() && entry.extension().is_some_and(|ext| ext == "lua")).then_some(entry)
        });
        let Some(entry) = entry else {
            self.extensions.lock().unwrap().remove(name);
            return self.status(format!("Removed {name}"));
        };
        let bundled = !entry.starts_with(&self.dir);
        let started = Instant::now();
        let (jobs, queue) = mpsc::channel();
        let (loaded, load_result) = mpsc::channel();
        let current = self.current.clone();
        let thread_name = name.to_string();
        thread::spawn(move || run(&thread_name, &entry, current, loaded, queue));
        match load_result.recv() {
            Ok(Ok(Declared { keyword, has_query_hook, empty })) => {
                let extension = Extension { jobs, keyword, has_query_hook, empty, bundled };
                self.extensions.lock().unwrap().insert(name.to_string(), extension);
                self.status(format!("Loaded {name} in {} ms", started.elapsed().as_millis()));
            }
            Ok(Err(message)) => {
                self.extensions.lock().unwrap().remove(name);
                self.status(format!("Error in {name}: {message}"));
            }
            Err(_) => {
                self.extensions.lock().unwrap().remove(name);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Call {
    seq: Option<u64>,
    deadline: Instant,
    limit: Duration,
}

impl Call {
    fn new(seq: Option<u64>, limit: Duration) -> Self {
        Self { seq, deadline: Instant::now() + limit, limit }
    }

    fn timed_out(&self) -> mlua::Error {
        mlua::Error::runtime(format!("timed out after {}s", self.limit.as_secs()))
    }
}

fn run(
    name: &str,
    entry: &Path,
    current: Arc<AtomicU64>,
    loaded: mpsc::Sender<Result<Declared, String>>,
    queue: mpsc::Receiver<Job>,
) {
    let lua = Lua::new();
    let call: Rc<Cell<Option<Call>>> = Rc::new(Cell::new(None));
    let is_cancelled = {
        let current = current.clone();
        move |call: &Call| call.seq.is_some_and(|seq| current.load(Ordering::SeqCst) != seq)
    };
    let hook_call = call.clone();
    let hook_cancelled = is_cancelled.clone();
    lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |_, _| match hook_call.get() {
        Some(call) if hook_cancelled(&call) => Err(mlua::Error::runtime("cancelled")),
        Some(call) if Instant::now() > call.deadline => Err(call.timed_out()),
        _ => Ok(VmState::Continue),
    })
    .expect("lua hook");
    let dir = entry.parent().unwrap().to_path_buf();
    // A folder extension's `icon.svg` is the icon of its rows that name none.
    let default_icon = Some(dir.join("icon.svg")).filter(|icon| entry.ends_with("init.lua") && icon.is_file());
    let module = install_api(&lua, name, &dir, call.clone(), is_cancelled.clone()).and_then(|()| {
        call.set(Some(Call::new(None, TIMEOUT)));
        let source = std::fs::read_to_string(entry)?;
        let module: Table = lua.load(source).set_name(format!("@{}", entry.display())).eval()?;
        call.set(None);
        let search: Option<Function> = module.get("search")?;
        let query: Option<Function> = module.get("query")?;
        let keyword: Option<String> = module.get("keyword")?;
        let empty = module.get::<Option<bool>>("empty")?.unwrap_or(false);
        if search.is_none() && query.is_none() {
            return Err(mlua::Error::runtime("the returned table has neither `search` nor `query`"));
        }
        Ok((search, query, keyword, empty))
    });
    let (search, query_hook) = match module {
        Ok((search, query, keyword, empty)) => {
            _ = loaded.send(Ok(Declared { keyword, has_query_hook: query.is_some(), empty }));
            (search, query)
        }
        Err(error) => {
            _ = loaded.send(Err(first_line(&error)));
            return;
        }
    };
    let report = |seq: u64, error: mlua::Error| {
        // A cancelled call ends with an error on purpose; only real failures are shown.
        if current.load(Ordering::SeqCst) == seq {
            crate::emit(Event::SearchError(seq, format!("Error in {name}: {}", first_line(&error))));
        }
    };
    // The `run` callbacks of the rows from the latest search this extension answered.
    let mut callbacks: (u64, Vec<Function>) = (0, Vec::new());
    for job in queue {
        match job {
            Job::Search { seq, query, keyword, rows } => {
                let Some(search) = &search else { continue };
                if current.load(Ordering::SeqCst) != seq {
                    continue;
                }
                call.set(Some(Call::new(Some(seq), TIMEOUT)));
                let result = context(&lua, seq, keyword, &current).and_then(|ctx| search.call::<Value>((query, ctx)));
                call.set(None);
                callbacks = (seq, Vec::new());
                match result
                    .and_then(|items| parse_items(name, &dir, default_icon.as_deref(), items, seq, &mut callbacks.1))
                {
                    Ok(items) => items.into_iter().for_each(|row| _ = rows.send(row)),
                    Err(error) => report(seq, error),
                }
            }
            Job::Query { seq, query, reply } => {
                let Some(hook) = &query_hook else { continue };
                call.set(Some(Call::new(Some(seq), TIMEOUT)));
                let result = hook.call::<Option<String>>(query.clone());
                call.set(None);
                match result {
                    Ok(changed) => _ = reply.send(changed.unwrap_or(query)),
                    Err(error) => {
                        report(seq, error);
                        _ = reply.send(query);
                    }
                }
            }
            Job::Run { seq, index } => {
                let Some(callback) = callbacks.1.get(index).filter(|_| callbacks.0 == seq) else { continue };
                call.set(Some(Call::new(None, RUN_TIMEOUT)));
                let result = callback.call::<()>(());
                call.set(None);
                if let Err(error) = result {
                    crate::emit(Event::Status(format!("Error in {name}: {}", first_line(&error))));
                }
                crate::emit(Event::RunFinished);
            }
        }
    }
}

/// The `ctx` a search gets. `keyword` says the extension's keyword was typed, so the query is the text after it.
fn context(lua: &Lua, seq: u64, keyword: bool, current: &Arc<AtomicU64>) -> mlua::Result<Table> {
    let current = current.clone();
    let ctx = lua.create_table()?;
    ctx.set("keyword", keyword)?;
    ctx.set("cancelled", lua.create_function(move |_, ()| Ok(current.load(Ordering::SeqCst) != seq))?)?;
    Ok(ctx)
}

fn install_api(
    lua: &Lua,
    name: &str,
    dir: &Path,
    call: Rc<Cell<Option<Call>>>,
    is_cancelled: impl Fn(&Call) -> bool + Clone + 'static,
) -> mlua::Result<()> {
    let package: Table = lua.globals().get("package")?;
    let path: String = package.get("path")?;
    package.set("path", format!("{0}/?.lua;{0}/?/init.lua;{path}", dir.display()))?;

    let api = lua.create_table()?;
    let http = lua.create_table()?;
    let http_call = call.clone();
    let exec_call = call.clone();
    let http_cancelled = is_cancelled.clone();
    http.set(
        "get",
        lua.create_function(move |_, url: String| {
            let remaining =
                http_call.get().map_or(TIMEOUT, |call| call.deadline.saturating_duration_since(Instant::now()));
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_global(Some(remaining))
                .http_status_as_error(false)
                .build()
                .into();
            let response = agent.get(&url).call().map_err(mlua::Error::external)?;
            let status = response.status().as_u16();
            let body = response.into_body().read_to_string().map_err(mlua::Error::external)?;
            if http_call.get().is_some_and(|call| http_cancelled(&call)) {
                return Err(mlua::Error::runtime("cancelled"));
            }
            Ok((body, status))
        })?,
    )?;
    api.set("http", http)?;

    let json = lua.create_table()?;
    json.set(
        "decode",
        lua.create_function(|lua, text: String| {
            let value: serde_json::Value = serde_json::from_str(&text).map_err(mlua::Error::external)?;
            lua.to_value(&value)
        })?,
    )?;
    json.set(
        "encode",
        lua.create_function(|lua, value: Value| {
            // Sorted keys, so rewriting a file moves no lines. Lua cannot tell an empty array from an empty object.
            let value: serde_json::Value = lua.from_value_with(
                value,
                mlua::serde::DeserializeOptions::new().sort_keys(true).encode_empty_tables_as_array(true),
            )?;
            serde_json::to_string_pretty(&value).map_err(mlua::Error::external)
        })?,
    )?;
    api.set("json", json)?;

    api.set(
        "sleep",
        lua.create_function(move |_, ms: u64| {
            let until = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < until {
                if let Some(call) = call.get() {
                    if is_cancelled(&call) {
                        return Ok(false);
                    }
                    if Instant::now() > call.deadline {
                        return Err(call.timed_out());
                    }
                }
                thread::sleep(Duration::from_millis(10).min(until.saturating_duration_since(Instant::now())));
            }
            Ok(true)
        })?,
    )?;
    api.set(
        "exec",
        lua.create_function(move |_, (program, args): (String, Option<Vec<String>>)| {
            use std::process::Stdio;
            let mut child = std::process::Command::new(program)
                .args(args.unwrap_or_default())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(mlua::Error::external)?;
            // Read both pipes on their own threads, so a full pipe cannot stall the wait below.
            let read = |mut pipe: Box<dyn std::io::Read + Send>| {
                thread::spawn(move || {
                    let mut text = Vec::new();
                    _ = pipe.read_to_end(&mut text);
                    String::from_utf8_lossy(&text).into_owned()
                })
            };
            let stdout = read(Box::new(child.stdout.take().unwrap()));
            let stderr = read(Box::new(child.stderr.take().unwrap()));
            let status = loop {
                if let Some(status) = child.try_wait().map_err(mlua::Error::external)? {
                    break status;
                }
                if let Some(call) = exec_call.get().filter(|call| Instant::now() > call.deadline) {
                    _ = child.kill();
                    _ = child.wait();
                    return Err(call.timed_out());
                }
                thread::sleep(Duration::from_millis(5));
            };
            Ok((stdout.join().unwrap_or_default(), status.code(), stderr.join().unwrap_or_default()))
        })?,
    )?;
    let fs = lua.create_table()?;
    fs.set(
        "list",
        lua.create_function(|_, (dir, order): (PathBuf, Option<String>)| {
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                // macOS stores Hangul file names decomposed (NFD); the search text is composed.
                .map(|entries| entries.filter_map(|entry| Some(entry.ok()?.file_name().to_str()?.nfc().collect())))
                .map(Iterator::collect)
                .unwrap_or_default();
            names.sort();
            match order.as_deref() {
                None => {}
                // The sort is stable, so entries modified at the same time stay in name order.
                Some("newest") => names.sort_by_cached_key(|name| {
                    std::cmp::Reverse(std::fs::symlink_metadata(dir.join(name)).and_then(|file| file.modified()).ok())
                }),
                Some(order) => return Err(mlua::Error::runtime(format!("fs.list cannot order by {order:?}"))),
            }
            Ok(names)
        })?,
    )?;
    // Where a path leads once its links are followed, and when it last changed and was added to its
    // folder, in seconds since 1970; nil for a path that leads nowhere.
    fs.set(
        "stat",
        lua.create_function(|lua, path: PathBuf| {
            let (Ok(real), Some((modified, added))) = (path.canonicalize(), crate::mac::times(&path)) else {
                return Ok(None);
            };
            let stat = lua.create_table()?;
            stat.set("real", real.to_string_lossy())?;
            stat.set("modified", modified)?;
            stat.set("added", added)?;
            Ok(Some(stat))
        })?,
    )?;
    api.set("fs", fs)?;
    let plist = lua.create_table()?;
    plist.set(
        "read",
        lua.create_function(|lua, path: PathBuf| match plist::Value::from_file(path) {
            Ok(value) => lua.to_value(&value),
            Err(_) => Ok(Value::Nil),
        })?,
    )?;
    api.set("plist", plist)?;

    api.set("dir", crate::config::data_dir().to_string_lossy())?;
    // Each read looks the key up in the config as it is now, so an extension never holds a stale copy.
    let config = lua.create_table()?;
    let config_meta = lua.create_table()?;
    config_meta.set(
        "__index",
        lua.create_function(|lua, (_, key): (Table, String)| match crate::config::raw().get(&key) {
            Some(value) => lua.to_value(value),
            None => Ok(Value::Nil),
        })?,
    )?;
    // A value the app's own settings cannot take is refused, and the file stays as it was.
    config_meta.set(
        "__newindex",
        lua.create_function(|lua, (_, key, value): (Table, String, Value)| {
            let options = mlua::serde::DeserializeOptions::new().encode_empty_tables_as_array(true);
            crate::config::set(&key, lua.from_value_with::<serde_json::Value>(value, options)?);
            Ok(())
        })?,
    )?;
    config.set_metatable(Some(config_meta))?;
    api.set("config", config)?;
    let clipboard = lua.create_table()?;
    clipboard.set(
        "write",
        lua.create_function(|_, text: String| {
            crate::mac::copy(crate::mac::Clip::Text(&text));
            Ok(())
        })?,
    )?;
    crate::clipboard_history::install(lua, &clipboard)?;
    api.set("clipboard", clipboard)?;

    api.set(
        "paste",
        lua.create_function(|_, text: String| {
            crate::emit(Event::Hide);
            crate::mac::copy(crate::mac::Clip::Text(&text));
            crate::mac::paste();
            Ok(())
        })?,
    )?;
    api.set(
        "match",
        lua.create_function(|_, (query, name, words, loose): (String, String, Option<Vec<String>>, Option<bool>)| {
            // The letters in order (20) count only for a caller that asks: most extensions list every row they score.
            Ok(crate::matcher::score(&query, &name, &words.unwrap_or_default())
                .filter(|score| *score > 20 || loose == Some(true)))
        })?,
    )?;
    lua.globals().set("onesearch", api)?;
    let link = lua.create_function(|_, url: String| {
        crate::emit(Event::Link(url));
        Ok(())
    })?;
    // The rest of the API is written in Lua.
    lua.load(include_str!("api.lua")).set_name("=api.lua").call((name, link))
}

fn parse_items(
    name: &str,
    dir: &Path,
    default_icon: Option<&Path>,
    items: Value,
    seq: u64,
    callbacks: &mut Vec<Function>,
) -> mlua::Result<Vec<Row>> {
    let Value::Table(items) = items else { return Ok(Vec::new()) };
    items
        .sequence_values::<Table>()
        .map(|item| {
            let item = item?;
            let title: String = item.get("title")?;
            let icon: Option<String> = item.get("icon")?;
            let mut actions = Vec::new();
            for extra in item.get::<Option<Vec<Table>>>("actions")?.unwrap_or_default() {
                let title: String = extra.get("title")?;
                actions.push(RowAction { action: parse_action(&extra, &title, seq, callbacks)?, title });
            }
            Ok(Row {
                source: name.to_string(),
                subtitle: item.get::<Option<String>>("subtitle")?.unwrap_or_default(),
                action: parse_action(&item, &title, seq, callbacks)?,
                actions,
                title,
                icon: icon
                    .map(|icon| dir.join(icon))
                    .or_else(|| default_icon.map(Path::to_path_buf))
                    .map(|path| path.to_string_lossy().into_owned())
                    // An application's own icon is drawn for its bundle.
                    .map(|path| if path.ends_with(".app") { Icon::App(path) } else { Icon::File(path) }),
                score: item.get::<Option<f64>>("score")?.unwrap_or(DEFAULT_SCORE),
            })
        })
        .collect()
}

/// The first of `run`, `url` and `copy` the table has; with none, copying the title.
fn parse_action(item: &Table, title: &str, seq: u64, callbacks: &mut Vec<Function>) -> mlua::Result<Action> {
    if let Some(run) = item.get::<Option<Function>>("run")? {
        callbacks.push(run);
        return Ok(Action::Run { seq, index: callbacks.len() - 1 });
    }
    if let Some(url) = item.get::<Option<String>>("url")? {
        return Ok(Action::Url(url));
    }
    Ok(Action::Copy(item.get::<Option<String>>("copy")?.unwrap_or_else(|| title.to_string())))
}

fn first_line(error: &mlua::Error) -> String {
    error.to_string().lines().next().unwrap_or_default().to_string()
}
