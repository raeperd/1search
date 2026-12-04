// Each extension runs on its own thread with its own Lua VM, driven as a closure actor so a slow
// or broken extension leaves the others alone. Only the latest foreground search counts.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mlua::{Function, HookTriggers, IntoLuaMulti, Lua, LuaSerdeExt, Value, VmState};

use crate::{
    Event, config,
    snapshot::{self, Row},
};

const TIMEOUT: Duration = Duration::from_secs(5);
const RUN_TIMEOUT: Duration = Duration::from_secs(30);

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

#[derive(Clone, Copy)]
struct Call(Option<u64>, Instant, Duration);

impl Call {
    fn timed_out(self) -> mlua::Error {
        mlua::Error::runtime(format!("timed out after {}s", self.2.as_secs()))
    }
}

struct Vm<'a> {
    name: &'a str,
    lua: &'a Lua,
    dispatch: &'a Function,
    call: &'a Cell<Option<Call>>,
    current: &'a AtomicU64,
}

impl Vm<'_> {
    fn invoke(&self, seq: Option<u64>, limit: Duration, args: impl IntoLuaMulti) -> mlua::Result<Value> {
        self.call.set(Some(Call(seq, Instant::now() + limit, limit)));
        let out = self.dispatch.call(args);
        self.call.set(None);
        out
    }

    fn report_search(&self, seq: u64, err: mlua::Error) {
        if self.current.load(Ordering::SeqCst) == seq {
            crate::emit(Event::SearchError(seq, format!("Error in {}: {}", self.name, first_line(&err))));
        }
    }
}

