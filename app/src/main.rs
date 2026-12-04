// Thin Rune UI shell: a non-activating launcher panel forwarding input to the extension engine.

mod config;
mod extensions;
mod mac;
mod snapshot;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use rune::{
    Align, App, AppHandle, AppSpec, Color, Cx, El, GrowthSpec, Image, ImageCache, Ime, Key, KeyEvent, MacWindowOptions,
    Mods, RunOptions, ScrollSpec, ShortcutId, SurfaceFit, TextEdit, TextStyle, Tx, Waker, WindowOptions, WindowSpec,
    col, el, row, text, text_input,
};
use serde_json::Value;

use extensions::Engine;
use mac::Placement;
use snapshot::{Row, Snapshot};

const ICON: f32 = 28.;

pub enum Event {
    Status(String),
    RunFinished,
    SearchError(u64, String),
    Results(u64, Vec<Row>, bool, bool),
    Config,
    Hide,
    Link(String),
}

pub fn emit(event: Event) {
    if let Some(send) = SEND.get() {
        send(event);
    }
}

static SEND: OnceLock<Box<dyn Fn(Event) + Send + Sync>> = OnceLock::new();

#[derive(Default)]
struct State {
    query: String,
    rows: Vec<Row>,
    selected: usize,
    searching: bool,
    images: Option<ImageCache>,
    icons: HashMap<String, Image>,
    search_error: bool,
    status_events: u64,
    runs_finished: u64,
    visible: bool,
    welcome: bool,
    active: bool,
    menu: Option<usize>,
    hidden_at: Option<Instant>,
    applied: Option<Arc<config::Raw>>,
    shortcuts: Vec<ShortcutId>,
    hotkey: Option<String>,
    hotkeys: Vec<String>,
    layout: HashMap<String, [f32; 4]>,
    empty_rows: bool,
    placed: Option<Placement>,
}

struct Launcher {
    me: AppHandle<Launcher>,
    engine: Arc<Engine>,
    input: TextEdit,
    status: String,
    dark: Cell<bool>,
    expanded: bool,
    scale: f32,
    s: State,
}

fn main() {
    rune::run_windows_with_args(RunOptions { accessory: true }, std::env::args().skip(1), |_| {
        let spec = AppSpec::<Launcher> {
            setup: Some(|l, waker: Waker| l.s.images = Some(ImageCache::new(waker))),
            poll: Some(|l, _, _| l.search_typed()),
            ..AppSpec::new("1search", (640., 420.), || unreachable!(), view)
        };
        let app = App::new(spec).windowless();
        let (me, from_engine) = (app.handle(), app.handle());
        _ = SEND.set(Box::new(move |ev| from_engine.update(move |l, tx| l.on_event(ev, tx))));
        let controlled = std::env::var_os("NATIVECAST_CONTROL").is_some();
        let first_run = (!controlled || std::env::var_os("NATIVECAST_FIRST_RUN").is_some()) && config::create();
        let engine = Engine::start();
        mac::watch_clipboard(engine.clone());
        let state = Launcher {
            me: me.clone(),
            engine,
            input: TextEdit::new(""),
            status: "Loading extensions…".into(),
            dark: Cell::new(true),
            expanded: true,
            scale: 1.,
            s: State::default(),
        };
        if controlled {
            let control = me.clone();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    control.update(move |l, tx| l.control(&line, tx));
                }
            });
        }
        me.update(move |l, _| {
            l.apply_config();
            if first_run {
                l.s.welcome = true;
                l.show();
            }
        });
        let app = app
            .init(move || state)
            .on_focus(|l, focused, _| l.s.active = focused)
            .on_open_url(|l, url, _| l.open_url(url));
        let panel = WindowOptions::launcher_panel().macos(|n: MacWindowOptions| n.corner_radius(12.).level(101));
        vec![WindowSpec::from_app("launcher", app).configured_options(panel).into()] as Vec<rune::AnyWindowSpec>
    });
}

impl Launcher {
    fn set_status(&mut self, message: String, search_error: bool) {
        (self.status, self.s.search_error) = (message, search_error);
        self.s.status_events += 1;
    }

    fn bind(&mut self, acc: &str, f: impl Fn(&mut Launcher, &mut Tx) + Send + Sync + 'static) -> bool {
        match acc
            .parse()
            .map_err(|e| format!("{e:?}"))
            .and_then(|s| self.me.register_shortcut(s, f).map_err(|e| format!("{e:?}")))
        {
            Ok(id) => {
                self.s.shortcuts.push(id);
                true
            }
            Err(e) => {
                self.set_status(format!("Error in config: hotkey {acc:?}: {e}"), false);
                false
            }
        }
    }

