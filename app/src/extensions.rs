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
use smol::channel::Sender;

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
    /// From a `fallback` extension: listed below every other row, whatever its score.
    pub fallback: bool,
    /// The heading the row is listed under. Only an empty or keyword search keeps it; a typed search is one flat list.
    pub section: Option<String>,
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
    /// Ships with the app, rather than a user extension.
    bundled: bool,
}

/// What a loaded extension declared in the table it returned.
struct Declared {
    keyword: Option<String>,
    has_query_hook: bool,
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
    extensions: Arc<Mutex<BTreeMap<String, Extension>>>,
    /// The seq of the latest search; anything older is cancelled.
    current: Arc<AtomicU64>,
    events: Sender<Event>,
}

impl Engine {
    pub fn start(events: Sender<Event>) -> Arc<Self> {
        _ = crate::native_api::EVENTS.set(events.clone());
        let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
        let dir = std::env::var_os("NATIVECAST_EXTENSIONS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::config::data_dir().join("extensions"));
        _ = std::fs::create_dir_all(&dir);
        let bundled = std::env::var_os("NATIVECAST_BUILTIN_DIR")
            .map(PathBuf::from)
            .or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("../Resources/extensions")));
        let engine = Arc::new(Self {
            apps: Apps::from_env(&home),
            dir,
            bundled,
            extensions: Arc::default(),
            current: Arc::new(AtomicU64::new(0)),
            events,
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
            _ = engine.events.send_blocking(Event::SearchStarted(seq));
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
                    None => !text.is_empty(),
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
            let flat = keyword.is_none() && !text.is_empty();
            for row in results {
                let section = row.section.filter(|_| !flat);
                _ = engine.events.send_blocking(Event::Row(seq, Row { section, ..row }));
            }
            _ = engine.events.send_blocking(Event::SearchDone(seq));
        });
    }

    pub fn loaded(&self) -> Vec<snapshot::Extension> {
        let extensions = self.extensions.lock().unwrap();
        extensions.iter().map(|(name, ext)| snapshot::Extension { name: name.clone(), bundled: ext.bundled }).collect()
    }

    pub fn run_app(self: &Arc<Self>, verb: apps::Verb, path: String) {
        let engine = self.clone();
        thread::spawn(move || engine.apps.run(verb, &path));
    }

    pub fn run(&self, source: &str, seq: u64, index: usize) {
        if let Some(extension) = self.extensions.lock().unwrap().get(source) {
            _ = extension.jobs.send(Job::Run { seq, index });
        }
    }

    fn status(&self, message: String) {
        _ = self.events.send_blocking(Event::Status(message));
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
        let events = self.events.clone();
        let thread_name = name.to_string();
        let extensions = self.extensions.clone();
        thread::spawn(move || run(&thread_name, &entry, current, events, loaded, queue, extensions));
        match load_result.recv() {
            Ok(Ok(Declared { keyword, has_query_hook })) => {
                let extension = Extension { jobs, keyword, has_query_hook, bundled };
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
    events: Sender<Event>,
    loaded: mpsc::Sender<Result<Declared, String>>,
    queue: mpsc::Receiver<Job>,
    extensions: Arc<Mutex<BTreeMap<String, Extension>>>,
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
    let module = install_api(&lua, name, &dir, call.clone(), is_cancelled.clone(), extensions).and_then(|()| {
        call.set(Some(Call::new(None, TIMEOUT)));
        let source = std::fs::read_to_string(entry)?;
        let module: Table = lua.load(source).set_name(format!("@{}", entry.display())).eval()?;
        call.set(None);
        let search: Option<Function> = module.get("search")?;
        let query: Option<Function> = module.get("query")?;
        let keyword: Option<String> = module.get("keyword")?;
        let fallback: Option<bool> = module.get("fallback")?;
        if search.is_none() && query.is_none() {
            return Err(mlua::Error::runtime("the returned table has neither `search` nor `query`"));
        }
        Ok((search, query, keyword, fallback.unwrap_or(false)))
    });
    let (search, query_hook, fallback) = match module {
        Ok((search, query, keyword, fallback)) => {
            _ = loaded.send(Ok(Declared { keyword, has_query_hook: query.is_some() }));
            (search, query, fallback)
        }
        Err(error) => {
            _ = loaded.send(Err(first_line(&error)));
            return;
        }
    };
    let report = |seq: u64, error: mlua::Error| {
        // A cancelled call ends with an error on purpose; only real failures are shown.
        if current.load(Ordering::SeqCst) == seq {
            _ = events.send_blocking(Event::SearchError(seq, format!("Error in {name}: {}", first_line(&error))));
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
                match result.and_then(|items| {
                    parse_items(name, &dir, default_icon.as_deref(), fallback, items, seq, &mut callbacks.1)
                }) {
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
                    _ = events.send_blocking(Event::Status(format!("Error in {name}: {}", first_line(&error))));
                }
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
    extensions: Arc<Mutex<BTreeMap<String, Extension>>>,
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

    let url = lua.create_table()?;
    url.set("encode", lua.create_function(|_, text: String| Ok(percent_encode(&text)))?)?;
    api.set("url", url)?;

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
    api.set(
        "open",
        lua.create_function(|_, target: String| {
            if target.starts_with("onesearch://") {
                if let Some(events) = crate::native_api::EVENTS.get() {
                    _ = events.send_blocking(Event::Link(target));
                }
                return Ok(());
            }
            let status = std::process::Command::new("open").arg(&target).status().map_err(mlua::Error::external)?;
            if !status.success() {
                return Err(mlua::Error::runtime(format!("could not open {target}")));
            }
            Ok(())
        })?,
    )?;
    let notes = lua.create_table()?;
    notes.set(
        "open",
        lua.create_function(|_, name: String| {
            if let Some(events) = crate::native_api::EVENTS.get() {
                _ = events.send_blocking(Event::Link(format!("onesearch://note/{}", percent_encode(&name))));
            }
            Ok(())
        })?,
    )?;
    notes.set("list", lua.create_function(|_, ()| Ok(crate::notes::list()))?)?;
    notes.set(
        "path",
        lua.create_function(|_, name: String| {
            Ok(crate::notes::name(&name).map(|name| crate::notes::path(&name).to_string_lossy().into_owned()))
        })?,
    )?;
    api.set("notes", notes)?;
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let fs = lua.create_table()?;
    let expand = {
        let home = home.clone();
        move |path: String| match path.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None if path == "~" => home.clone(),
            None => PathBuf::from(path),
        }
    };
    let read_expand = expand.clone();
    let write_expand = expand.clone();
    let append_expand = expand.clone();
    fs.set(
        "read",
        lua.create_function(move |_, path: String| match std::fs::read_to_string(read_expand(path)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(mlua::Error::external(error)),
        })?,
    )?;
    fs.set(
        "list",
        lua.create_function(move |_, (dir, order): (String, Option<String>)| {
            let dir = expand(dir);
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .map(|entries| entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect())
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
    fs.set(
        "write",
        lua.create_function(move |_, (path, text): (String, String)| {
            let path = write_expand(path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(mlua::Error::external)?;
            }
            std::fs::write(path, text).map_err(mlua::Error::external)
        })?,
    )?;
    fs.set(
        "append",
        lua.create_function(move |_, (path, text): (String, String)| {
            use std::io::Write;
            let path = append_expand(path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(mlua::Error::external)?;
            }
            let mut file =
                std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(mlua::Error::external)?;
            file.write_all(text.as_bytes()).map_err(mlua::Error::external)
        })?,
    )?;
    api.set("fs", fs)?;

    let root = crate::config::data_dir();
    api.set("dir", root.to_string_lossy())?;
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
    config_meta.set(
        "__newindex",
        lua.create_function(|_, ()| -> mlua::Result<()> {
            Err(mlua::Error::runtime("onesearch.config is read-only"))
        })?,
    )?;
    config.set_metatable(Some(config_meta))?;
    api.set("config", config)?;
    let file = root.join("data").join(format!("{}.json", name.strip_suffix(".lua").unwrap_or(name)));
    // A file that cannot be read is an error, so `set` never writes over it.
    let load = |file: &Path| -> mlua::Result<serde_json::Map<String, serde_json::Value>> {
        match std::fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(mlua::Error::external),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
            Err(error) => Err(mlua::Error::external(error)),
        }
    };
    let store = lua.create_table()?;
    let get_file = file.clone();
    store.set(
        "get",
        lua.create_function(move |lua, key: String| match load(&get_file)?.remove(&key) {
            Some(value) => lua.to_value(&value),
            None => Ok(Value::Nil),
        })?,
    )?;
    store.set(
        "set",
        lua.create_function(move |lua, (key, value): (String, Value)| {
            let mut values = load(&file)?;
            match value {
                Value::Nil => _ = values.remove(&key),
                value => _ = values.insert(key, lua.from_value(value)?),
            }
            std::fs::create_dir_all(file.parent().unwrap()).map_err(mlua::Error::external)?;
            std::fs::write(&file, serde_json::to_vec_pretty(&values).map_err(mlua::Error::external)?)
                .map_err(mlua::Error::external)
        })?,
    )?;
    api.set("store", store)?;

    let clipboard = lua.create_table()?;
    clipboard.set(
        "read",
        lua.create_function(|_, ()| {
            let output = std::process::Command::new("pbpaste").output().map_err(mlua::Error::external)?;
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        })?,
    )?;
    clipboard.set(
        "write",
        lua.create_function(|_, text: String| {
            use std::io::Write;
            let mut copy = std::process::Command::new("pbcopy")
                .stdin(std::process::Stdio::piped())
                .spawn()
                .map_err(mlua::Error::external)?;
            copy.stdin.take().unwrap().write_all(text.as_bytes()).map_err(mlua::Error::external)?;
            copy.wait().map_err(mlua::Error::external)?;
            Ok(())
        })?,
    )?;
    crate::clipboard_history::install(lua, &clipboard)?;
    api.set("clipboard", clipboard)?;

    api.set(
        "confirm",
        lua.create_function(|_, message: String| {
            // Tests answer through the environment instead of a dialog.
            if std::env::var_os("NATIVECAST_CONTROL").is_some() {
                return Ok(std::env::var("NATIVECAST_CONFIRM").is_ok_and(|answer| answer == "yes"));
            }
            let status = std::process::Command::new("osascript")
                .args(["-e", "on run argv", "-e", "display dialog (item 1 of argv)", "-e", "end run", &message])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map_err(mlua::Error::external)?;
            Ok(status.success())
        })?,
    )?;
    crate::native_api::install(lua, &api)?;
    api.set(
        "extensions",
        lua.create_function(move |_, ()| Ok(extensions.lock().unwrap().keys().cloned().collect::<Vec<_>>()))?,
    )?;
    api.set(
        "search",
        lua.create_function(|_, text: String| {
            if let Some(events) = crate::native_api::EVENTS.get() {
                _ = events.send_blocking(Event::Search(text));
            }
            Ok(())
        })?,
    )?;
    api.set(
        "match",
        lua.create_function(|_, (query, name, words): (String, String, Option<Vec<String>>)| {
            // The letters in order (20) rank applications only: an extension lists every row it scores.
            Ok(crate::matcher::score(&query, &name, &words.unwrap_or_default()).filter(|score| *score > 20))
        })?,
    )?;
    // `onesearch.best(rows, n)`: the `n` rows the list would put first, for an extension that lists only
    // its best few. `rows` are any tables with a `score`, so matches can be ranked before their rows are built.
    api.set(
        "best",
        lua.create_function(|_, (rows, n): (Vec<Table>, usize)| {
            let mut scored = rows
                .into_iter()
                .map(|row| Ok((row.get::<Option<f64>>("score")?.unwrap_or(DEFAULT_SCORE), row)))
                .collect::<mlua::Result<Vec<_>>>()?;
            // A stable sort, so equal scores keep the order they came in, as they do in the list.
            scored.sort_by(|a, b| b.0.total_cmp(&a.0));
            Ok(scored.into_iter().take(n).map(|(_, row)| row).collect::<Vec<_>>())
        })?,
    )?;
    lua.globals().set("onesearch", api)
}

fn parse_items(
    name: &str,
    dir: &Path,
    default_icon: Option<&Path>,
    fallback: bool,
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
                    .map(|path| Icon::File(path.to_string_lossy().into_owned())),
                score: item.get::<Option<f64>>("score")?.unwrap_or(DEFAULT_SCORE),
                fallback,
                section: item.get("section")?,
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

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn first_line(error: &mlua::Error) -> String {
    error.to_string().lines().next().unwrap_or_default().to_string()
}