type Job = Box<dyn FnOnce(&Vm) + Send>;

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
        let (watcher, disabled) = (engine.clone(), config::disabled(&config::raw()));
        thread::spawn(move || {
            let mut names: Vec<String> = [Some(&watcher.dir), watcher.bundled.as_ref()]
                .into_iter()
                .flatten()
                .filter_map(|d| std::fs::read_dir(d).ok())
                .flatten()
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| !n.starts_with('.'))
                .collect();
            names.sort();
            names.dedup();
            names.iter().for_each(|n| watcher.reload(n));
            crate::emit(Event::Status("Ready".into()));
            watcher.watch(disabled);
        });
        engine
    }

    pub fn is_current(&self, seq: u64) -> bool {
        self.current.load(Ordering::SeqCst) == seq
    }

    /// Searches all matching extensions. With `run_top`, runs in the background and performs the
    /// top row; otherwise streams sorted batches to the launcher UI.
    pub fn query(self: &Arc<Self>, mut query: String, run_top: bool) {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst) + 1;
        if !run_top {
            self.current.store(seq, Ordering::SeqCst);
        }
        let engine = self.clone();
        thread::spawn(move || {
            let cancellable = !run_top;
            if cancellable {
                if !engine.is_current(seq) {
                    return;
                }
                crate::emit(Event::Results(seq, Vec::new(), true, true));
            }
            let exts: Vec<Extension> = engine.extensions.lock().unwrap().values().cloned().collect();
            for ext in exts.iter().filter(|e| e.declared.query) {
                let ((tx, rx), q) = (mpsc::channel(), query.clone());
                _ = ext.jobs.send(Box::new(move |vm| {
                    let res = vm
                        .invoke(cancellable.then_some(seq), TIMEOUT, ("query", q.as_str()))
                        .and_then(|v| vm.lua.from_value::<Option<String>>(v));
                    match res {
                        Ok(changed) => _ = tx.send(changed.unwrap_or(q)),
                        Err(e) => {
                            if cancellable {
                                vm.report_search(seq, e);
                            }
                            _ = tx.send(q);
                        }
                    }
                }));
                if let Ok(changed) = rx.recv() {
                    query = changed;
                }
            }
            let (first, rest) = query.split_once(' ').unwrap_or((&query, ""));
            let keyword = exts.iter().any(|e| e.declared.keyword.as_deref() == Some(first)).then_some(first);
            let text = if keyword.is_some() { rest.trim() } else { query.trim() };
            let (tx, rx) = mpsc::channel::<Vec<Row>>();
            for ext in &exts {
                let runs = keyword
                    .map_or(!text.is_empty() || ext.declared.empty, |kw| ext.declared.keyword.as_deref() == Some(kw));
                if !runs {
                    continue;
                }
                let (q, kw, tx) = (text.to_string(), keyword.is_some(), tx.clone());
                _ = ext.jobs.send(Box::new(move |vm| {
                    if cancellable && vm.current.load(Ordering::SeqCst) != seq {
                        return;
                    }
                    let found = vm
                        .invoke(cancellable.then_some(seq), TIMEOUT, ("search", seq, q.as_str(), kw))
                        .and_then(|v| vm.lua.from_value::<Vec<Row>>(v));
                    match found {
                        Ok(found) => {
                            let batch: Vec<Row> = found
                                .into_iter()
                                .enumerate()
                                .map(|(i, r)| Row { source: vm.name.into(), seq, id: i + 1, ..r })
                                .collect();
                            _ = tx.send(batch);
                        }
                        Err(e) if cancellable => vm.report_search(seq, e),
                        Err(_) => {}
                    }
                }));
            }
            drop(tx);
            let mut rows: Vec<Row> = Vec::new();
            for batch in rx {
                if cancellable && !engine.is_current(seq) {
                    return;
                }
                if !batch.is_empty() {
                    for row in batch {
                        let at = rows.partition_point(|r| {
                            r.score > row.score || (r.score == row.score && r.source <= row.source)
                        });
                        rows.insert(at, row);
                    }
                    if cancellable {
                        crate::emit(Event::Results(seq, rows.clone(), true, false));
                    }
                }
            }
            if run_top {
                if let Some(top) = rows.into_iter().next() {
                    engine.run(&top.source, top.seq, top.id, 0);
                }
            } else if engine.is_current(seq) {
                crate::emit(Event::Results(seq, rows, false, false));
            }
        });
    }

    pub fn loaded(&self) -> Vec<snapshot::Extension> {
        let map = self.extensions.lock().unwrap();
        map.iter().map(|(name, e)| snapshot::Extension { name: name.clone(), bundled: e.bundled }).collect()
    }

    pub fn copied(&self, copy: impl FnOnce() -> Option<serde_json::Value>) {
        let hooks: Vec<_> = self.extensions.lock().unwrap().values().filter(|e| e.declared.copied).cloned().collect();
        if let Some(copy) = (!hooks.is_empty()).then(copy).flatten() {
            for ext in hooks {
                let copy = copy.clone();
                _ = ext.jobs.send(Box::new(move |vm| {
                    if let Err(e) = vm.lua.to_value(&copy).and_then(|v| vm.invoke(None, TIMEOUT, ("copied", v))) {
                        crate::emit(Event::Status(format!("Error in {}: {}", vm.name, first_line(&e))));
                    }
                }));
            }
        }
    }

    pub fn run(&self, source: &str, seq: u64, row: usize, extra: usize) {
        if let Some(ext) = self.extensions.lock().unwrap().get(source) {
            _ = ext.jobs.send(Box::new(move |vm| {
                match vm.invoke(None, RUN_TIMEOUT, ("run", seq, row, extra)).and_then(|v| vm.lua.from_value::<bool>(v))
                {
                    Ok(false) => return,
                    Ok(true) => {}
                    Err(e) => crate::emit(Event::Status(format!("Error in {}: {}", vm.name, first_line(&e)))),
                }
                crate::emit(Event::RunFinished);
            }));
        }
    }

    fn watch(&self, disabled: Vec<String>) {
        let (tx, rx) = mpsc::channel();
        let _watcher = match config::watch_dir(&self.dir, true, tx.clone()) {
            Ok(w) => w,
            Err(e) => return crate::emit(Event::Status(format!("Error in extensions: {e}"))),
        };
        let (disabled, dir) = (Mutex::new(disabled), self.dir.clone());
        config::watch(move || {
            let (now, mut before) = (config::disabled(&config::raw()), disabled.lock().unwrap());
            for n in now.iter().chain(before.iter()).filter(|n| now.contains(n) != before.contains(n)) {
                _ = tx.send(dir.join(n));
            }
            *before = now;
        });
        let canon = self.dir.canonicalize().unwrap_or_else(|_| self.dir.clone());
        let name_of = |p: PathBuf| {
            let rel = p.strip_prefix(&self.dir).or_else(|_| p.strip_prefix(&canon)).ok()?;
            let name = rel.components().next()?.as_os_str().to_str()?.to_string();
            (!name.starts_with('.')).then_some(name)
        };
        while let Some(batch) = config::debounce(&rx) {
            batch.into_iter().filter_map(name_of).collect::<HashSet<_>>().iter().for_each(|n| self.reload(n));
        }
    }

    fn reload(&self, name: &str) {
        if config::disabled(&config::raw()).iter().any(|d| d == name) {
            if self.extensions.lock().unwrap().remove(name).is_some() {
                crate::emit(Event::Status(format!("Disabled {name}")));
            }
            return;
        }
        let entry = [Some(&self.dir), self.bundled.as_ref()].into_iter().flatten().find_map(|dir| {
            let path = dir.join(name);
            let entry = if path.is_dir() { path.join("init.lua") } else { path };
            (entry.is_file() && entry.extension().is_some_and(|e| e == "lua")).then_some(entry)
        });
        let Some(entry) = entry else {
            self.extensions.lock().unwrap().remove(name);
            return crate::emit(Event::Status(format!("Removed {name}")));
        };
        let (bundled, started) = (!entry.starts_with(&self.dir), Instant::now());
        let ((jobs, queue), (loaded, load_result)) = (mpsc::channel(), mpsc::channel());
        let (current, thread_name) = (self.current.clone(), name.to_string());
        thread::spawn(move || run_vm(&thread_name, &entry, current, loaded, queue));
        match load_result.recv() {
            Ok(Ok(declared)) => {
                self.extensions.lock().unwrap().insert(name.into(), Extension { jobs, declared, bundled });
                crate::emit(Event::Status(format!("Loaded {name} in {} ms", started.elapsed().as_millis())));
            }
            Ok(Err(msg)) => {
                self.extensions.lock().unwrap().remove(name);
                crate::emit(Event::Status(format!("Error in {name}: {msg}")));
            }
            Err(_) => _ = self.extensions.lock().unwrap().remove(name),
        }
    }
}