    fn apply_config(&mut self) {
        let (cfg, prev) = (config::raw(), self.s.applied.as_deref());
        let login = config::bool_or(&cfg, "launch_at_login", false);
        if prev.is_none_or(|p| config::bool_or(p, "launch_at_login", false) != login) {
            mac::launch_at_login(login);
        }
        let hk = config::str_or(&cfg, "hotkey", "ctrl+alt+space");
        let hks = |r: &config::Raw| -> BTreeMap<String, Value> {
            r.get("hotkeys")
                .and_then(Value::as_object)
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default()
        };
        let hotkeys = hks(&cfg);
        if prev.is_none_or(|p| config::str_or(p, "hotkey", "ctrl+alt+space") != hk || hks(p) != hotkeys) {
            self.s.shortcuts.drain(..).for_each(|id| _ = self.me.unregister_shortcut(id));
            (self.s.hotkey, self.s.hotkeys) = (None, Vec::new());
            if self.bind(hk, |l, _| l.toggle()) {
                self.s.hotkey = Some(hk.into());
            }
            for (acc, val) in hotkeys {
                if self.bind(&acc, move |l, _| l.press(&val)) {
                    self.s.hotkeys.push(acc);
                }
            }
        }
        self.s.applied = Some(cfg);
    }

    fn show_search(&mut self, text: &str) {
        if !self.s.visible {
            self.show();
        }
        self.input.replace_text(text);
        self.search_typed();
    }

    fn press(&mut self, hotkey: &Value) {
        if let Some(text) = hotkey.as_str() {
            if self.s.visible && self.typed() == text { self.hide() } else { self.show_search(text) }
        } else if let Some(run) = hotkey.get("run").and_then(Value::as_str) {
            self.engine.query(run.into(), true);
        }
    }

    fn open_url(&mut self, url: &str) {
        if url == "onesearch://quit" {
            self.hide();
            return self.me.quit();
        }
        if let Some(raw) =
            url.strip_prefix("onesearch://search?").and_then(|q| q.split('&').find_map(|p| p.strip_prefix("text=")))
        {
            self.show_search(&percent_encoding::percent_decode_str(&raw.replace('+', " ")).decode_utf8_lossy());
        }
    }

    fn on_event(&mut self, event: Event, tx: &mut Tx) {
        match event {
            Event::Results(seq, rows, searching, reset) if self.engine.is_current(seq) => {
                if reset {
                    (self.s.rows, self.s.selected) = (Vec::new(), 0);
                    self.s.layout.clear();
                    return tx.scroll_to("results", 0., 0.);
                }
                let pinned = (self.s.selected > 0 || self.s.menu.is_some())
                    .then(|| self.s.rows.get(self.s.selected).map(|r| (r.source.clone(), r.id)))
                    .flatten();
                if let Some(images) = &self.s.images {
                    for icon in rows.iter().filter_map(|r| r.icon.as_ref()) {
                        self.s.icons.entry(icon.clone()).or_insert_with(|| {
                            if icon.ends_with(".app") {
                                images.app_icon(icon, ICON)
                            } else {
                                images.file(icon, ICON, 2.)
                            }
                        });
                    }
                }
                let auto = config::str_or(&config::raw(), "window_mode", "expanded") != "compact";
                if !rows.is_empty() && auto {
                    self.set_expanded(true);
                }
                (self.s.rows, self.s.searching) = (rows, searching);
                if let Some((src, id)) = pinned {
                    self.s.selected = self.s.rows.iter().position(|r| r.source == src && r.id == id).unwrap_or(0);
                }
                if !searching && self.s.query.is_empty() {
                    self.s.empty_rows = !self.s.rows.is_empty();
                    if !self.s.empty_rows && auto {
                        self.set_expanded(false);
                    }
                }
            }
            Event::SearchError(seq, msg) if self.engine.is_current(seq) => self.set_status(msg, true),
            Event::Status(msg) => self.set_status(msg, false),
            Event::RunFinished => self.s.runs_finished += 1,
            Event::Config => self.apply_config(),
            Event::Hide => self.hide(),
            Event::Link(url) => self.open_url(&url),
            Event::Results(..) | Event::SearchError(..) => {}
        }
    }

    fn typed(&self) -> String {
        let mut typed = self.input.text.clone();
        if let Some((composing, _)) = self.input.preedit() {
            typed.insert_str(self.input.focus.min(typed.len()), composing);
        }
        typed
    }

