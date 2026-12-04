// Thin Rune UI shell: a non-activating launcher panel that forwards input to the extension engine
// and renders the sorted rows it returns.

mod config;
mod extensions;
mod mac;
mod placement;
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

use config::{Hotkey, Theme, WindowMode};
use extensions::{Engine, Row, RowAction};
use placement::Placement;
use snapshot::Snapshot;

const ICON: f32 = 28.;

pub enum Event {
    Status(String),
    RunFinished,
    SearchError(u64, String),
    Results(u64, Vec<Row>, bool, bool),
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
    hotkey: Option<(String, ShortcutId)>,
    search_hotkeys: BTreeMap<String, Hotkey>,
    registered_searches: Vec<(String, ShortcutId)>,
    launch_at_login: Option<bool>,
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
        let me = app.handle();
        let from_engine = me.clone();
        _ = SEND.set(Box::new(move |ev| from_engine.update(move |l, tx| l.on_event(ev, tx))));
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
        let reload = me.clone();
        config::watch(move || reload.update(|l, _| l.apply_config()));
        if std::env::var_os("NATIVECAST_CONTROL").is_some() {
            let control = me.clone();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    control.update(move |l, tx| l.control(&line, tx));
                }
            });
        }
        let welcome =
            std::env::var_os("NATIVECAST_CONTROL").is_none() || std::env::var_os("NATIVECAST_FIRST_RUN").is_some();
        if welcome && config::create() {
            me.update(|l, _| {
                l.s.welcome = true;
                l.show();
            });
        }
        let app = app
            .init(move || state)
            .on_focus(|l, focused, _| l.s.active = focused)
            .on_open_url(|l, url, _| l.open_url(url));
        // Level 101 is AppKit's pop-up menu level, above system alerts.
        let panel = WindowOptions::launcher_panel().macos(|n: MacWindowOptions| n.corner_radius(12.).level(101));
        vec![WindowSpec::from_app("launcher", app).configured_options(panel).into()] as Vec<rune::AnyWindowSpec>
    });
}

impl Launcher {
    fn set_status(&mut self, message: String, search_error: bool) {
        self.status = message;
        self.s.search_error = search_error;
        self.s.status_events += 1;
    }

    fn apply_config(&mut self) {
        let cfg = config::current();
        if self.s.launch_at_login != Some(cfg.launch_at_login) {
            self.s.launch_at_login = Some(cfg.launch_at_login);
            mac::launch_at_login(cfg.launch_at_login);
        }
        if self.s.hotkey.as_ref().is_none_or(|(key, _)| *key != cfg.hotkey) {
            if let Some((_, id)) = self.s.hotkey.take() {
                _ = self.me.unregister_shortcut(id);
            }
            match self.register(&cfg.hotkey, |l, _| l.toggle()) {
                Ok(id) => self.s.hotkey = Some((cfg.hotkey.clone(), id)),
                Err(err) => self.set_status(format!("Error in config: hotkey {:?}: {err}", cfg.hotkey), false),
            }
        }
        if self.s.search_hotkeys != cfg.hotkeys {
            self.s.search_hotkeys = cfg.hotkeys.clone();
            for (_, id) in std::mem::take(&mut self.s.registered_searches) {
                _ = self.me.unregister_shortcut(id);
            }
            for (acc, hotkey) in &cfg.hotkeys {
                let hotkey = hotkey.clone();
                match self.register(acc, move |l, _| l.press(&hotkey)) {
                    Ok(id) => self.s.registered_searches.push((acc.clone(), id)),
                    Err(err) => self.set_status(format!("Error in config: hotkey {acc:?}: {err}"), false),
                }
            }
        }
    }

    fn register(
        &self,
        acc: &str,
        f: impl Fn(&mut Launcher, &mut Tx) + Send + Sync + 'static,
    ) -> Result<ShortcutId, String> {
        let shortcut = acc.parse().map_err(|e| format!("{e:?}"))?;
        self.me.register_shortcut(shortcut, f).map_err(|e| format!("{e:?}"))
    }

