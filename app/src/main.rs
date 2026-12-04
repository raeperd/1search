// The UI is on Rune. The window is Rune's launcher panel: a non-activating
// panel that is hidden and shown again, so the app in front stays the active app.

mod clipboard_history;
mod config;
mod extensions;
mod login;
mod mac;
mod matcher;
mod placement;
mod results;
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
use extensions::{Engine, Row};
use placement::Placement;
use results::{Change, Results};
use snapshot::Snapshot;

const ICON: f32 = 28.;
/// The window's corner radius: the search field's 18 plus the 8 around it, so the two curves are concentric.
const RADIUS: f32 = 26.;

pub enum Event {
    Status(String),
    /// A row's `run` callback ended; a failed one sent its `Status` first.
    RunFinished,
    /// An extension's error in the search with this seq; the next search clears it.
    SearchError(u64, String),
    SearchStarted(u64),
    Row(u64, Row),
    SearchDone(u64),
    /// `onesearch.paste` hides the launcher before it sends Cmd+V.
    Hide,
    /// `onesearch.open` with a `onesearch://` link, handled here rather than by whichever copy
    /// of the app macOS would pick.
    Link(String),
}

/// Hands an event to the launcher from any thread. The events one thread sends arrive in the order it sent them.
pub fn emit(event: Event) {
    if let Some(send) = SEND.get() {
        send(event);
    }
}

static SEND: OnceLock<Box<dyn Fn(Event) + Send + Sync>> = OnceLock::new();

struct Launcher {
    me: AppHandle<Launcher>,
    engine: Arc<Engine>,
    input: TextEdit,
    /// The text of the latest search, with the text an input method is still composing.
    query: String,
    /// The rows of the latest search, as listed.
    results: Results,
    images: Option<ImageCache>,
    icons: HashMap<String, Image>,
    status: String,
    /// Whether `status` is an error from a search, which the next search clears.
    search_error: bool,
    /// Counts status changes, so a test can tell a repeated status from a new one.
    status_events: u64,
    /// Counts the runs that ended, so a test can wait for one.
    runs_finished: u64,
    visible: bool,
    /// Whether this is the first run's launcher, whose search field names the hotkey until it hides.
    welcome: bool,
    active: bool,
    /// The selected entry of the open ⌘K action menu.
    menu: Option<usize>,
    /// When the launcher last hid, to keep its search for `keep_query_seconds`.
    hidden_at: Option<Instant>,
    /// The registered global shortcut, as the config names it.
    hotkey: Option<(String, ShortcutId)>,
    /// The config's search hotkeys as last applied, and the ones that registered.
    search_hotkeys: BTreeMap<String, Hotkey>,
    registered_searches: Vec<(String, ShortcutId)>,
    /// The `launch_at_login` setting as last applied.
    launch_at_login: Option<bool>,
    /// Whether the last frame drew the dark palette.
    dark: Cell<bool>,
    /// Where the list's rows were last laid out, by key, for the snapshot.
    layout: HashMap<String, [f32; 4]>,
    /// Whether the list shows. A compact launcher hides it until there is text or Down, and the
    /// default one while the search is empty and lists nothing.
    expanded: bool,
    /// Whether the last empty search listed any rows, so the default launcher opens at the size
    /// that search left it instead of growing or shrinking once it is done.
    empty_rows: bool,
    /// Where the launcher last opened.
    placed: Option<Placement>,
    /// The config's `size` as of the last show, so the window and its text scale together.
    scale: f32,
}