fn run_vm(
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
        move |c: &Call| c.0.is_some_and(|seq| current.load(Ordering::SeqCst) != seq)
    };
    let (hook_call, hook_cancelled) = (call.clone(), cancelled.clone());
    lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |_, _| match hook_call.get() {
        Some(c) if hook_cancelled(&c) => Err(mlua::Error::runtime("cancelled")),
        Some(c) if Instant::now() > c.1 => Err(c.timed_out()),
        _ => Ok(VmState::Continue),
    })
    .expect("lua hook");
    let dispatch = match load_extension(&lua, name, entry, current.clone(), call.clone(), cancelled) {
        Ok((declared, dispatch)) => {
            _ = loaded.send(Ok(declared));
            dispatch
        }
        Err(e) => {
            _ = loaded.send(Err(first_line(&e)));
            return;
        }
    };
    let vm = Vm { name, lua: &lua, dispatch: &dispatch, call: &call, current: &current };
    for job in queue {
        job(&vm);
    }
}

fn load_extension(
    lua: &Lua,
    name: &str,
    entry: &Path,
    current: Arc<AtomicU64>,
    call: Rc<Cell<Option<Call>>>,
    cancelled: impl Fn(&Call) -> bool + Clone + 'static,
) -> mlua::Result<(Declared, Function)> {
    let native = lua.create_table()?;
    let (http_call, exec_call, load_call, http_cancelled) =
        (call.clone(), call.clone(), call.clone(), cancelled.clone());
    macro_rules! bind {
        ($k:expr, $f:expr) => {
            native.set($k, lua.create_function($f)?)?;
        };
    }
    native.set("dir", config::data_dir().to_string_lossy())?;
    bind!("http_get", move |_, url: String| {
        let left = http_call.get().map_or(TIMEOUT, |c| c.1.saturating_duration_since(Instant::now()));
        let agent: ureq::Agent =
            ureq::Agent::config_builder().timeout_global(Some(left)).http_status_as_error(false).build().into();
        let res = agent.get(&url).call().map_err(mlua::Error::external)?;
        let (status, body) = (res.status().as_u16(), res.into_body().read_to_string().map_err(mlua::Error::external)?);
        if http_call.get().is_some_and(|c| http_cancelled(&c)) {
            return Err(mlua::Error::runtime("cancelled"));
        }
        Ok((body, status))
    });
    bind!("json_decode", |lua, text: String| {
        lua.to_value(&serde_json::from_str::<serde_json::Value>(&text).map_err(mlua::Error::external)?)
    });
    bind!("json_encode", |lua, value: Value| {
        let opts = mlua::serde::DeserializeOptions::new().sort_keys(true).encode_empty_tables_as_array(true);
        serde_json::to_string_pretty(&lua.from_value_with::<serde_json::Value>(value, opts)?)
            .map_err(mlua::Error::external)
    });
    bind!("sleep", move |_, ms: u64| {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            if let Some(c) = call.get() {
                if cancelled(&c) {
                    return Ok(false);
                }
                if Instant::now() > c.1 {
                    return Err(c.timed_out());
                }
            }
            thread::sleep(Duration::from_millis(10).min(until.saturating_duration_since(Instant::now())));
        }
        Ok(true)
    });
    bind!("exec", move |_, (program, args): (String, Option<Vec<String>>)| {
        let mut child = Command::new(program)
            .args(args.unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(mlua::Error::external)?;
        let (out, err) = (drain(child.stdout.take().unwrap()), drain(child.stderr.take().unwrap()));
        let status = loop {
            if let Some(s) = child.try_wait().map_err(mlua::Error::external)? {
                break s;
            }
            if let Some(c) = exec_call.get().filter(|c| Instant::now() > c.1) {
                _ = child.kill();
                _ = child.wait();
                return Err(c.timed_out());
            }
            thread::sleep(Duration::from_millis(5));
        };
        Ok((out.join().unwrap_or_default(), status.code(), err.join().unwrap_or_default()))
    });
    bind!("fs_list", |_, dir: PathBuf| {
        Ok(std::fs::read_dir(&dir)
            .map(|es| es.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>())
            .unwrap_or_default())
    });
    bind!("fs_stat", |_, path: PathBuf| {
        Ok(path
            .canonicalize()
            .ok()
            .zip(crate::mac::times(&path))
            .map_or((None, 0., 0.), |(r, (m, a))| (Some(r.to_string_lossy().into_owned()), m, a)))
    });
    bind!("plist_read", |lua, path: PathBuf| plist::Value::from_file(path)
        .map_or(Ok(Value::Nil), |v| lua.to_value(&v)));
    bind!("config_get", |lua, key: String| config::raw().get(&key).map_or(Ok(Value::Nil), |v| lua.to_value(v)));
    bind!("config_set", |lua, (key, value): (String, Value)| {
        let opts = mlua::serde::DeserializeOptions::new().encode_empty_tables_as_array(true);
        config::set(&key, lua.from_value_with::<serde_json::Value>(value, opts)?);
        Ok(())
    });
    bind!("copy", |_, (text, kind): (String, Option<String>)| {
        crate::mac::copy(&text, kind.as_deref());
        Ok(())
    });
    bind!("paste", |_, (text, kind): (String, Option<String>)| {
        crate::emit(Event::Hide);
        crate::mac::copy(&text, kind.as_deref());
        crate::mac::paste();
        Ok(())
    });
    bind!("link", |_, url: String| {
        crate::emit(Event::Link(url));
        Ok(())
    });
    bind!("current", move |_, ()| Ok(current.load(Ordering::SeqCst)));
    load_call.set(Some(Call(None, Instant::now() + TIMEOUT, TIMEOUT)));
    let res: mlua::Result<(Value, Function)> =
        lua.load(include_str!("api.lua")).set_name("=api.lua").call((name, entry, native));
    load_call.set(None);
    let (declared, dispatch) = res?;
    Ok((lua.from_value(declared)?, dispatch))
}

fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn first_line(error: &mlua::Error) -> String {
    error.to_string().lines().next().unwrap_or_default().to_string()
}