    fn press(&mut self, hotkey: &Hotkey) {
        match hotkey {
            Hotkey::Search(text) if self.s.visible && self.typed() == *text => self.hide(),
            Hotkey::Search(text) => self.show_search(text),
            Hotkey::Run { run } => self.engine.run_top(run.clone()),
        }
    }

    fn open_url(&mut self, url: &str) {
        if url == "onesearch://quit" {
            self.hide();
            return self.me.quit();
        }
        if let Some(text) =
            url.strip_prefix("onesearch://search?").and_then(|q| q.split('&').find_map(|p| p.strip_prefix("text=")))
        {
            self.show_search(&percent_decode(text));
        }
    }

    fn show_search(&mut self, text: &str) {
        if !self.s.visible {
            self.show();
        }
        self.input.replace_text(text);
        self.search_typed();
    }

    fn on_event(&mut self, event: Event, tx: &mut Tx) {
        match event {
            Event::Results(seq, rows, searching, reset) if self.engine.is_current(seq) => {
                if reset {
                    self.s.rows.clear();
                    self.s.selected = 0;
                    self.s.layout.clear();
                    tx.scroll_to("results", 0., 0.);
                    return;
                }
                let pinned = (self.s.selected > 0 || self.s.menu.is_some())
                    .then(|| self.s.rows.get(self.s.selected).map(|r| (r.source.clone(), r.action)))
                    .flatten();
                if let Some(images) = &self.s.images {
                    for icon in rows.iter().filter_map(|r| r.icon.as_ref()) {
                        self.s.icons.entry(icon.clone()).or_insert_with(|| match icon.ends_with(".app") {
                            true => images.app_icon(icon, ICON),
                            false => images.file(icon, ICON, 2.),
                        });
                    }
                }
                if !rows.is_empty() && config::current().window_mode == WindowMode::Expanded {
                    self.set_expanded(true);
                }
                self.s.rows = rows;
                self.s.searching = searching;
                if let Some((source, action)) = pinned {
                    self.s.selected =
                        self.s.rows.iter().position(|r| r.source == source && r.action == action).unwrap_or(0);
                }
                if !searching && self.s.query.is_empty() {
                    self.s.empty_rows = !self.s.rows.is_empty();
                    if !self.s.empty_rows && config::current().window_mode == WindowMode::Expanded {
                        self.set_expanded(false);
                    }
                }
            }
            Event::SearchError(seq, msg) if self.engine.is_current(seq) => self.set_status(msg, true),
            Event::Status(msg) => self.set_status(msg, false),
            Event::RunFinished => self.s.runs_finished += 1,
            Event::Hide => self.hide(),
            Event::Link(url) => self.open_url(&url),
            Event::Results(..) | Event::SearchError(..) => {}
        }
    }

    /// Input text including any active IME composition so Korean searches update per jamo.
    fn typed(&self) -> String {
        let mut typed = self.input.text.clone();
        if let Some((composing, _)) = self.input.preedit() {
            typed.insert_str(self.input.focus.min(typed.len()), composing);
        }
        typed
    }

    fn search_typed(&mut self) -> bool {
        let typed = self.typed();
        let changed = typed != self.s.query;
        if changed {
            self.search(typed);
        }
        changed
    }

    fn search(&mut self, query: String) {
        if !query.is_empty() {
            self.set_expanded(true);
        }
        self.s.menu = None;
        self.s.query = query;
        if std::mem::take(&mut self.s.search_error) {
            self.status = "Ready".into();
        }
        self.s.searching = true;
        self.engine.search(self.s.query.clone());
    }

    fn toggle(&mut self) {
        if self.s.visible { self.hide() } else { self.show() }
    }

    fn show(&mut self) {
        let cfg = config::current();
        let keep = Duration::from_secs(cfg.keep_query_seconds);
        if self.s.hidden_at.is_none_or(|at| at.elapsed() >= keep) {
            self.s.rows.clear();
            self.s.selected = 0;
            self.input.replace_text("");
            self.search(String::new());
        }
        self.input.focused = true;
        self.scale = cfg.size.scale();
        self.s.visible = true;
        self.s.placed = Placement::choose(&cfg);
        self.expanded = !self.input.text.is_empty() || (cfg.window_mode == WindowMode::Expanded && self.s.empty_rows);
        self.place();
        self.me.show();
        self.me.focus();
    }