fn main() {
    rune::run_windows_with_args(RunOptions { accessory: true }, std::env::args().skip(1), |_| {
        let spec = AppSpec::<Launcher> {
            setup: Some(|launcher, waker: Waker| launcher.images = Some(ImageCache::new(waker))),
            poll: Some(|launcher, _, _| launcher.search_typed()),
            ..AppSpec::new("1search", (640., 420.), || unreachable!(), view)
        };
        let app = App::new(spec).windowless();
        let me = app.handle();
        let from_engine = me.clone();
        _ = SEND.set(Box::new(move |event| from_engine.update(move |launcher, tx| launcher.on_event(event, tx))));
        let engine = Engine::start();
        clipboard_history::start(engine.clone());
        let state = Launcher {
            me: me.clone(),
            engine,
            input: TextEdit::new(""),
            query: String::new(),
            results: Results::default(),
            images: None,
            icons: HashMap::new(),
            status: "Loading extensions…".to_string(),
            search_error: false,
            status_events: 0,
            runs_finished: 0,
            visible: false,
            welcome: false,
            active: false,
            menu: None,
            hidden_at: None,
            hotkey: None,
            search_hotkeys: BTreeMap::new(),
            registered_searches: Vec::new(),
            launch_at_login: None,
            dark: Cell::new(true),
            scale: 1.,
            layout: HashMap::new(),
            expanded: true,
            empty_rows: false,
            placed: None,
        };
        let reload = me.clone();
        config::watch(move || reload.update(|launcher, _| launcher.apply_config()));
        if std::env::var_os("NATIVECAST_CONTROL").is_some() {
            let control = me.clone();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    control.update(move |launcher, tx| launcher.control(&line, tx));
                }
            });
        }
        // First run: no config file yet. It is written with the defaults, and the launcher shows once
        // on its own, naming the hotkey. Tests start without one too, so under the control channel only
        // NATIVECAST_FIRST_RUN asks for the welcome.
        let welcome =
            std::env::var_os("NATIVECAST_CONTROL").is_none() || std::env::var_os("NATIVECAST_FIRST_RUN").is_some();
        if welcome && config::create() {
            me.update(|launcher, _| {
                launcher.welcome = true;
                launcher.show();
            });
        }
        let app = app
            .init(move || state)
            .on_focus(|launcher, focused, _| launcher.active = focused)
            .on_open_url(|launcher, url, _| launcher.open_url(url));
        // Level 101 is AppKit's pop-up menu level, above system alerts; the panel's default is 3.
        let panel =
            WindowOptions::launcher_panel().macos(|native: MacWindowOptions| native.corner_radius(RADIUS).level(101));
        vec![WindowSpec::from_app("launcher", app).configured_options(panel).into()] as Vec<rune::AnyWindowSpec>
    });
}

impl Launcher {
    /// Registers the config's hotkeys when they changed; the palette is read on every frame.
    fn apply_config(&mut self) {
        let config = config::current();
        // At start, too, so a LaunchAgent left from turning it off while 1search was not running goes.
        if self.launch_at_login != Some(config.launch_at_login) {
            self.launch_at_login = Some(config.launch_at_login);
            login::set(config.launch_at_login);
        }
        if self.hotkey.as_ref().is_none_or(|(registered, _)| *registered != config.hotkey) {
            if let Some((_, id)) = self.hotkey.take() {
                _ = self.me.unregister_shortcut(id);
            }
            match self.register(&config.hotkey, |launcher, _| launcher.toggle()) {
                Ok(id) => self.hotkey = Some((config.hotkey.clone(), id)),
                Err(error) => self.config_error(&config.hotkey, error),
            }
        }
        if self.search_hotkeys != config.hotkeys {
            self.search_hotkeys = config.hotkeys.clone();
            for (_, id) in std::mem::take(&mut self.registered_searches) {
                _ = self.me.unregister_shortcut(id);
            }
            for (accelerator, hotkey) in &config.hotkeys {
                let hotkey = hotkey.clone();
                match self.register(accelerator, move |launcher, _| launcher.press(&hotkey)) {
                    Ok(id) => self.registered_searches.push((accelerator.clone(), id)),
                    Err(error) => self.config_error(accelerator, error),
                }
            }
        }
    }

    fn register(
        &self,
        accelerator: &str,
        handler: impl Fn(&mut Launcher, &mut Tx) + Send + Sync + 'static,
    ) -> Result<ShortcutId, String> {
        let shortcut = accelerator.parse().map_err(|error| format!("{error:?}"))?;
        self.me.register_shortcut(shortcut, handler).map_err(|error| format!("{error:?}"))
    }

