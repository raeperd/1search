// The UI is on Rune. The window is Rune's launcher panel: a non-activating
// panel that is hidden and shown again, so the app in front stays the active app.

mod apps;
mod clipboard_history;
mod config;
mod expander;
mod extensions;
mod login;
mod mac;
mod matcher;
mod native_api;
mod notes;
mod notes_window;
mod placement;
mod results;
mod settings;
mod snapshot;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rune::{
    Align, App, AppHandle, AppSpec, Color, Cx, El, GrowthSpec, Image, ImageCache, Ime, Key, KeyEvent, MacWindowOptions,
    Mods, RunOptions, ScrollSpec, ShortcutId, SurfaceFit, TextEdit, TextStyle, Tray, TrayEvent, TrayIcon, TrayItem,
    TraySpec, Tx, Waker, WindowOptions, WindowSpec, col, el, row, text, text_input,
};

use config::{Hotkey, Theme, WindowMode};
use extensions::{Action, Engine, Icon, Row};
use placement::Placement;
use results::{Change, Entry, Results};
use snapshot::Snapshot;

const ICON: f32 = 28.;

pub enum Event {
    Status(String),
    /// A row's `run` callback or an app row's action ended; a failed one sent its `Status` first.
    RunFinished,
    /// An extension's error in the search with this seq; the next search clears it.
    SearchError(u64, String),
    SearchStarted(u64),
    Row(u64, Row),
    SearchDone(u64),
    /// `onesearch.paste` hides the launcher before it sends Cmd+V.
    Hide,
    /// `onesearch.search`: show the launcher with this text searched.
    Search(String),
    /// `onesearch.open` with a `onesearch://` link, handled here rather than by whichever copy
    /// of the app macOS would pick.
    Link(String),
}

struct Launcher {
    me: AppHandle<Launcher>,
    settings: AppHandle<settings::Settings>,
    notes: AppHandle<notes_window::Notes>,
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
    active: bool,
    tray: Option<Tray>,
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
    /// Where the list's headings and rows were last laid out, by key, for the snapshot.
    layout: HashMap<String, [f32; 4]>,
    /// Whether the list shows; a compact launcher hides it until there is text or Down.
    expanded: bool,
    /// Where the launcher last opened.
    placed: Option<Placement>,
    /// The config's `size` as of the last show, so the window and its text scale together.
    scale: f32,
}

fn main() {
    rune::run_windows_with_args(RunOptions { accessory: true }, std::env::args().skip(1), |_| {
        let (events, receiver) = smol::channel::unbounded();
        let spec = AppSpec::<Launcher> {
            setup: Some(|launcher, waker: Waker| launcher.images = Some(ImageCache::new(waker))),
            poll: Some(|launcher, _, _| launcher.search_typed()),
            ..AppSpec::new("1search", (640., 420.), || unreachable!(), view)
        };
        let app = App::new(spec).windowless();
        let me = app.handle();
        let settings_window = settings::app();
        let settings = settings_window.handle();
        let notes_app = notes_window::app();
        clipboard_history::start();
        let engine = Engine::start(events);
        let settings_engine = engine.clone();
        let state = Launcher {
            me: me.clone(),
            settings: settings.clone(),
            notes: notes_app.handle(),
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
            active: false,
            tray: None,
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
            placed: None,
        };
        let reload = me.clone();
        let settings_list = settings.clone();
        config::watch(move || {
            reload.update(|launcher, _| launcher.apply_config());
            settings.update(|settings, _| settings.sync());
        });
        expander::start();
        let from_engine = me.clone();
        std::thread::spawn(move || {
            while let Ok(event) = receiver.recv_blocking() {
                // A status is an extension loading, unloading or failing: the settings window lists them.
                if matches!(event, Event::Status(_)) {
                    settings_list.update(|_, _| {});
                }
                from_engine.update(move |launcher, tx| launcher.on_event(event, tx));
            }
        });
        if std::env::var_os("NATIVECAST_CONTROL").is_some() {
            let control = me.clone();
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    control.update(move |launcher, tx| launcher.control(&line, tx));
                }
            });
        }
        // First run: no config file yet. Tests start without one too, so under the control channel
        // only NATIVECAST_FIRST_RUN asks for the welcome.
        let welcome =
            std::env::var_os("NATIVECAST_CONTROL").is_none() || std::env::var_os("NATIVECAST_FIRST_RUN").is_some();
        if welcome && config::create() {
            me.update(|launcher, _| {
                settings::WELCOME.store(true, Ordering::SeqCst);
                launcher.open_settings();
            });
        }
        let app = app
            .init(move || state)
            .on_focus(|launcher, focused, _| launcher.active = focused)
            .on_open_url(|launcher, url, _| launcher.open_url(url));
        // Level 101 is AppKit's pop-up menu level, above system alerts; the panel's default is 3.
        let panel =
            WindowOptions::launcher_panel().macos(|native: MacWindowOptions| native.corner_radius(12.).level(101));
        vec![
            WindowSpec::from_app("launcher", app).configured_options(panel).into(),
            WindowSpec::from_app("settings", settings_window.init(move || settings::Settings::new(settings_engine)))
                .into(),
            notes_window::window(notes_app).into(),
        ] as Vec<rune::AnyWindowSpec>
    });
}

