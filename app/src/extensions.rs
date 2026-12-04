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

use crate::Event;
use crate::snapshot;

const TIMEOUT: Duration = Duration::from_secs(5);
const RUN_TIMEOUT: Duration = Duration::from_secs(30);
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(50);
/// A row as src/api.lua hands it over, from what an extension's `search` returned.
#[derive(Clone, serde::Deserialize)]
pub struct Row {
    /// The extension the row came from, and the search it answered.
    #[serde(skip)]
    pub source: String,
    #[serde(skip)]
    pub seq: u64,
    pub title: String,
    pub subtitle: String,
    /// What Enter does: the index of a callback the extension keeps for that search.
    pub action: usize,
    /// More things to do with the row besides `action`.
    pub actions: Vec<RowAction>,
    /// An image file, or an `.app` for the icon macOS shows for that application.
    pub icon: Option<String>,
    /// How well the row answers the search; the list is sorted by it, highest first.
    pub score: f64,
}

#[derive(Clone, serde::Deserialize)]
pub struct RowAction {
    pub title: String,
    pub action: usize,
}

#[derive(Clone)]
struct Extension {
    jobs: mpsc::Sender<Job>,
    declared: Declared,
    /// Ships with the app, rather than a user extension.
    bundled: bool,
}

/// What a loaded extension declared in the table it returned.
#[derive(Clone, serde::Deserialize)]
struct Declared {
    keyword: Option<String>,
    /// Whether it has a `query` hook, which may rewrite the text before anything searches it.
    query: bool,
    /// Whether `search` also runs while nothing is typed.
    empty: bool,
    /// Whether it has a `copied` hook, which gets each new copy on the clipboard.
    copied: bool,
}

enum Job {
    Search { seq: u64, cancellable: bool, query: String, keyword: bool, rows: mpsc::Sender<Vec<Row>> },
    Query { seq: u64, cancellable: bool, query: String, reply: mpsc::Sender<String> },
    Run { seq: u64, index: usize },
    Copied(serde_json::Value),
}

