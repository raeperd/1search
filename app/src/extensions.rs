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
use notify::{RecursiveMode, Watcher};

use crate::{Event, config, snapshot};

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

struct Guard {
    current: Arc<AtomicU64>,
    call: Cell<Option<(Option<u64>, Instant, Duration)>>,
}

impl Guard {
    fn cancelled(&self) -> bool {
        self.call.get().and_then(|c| c.0).is_some_and(|s| self.current.load(Ordering::SeqCst) != s)
    }
    fn timed_out(&self) -> Option<mlua::Error> {
        self.call.get().filter(|c| Instant::now() > c.1).map(|c| err(format!("timed out after {}s", c.2.as_secs())))
    }
    fn check(&self) -> mlua::Result<()> {
        if self.cancelled() { Err(err("cancelled")) } else { self.timed_out().map_or(Ok(()), Err) }
    }
    fn run<T>(&self, seq: Option<u64>, limit: Duration, f: impl FnOnce() -> T) -> T {
        self.call.set(Some((seq, Instant::now() + limit, limit)));
        let out = f();
        self.call.set(None);
        out
    }
}

struct Vm<'a> {
    name: &'a str,
    lua: &'a Lua,
    dispatch: &'a Function,
    guard: &'a Guard,
}

impl Vm<'_> {
    fn invoke(&self, seq: Option<u64>, limit: Duration, args: impl IntoLuaMulti) -> mlua::Result<Value> {
        self.guard.run(seq, limit, || self.dispatch.call(args))
    }
    fn fail(&self, seq: Option<u64>, e: mlua::Error) {
        let msg = format!("Error in {}: {}", self.name, e.to_string().lines().next().unwrap_or_default());
        match seq {
            Some(s) if self.guard.current.load(Ordering::SeqCst) == s => crate::emit(Event::SearchError(s, msg)),
            None => crate::emit(Event::Status(msg)),
            _ => {}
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
        let watcher = engine.clone();
        thread::spawn(move || watcher.boot_and_watch());
        engine
    }

    pub fn is_current(&self, seq: u64) -> bool {
        self.current.load(Ordering::SeqCst) == seq
    }

    /// Searches all matching extensions: with `run_top`, performs the top row in the background;
    /// otherwise streams sorted batches to the launcher UI.
    pub fn query(self: &Arc<Self>, mut query: String, run_top: bool) {
        let seq = self.next_seq.fetch_add(1, Ordering::SeqCst) + 1;
        if !run_top {
            self.current.store(seq, Ordering::SeqCst);
        }
        let engine = self.clone();
        thread::spawn(move || {
            let live = !run_top;
            if live {
                if !engine.is_current(seq) {
                    return;
                }
                crate::emit(Event::Results(seq, Vec::new(), true, true));
            }
            let exts: Vec<Extension> = engine.extensions.lock().unwrap().values().cloned().collect();
            for ext in exts.iter().filter(|e| e.declared.query) {
                let ((tx, rx), q) = (mpsc::channel(), query.clone());
                _ = ext.jobs.send(Box::new(move |vm| {
                    match vm
                        .invoke(live.then_some(seq), TIMEOUT, ("query", q.as_str()))
                        .and_then(|v| vm.lua.from_value::<Option<String>>(v))
                    {
                        Ok(changed) => _ = tx.send(changed),
                        Err(e) if live => vm.fail(Some(seq), e),
                        Err(_) => {}
                    }
                }));
                if let Ok(Some(changed)) = rx.recv() {
                    query = changed;
                }
            }
            let (first, rest) = query.split_once(' ').unwrap_or((&query, ""));
            let kw = exts.iter().any(|e| e.declared.keyword.as_deref() == Some(first)).then_some(first);
            let text = if kw.is_some() { rest.trim() } else { query.trim() };
            let (tx, rx) = mpsc::channel::<Vec<snapshot::Row>>();
            for ext in exts.iter().filter(|e| {
                kw.map_or(!text.is_empty() || e.declared.empty, |k| e.declared.keyword.as_deref() == Some(k))
            }) {
                let (q, has_kw, tx) = (text.to_string(), kw.is_some(), tx.clone());
                _ = ext.jobs.send(Box::new(move |vm| {
                    if live && vm.guard.current.load(Ordering::SeqCst) != seq {
                        return;
                    }
                    match vm
                        .invoke(live.then_some(seq), TIMEOUT, ("search", seq, q.as_str(), has_kw))
                        .and_then(|v| vm.lua.from_value::<Vec<snapshot::Row>>(v))
                    {
                        Ok(found) => {
                            let rows = found
                                .into_iter()
                                .enumerate()
                                .map(|(i, r)| snapshot::Row { source: vm.name.into(), seq, id: i + 1, ..r })
                                .collect();
                            _ = tx.send(rows);
                        }
                        Err(e) if live => vm.fail(Some(seq), e),
                        Err(_) => {}
                    }
                }));
            }
            drop(tx);
            let mut rows: Vec<snapshot::Row> = Vec::new();
            for batch in rx {
                if live && !engine.is_current(seq) {
                    return;
                }
                if !batch.is_empty() {
                    for row in batch {
                        let at = rows.partition_point(|r| {
                            r.score > row.score || (r.score == row.score && r.source <= row.source)
                        });
                        rows.insert(at, row);
                    }
                    if live {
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
        self.extensions
            .lock()
            .unwrap()
            .iter()
            .map(|(n, e)| snapshot::Extension { name: n.clone(), bundled: e.bundled })
            .collect()
    }

    pub fn copied(&self, copy: impl FnOnce() -> Option<serde_json::Value>) {
        let hooks: Vec<_> = self.extensions.lock().unwrap().values().filter(|e| e.declared.copied).cloned().collect();
        if let Some(copy) = (!hooks.is_empty()).then(copy).flatten() {
            for ext in hooks {
                let copy = copy.clone();
                _ = ext.jobs.send(Box::new(move |vm| {
                    if let Err(e) = vm.lua.to_value(&copy).and_then(|v| vm.invoke(None, TIMEOUT, ("copied", v))) {
                        vm.fail(None, e);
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
                    Err(e) => vm.fail(None, e),
                }
                crate::emit(Event::RunFinished);
            }));
        }
    }

    fn boot_and_watch(&self) {
        let mut names: Vec<String> = [Some(&self.dir), self.bundled.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort();
        names.dedup();
        names.iter().for_each(|n| self.reload(n));

        let (data, (tx, rx)) = (config::data_dir(), mpsc::channel());
        let watch = || -> notify::Result<_> {
            let mut w = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                if let Ok(ev) = ev {
                    ev.paths.into_iter().for_each(|p| _ = tx.send(p));
                }
            })?;
            w.watch(&data, RecursiveMode::Recursive)?;
            Ok(w)
        };
        let _w = match watch() {
            Ok(w) => w,
            Err(e) => return crate::emit(Event::Status(format!("Error in extensions: {e}"))),
        };
        let mut disabled = config::disabled(&config::raw());
        crate::emit(Event::Status("Ready".into()));

        let canon = data.canonicalize().unwrap_or_else(|_| data.clone());
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(next) = rx.recv_timeout(Duration::from_millis(50)) {
                batch.push(next);
            }
            let (mut cfg_changed, mut dirty) = (false, HashSet::new());
            for p in batch {
                let Ok(rel) = p.strip_prefix(&data).or_else(|_| p.strip_prefix(&canon)) else { continue };
                let mut parts = rel.components();
                match parts.next().and_then(|c| c.as_os_str().to_str()) {
                    Some("config.json") if parts.next().is_none() => cfg_changed = true,
                    Some("extensions") => {
                        if let Some(n) =
                            parts.next().and_then(|c| c.as_os_str().to_str()).filter(|n| !n.starts_with('.'))
                        {
                            dirty.insert(n.to_string());
                        }
                    }
                    _ => {}
                }
            }
            if cfg_changed {
                config::reload();
                crate::emit(Event::Config);
                let now = config::disabled(&config::raw());
                for n in now.iter().chain(&disabled).filter(|n| now.contains(n) != disabled.contains(n)) {
                    dirty.insert(n.clone());
                }
                disabled = now;
            }
            dirty.iter().for_each(|n| self.reload(n));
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
    let (lua, guard) = (Lua::new(), Rc::new(Guard { current, call: Cell::new(None) }));
    let hg = guard.clone();
    lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |_, _| hg.check().map(|()| VmState::Continue))
        .expect("lua hook");
    let dispatch = match load_extension(&lua, name, entry, &guard) {
        Ok((declared, dispatch)) => {
            _ = loaded.send(Ok(declared));
            dispatch
        }
        Err(e) => {
            _ = loaded.send(Err(e.to_string().lines().next().unwrap_or_default().into()));
            return;
        }
    };
    let vm = Vm { name, lua: &lua, dispatch: &dispatch, guard: &guard };
    for job in queue {
        job(&vm);
    }
}

fn load_extension(lua: &Lua, name: &str, entry: &Path, g: &Rc<Guard>) -> mlua::Result<(Declared, Function)> {
    let native = lua.create_table()?;
    let (hg, sg, eg, cg) = (g.clone(), g.clone(), g.clone(), g.clone());
    macro_rules! bind {
        ($k:expr, $f:expr) => {
            native.set($k, lua.create_function($f)?)?;
        };
    }
    native.set("dir", config::data_dir().to_string_lossy())?;
    bind!("http_get", move |_, url: String| {
        let left = hg.call.get().map_or(TIMEOUT, |c| c.1.saturating_duration_since(Instant::now()));
        let agent: ureq::Agent =
            ureq::Agent::config_builder().timeout_global(Some(left)).http_status_as_error(false).build().into();
        let res = agent.get(&url).call().map_err(mlua::Error::external)?;
        let (status, body) = (res.status().as_u16(), res.into_body().read_to_string().map_err(mlua::Error::external)?);
        if hg.cancelled() {
            return Err(err("cancelled"));
        }
        Ok((body, status))
    });
    bind!("json_decode", |lua, s: String| lua
        .to_value(&serde_json::from_str::<serde_json::Value>(&s).map_err(mlua::Error::external)?));
    bind!("json_encode", |lua, v: Value| {
        let opts = mlua::serde::DeserializeOptions::new().sort_keys(true).encode_empty_tables_as_array(true);
        serde_json::to_string_pretty(&lua.from_value_with::<serde_json::Value>(v, opts)?).map_err(mlua::Error::external)
    });
    bind!("sleep", move |_, ms: u64| {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            if sg.cancelled() {
                return Ok(false);
            }
            sg.check()?;
            thread::sleep(Duration::from_millis(10).min(until.saturating_duration_since(Instant::now())));
        }
        Ok(true)
    });
    bind!("exec", move |_, (prog, args): (String, Option<Vec<String>>)| {
        let mut child = Command::new(prog)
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
            if let Some(e) = eg.timed_out() {
                _ = child.kill();
                _ = child.wait();
                return Err(e);
            }
            thread::sleep(Duration::from_millis(5));
        };
        Ok((out.join().unwrap_or_default(), status.code(), err.join().unwrap_or_default()))
    });
    bind!("fs_list", |_, dir: PathBuf| Ok(std::fs::read_dir(&dir)
        .map(|es| es.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>())
        .unwrap_or_default()));
    bind!("fs_stat", |_, path: PathBuf| Ok(path
        .canonicalize()
        .ok()
        .zip(crate::mac::times(&path))
        .map_or((None, 0., 0.), |(r, (m, a))| (Some(r.to_string_lossy().into_owned()), m, a))));
    bind!("plist_read", |lua, path: PathBuf| plist::Value::from_file(path)
        .map_or(Ok(Value::Nil), |v| lua.to_value(&v)));
    bind!("config_get", |lua, key: String| config::raw().get(&key).map_or(Ok(Value::Nil), |v| lua.to_value(v)));
    bind!("config_set", |lua, (key, value): (String, Value)| {
        let opts = mlua::serde::DeserializeOptions::new().encode_empty_tables_as_array(true);
        config::set(&key, lua.from_value_with::<serde_json::Value>(value, opts)?);
        Ok(())
    });
    bind!("clipboard", |_, (t, k, paste): (String, Option<String>, bool)| {
        if paste {
            crate::emit(Event::Hide);
        }
        crate::mac::copy(&t, k.as_deref());
        if paste {
            crate::mac::paste();
        }
        Ok(())
    });
    bind!("link", |_, url: String| {
        crate::emit(Event::Link(url));
        Ok(())
    });
    bind!("current", move |_, ()| Ok(cg.current.load(Ordering::SeqCst)));
    let (declared, dispatch): (Value, Function) =
        g.run(None, TIMEOUT, || lua.load(include_str!("api.lua")).set_name("=api.lua").call((name, entry, native)))?;
    Ok((lua.from_value(declared)?, dispatch))
}

fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut b = Vec::new();
        _ = pipe.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    })
}

fn err(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(msg.into())
}