    fn config_error(&mut self, accelerator: &str, error: String) {
        self.status = format!("Error in config: hotkey {accelerator:?}: {error}");
        self.status_events += 1;
    }

    /// What a hotkey from `hotkeys` does; the `hotkey` control command feeds this too.
    fn press(&mut self, hotkey: &Hotkey) {
        match hotkey {
            Hotkey::Search(text) => self.search_for(text),
            // Searched in the background, without showing the launcher; `on_event` performs the
            // top row once the search is done.
            Hotkey::Run { run } => self.engine.search(self.results.begin_run(), run.clone()),
        }
    }

    /// What a search hotkey does: show the launcher with `text` searched, or hide it when it
    /// already shows that search.
    fn search_for(&mut self, text: &str) {
        if self.visible && self.typed() == text {
            return self.hide();
        }
        self.show_search(text);
    }

    /// What a `onesearch://search?text=…` link does: show the launcher with that text searched.
    /// `onesearch://quit` quits 1search. Other links do nothing.
    fn open_url(&mut self, url: &str) {
        if url == "onesearch://quit" {
            self.hide();
            return self.me.quit();
        }
        let Some(query) = url.strip_prefix("onesearch://search?") else { return };
        if let Some(text) = query.split('&').find_map(|pair| pair.strip_prefix("text=")) {
            self.show_search(&percent_decode(text));
        }
    }

    fn show_search(&mut self, text: &str) {
        if !self.visible {
            self.show();
        }
        self.input.replace_text(text);
        self.search_typed();
    }

    fn on_event(&mut self, event: Event, tx: &mut Tx) {
        match self.results.handle(event, self.menu.is_some()) {
            Change::Started => {
                self.layout.clear();
                tx.scroll_to("results", 0., 0.);
            }
            Change::Row(index) => {
                if config::current().window_mode == WindowMode::Expanded {
                    self.set_expanded(true);
                }
                if let (Some(images), Some(icon)) = (&self.images, &self.results.rows()[index].icon) {
                    self.icons.entry(icon.clone()).or_insert_with(|| match icon.ends_with(".app") {
                        true => images.app_icon(icon, ICON),
                        false => images.file(icon, ICON, 2.),
                    });
                }
            }
            Change::Done if self.query.is_empty() => {
                self.empty_rows = !self.results.rows().is_empty();
                if !self.empty_rows && config::current().window_mode == WindowMode::Expanded {
                    self.set_expanded(false);
                }
            }
            Change::Error(message) => {
                self.status = message;
                self.search_error = true;
                self.status_events += 1;
            }
            Change::Ran(top) => {
                // The top row, as Enter would.
                if let Some(top) = &top {
                    self.engine.run(&top.source, top.seq, top.action);
                }
                // This search cancelled the launcher's own, and extensions now run only its rows'
                // callbacks: an open launcher searches again, a hidden one forgets its kept search.
                if self.visible {
                    self.search(self.typed());
                } else {
                    self.hidden_at = None;
                }
            }
            Change::Done | Change::Nothing => {}
            Change::Other(Event::Status(message)) => {
                self.status = message;
                self.search_error = false;
                self.status_events += 1;
            }
            Change::Other(Event::RunFinished) => self.runs_finished += 1,
            Change::Other(Event::Hide) => self.hide(),
            Change::Other(Event::Link(url)) => self.open_url(&url),
            Change::Other(Event::SearchError(..) | Event::SearchStarted(_) | Event::Row(..) | Event::SearchDone(_)) => {
            }
        }
    }

    /// The field's text with what the input method is composing at the cursor: Korean
    /// searches while the last syllable is still open.
    fn typed(&self) -> String {
        let mut typed = self.input.text.clone();
        if let Some((composing, _)) = self.input.preedit() {
            typed.insert_str(self.input.focus.min(typed.len()), composing);
        }
        typed
    }