pub struct Engine {
    dir: PathBuf,
    /// Extensions that ship with the app; a user extension with the same name replaces one.
    bundled: Option<PathBuf>,
    extensions: Mutex<BTreeMap<String, Extension>>,
    next_seq: AtomicU64,
    /// The seq of the latest foreground search; anything older is cancelled.
    current: Arc<AtomicU64>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let dir = crate::config::data_dir().join("extensions");
        _ = std::fs::create_dir_all(&dir);
        let bundled = std::env::var_os("NATIVECAST_BUILTIN_DIR")
            .map(PathBuf::from)
            .or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("../Resources/extensions")));
        let engine = Arc::new(Self {
            dir,
            bundled,
            extensions: Mutex::default(),
            next_seq: AtomicU64::new(0),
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

    pub fn is_current(&self, seq: u64) -> bool {
        self.current.load(Ordering::SeqCst) == seq
    }

    pub fn search(self: &Arc<Self>, query: String) {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.current.store(seq, Ordering::SeqCst);
        let engine = self.clone();
        thread::spawn(move || {
            if !engine.is_current(seq) {
                return;
            }
            crate::emit(Event::Results { seq, rows: Vec::new(), searching: true, reset: true });
            let mut rows = Vec::new();
            for batch in engine.dispatch_search(seq, query, true) {
                if !engine.is_current(seq) {
                    return;
                }
                if !batch.is_empty() {
                    batch.into_iter().for_each(|row| insert_row(&mut rows, row));
                    crate::emit(Event::Results { seq, rows: rows.clone(), searching: true, reset: false });
                }
            }
            if engine.is_current(seq) {
                crate::emit(Event::Results { seq, rows, searching: false, reset: false });
            }
        });
    }

    /// Runs `query` in the background and performs its top row, without showing the launcher or
    /// cancelling its search.
    pub fn run_top(self: &Arc<Self>, query: String) {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let engine = self.clone();
        thread::spawn(move || {
            let mut rows = Vec::new();
            for batch in engine.dispatch_search(seq, query, false) {
                batch.into_iter().for_each(|row| insert_row(&mut rows, row));
            }
            if let Some(top) = rows.into_iter().next() {
                engine.run(&top.source, top.seq, top.action);
            }
        });
    }

    fn dispatch_search(&self, seq: u64, mut query: String, cancellable: bool) -> mpsc::Receiver<Vec<Row>> {
        let extensions: Vec<(String, Extension)> =
            self.extensions.lock().unwrap().iter().map(|(name, ext)| (name.clone(), ext.clone())).collect();
        for (_, extension) in extensions.iter().filter(|(_, ext)| ext.declared.query) {
            let (reply, replies) = mpsc::channel();
            _ = extension.jobs.send(Job::Query { seq, cancellable, query: query.clone(), reply });
            if let Ok(changed) = replies.recv() {
                query = changed;
            }
        }
        let (first, rest) = query.split_once(' ').unwrap_or((&query, ""));
        let keyword = extensions.iter().any(|(_, ext)| ext.declared.keyword.as_deref() == Some(first)).then_some(first);
        // The `q` an extension's `search` gets: without its keyword, and without spaces at either end.
        let text = if keyword.is_some() { rest.trim() } else { query.trim() };
        let (rows, results) = mpsc::channel();
        for (_, extension) in &extensions {
            let runs = match keyword {
                Some(keyword) => extension.declared.keyword.as_deref() == Some(keyword),
                None => !text.is_empty() || extension.declared.empty,
            };
            if runs {
                _ = extension.jobs.send(Job::Search {
                    seq,
                    cancellable,
                    query: text.to_string(),
                    keyword: keyword.is_some(),
                    rows: rows.clone(),
                });
            }
        }
        results
    }

    pub fn loaded(&self) -> Vec<snapshot::Extension> {
        let extensions = self.extensions.lock().unwrap();
        extensions.iter().map(|(name, ext)| snapshot::Extension { name: name.clone(), bundled: ext.bundled }).collect()
    }

    /// Hands what `copy` reads off the clipboard to every extension with a `copied` hook; with
    /// none, nothing is read.
    pub fn copied(&self, copy: impl FnOnce() -> Option<serde_json::Value>) {
        let hooks: Vec<_> =
            self.extensions.lock().unwrap().values().filter(|ext| ext.declared.copied).cloned().collect();
        if let Some(copy) = (!hooks.is_empty()).then(copy).flatten() {
            hooks.iter().for_each(|extension| _ = extension.jobs.send(Job::Copied(copy.clone())));
        }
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
            Ok(Ok(declared)) => {
                self.extensions.lock().unwrap().insert(name.to_string(), Extension { jobs, declared, bundled });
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
    let api = install_api(&lua, name, entry, current.clone(), call.clone(), is_cancelled.clone());
    // What src/api.lua returns once it has loaded the extension: what it declared, and how to ask it.
    type Loaded = (Value, Option<Function>, Option<Function>, Function, Option<Function>);
    let (search, query_hook, run, copied) = match api.and_then(|(declared, search, query, run, copied): Loaded| {
        Ok((lua.from_value(declared)?, search, query, run, copied))
    }) {
        Ok((declared, search, query, run, copied)) => {
            _ = loaded.send(Ok(declared));
            (search, query, run, copied)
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
    for job in queue {
        match job {
            Job::Search { seq, cancellable, query, keyword, rows } => {
                let Some(search) = &search else { continue };
                if cancellable && current.load(Ordering::SeqCst) != seq {
                    continue;
                }
                call.set(Some(Call::new(cancellable.then_some(seq), TIMEOUT)));
                let found = search.call((seq, query, keyword)).and_then(|found| lua.from_value::<Vec<Row>>(found));
                call.set(None);
                match found {
                    Ok(found) => {
                        let batch = found.into_iter().map(|row| Row { source: name.to_string(), seq, ..row }).collect();
                        _ = rows.send(batch);
                    }
                    Err(error) if cancellable => report(seq, error),
                    Err(_) => {}
                }
            }
            Job::Query { seq, cancellable, query, reply } => {
                let Some(hook) = &query_hook else { continue };
                call.set(Some(Call::new(cancellable.then_some(seq), TIMEOUT)));
                let result = hook.call::<Option<String>>(query.clone());
                call.set(None);
                match result {
                    Ok(changed) => _ = reply.send(changed.unwrap_or(query)),
                    Err(error) => {
                        if cancellable {
                            report(seq, error);
                        }
                        _ = reply.send(query);
                    }
                }
            }
            Job::Run { seq, index } => {
                call.set(Some(Call::new(None, RUN_TIMEOUT)));
                let ran = run.call::<bool>((seq, index));
                call.set(None);
                match ran {
                    // The rows of a newer search have replaced the one this callback belonged to.
                    Ok(false) => continue,
                    Ok(true) => {}
                    Err(error) => crate::emit(Event::Status(format!("Error in {name}: {}", first_line(&error)))),
                }
                crate::emit(Event::RunFinished);
            }
            Job::Copied(copy) => {
                let Some(hook) = &copied else { continue };
                call.set(Some(Call::new(None, TIMEOUT)));
                let result = lua.to_value(&copy).and_then(|copy| hook.call::<()>(copy));
                call.set(None);
                if let Err(error) = result {
                    crate::emit(Event::Status(format!("Error in {name}: {}", first_line(&error))));
                }
            }
        }
    }
}

/// Sets up `onesearch`, loads the extension at `entry`, and returns what src/api.lua says of it.
fn install_api<R: mlua::FromLuaMulti>(
    lua: &Lua,
    name: &str,
    entry: &Path,
    current: Arc<AtomicU64>,
    call: Rc<Cell<Option<Call>>>,
    is_cancelled: impl Fn(&Call) -> bool + Clone + 'static,
) -> mlua::Result<R> {
    let api = lua.create_table()?;
    let http = lua.create_table()?;
    let http_call = call.clone();
    let (exec_call, load_call) = (call.clone(), call.clone());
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
        lua.create_function(|_, dir: PathBuf| {
            Ok(std::fs::read_dir(&dir)
                .map(|entries| entries.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>())
                .unwrap_or_default())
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
    // `kind` is nil for text, "file" for file paths, one per line, or "image" for the path of a PNG file.
    clipboard.set(
        "write",
        lua.create_function(|_, (text, kind): (String, Option<String>)| {
            crate::mac::copy(&text, kind.as_deref());
            Ok(())
        })?,
    )?;
    api.set("clipboard", clipboard)?;
    api.set(
        "paste",
        lua.create_function(|_, (text, kind): (String, Option<String>)| {
            crate::emit(Event::Hide);
            crate::mac::copy(&text, kind.as_deref());
            crate::mac::paste();
            Ok(())
        })?,
    )?;
    lua.globals().set("onesearch", api)?;
    let link = lua.create_function(|_, url: String| {
        crate::emit(Event::Link(url));
        Ok(())
    })?;
    let current = lua.create_function(move |_, ()| Ok(current.load(Ordering::SeqCst)))?;
    // The rest of the API is written in Lua, and so is loading the extension.
    load_call.set(Some(Call::new(None, TIMEOUT)));
    let loaded = lua.load(include_str!("api.lua")).set_name("=api.lua").call((name, entry, link, current));
    load_call.set(None);
    loaded
}

/// Inserts a row in display order: highest score first, equal scores by source name, and one
/// source's rows keep the order it gave them.
fn insert_row(rows: &mut Vec<Row>, row: Row) {
    let at = rows.partition_point(|r| r.score > row.score || (r.score == row.score && r.source <= row.source));
    rows.insert(at, row);
}

fn first_line(error: &mlua::Error) -> String {
    error.to_string().lines().next().unwrap_or_default().to_string()
}