    fn search_typed(&mut self) -> bool {
        let typed = self.typed();
        if typed == self.s.query {
            return false;
        }
        self.search(typed);
        true
    }

    fn search(&mut self, query: String) {
        if !query.is_empty() {
            self.set_expanded(true);
        }
        (self.s.menu, self.s.query, self.s.searching) = (None, query, true);
        if std::mem::take(&mut self.s.search_error) {
            self.status = "Ready".into();
        }
        self.engine.query(self.s.query.clone(), false);
    }

    fn toggle(&mut self) {
        if self.s.visible { self.hide() } else { self.show() }
    }

    fn show(&mut self) {
        let cfg = config::raw();
        let keep = Duration::from_secs(config::u64_or(&cfg, "keep_query_seconds", 0));
        if self.s.hidden_at.is_none_or(|at| at.elapsed() >= keep) {
            (self.s.rows, self.s.selected) = (Vec::new(), 0);
            self.input.replace_text("");
            self.search(String::new());
        }
        (self.input.focused, self.scale, self.s.visible) = (true, config::scale(&cfg), true);
        self.s.placed = Placement::choose(&cfg);
        self.expanded = !self.input.text.is_empty()
            || (config::str_or(&cfg, "window_mode", "expanded") != "compact" && self.s.empty_rows);
        if let Some(p) = &self.s.placed {
            let (d, r) = p.target(self.expanded);
            self.me.place(d, r);
        }
        self.me.show();
        self.me.focus();
    }

    fn set_expanded(&mut self, expanded: bool) {
        if self.expanded != expanded {
            self.expanded = expanded;
            if let Some(p) = &mut self.s.placed {
                p.resized();
                let (d, r) = p.target(expanded);
                self.me.place(d, r);
            }
        }
    }

    fn hide(&mut self) {
        if let Some(p) = &self.s.placed {
            p.hidden();
        }
        (self.s.menu, self.s.hidden_at, self.s.visible, self.s.welcome) = (None, Some(Instant::now()), false, false);
        self.me.hide();
    }