    fn set_expanded(&mut self, expanded: bool) {
        if self.expanded != expanded {
            self.expanded = expanded;
            if let Some(placed) = &mut self.s.placed {
                placed.resized();
            }
            self.place();
        }
    }

    fn place(&self) {
        if let Some(placed) = &self.s.placed {
            let (display, rect) = placed.target(self.expanded);
            self.me.place(display, rect);
        }
    }

    fn hide(&mut self) {
        if let Some(placed) = &self.s.placed {
            placed.hidden();
        }
        self.s.menu = None;
        self.s.hidden_at = Some(Instant::now());
        self.s.visible = false;
        self.s.welcome = false;
        self.me.hide();
    }

    fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let ctrl = |c: &str| {
            event.mods.ctrl && !event.mods.cmd && !event.mods.alt && matches!(&event.key, Key::Text(t) if t == c)
        };
        let (down, up) = (event.key == Key::Down || ctrl("n"), event.key == Key::Up || ctrl("p"));
        if let Some(chosen) = self.s.menu {
            match () {
                _ if down => self.s.menu = Some((chosen + 1).min(self.actions().map_or(0, |a| a.len() - 1))),
                _ if up => self.s.menu = Some(chosen.saturating_sub(1)),
                _ if event.key == Key::Enter => self.perform(Some(chosen + 1)),
                _ if event.key == Key::Escape => self.s.menu = None,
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
            _ if event.key == Key::Escape => {
                if self.input.text.is_empty() {
                    self.hide()
                } else {
                    self.input.replace_text("")
                }
            }
            _ if event.key == Key::Enter && event.mods.cmd => self.perform(Some(1)),
            _ if event.is_command('k') && self.expanded && self.actions().is_some() => self.s.menu = Some(0),
            _ if event.is_command('k') => {}
            _ if event.is_command(',') => {
                self.hide();
                self.engine.run_top("1search Settings".into());
            }
            _ if self.input.text.is_empty()
                && let Key::Command(c) = event.key
                && let Some(d) = c.to_digit(10).filter(|&d| d > 0) =>
            {
                if (d as usize) <= self.s.rows.len() {
                    self.s.selected = d as usize - 1;
                    self.perform(None);
                }
            }
            _ => return false,
        }
        true
    }

    fn actions(&self) -> Option<&[RowAction]> {
        self.s.rows.get(self.s.selected).map(|r| r.actions.as_slice()).filter(|a| !a.is_empty())
    }

    fn select(&mut self, index: usize, tx: &mut Tx) {
        self.s.selected = index;
        self.s.menu = None;
        tx.scroll_into_view(format!("row-{index}"));
    }

    fn perform(&mut self, extra: Option<usize>) {
        let Some(row) = self.s.rows.get(self.s.selected).filter(|_| self.expanded) else { return };
        let action = match extra {
            None => row.action,
            Some(n) => match n.checked_sub(1).and_then(|i| row.actions.get(i)) {
                Some(extra) => extra.action,
                None => return,
            },
        };
        self.engine.run(&row.source, row.seq, action);
        self.hide();
    }