fn tray(me: AppHandle<Launcher>) -> Option<Tray> {
    let menu = vec![
        TrayItem::action("open", "Open 1search"),
        TrayItem::action("clipboard", "Clipboard History"),
        TrayItem::Separator,
        TrayItem::action("settings", "Settings…"),
        TrayItem::action("updates", "Check for Updates…"),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit 1search"),
    ];
    let spec =
        TraySpec::new("dev.1search.app", "1search", TrayIcon::rgba(1, 1, vec![0; 4])).tooltip("1search").menu(menu);
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Menu(id) if id == "quit" => {
            me.update(|launcher, _| {
                if let Some(placed) = &launcher.placed {
                    placed.hidden();
                }
            });
            me.quit();
        }
        TrayEvent::Menu(id) => me.update(move |launcher, tx| _ = launcher.menu_item(&id, tx)),
        _ => me.update(|launcher, _| launcher.toggle()),
    });
    match tray {
        Ok(tray) => {
            tray.set_title("1S");
            Some(tray)
        }
        Err(error) => {
            eprintln!("1search: no menu bar item: {error}");
            None
        }
    }
}

impl Launcher {
    /// Adds or removes the menu bar item and registers the config's hotkeys when they changed;
    /// the palette is read on every frame.
    fn apply_config(&mut self) {
        let config = config::current();
        // At start, too, so a LaunchAgent left from turning it off while 1search was not running goes.
        if self.launch_at_login != Some(config.launch_at_login) {
            self.launch_at_login = Some(config.launch_at_login);
            login::set(config.launch_at_login);
        }
        if config.menu_bar != self.tray.is_some() {
            // Dropping the tray removes the item.
            self.tray = if config.menu_bar { tray(self.me.clone()) } else { None };
        }
        if self.hotkey.as_ref().is_none_or(|(registered, _)| *registered != config.hotkey) {
            if let Some((_, id)) = self.hotkey.take() {
                _ = self.me.unregister_shortcut(id);
            }
            // `double:cmd` and the like are a double tap of that modifier, which the event tap watches.
            let me = self.me.clone();
            let double = config.hotkey.strip_prefix("double:");
            if let Err(error) = expander::double_tap(double, move || me.update(|launcher, _| launcher.toggle())) {
                self.config_error(&config.hotkey, error);
            } else if double.is_none() {
                match self.register(&config.hotkey, |launcher, _| launcher.toggle()) {
                    Ok(id) => self.hotkey = Some((config.hotkey.clone(), id)),
                    Err(error) => self.config_error(&config.hotkey, error),
                }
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
    /// `onesearch://settings` opens the settings window, `onesearch://note/<name>` the notes window
    /// on that note. Other links do nothing.
    fn open_url(&mut self, url: &str) {
        if url == "onesearch://settings" {
            return self.open_settings();
        }
        if let Some(name) = url.strip_prefix("onesearch://note/") {
            let name = percent_decode(name);
            self.notes.update(move |notes, tx| notes.open(&name, tx));
            self.notes.open();
            return self.hide();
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
                let row = &self.results.rows()[index];
                if let Some(images) = &self.images {
                    match &row.icon {
                        Some(Icon::File(file)) => {
                            _ = self.icons.entry(file.clone()).or_insert_with(|| images.file(file, ICON, 2.))
                        }
                        Some(Icon::App(path)) => {
                            _ = self.icons.entry(path.clone()).or_insert_with(|| images.app_icon(path, ICON))
                        }
                        None => {}
                    }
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
                    self.act(top, &top.action, tx);
                }
                // This search cancelled the launcher's own, and extensions now run only its rows'
                // callbacks: an open launcher searches again, a hidden one forgets its kept search.
                if self.visible {
                    self.search(self.typed());
                } else {
                    self.hidden_at = None;
                }
            }
            Change::Nothing => {}
            Change::Other(Event::Status(message)) => {
                self.status = message;
                self.search_error = false;
                self.status_events += 1;
            }
            Change::Other(Event::RunFinished) => self.runs_finished += 1,
            Change::Other(Event::Hide) => self.hide(),
            Change::Other(Event::Search(text)) => self.show_search(&text),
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
            self.expand();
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
        self.expanded = config.window_mode == WindowMode::Expanded || !self.input.text.is_empty();
        self.place();
        self.me.show();
        self.me.focus();
    }

    /// Grows a compact launcher to the full list.
    fn expand(&mut self) {
        if !self.expanded {
            self.expanded = true;
            if let Some(placed) = &mut self.placed {
                placed.grew();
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
        self.me.hide();
    }

    /// What a menu bar item does, besides Quit; false when `id` names none. The `menubar` control
    /// command feeds this too.
    fn menu_item(&mut self, id: &str, tx: &mut Tx) -> bool {
        match id {
            "open" if !self.visible => self.show(),
            "open" => {}
            "clipboard" => self.show_search("clip "),
            "settings" => self.open_settings(),
            "updates" => _ = tx.open_url("https://github.com/raeperd/1search/releases"),
            _ => return false,
        }
        true
    }

    fn open_settings(&mut self) {
        settings::OPEN.store(true, Ordering::SeqCst);
        self.settings.update(|settings, _| settings.reset());
        self.settings.open();
        self.hide();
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
                self.perform(Some(chosen + 1), tx);
            } else if event.key == Key::Escape {
                self.menu = None;
            } else {
                return false;
            }
            return true;
        }
        if event.key == Key::Down || ctrl("n") {
            self.expand();
            if self.results.selected() + 1 < self.results.rows().len() {
                self.select(self.results.selected() + 1, tx);
            }
        } else if event.key == Key::Up || ctrl("p") {
            self.select(self.results.selected().saturating_sub(1), tx);
        } else if event.key == Key::Escape {
            if self.input.text.is_empty() { self.hide() } else { self.input.replace_text("") }
        } else if event.key == Key::Enter && event.mods.cmd {
            self.perform(Some(1), tx);
        } else if event.is_command('k') {
            if self.expanded && self.results.actions().is_some() {
                self.menu = Some(0);
            }
        } else if event.is_command(',') {
            self.open_settings();
        } else if let Some(digit) = match event.key {
            Key::Command(c) if self.input.text.is_empty() => c.to_digit(10).filter(|&d| d > 0),
            _ => None,
        } {
            if (digit as usize) <= self.results.rows().len() {
                self.results.select(digit as usize - 1);
                self.open_selected(tx);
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

    fn open_selected(&mut self, tx: &mut Tx) {
        self.perform(None, tx);
    }

    /// Does the selected row's action, or with `extra` its n-th extra action counting from 1, then hides.
    fn perform(&mut self, extra: Option<usize>, tx: &mut Tx) {
        // A compact launcher shows no rows, so it has none to act on.
        let Some(row) = self.results.rows().get(self.results.selected()).filter(|_| self.expanded) else { return };
        let action = match extra {
            None => &row.action,
            Some(n) => match n.checked_sub(1).and_then(|index| row.actions.get(index)) {
                Some(extra) => &extra.action,
                None => return,
            },
        };
        self.act(row, action, tx);
        self.hide();
    }

    fn act(&self, row: &Row, action: &Action, tx: &mut Tx) {
        match action {
            // Rune opens only web and mail links; others, such as System Settings' panes, go to `open`.
            Action::Url(url) => {
                if tx.open_url(url).is_err() {
                    _ = std::process::Command::new("open").arg(url).spawn();
                }
            }
            Action::App(verb, path) => self.engine.run_app(*verb, path.clone()),
            Action::Copy(text) => tx.copy(text.clone()),
            Action::Run { seq, index } => self.engine.run(&row.source, *seq, *index),
        }
    }

    fn icon<'a>(&'a self, row: &'a Row) -> Option<(&'a str, &'a Image)> {
        let (Icon::File(path) | Icon::App(path)) = row.icon.as_ref()?;
        self.icons.get(path).map(|image| (path.as_str(), image))
    }

    fn control(&mut self, command: &str, tx: &mut Tx) {
        let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
        // The harness reads either refusal in place of the next snapshot and fails the test with it.
        let bad = || println!("bad control argument: {command}");
        match name {
            "commit" | "next" | "enter" | "toggle" | "settings" | "snapshot" if !argument.is_empty() => bad(),
            "type" => self.input.replace_text(argument),
            "compose" => _ = self.input.ime(&Ime::Preedit(argument.to_string(), None, Vec::new())),
            "commit" => _ = self.input.finish_composition(),
            "next" => {
                if self.results.selected() + 1 < self.results.rows().len() {
                    self.select(self.results.selected() + 1, tx)
                }
            }
            "enter" => self.open_selected(tx),
            "action" => match argument.parse() {
                Ok(n) if (1..=self.results.actions().map_or(0, <[_]>::len)).contains(&n) => self.perform(Some(n), tx),
                _ => bad(),
            },
            "toggle" => self.toggle(),
            "settings" => self.open_settings(),
            // `add aliases Safari\tsf`: a map's value follows a tab.
            "add" => {
                let (field, entry) = argument.split_once(' ').unwrap_or((argument, ""));
                let (key, value) = entry.split_once('\t').unwrap_or((entry, ""));
                if !settings::add(field, key, value) {
                    bad();
                }
            }
            "remove" => {
                let (field, key) = argument.split_once(' ').unwrap_or((argument, ""));
                if !settings::remove(field, key) {
                    bad();
                }
            }
            "set" => {
                // The value is JSON, or else a plain string: `set theme light`, `set menu_bar false`.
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
            "note-type" => {
                let text = argument.to_string();
                self.notes.update(move |notes, tx| notes.type_text(&text, tx));
            }
            "note-key" => match key_event(argument) {
                Some(event) => self.notes.update(move |notes, tx| _ = notes.on_key(&event, tx)),
                None => bad(),
            },
            "menubar" => {
                if !self.menu_item(argument, tx) {
                    bad();
                }
            }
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
                                .filter(|(_, image)| matches!(row.icon, Some(Icon::File(_))) || image.size().is_some())
                                .map(|(path, _)| path);
                            snapshot::Row {
                                source: row.source.clone(),
                                title: row.title.clone(),
                                subtitle: row.subtitle.clone(),
                                icon: icon.map(str::to_string),
                                actions: row.actions.iter().map(|action| action.title.clone()).collect(),
                                score: row.score,
                                section: row.section.clone(),
                            }
                        })
                        .collect(),
                    selected: self.results.selected(),
                    menu: self.menu,
                    actions_hint: self.results.actions().is_some(),
                    scale: self.scale,
                    menu_bar: self.tray.is_some(),
                    expanded: self.expanded,
                    layout: self.layout.clone(),
                    position: self.placed.as_ref().map(Placement::top_left),
                    settings_open: settings::OPEN.load(Ordering::SeqCst),
                    welcome: settings::WELCOME.load(Ordering::SeqCst),
                    theme: if self.dark.get() { "dark" } else { "light" }.to_string(),
                    hotkey: self.hotkey.as_ref().map(|(hotkey, _)| hotkey.clone()),
                    extensions: self.engine.loaded(),
                    hotkeys: self.registered_searches.iter().map(|(accelerator, _)| accelerator.clone()).collect(),
                    config: (*config::raw()).clone(),
                    notes_window: notes_window::SHOWN.lock().unwrap().clone(),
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
    cx.zoom(launcher.scale);
    let Palette { background, border, line, text: foreground, muted, placeholder, accent, selected } =
        Palette::new(dark);
    let small = TextStyle::new(12., 400.).lh(16.);
    let field = text_input(&launcher.input, TextStyle::new(20., 400.).lh(28.))
        .key("query")
        .label("Search")
        .single_line()
        .grow(1.)
        .color(foreground)
        .caret(accent, accent.alpha(0.3))
        .placeholder("Search applications and extensions…", placeholder)
        .on_edit(|launcher: &mut Launcher| &mut launcher.input)
        .on_input_key(Launcher::on_key)
        .on_input_change(|launcher: &mut Launcher, _| _ = launcher.search_typed())
        .on_submit(Launcher::open_selected);
    // Only the rows near the viewport are built, as GPUI's uniform_list does.
    let results = col().key("results").w_full().grow(1.).px(8.).scroll(ScrollSpec::default()).child(
        col().key("rows").w_full().growth(GrowthSpec::default()).virtual_rows(
            launcher.results.entries().len(),
            44.,
            |launcher: &Launcher, index| match launcher.results.entries()[index] {
                Entry::Heading(section) => format!("heading-{section}").into(),
                Entry::Row(index) => format!("row-{index}").into(),
            },
            |launcher, index| {
                // A heading is only as tall as its text; rows keep their measured heights.
                let (key, entry) = match launcher.results.entries()[index] {
                    Entry::Heading(section) => (
                        format!("heading-{section}"),
                        row().w_full().px(12.).pt(8.).pb(4.).child(
                            text(section.to_string())
                                .font(TextStyle::new(12., 600.).lh(16.))
                                .color(Palette::new(launcher.dark.get()).muted),
                        ),
                    ),
                    Entry::Row(index) => (format!("row-{index}"), result_row(launcher, index)),
                };
                // Only the snapshot reads it, so recording it does not re-run the view.
                entry.on_layout_tx(move |launcher: &mut Launcher, frame, tx| {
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
            .radius(8.);
        body = body.child(actions.iter().enumerate().fold(menu, |menu, (index, action)| {
            menu.child(
                row()
                    .w_full()
                    .h(32.)
                    .px(8.)
                    .radius(6.)
                    .center_y()
                    .fill(if index == chosen { selected } else { Color::TRANSPARENT })
                    .child(
                        text(action.title.clone()).font(TextStyle::new(14., 400.).lh(20.)).color(foreground).truncate(),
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
    let window = col().w_full().h_full().fill(background).border(1., border).radius(12.);
    // With `drag_to_move`, pressing the bar around the field moves the window; the field keeps its presses.
    let mut bar = row().w_full().px(16.).py(12.);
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
    let Palette { text: foreground, muted, selected, .. } = Palette::new(launcher.dark.get());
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
        .radius(6.)
        .center_y()
        .fill(if index == launcher.results.selected() { selected } else { Color::TRANSPARENT })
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

struct Palette {
    background: Color,
    border: Color,
    line: Color,
    text: Color,
    muted: Color,
    placeholder: Color,
    accent: Color,
    selected: Color,
}

impl Palette {
    fn new(dark: bool) -> Self {
        let [background, border, line, text, muted, placeholder, accent, selected] = if dark {
            [0x1c1c1f, 0x3f3f46, 0x2a2a2e, 0xf3f4f6, 0x9ca3af, 0x6b7280, 0x60a5fa, 0x2f3a4f]
        } else {
            [0xfafafa, 0xd4d4d8, 0xe4e4e7, 0x18181b, 0x6b7280, 0x9ca3af, 0x2563eb, 0xdbeafe]
        }
        .map(rgb);
        Self { background, border, line, text, muted, placeholder, accent, selected }
    }
}