    fn on_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        let ctrl = |c| ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && matches!(&ev.key, Key::Text(t) if t == c);
        let (down, up) = (ev.key == Key::Down || ctrl("n"), ev.key == Key::Up || ctrl("p"));
        if let Some(i) = self.s.menu {
            match () {
                _ if down => self.s.menu = Some((i + 1).min(self.actions().map_or(0, |a| a.len() - 1))),
                _ if up => self.s.menu = Some(i.saturating_sub(1)),
                _ if ev.key == Key::Enter => self.perform(i + 1),
                _ if ev.key == Key::Escape => self.s.menu = None,
                _ => return false,
            }
            return true;
        }
        match () {
            _ if down => {
                self.set_expanded(true);
                if self.s.selected + 1 < self.s.rows.len() {
                    self.select(self.s.selected + 1, tx);
                }
            }
            _ if up => self.select(self.s.selected.saturating_sub(1), tx),
            _ if ev.key == Key::Escape && self.input.text.is_empty() => self.hide(),
            _ if ev.key == Key::Escape => self.input.replace_text(""),
            _ if ev.key == Key::Enter && ev.mods.cmd => self.perform(1),
            _ if ev.is_command('k') => self.s.menu = (self.expanded && self.actions().is_some()).then_some(0),
            _ if ev.is_command(',') => {
                self.hide();
                self.engine.query("1search Settings".into(), true);
            }
            _ if self.input.text.is_empty()
                && let Key::Command(c) = ev.key
                && let Some(d) = c.to_digit(10).filter(|&d| d > 0) =>
            {
                if (d as usize) <= self.s.rows.len() {
                    self.s.selected = d as usize - 1;
                    self.perform(0);
                }
            }
            _ => return false,
        }
        true
    }

    fn actions(&self) -> Option<&[String]> {
        self.s.rows.get(self.s.selected).map(|r| r.actions.as_slice()).filter(|a| !a.is_empty())
    }

    fn select(&mut self, index: usize, tx: &mut Tx) {
        (self.s.selected, self.s.menu) = (index, None);
        tx.scroll_into_view(format!("row-{index}"));
    }

    fn perform(&mut self, extra: usize) {
        let Some(row) = self.s.rows.get(self.s.selected).filter(|r| self.expanded && extra <= r.actions.len()) else {
            return;
        };
        self.engine.run(&row.source, row.seq, row.id, extra);
        self.hide();
    }

    fn icon<'a>(&'a self, row: &'a Row) -> Option<(&'a str, &'a Image)> {
        row.icon.as_deref().and_then(|p| self.s.icons.get(p).map(|img| (p, img)))
    }

    fn control(&mut self, command: &str, tx: &mut Tx) {
        let (name, arg) = command.split_once(' ').unwrap_or((command, ""));
        let bad = || println!("bad control argument: {command}");
        match name {
            "commit" | "next" | "enter" | "toggle" | "snapshot" if !arg.is_empty() => bad(),
            "type" => self.input.replace_text(arg),
            "compose" => _ = self.input.ime(&Ime::Preedit(arg.into(), None, Vec::new())),
            "commit" => _ = self.input.finish_composition(),
            "next" if self.s.selected + 1 < self.s.rows.len() => self.select(self.s.selected + 1, tx),
            "next" => {}
            "enter" => self.perform(0),
            "action" => match arg.parse() {
                Ok(n) if (1..=self.actions().map_or(0, <[_]>::len)).contains(&n) => self.perform(n),
                _ => bad(),
            },
            "toggle" => self.toggle(),
            "set" => {
                let (k, v) = arg.split_once(' ').unwrap_or((arg, ""));
                config::set(k, serde_json::from_str::<Value>(v).unwrap_or_else(|_| Value::String(v.into())));
            }
            "key" => match key_event(arg) {
                Some(ev) => _ = self.on_key(&ev, tx),
                None => bad(),
            },
            "drag" => match arg.split(' ').map(str::parse).collect::<Result<Vec<f32>, _>>().as_deref() {
                Ok([x, y]) => mac::drag(*x, *y),
                _ => bad(),
            },
            "open" => self.open_url(arg),
            "hotkey" => match config::raw().get("hotkeys").and_then(|h| h.get(arg)) {
                Some(hk) => self.press(hk),
                None => bad(),
            },
            "snapshot" => println!("{}", serde_json::to_string(&self.snapshot()).unwrap()),
            _ => println!("unknown control command: {command}"),
        }
        self.search_typed();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            status: self.status.clone(),
            status_events: self.s.status_events,
            runs_finished: self.s.runs_finished,
            query: self.typed(),
            composing: self.input.is_composing(),
            searching: self.s.searching,
            visible: self.s.visible,
            active: self.s.visible.then_some(self.s.active),
            rows: self
                .s
                .rows
                .iter()
                .map(|r| Row {
                    icon: self
                        .icon(r)
                        .filter(|(p, i)| !p.ends_with(".app") || i.size().is_some())
                        .map(|(p, _)| p.into()),
                    ..r.clone()
                })
                .collect(),
            selected: self.s.selected,
            menu: self.s.menu,
            actions_hint: self.actions().is_some(),
            scale: self.scale,
            expanded: self.expanded,
            layout: self.s.layout.clone(),
            position: self.s.placed.as_ref().map(|p| p.at),
            welcome: self.s.welcome,
            theme: if self.dark.get() { "dark" } else { "light" }.into(),
            hotkey: self.s.hotkey.clone(),
            extensions: self.engine.loaded(),
            hotkeys: self.s.hotkeys.clone(),
            config: (*config::raw()).clone(),
        }
    }
}

fn key_event(name: &str) -> Option<KeyEvent> {
    let (m, key) = name.rsplit_once('+').unwrap_or(("", name));
    if !m.is_empty() && !m.split('+').all(|h| matches!(h, "cmd" | "ctrl" | "alt")) {
        return None;
    }
    let mods = Mods {
        cmd: m.contains("cmd"),
        ctrl: m.contains("ctrl"),
        alt: m.contains("alt"),
        logo: m.contains("cmd"),
        ..Mods::default()
    };
    let key = match key {
        "down" => Key::Down,
        "up" => Key::Up,
        "escape" => Key::Escape,
        "enter" => Key::Enter,
        k if k.chars().count() != 1 => return None,
        k if mods.cmd => Key::Command(k.chars().next().unwrap_or(' ')),
        k => Key::Text(k.into()),
    };
    Some(KeyEvent { key, mods })
}