    fn icon<'a>(&'a self, row: &'a Row) -> Option<(&'a str, &'a Image)> {
        let path = row.icon.as_ref()?;
        self.s.icons.get(path).map(|img| (path.as_str(), img))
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
            "enter" => self.perform(None),
            "action" => match arg.parse() {
                Ok(n) if (1..=self.actions().map_or(0, <[_]>::len)).contains(&n) => self.perform(Some(n)),
                _ => bad(),
            },
            "toggle" => self.toggle(),
            "set" => {
                let (field, val) = arg.split_once(' ').unwrap_or((arg, ""));
                let json = serde_json::from_str(val).unwrap_or_else(|_| serde_json::Value::String(val.into()));
                config::set(field, json);
            }
            "key" => match key_event(arg) {
                Some(ev) => _ = self.on_key(&ev, tx),
                None => bad(),
            },
            "drag" => match arg.split(' ').map(str::parse).collect::<Result<Vec<f32>, _>>().as_deref() {
                Ok([x, y]) => placement::drag(*x, *y),
                _ => bad(),
            },
            "open" => self.open_url(arg),
            "hotkey" => match config::current().hotkeys.get(arg) {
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
                .map(|r| snapshot::Row {
                    source: r.source.clone(),
                    title: r.title.clone(),
                    subtitle: r.subtitle.clone(),
                    icon: self
                        .icon(r)
                        .filter(|(p, img)| !p.ends_with(".app") || img.size().is_some())
                        .map(|(p, _)| p.into()),
                    actions: r.actions.iter().map(|a| a.title.clone()).collect(),
                    score: r.score,
                })
                .collect(),
            selected: self.s.selected,
            menu: self.s.menu,
            actions_hint: self.actions().is_some(),
            scale: self.scale,
            expanded: self.expanded,
            layout: self.s.layout.clone(),
            position: self.s.placed.as_ref().map(Placement::top_left),
            welcome: self.s.welcome,
            theme: if self.dark.get() { "dark" } else { "light" }.into(),
            hotkey: self.s.hotkey.as_ref().map(|(h, _)| h.clone()),
            extensions: self.engine.loaded(),
            hotkeys: self.s.registered_searches.iter().map(|(a, _)| a.clone()).collect(),
            config: (*config::raw()).clone(),
        }
    }
}

fn percent_decode(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((&b, tail)) = rest.split_first() {
        let hex = (b == b'%')
            .then(|| tail.get(..2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()))
            .flatten();
        if let Some(decoded) = hex {
            bytes.push(decoded);
            rest = &tail[2..];
        } else {
            bytes.push(if b == b'+' { b' ' } else { b });
            rest = tail;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn key_event(name: &str) -> Option<KeyEvent> {
    let (mods, key) = name.rsplit_once('+').unwrap_or(("", name));
    if !mods.is_empty() && !mods.split('+').all(|m| matches!(m, "cmd" | "ctrl" | "alt")) {
        return None;
    }
    let mods = Mods {
        cmd: mods.contains("cmd"),
        ctrl: mods.contains("ctrl"),
        alt: mods.contains("alt"),
        logo: mods.contains("cmd"),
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

fn palette(dark: bool) -> [Color; 10] {
    let hexes = if dark {
        [0x0f172a, 0x020617, 0x1e293b, 0x1e293b, 0xf8fafc, 0xcbd5e1, 0x64748b, 0x1e293b, 0xffffff, 0x111a36]
    } else {
        [0xf8fafc, 0xe2e8f0, 0xcbd5e1, 0xcbd5e1, 0x111a36, 0x475569, 0xcbd5e1, 0xcbd5e1, 0x111a36, 0xffffff]
    };
    hexes.map(|h| rune::color::hex(&format!("#{h:06x}")).unwrap())
}

fn view(launcher: &Launcher, cx: &mut Cx<Launcher>) -> El {
    let cfg = config::current();
    let dark = match cfg.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => cx.system_dark(),
    };
    launcher.dark.set(dark);
    cx.zoom(launcher.scale);
    let [bg, deep, border, line, fg, muted, placeholder, selected, bar_fill, on_bar] = palette(dark);
    let (small, normal) = (TextStyle::new(12., 400.).lh(16.), TextStyle::new(14., 400.).lh(20.));
    let hint = if launcher.s.welcome {
        format!("Press {} to open 1search", cfg.hotkey)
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
        .on_submit(|l: &mut Launcher, _| l.perform(None));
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
                    .on_layout_tx(move |l: &mut Launcher, frame, tx| {
                        l.s.layout.insert(key.clone(), frame);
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
                    .child(text(a.title.clone()).font(normal).color(fg).truncate()),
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
    if cfg.drag_to_move {
        bar = bar.window_drag();
    }
    if !launcher.expanded {
        return window.child(bar.child(pill));
    }
    window.child(bar.child(pill)).child(body).child(status)
}