    /// Rune tells a field's change handler about committed text only, so this also runs
    /// from `poll`, once a frame, to see the composing text change.
    fn search_typed(&mut self) -> bool {
        let typed = self.typed();
        let changed = typed != self.query;
        if changed {
            self.search(typed);
        }
        changed
    }

    fn search(&mut self, query: String) {
        if !query.is_empty() {
            self.set_expanded(true);
        }
        self.menu = None;
        self.query = query;
        if std::mem::take(&mut self.search_error) {
            self.status = "Ready".to_string();
        }
        self.engine.search(self.results.begin(), self.query.clone());
    }

    fn toggle(&mut self) {
        if self.visible { self.hide() } else { self.show() }
    }

    fn show(&mut self) {
        let config = config::current();
        let keep = Duration::from_secs(config.keep_query_seconds);
        if self.hidden_at.is_none_or(|hidden_at| hidden_at.elapsed() >= keep) {
            self.results.clear();
            self.input.replace_text("");
            self.search(String::new());
        }
        self.input.focused = true;
        self.scale = config.size.scale();
        self.visible = true;
        self.placed = Placement::choose(&config);
        self.expanded = !self.input.text.is_empty() || (config.window_mode == WindowMode::Expanded && self.empty_rows);
        self.place();
        self.me.show();
        self.me.focus();
    }

    /// Grows the launcher to the full list, or shrinks it to just its search field.
    fn set_expanded(&mut self, expanded: bool) {
        if self.expanded != expanded {
            self.expanded = expanded;
            if let Some(placed) = &mut self.placed {
                placed.resized();
            }
            self.place();
        }
    }

    fn place(&self) {
        if let Some(placed) = &self.placed {
            let (display, rect) = placed.target(self.expanded);
            self.me.place(display, rect);
        }
    }

    fn hide(&mut self) {
        if let Some(placed) = &self.placed {
            placed.hidden();
        }
        self.menu = None;
        self.hidden_at = Some(Instant::now());
        self.visible = false;
        self.welcome = false;
        self.me.hide();
    }