fn view(launcher: &Launcher, cx: &mut Cx<Launcher>) -> El {
    let cfg = config::raw();
    let dark = match config::str_or(&cfg, "theme", "dark") {
        "light" => false,
        "system" => cx.system_dark(),
        _ => true,
    };
    launcher.dark.set(dark);
    cx.zoom(launcher.scale);
    let [bg, deep, border, line, fg, muted, placeholder, selected, bar_fill, on_bar] = (if dark {
        [0x0f172a, 0x020617, 0x1e293b, 0x1e293b, 0xf8fafc, 0xcbd5e1, 0x64748b, 0x1e293b, 0xffffff, 0x111a36]
    } else {
        [0xf8fafc, 0xe2e8f0, 0xcbd5e1, 0xcbd5e1, 0x111a36, 0x475569, 0xcbd5e1, 0xcbd5e1, 0x111a36, 0xffffff]
    })
    .map(|h| rune::color::hex(&format!("#{h:06x}")).unwrap());
    let (small, normal) = (TextStyle::new(12., 400.).lh(16.), TextStyle::new(14., 400.).lh(20.));
    let hint = if launcher.s.welcome {
        format!("Press {} to open 1search", config::str_or(&cfg, "hotkey", "ctrl+alt+space"))
    } else {
        "Search applications and extensions…".into()
    };
    let field = text_input(&launcher.input, TextStyle::new(20., 400.).lh(28.))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.)
        .color(on_bar)
        .caret(on_bar, on_bar.alpha(0.3))
        .placeholder(hint, placeholder)
        .on_edit(|l: &mut Launcher| &mut l.input)
        .on_input_key(Launcher::on_key)
        .on_input_change(|l: &mut Launcher, _| _ = l.search_typed())
        .on_submit(|l: &mut Launcher, _| l.perform(0));
    let results = col().key("results").w_full().grow(1.).px(8.).scroll(ScrollSpec::default()).child(
        col().key("rows").w_full().growth(GrowthSpec::default()).virtual_rows(
            launcher.s.rows.len(),
            44.,
            |_: &Launcher, i| format!("row-{i}").into(),
            move |l, i| {
                let (item, key) = (&l.s.rows[i], format!("row-{i}"));
                let mut icon = el().size(ICON, ICON);
                if let Some((_, img)) = l.icon(item).filter(|(_, img)| img.size().is_some()) {
                    icon = icon.pixels_fit(img.pixels(), SurfaceFit::Fit);
                }
                row()
                    .w_full()
                    .h(44.)
                    .px(12.)
                    .gap(12.)
                    .radius(22.)
                    .center_y()
                    .fill(if i == l.s.selected { selected } else { Color::TRANSPARENT })
                    .on_press_tx(move |l: &mut Launcher, tx| l.select(i, tx))
                    .on_layout_tx(move |l: &mut Launcher, f, tx| {
                        l.s.layout.insert(key.clone(), f);
                        tx.live_only();
                    })
                    .child(icon)
                    .child(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .child(text(item.title.clone()).font(normal).color(fg).truncate())
                            .child(text(item.subtitle.clone()).font(small).color(muted).truncate()),
                    )
                    .child(text(item.source.clone()).font(small).color(muted))
            },
        ),
    );
    let mut body = col().w_full().grow(1.).min_h(0.).py(8.).child(results);
    let actions = launcher.actions();
    if let (Some(chosen), Some(actions)) = (launcher.s.menu, actions) {
        let menu = col()
            .key("actions")
            .pin(None, None, Some(16.), Some(8.))
            .w(260.)
            .px(4.)
            .py(4.)
            .fill(bg)
            .border(1., border)
            .radius(20.);
        body = body.child(actions.iter().enumerate().fold(menu, |m, (i, a)| {
            m.child(
                row()
                    .w_full()
                    .h(32.)
                    .px(12.)
                    .radius(16.)
                    .center_y()
                    .fill(if i == chosen { selected } else { Color::TRANSPARENT })
                    .child(text(a.clone()).font(normal).color(fg).truncate()),
            )
        }));
    }
    let mut status = row()
        .w_full()
        .px(16.)
        .py(6.)
        .gap(12.)
        .border_sides([1., 0., 0., 0.], line)
        .child(text(launcher.status.clone()).font(small).color(muted).truncate().grow(1.).align_y(Align::Center));
    if actions.is_some() {
        status = status.child(text("⌘K Actions").font(small).color(muted));
    }
    let window = col().w_full().h_full().fill(bg).gradient(bg, deep).border(1., border).radius(12.);
    let crescent = el()
        .size(20., 20.)
        .mx(4.)
        .radius(10.)
        .fill(on_bar)
        .child(el().absolute(5.4, -0.5).size(16.9, 16.9).radius(8.45).fill(bar_fill));
    let pill =
        row().grow(1.).h(40.).px(12.).gap(12.).radius(20.).center_y().fill(bar_fill).child(crescent).child(field);
    let mut bar = row().w_full().px(8.).py(6.);
    if config::bool_or(&cfg, "drag_to_move", false) {
        bar = bar.window_drag();
    }
    if !launcher.expanded {
        return window.child(bar.child(pill));
    }
    window.child(bar.child(pill)).child(body).child(status)
}
