// Each extension runs on its own thread with its own Lua state, so a slow or broken one leaves the
// others alone. Only the latest foreground search counts; older ones are cancelled.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mlua::{Function, HookTriggers, Lua, LuaSerdeExt, Value, VmState};

use crate::{Event, config, snapshot};

const TIMEOUT: Duration = Duration::from_secs(5);
const RUN_TIMEOUT: Duration = Duration::from_secs(30);

/// A row as src/api.lua hands it over, from what an extension's `search` returned.
#[derive(Clone, serde::Deserialize)]
pub struct Row {
    #[serde(skip)]
    pub source: String,
    #[serde(skip)]
    pub seq: u64,
    pub title: String,
    pub subtitle: String,
    pub action: usize,
    pub actions: Vec<RowAction>,
    pub icon: Option<String>,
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
    bundled: bool,
}

#[derive(Clone, serde::Deserialize)]
struct Declared {
    keyword: Option<String>,
    query: bool,
    empty: bool,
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
    bundled: Option<PathBuf>,
    extensions: Mutex<BTreeMap<String, Extension>>,
    next_seq: AtomicU64,
    current: Arc<AtomicU64>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let dir = config::data_dir().join("extensions");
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
        let watcher = engine.clone();
        let disabled = config::current().disabled.clone();
        thread::spawn(move || {
            let mut names: Vec<String> = [Some(&watcher.dir), watcher.bundled.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(|dir| std::fs::read_dir(dir).ok())
                .flatten()
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect();
            names.sort();
            names.dedup();
            names.iter().for_each(|name| watcher.reload(name));
            crate::emit(Event::Status("Ready".to_string()));
            watcher.watch(disabled);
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

    /// Runs `query` in the background and performs its top row without disturbing the launcher.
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
        for (_, ext) in extensions.iter().filter(|(_, ext)| ext.declared.query) {
            let (reply, replies) = mpsc::channel();
            _ = ext.jobs.send(Job::Query { seq, cancellable, query: query.clone(), reply });
            if let Ok(changed) = replies.recv() {
                query = changed;
            }
        }
        let (first, rest) = query.split_once(' ').unwrap_or((&query, ""));
        let keyword = extensions.iter().any(|(_, ext)| ext.declared.keyword.as_deref() == Some(first)).then_some(first);
        let text = if keyword.is_some() { rest.trim() } else { query.trim() };
        let (rows, results) = mpsc::channel();
        for (_, ext) in &extensions {
            let runs = match keyword {
                Some(kw) => ext.declared.keyword.as_deref() == Some(kw),
                None => !text.is_empty() || ext.declared.empty,
            };
            if runs {
                _ = ext.jobs.send(Job::Search {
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
        let map = self.extensions.lock().unwrap();
        map.iter().map(|(name, ext)| snapshot::Extension { name: name.clone(), bundled: ext.bundled }).collect()
    }

    /// Hands what `copy` reads off the clipboard to every extension with a `copied` hook.
    pub fn copied(&self, copy: impl FnOnce() -> Option<serde_json::Value>) {
        let hooks: Vec<_> =
            self.extensions.lock().unwrap().values().filter(|ext| ext.declared.copied).cloned().collect();
        if let Some(copy) = (!hooks.is_empty()).then(copy).flatten() {
            hooks.iter().for_each(|ext| _ = ext.jobs.send(Job::Copied(copy.clone())));
        }
    }

    pub fn run(&self, source: &str, seq: u64, index: usize) {
        if let Some(ext) = self.extensions.lock().unwrap().get(source) {
            _ = ext.jobs.send(Job::Run { seq, index });
        }
    }

    fn watch(&self, disabled: Vec<String>) {
        let (changes, paths) = mpsc::channel();
        let _watcher = match config::watch_dir(&self.dir, true, changes.clone()) {
            Ok(watcher) => watcher,
            Err(error) => return crate::emit(Event::Status(format!("Error in extensions: {error}"))),
        };
        let disabled = Mutex::new(disabled);
        let dir = self.dir.clone();
        config::watch(move || {
            let now = config::current().disabled.clone();
            let mut before = disabled.lock().unwrap();
            for name in now.iter().chain(before.iter()).filter(|n| now.contains(n) != before.contains(n)) {
                _ = changes.send(dir.join(name));
            }
            *before = now;
        });
        let canonical = self.dir.canonicalize().unwrap_or_else(|_| self.dir.clone());
        let name_of = |path: PathBuf| {
            let rel = path.strip_prefix(&self.dir).or_else(|_| path.strip_prefix(&canonical)).ok()?;
            let name = rel.components().next()?.as_os_str().to_str()?.to_string();
            (!name.starts_with('.')).then_some(name)
        };
        while let Some(batch) = config::debounce(&paths) {
            let changed: HashSet<String> = batch.into_iter().filter_map(name_of).collect();
            changed.iter().for_each(|name| self.reload(name));
        }
    }

    fn reload(&self, name: &str) {
        if config::current().disabled.iter().any(|disabled| disabled == name) {
            if self.extensions.lock().unwrap().remove(name).is_some() {
                crate::emit(Event::Status(format!("Disabled {name}")));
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
            return crate::emit(Event::Status(format!("Removed {name}")));
        };
        let bundled = !entry.starts_with(&self.dir);
        let started = Instant::now();
        let (jobs, queue) = mpsc::channel();
        let (loaded, load_result) = mpsc::channel();
        let (current, thread_name) = (self.current.clone(), name.to_string());
        thread::spawn(move || run(&thread_name, &entry, current, loaded, queue));
        match load_result.recv() {
            Ok(Ok(declared)) => {
                self.extensions.lock().unwrap().insert(name.to_string(), Extension { jobs, declared, bundled });
                crate::emit(Event::Status(format!("Loaded {name} in {} ms", started.elapsed().as_millis())));
            }
            Ok(Err(message)) => {
                self.extensions.lock().unwrap().remove(name);
                crate::emit(Event::Status(format!("Error in {name}: {message}")));
            }
            Err(_) => _ = self.extensions.lock().unwrap().remove(name),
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
    let cancelled = {
        let current = current.clone();
        move |c: &Call| c.seq.is_some_and(|seq| current.load(Ordering::SeqCst) != seq)
    };
    let (hook_call, hook_cancelled) = (call.clone(), cancelled.clone());
    lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |_, _| match hook_call.get() {
        Some(c) if hook_cancelled(&c) => Err(mlua::Error::runtime("cancelled")),
        Some(c) if Instant::now() > c.deadline => Err(c.timed_out()),
        _ => Ok(VmState::Continue),
    })
    .expect("lua hook");
    let dispatch = match load_extension(&lua, name, entry, current.clone(), call.clone(), cancelled) {
        Ok((declared, dispatch)) => {
            _ = loaded.send(Ok(declared));
            dispatch
        }
        Err(error) => {
            _ = loaded.send(Err(first_line(&error)));
            return;
        }
    };
    let invoke = |seq: Option<u64>, limit: Duration, f: &mut dyn FnMut() -> mlua::Result<Value>| {
        call.set(Some(Call::new(seq, limit)));
        let out = f();
        call.set(None);
        out
    };
    let report = |seq: u64, error: mlua::Error| {
        if current.load(Ordering::SeqCst) == seq {
            crate::emit(Event::SearchError(seq, format!("Error in {name}: {}", first_line(&error))));
        }
    };
    for job in queue {
        match job {
            Job::Search { seq, cancellable, query, keyword, rows } => {
                if cancellable && current.load(Ordering::SeqCst) != seq {
                    continue;
                }
                let found = invoke(cancellable.then_some(seq), TIMEOUT, &mut || {
                    dispatch.call(("search", seq, query.as_str(), keyword))
                })
                .and_then(|v| lua.from_value::<Vec<Row>>(v));
                match found {
                    Ok(found) => {
                        _ = rows.send(found.into_iter().map(|r| Row { source: name.to_string(), seq, ..r }).collect());
                    }
                    Err(error) if cancellable => report(seq, error),
                    Err(_) => {}
                }
            }
            Job::Query { seq, cancellable, query, reply } => {
                let res = invoke(cancellable.then_some(seq), TIMEOUT, &mut || dispatch.call(("query", query.as_str())))
                    .and_then(|v| lua.from_value::<Option<String>>(v));
                match res {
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
                let ran = invoke(None, RUN_TIMEOUT, &mut || dispatch.call(("run", seq, index)))
                    .and_then(|v| lua.from_value::<bool>(v));
                match ran {
                    Ok(false) => continue,
                    Ok(true) => {}
                    Err(error) => crate::emit(Event::Status(format!("Error in {name}: {}", first_line(&error)))),
                }
                crate::emit(Event::RunFinished);
            }
            Job::Copied(copy) => {
                let res = invoke(None, TIMEOUT, &mut || dispatch.call(("copied", lua.to_value(&copy)?)));
                if let Err(error) = res {
                    crate::emit(Event::Status(format!("Error in {name}: {}", first_line(&error))));
                }
            }
        }
    }
}

/// Gives `src/api.lua` the minimal native primitives and returns the extension's metadata and dispatcher.
fn load_extension(
    lua: &Lua,
    name: &str,
    entry: &Path,
    current: Arc<AtomicU64>,
    call: Rc<Cell<Option<Call>>>,
    cancelled: impl Fn(&Call) -> bool + Clone + 'static,
) -> mlua::Result<(Declared, Function)> {
    let native = lua.create_table()?;
    let (http_call, exec_call, load_call) = (call.clone(), call.clone(), call.clone());
    let http_cancelled = cancelled.clone();
    native.set("dir", config::data_dir().to_string_lossy())?;
    native.set(
        "http_get",
        lua.create_function(move |_, url: String| {
            let left = http_call.get().map_or(TIMEOUT, |c| c.deadline.saturating_duration_since(Instant::now()));
            let agent: ureq::Agent =
                ureq::Agent::config_builder().timeout_global(Some(left)).http_status_as_error(false).build().into();
            let res = agent.get(&url).call().map_err(mlua::Error::external)?;
            let status = res.status().as_u16();
            let body = res.into_body().read_to_string().map_err(mlua::Error::external)?;
            if http_call.get().is_some_and(|c| http_cancelled(&c)) {
                return Err(mlua::Error::runtime("cancelled"));
            }
            Ok((body, status))
        })?,
    )?;
    native.set(
        "json_decode",
        lua.create_function(|lua, text: String| {
            lua.to_value(&serde_json::from_str::<serde_json::Value>(&text).map_err(mlua::Error::external)?)
        })?,
    )?;
    native.set(
        "json_encode",
        lua.create_function(|lua, value: Value| {
            let opts = mlua::serde::DeserializeOptions::new().sort_keys(true).encode_empty_tables_as_array(true);
            serde_json::to_string_pretty(&lua.from_value_with::<serde_json::Value>(value, opts)?)
                .map_err(mlua::Error::external)
        })?,
    )?;
    native.set(
        "sleep",
        lua.create_function(move |_, ms: u64| {
            let until = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < until {
                if let Some(c) = call.get() {
                    if cancelled(&c) {
                        return Ok(false);
                    }
                    if Instant::now() > c.deadline {
                        return Err(c.timed_out());
                    }
                }
                thread::sleep(Duration::from_millis(10).min(until.saturating_duration_since(Instant::now())));
            }
            Ok(true)
        })?,
    )?;
    native.set(
        "exec",
        lua.create_function(move |_, (program, args): (String, Option<Vec<String>>)| {
            use std::process::{Command, Stdio};
            let mut child = Command::new(program)
                .args(args.unwrap_or_default())
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(mlua::Error::external)?;
            let drain = |mut pipe: Box<dyn Read + Send>| {
                thread::spawn(move || {
                    let mut bytes = Vec::new();
                    _ = pipe.read_to_end(&mut bytes);
                    String::from_utf8_lossy(&bytes).into_owned()
                })
            };
            let (out, err) =
                (drain(Box::new(child.stdout.take().unwrap())), drain(Box::new(child.stderr.take().unwrap())));
            let status = loop {
                if let Some(status) = child.try_wait().map_err(mlua::Error::external)? {
                    break status;
                }
                if let Some(c) = exec_call.get().filter(|c| Instant::now() > c.deadline) {
                    _ = child.kill();
                    _ = child.wait();
                    return Err(c.timed_out());
                }
                thread::sleep(Duration::from_millis(5));
            };
            Ok((out.join().unwrap_or_default(), status.code(), err.join().unwrap_or_default()))
        })?,
    )?;
    native.set(
        "fs_list",
        lua.create_function(|_, dir: PathBuf| {
            Ok(std::fs::read_dir(&dir)
                .map(|es| es.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>())
                .unwrap_or_default())
        })?,
    )?;
    native.set(
        "fs_stat",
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
    native.set(
        "plist_read",
        lua.create_function(|lua, path: PathBuf| match plist::Value::from_file(path) {
            Ok(value) => lua.to_value(&value),
            Err(_) => Ok(Value::Nil),
        })?,
    )?;
    native.set(
        "config_get",
        lua.create_function(|lua, key: String| match config::raw().get(&key) {
            Some(value) => lua.to_value(value),
            None => Ok(Value::Nil),
        })?,
    )?;
    native.set(
        "config_set",
        lua.create_function(|lua, (key, value): (String, Value)| {
            let opts = mlua::serde::DeserializeOptions::new().encode_empty_tables_as_array(true);
            config::set(&key, lua.from_value_with::<serde_json::Value>(value, opts)?);
            Ok(())
        })?,
    )?;
    native.set(
        "copy",
        lua.create_function(|_, (text, kind): (String, Option<String>)| {
            crate::mac::copy(&text, kind.as_deref());
            Ok(())
        })?,
    )?;
    native.set(
        "paste",
        lua.create_function(|_, (text, kind): (String, Option<String>)| {
            crate::emit(Event::Hide);
            crate::mac::copy(&text, kind.as_deref());
            crate::mac::paste();
            Ok(())
        })?,
    )?;
    native.set(
        "link",
        lua.create_function(|_, url: String| {
            crate::emit(Event::Link(url));
            Ok(())
        })?,
    )?;
    native.set("current", lua.create_function(move |_, ()| Ok(current.load(Ordering::SeqCst)))?)?;
    load_call.set(Some(Call::new(None, TIMEOUT)));
    let res: mlua::Result<(Value, Function)> =
        lua.load(include_str!("api.lua")).set_name("=api.lua").call((name, entry, native));
    load_call.set(None);
    let (declared, dispatch) = res?;
    Ok((lua.from_value(declared)?, dispatch))
}

fn insert_row(rows: &mut Vec<Row>, row: Row) {
    let at = rows.partition_point(|r| r.score > row.score || (r.score == row.score && r.source <= row.source));
    rows.insert(at, row);
}

fn first_line(error: &mlua::Error) -> String {
    error.to_string().lines().next().unwrap_or_default().to_string()
}