    /// The search field's keys. The `key` control command feeds this too.
    fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let ctrl = |letter: &str| {
            event.mods.ctrl && !event.mods.cmd && !event.mods.alt && matches!(&event.key, Key::Text(t) if t == letter)
        };
        if let Some(chosen) = self.menu {
            if event.key == Key::Down || ctrl("n") {
                let last = self.results.actions().map_or(0, |actions| actions.len() - 1);
                self.menu = Some((chosen + 1).min(last));
            } else if event.key == Key::Up || ctrl("p") {
                self.menu = Some(chosen.saturating_sub(1));
            } else if event.key == Key::Enter {
                self.perform(Some(chosen + 1));
            } else if event.key == Key::Escape {
                self.menu = None;
            } else {
                return false;
            }
            return true;
        }
        if event.key == Key::Down || ctrl("n") {
            self.set_expanded(true);
            if self.results.selected() + 1 < self.results.rows().len() {
                self.select(self.results.selected() + 1, tx);
            }
        } else if event.key == Key::Up || ctrl("p") {
            self.select(self.results.selected().saturating_sub(1), tx);
        } else if event.key == Key::Escape {
            if self.input.text.is_empty() { self.hide() } else { self.input.replace_text("") }
        } else if event.key == Key::Enter && event.mods.cmd {
            self.perform(Some(1));
        } else if event.is_command('k') {
            if self.expanded && self.results.actions().is_some() {
                self.menu = Some(0);
            }
        } else if event.is_command(',') {
            // The `app` extension's row of that name opens the config file.
            self.hide();
            self.press(&Hotkey::Run { run: "1search Settings".to_string() });
        } else if let Some(digit) = match event.key {
            Key::Command(c) if self.input.text.is_empty() => c.to_digit(10).filter(|&d| d > 0),
            _ => None,
        } {
            if (digit as usize) <= self.results.rows().len() {
                self.results.select(digit as usize - 1);
                self.perform(None);
            }
        } else {
            return false;
        }
        true
    }

    fn select(&mut self, index: usize, tx: &mut Tx) {
        self.results.select(index);
        self.menu = None;
        tx.scroll_into_view(format!("row-{index}"));
    }

    /// Does the selected row's action, or with `extra` its n-th extra action counting from 1, then hides.
    fn perform(&mut self, extra: Option<usize>) {
        // A compact launcher shows no rows, so it has none to act on.
        let Some(row) = self.results.rows().get(self.results.selected()).filter(|_| self.expanded) else { return };
        let action = match extra {
            None => row.action,
            Some(n) => match n.checked_sub(1).and_then(|index| row.actions.get(index)) {
                Some(extra) => extra.action,
                None => return,
            },
        };
        self.engine.run(&row.source, row.seq, action);
        self.hide();
    }

    fn icon<'a>(&'a self, row: &'a Row) -> Option<(&'a str, &'a Image)> {
        let path = row.icon.as_ref()?;
        self.icons.get(path).map(|image| (path.as_str(), image))
    }

    fn control(&mut self, command: &str, tx: &mut Tx) {
        let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
        // The harness reads either refusal in place of the next snapshot and fails the test with it.
        let bad = || println!("bad control argument: {command}");
        match name {
            "commit" | "next" | "enter" | "toggle" | "snapshot" if !argument.is_empty() => bad(),
            "type" => self.input.replace_text(argument),
            "compose" => _ = self.input.ime(&Ime::Preedit(argument.to_string(), None, Vec::new())),
            "commit" => _ = self.input.finish_composition(),
            "next" => {
                if self.results.selected() + 1 < self.results.rows().len() {
                    self.select(self.results.selected() + 1, tx)
                }
            }
            "enter" => self.perform(None),
            "action" => match argument.parse() {
                Ok(n) if (1..=self.results.actions().map_or(0, <[_]>::len)).contains(&n) => self.perform(Some(n)),
                _ => bad(),
            },
            "toggle" => self.toggle(),
            "set" => {
                // The value is JSON, or else a plain string: `set theme light`, `set drag_to_move true`.
                let (field, value) = argument.split_once(' ').unwrap_or((argument, ""));
                let json = serde_json::from_str(value).unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
                config::set(field, json);
            }
            "key" => match key_event(argument) {
                Some(event) => _ = self.on_key(&event, tx),
                None => bad(),
            },
            // `drag 140 160`: the window's new top-left in global points, as a drag of the search bar leaves it.
            "drag" => match argument.split(' ').map(str::parse).collect::<Result<Vec<f32>, _>>().as_deref() {
                Ok([x, y]) => placement::drag(*x, *y),
                _ => bad(),
            },
            "open" => self.open_url(argument),
            "hotkey" => match config::current().hotkeys.get(argument) {
                Some(hotkey) => self.press(hotkey),
                None => bad(),
            },
            "snapshot" => {
                let snapshot = Snapshot {
                    status: self.status.clone(),
                    status_events: self.status_events,
                    runs_finished: self.runs_finished,
                    query: self.typed(),
                    composing: self.input.is_composing(),
                    searching: self.results.searching(),
                    visible: self.visible,
                    active: self.visible.then_some(self.active),
                    rows: self
                        .results
                        .rows()
                        .iter()
                        .map(|row| {
                            // An extension's icon counts as soon as it is named; an application's once it is drawn.
                            let icon = self
                                .icon(row)
                                .filter(|(path, image)| !path.ends_with(".app") || image.size().is_some())
                                .map(|(path, _)| path);
                            snapshot::Row {
                                source: row.source.clone(),
                                title: row.title.clone(),
                                subtitle: row.subtitle.clone(),
                                icon: icon.map(str::to_string),
                                actions: row.actions.iter().map(|action| action.title.clone()).collect(),
                                score: row.score,
                            }
                        })
                        .collect(),
                    selected: self.results.selected(),
                    menu: self.menu,
                    actions_hint: self.results.actions().is_some(),
                    scale: self.scale,
                    expanded: self.expanded,
                    layout: self.layout.clone(),
                    position: self.placed.as_ref().map(Placement::top_left),
                    welcome: self.welcome,
                    theme: if self.dark.get() { "dark" } else { "light" }.to_string(),
                    hotkey: self.hotkey.as_ref().map(|(hotkey, _)| hotkey.clone()),
                    extensions: self.engine.loaded(),
                    hotkeys: self.registered_searches.iter().map(|(accelerator, _)| accelerator.clone()).collect(),
                    config: (*config::raw()).clone(),
                };
                println!("{}", serde_json::to_string(&snapshot).unwrap());
            }
            _ => println!("unknown control command: {command}"),
        }
        self.search_typed();
    }
}

/// Decodes a link's query value: `%XX` escapes and `+` for a space.
fn percent_decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let escaped = (byte == b'%')
            .then(|| tail.get(..2).and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()))
            .flatten();
        match escaped {
            Some(decoded) => {
                bytes.push(decoded);
                rest = &tail[2..];
            }
            None => {
                bytes.push(if byte == b'+' { b' ' } else { byte });
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A key as the `key` control command names it: "down", "escape", "ctrl+n", "cmd+1". None for a
/// modifier other than cmd, ctrl and alt, or a key that is neither named here nor one character.
fn key_event(name: &str) -> Option<KeyEvent> {
    let (mods, key) = name.rsplit_once('+').unwrap_or(("", name));
    if !mods.is_empty() && !mods.split('+').all(|held| matches!(held, "cmd" | "ctrl" | "alt")) {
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
        key if key.chars().count() != 1 => return None,
        key if mods.cmd => Key::Command(key.chars().next().unwrap_or(' ')),
        key => Key::Text(key.to_string()),
    };
    Some(KeyEvent { key, mods })
}

fn rgb(hex: u32) -> Color {
    rune::color::hex(&format!("#{hex:06x}")).unwrap()
}

fn view(launcher: &Launcher, cx: &mut Cx<Launcher>) -> El {
    let dark = match config::current().theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => cx.system_dark(),
    };
    launcher.dark.set(dark);
    let hint = if launcher.welcome {
        format!("Press {} to open 1search", config::current().hotkey)
    } else {
        "Search applications and extensions…".to_string()
    };
    cx.zoom(launcher.scale);
    let Palette { top, background, border, line, text: foreground, muted, field: white, ink, placeholder, accent } =
        Palette::new(dark);
    let small = TextStyle::new(12., 400.).lh(16.);
    let text_field = text_input(&launcher.input, TextStyle::new(20., 400.).lh(28.))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.)
        .color(ink)
        .caret(accent, accent.alpha(0.3))
        .placeholder(hint, placeholder)
        .on_edit(|launcher: &mut Launcher| &mut launcher.input)
        .on_input_key(Launcher::on_key)
        .on_input_change(|launcher: &mut Launcher, _| _ = launcher.search_typed())
        .on_submit(|launcher: &mut Launcher, _| launcher.perform(None));
    // Only the rows near the viewport are built, as GPUI's uniform_list does.
    let results = col().key("results").w_full().grow(1.).px(8.).scroll(ScrollSpec::default()).child(
        col().key("rows").w_full().growth(GrowthSpec::default()).virtual_rows(
            launcher.results.rows().len(),
            44.,
            |_: &Launcher, index| format!("row-{index}").into(),
            |launcher, index| {
                let key = format!("row-{index}");
                // Only the snapshot reads it, so recording it does not re-run the view.
                result_row(launcher, index).on_layout_tx(move |launcher: &mut Launcher, frame, tx| {
                    launcher.layout.insert(key.clone(), frame);
                    tx.live_only();
                })
            },
        ),
    );
    let mut body = col().w_full().grow(1.).min_h(0.).py(8.).child(results);
    let actions = launcher.results.actions();
    if let (Some(chosen), Some(actions)) = (launcher.menu, actions) {
        let menu = col()
            .key("actions")
            .pin(None, None, Some(16.), Some(8.))
            .w(260.)
            .px(4.)
            .py(4.)
            .fill(background)
            .border(1., border)
            .radius(20.);
        body = body.child(actions.iter().enumerate().fold(menu, |menu, (index, action)| {
            menu.child(
                row()
                    .w_full()
                    .h(32.)
                    .px(8.)
                    .radius(16.)
                    .center_y()
                    .fill(if index == chosen { accent } else { Color::TRANSPARENT })
                    .child(
                        text(action.title.clone())
                            .font(TextStyle::new(14., 400.).lh(20.))
                            .color(if index == chosen { white } else { foreground })
                            .truncate(),
                    ),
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
    let window = col().w_full().h_full().fill(background).gradient(top, background).border(1., border).radius(RADIUS);
    // The field is the icon's white bar, and the crescent in it a blue disc with a white disc over its upper right.
    let field = row().grow(1.).h(36.).pl(9.).pr(16.).gap(9.).radius(18.).center_y().fill(white);
    let field = field
        .child(el().size(22., 22.).radius(11.).fill(accent).child(el().size(19., 19.).radius(9.5).fill(white).pin(
            Some(5.7),
            Some(-0.7),
            None,
            None,
        )))
        .child(text_field);
    // With `drag_to_move`, pressing the bar around the field moves the window; the field keeps its presses.
    let mut bar = row().w_full().px(8.).py(8.);
    if config::current().drag_to_move {
        bar = bar.window_drag();
    }
    if !launcher.expanded {
        return window.child(bar.child(field));
    }
    window.child(bar.border_sides([0., 0., 1., 0.], line).child(field)).child(body).child(status)
}

fn result_row(launcher: &Launcher, index: usize) -> El {
    let item = &launcher.results.rows()[index];
    let Palette { text: foreground, muted, field: white, accent, .. } = Palette::new(launcher.dark.get());
    let selected = index == launcher.results.selected();
    let (foreground, muted) = if selected { (white, white.alpha(0.85)) } else { (foreground, muted) };
    let small = TextStyle::new(12., 400.).lh(16.);
    let mut icon = el().size(ICON, ICON);
    if let Some((_, image)) = launcher.icon(item).filter(|(_, image)| image.size().is_some()) {
        icon = icon.pixels_fit(image.pixels(), SurfaceFit::Fit);
    }
    row()
        .w_full()
        .h(44.)
        .px(12.)
        .gap(12.)
        .radius(22.)
        .center_y()
        .fill(if selected { accent } else { Color::TRANSPARENT })
        .on_press_tx(move |launcher: &mut Launcher, tx| launcher.select(index, tx))
        .child(icon)
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(text(item.title.clone()).font(TextStyle::new(14., 400.).lh(20.)).color(foreground).truncate())
                .child(text(item.subtitle.clone()).font(small).color(muted).truncate()),
        )
        .child(text(item.source.clone()).font(small).color(muted))
}

/// The app icon's colours: a navy ground from `top` down to `background`, a white search field
/// and one blue, which draws the caret, the selection and the crescent.
struct Palette {
    top: Color,
    background: Color,
    border: Color,
    line: Color,
    text: Color,
    muted: Color,
    field: Color,
    /// The text on the field, which is white in both appearances, so this is navy in both.
    ink: Color,
    placeholder: Color,
    accent: Color,
}

impl Palette {
    fn new(dark: bool) -> Self {
        let [top, background, border, line, text, muted] = if dark {
            [0x1e2a4a, 0x0b1020, 0x34446b, 0x2a3757, 0xeef2ff, 0x9aa7c7]
        } else {
            [0xe9eefb, 0xd6e0f5, 0xb4c1de, 0xc3cfe8, 0x0b1020, 0x4d5a7a]
        }
        .map(rgb);
        let [field, ink, placeholder, accent] = [0xffffff, 0x0b1020, 0x8a94ab, 0x2563eb].map(rgb);
        Self { top, background, border, line, text, muted, field, ink, placeholder, accent }
    }
}
