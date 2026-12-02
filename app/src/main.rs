// The UI is on Rune. The window is Rune's launcher panel: a non-activating
// panel that is hidden and shown again, so the app in front stays the active app.

mod apps;
mod clipboard_history;
mod config;
mod expander;
mod extensions;
mod login;
mod mac;
mod native_api;
mod notes_window;
mod position;
mod settings;

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use rune::{
    Align, App, AppHandle, AppSpec, Color, Cx, DisplayId, DisplayTarget, El, GrowthSpec, Image, ImageCache, Ime, Key,
    KeyEvent, MacWindowOptions, Mods, OverlayPlacement, RunOptions, ScrollSpec, ShortcutId, SurfaceFit, TextEdit,
    TextStyle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, Waker, WindowOptions, WindowSpec, col, el, row, text,
    text_input,
};

use config::{Hotkey, Theme, WindowMode};
use extensions::{Action, Engine, Row, RowAction};

const ICON: f32 = 28.;
/// The height of a compact launcher, just its search field.
const COMPACT_HEIGHT: f32 = 54.;

pub enum Event {
    Status(String),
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
    seq: u64,
    searching: bool,
    rows: Vec<Row>,
    images: Option<ImageCache>,
    icons: HashMap<String, Image>,
    selected: usize,
    status: String,
    /// Whether `status` is an error from a search, which the next search clears.
    search_error: bool,
    /// Counts status changes, so a test can tell a repeated status from a new one.
    status_events: u64,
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
    /// A `run` hotkey's search in the background, and the rows it found so far.
    running: Option<(u64, Vec<Row>)>,
    /// Whether the last frame drew the dark palette.
    dark: Cell<bool>,
    /// Where the list's headings and rows were last laid out, by key, for the snapshot.
    layout: HashMap<String, [f32; 4]>,
    /// Whether the list shows; a compact launcher hides it until there is text or Down.
    expanded: bool,
    /// The display the launcher last opened on, its top-left, and the full frame on it (x, y, width, height).
    placed: Option<(DisplayId, [f32; 2], [f32; 4])>,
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
            seq: 0,
            searching: false,
            rows: Vec::new(),
            images: None,
            icons: HashMap::new(),
            selected: 0,
            status: "Loading extensions…".to_string(),
            search_error: false,
            status_events: 0,
            visible: false,
            active: false,
            tray: None,
            menu: None,
            hidden_at: None,
            hotkey: None,
            search_hotkeys: BTreeMap::new(),
            registered_searches: Vec::new(),
            launch_at_login: None,
            running: None,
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
            // A drag made while the launcher shows is kept on hiding, and so on quitting too.
            me.update(|launcher, _| {
                if let Some(now) = launcher.dragged() {
                    position::save(now);
                }
            });
            me.quit();
        }
        TrayEvent::Menu(id) => me.update(move |launcher, tx| launcher.menu_item(&id, tx)),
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
            Hotkey::Run { run } => {
                self.seq += 1;
                self.running = Some((self.seq, Vec::new()));
                self.engine.search(self.seq, run.clone());
            }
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
            // A name is a file in the notes folder, never a path out of it.
            if name.contains('/') {
                return;
            }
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
        if let Some((seq, rows)) = &mut self.running {
            match event {
                Event::Row(row_seq, row) if row_seq == *seq => {
                    insert_ranked(rows, row);
                    return;
                }
                Event::SearchDone(done) if done == *seq => {
                    let rows = std::mem::take(rows);
                    self.running = None;
                    // A newer search cancelled this one, so its rows may be partial; a fallback is
                    // no result. Otherwise the top row, as Enter would.
                    if let Some(top) = rows.iter().find(|row| !row.fallback).filter(|_| done == self.seq) {
                        self.act(top, &top.action, tx);
                    }
                    // This search cancelled the launcher's own, and extensions now run only its rows'
                    // callbacks: an open launcher searches again, a hidden one forgets its kept search.
                    if self.visible {
                        self.search(self.typed());
                    } else {
                        self.hidden_at = None;
                    }
                    return;
                }
                Event::SearchStarted(started) | Event::SearchError(started, _) if started == *seq => return,
                _ => {}
            }
        }
        match event {
            Event::Status(message) => {
                self.status = message;
                self.search_error = false;
                self.status_events += 1;
            }
            Event::SearchError(seq, message) if seq == self.seq => {
                self.status = message;
                self.search_error = true;
                self.status_events += 1;
            }
            Event::SearchStarted(seq) if seq == self.seq => {
                self.rows.clear();
                self.layout.clear();
                self.selected = 0;
                tx.scroll_to("results", 0., 0.);
            }
            Event::Row(seq, row) if seq == self.seq => {
                if let Some(images) = &self.images {
                    match (&row.icon, &row.action) {
                        (Some(file), _) => {
                            _ = self.icons.entry(file.clone()).or_insert_with(|| images.file(file, ICON, 2.))
                        }
                        (None, Action::Open(path)) => {
                            _ = self.icons.entry(path.clone()).or_insert_with(|| images.app_icon(path, ICON))
                        }
                        (None, _) => {}
                    }
                }
                let index = insert_ranked(&mut self.rows, row);
                // The top row stays selected until the user moves or opens its menu; then their row stays chosen.
                if (self.selected > 0 || self.menu.is_some()) && index <= self.selected {
                    self.selected += 1;
                }
            }
            Event::SearchDone(seq) if seq == self.seq => self.searching = false,
            Event::Hide => self.hide(),
            Event::Search(text) => self.show_search(&text),
            Event::Link(url) => self.open_url(&url),
            Event::SearchError(..) | Event::SearchStarted(_) | Event::Row(..) | Event::SearchDone(_) => {}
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
        self.seq += 1;
        self.searching = true;
        self.menu = None;
        self.query = query;
        if std::mem::take(&mut self.search_error) {
            self.status = "Ready".to_string();
        }
        self.engine.search(self.seq, self.query.clone());
    }

    fn toggle(&mut self) {
        if self.visible { self.hide() } else { self.show() }
    }

    fn show(&mut self) {
        let config = config::current();
        let keep = Duration::from_secs(config.keep_query_seconds);
        if self.hidden_at.is_none_or(|hidden_at| hidden_at.elapsed() >= keep) {
            self.rows.clear();
            self.selected = 0;
            self.input.replace_text("");
            self.search(String::new());
        }
        self.input.focused = true;
        self.scale = config.size.scale();
        self.visible = true;
        // The middle of the display the pointer is on; AppKit's own centring sits higher.
        // Rune does not say where the pointer is, so find its display here.
        let (x, y) = pointer();
        let displays = rune::displays();
        let showing = |x: f32, y: f32| {
            displays.iter().find(move |display| {
                let [left, top, width, height] = display.native_bounds().map(|bound| bound as f32);
                (left..left + width).contains(&x) && (top..top + height).contains(&y)
            })
        };
        // A dragged launcher opens where it was left, unless no display shows that spot any more.
        let saved = config.drag_to_move.then(position::load).flatten();
        let at_saved = saved.and_then(|(x, y)| Some((showing(x, y)?, (x, y))));
        if saved.is_some() && at_saved.is_none() {
            position::forget();
        }
        let display = at_saved.map(|(display, _)| display).or_else(|| showing(x as f32, y as f32));
        self.placed = display.or_else(|| displays.iter().find(|display| display.primary)).and_then(|display| {
            let [left, top, width, height] = display.native_bounds().map(|bound| bound as f32);
            let (w, h) = (640. * self.scale, 420. * self.scale);
            let (x, y) = match at_saved {
                Some((_, (x, y))) => (x - left, y - top),
                None => ((width - w) / 2., (height - h) / 2.),
            };
            Some((display.id.clone()?, [left, top], [x, y, w, h]))
        });
        // A compact launcher is the top of the full one, so growing keeps the field in place.
        self.expanded = config.window_mode == WindowMode::Expanded || !self.input.text.is_empty();
        self.place();
        self.me.show();
        self.me.focus();
    }

    /// Grows a compact launcher to the full list, from where it was dragged to if it was.
    fn expand(&mut self) {
        if !self.expanded {
            self.expanded = true;
            if let (Some(now), Some((_, [left, top], [x, y, ..]))) = (self.dragged(), &mut self.placed) {
                (*x, *y) = (now.0 - *left, now.1 - *top);
            }
            self.place();
        }
    }

    /// Where the launcher is now, in global points, when `drag_to_move` is on and it was dragged
    /// away from where it opened.
    fn dragged(&self) -> Option<(f32, f32)> {
        let (_, [left, top], [x, y, ..]) = self.placed.as_ref()?;
        let now = position::current().filter(|_| config::current().drag_to_move)?;
        ((now.0 - left - x).abs() > 1. || (now.1 - top - y).abs() > 1.).then_some(now)
    }

    fn place(&self) {
        if let Some((id, _, [x, y, width, height])) = &self.placed {
            let height = if self.expanded { *height } else { COMPACT_HEIGHT * self.scale };
            let rect = OverlayPlacement::Rect { x: *x, y: *y, width: *width, height };
            self.me.place(DisplayTarget::Id(id.clone()), rect);
        }
    }

    fn hide(&mut self) {
        // A launcher dragged away from where it opened keeps its new place for the next show.
        if let Some(now) = self.dragged() {
            position::save(now);
        }
        self.menu = None;
        self.hidden_at = Some(Instant::now());
        self.visible = false;
        self.me.hide();
    }

    /// What a menu bar item does, besides Quit. The `menubar` control command feeds this too.
    fn menu_item(&mut self, id: &str, tx: &mut Tx) {
        match id {
            "open" if !self.visible => self.show(),
            "clipboard" => self.show_search("clip "),
            "settings" => self.open_settings(),
            "updates" => _ = tx.open_url("https://github.com/raeperd/1search/releases"),
            _ => {}
        }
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
                let last = self.selected_actions().map_or(0, |actions| actions.len() - 1);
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
            if self.selected + 1 < self.rows.len() {
                self.select(self.selected + 1, tx);
            }
        } else if event.key == Key::Up || ctrl("p") {
            self.select(self.selected.saturating_sub(1), tx);
        } else if event.key == Key::Escape {
            if self.input.text.is_empty() { self.hide() } else { self.input.replace_text("") }
        } else if event.key == Key::Enter && event.mods.cmd {
            self.perform(Some(1), tx);
        } else if event.is_command('k') {
            if self.expanded && self.selected_actions().is_some() {
                self.menu = Some(0);
            }
        } else if event.is_command(',') {
            self.open_settings();
        } else if let Some(digit) = match event.key {
            Key::Command(c) if self.input.text.is_empty() => c.to_digit(10).filter(|&d| d > 0),
            _ => None,
        } {
            if (digit as usize) <= self.rows.len() {
                self.selected = digit as usize - 1;
                self.open_selected(tx);
            }
        } else {
            return false;
        }
        true
    }

    /// The selected row's extra actions, when it has any.
    fn selected_actions(&self) -> Option<&[RowAction]> {
        self.rows.get(self.selected).map(|row| row.actions.as_slice()).filter(|actions| !actions.is_empty())
    }

    /// The list as drawn: the rows, with a heading above the first row of each section. Headings are not selectable.
    fn entries(&self) -> Vec<Entry<'_>> {
        let mut entries = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            if let Some(section) =
                row.section.as_deref().filter(|s| index == 0 || self.rows[index - 1].section.as_deref() != Some(s))
            {
                entries.push(Entry::Heading(section));
            }
            entries.push(Entry::Row(index));
        }
        entries
    }

    fn select(&mut self, index: usize, tx: &mut Tx) {
        self.selected = index;
        self.menu = None;
        tx.scroll_into_view(format!("row-{index}"));
    }

    fn open_selected(&mut self, tx: &mut Tx) {
        self.perform(None, tx);
    }

    /// Does the selected row's action, or with `extra` its n-th extra action counting from 1, then hides.
    fn perform(&mut self, extra: Option<usize>, tx: &mut Tx) {
        // A compact launcher shows no rows, so it has none to act on.
        let Some(row) = self.rows.get(self.selected).filter(|_| self.expanded) else { return };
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
            Action::Open(path) => self.engine.open(path.clone()),
            Action::Copy(text) => tx.copy(text.clone()),
            Action::Run { seq, index } => self.engine.run(&row.source, *seq, *index),
        }
    }

    fn icon<'a>(&'a self, row: &'a Row) -> Option<(&'a str, &'a Image)> {
        let path = match (&row.icon, &row.action) {
            (Some(file), _) => file,
            (None, Action::Open(path)) => path,
            (None, _) => return None,
        };
        self.icons.get(path).map(|image| (path.as_str(), image))
    }

    fn control(&mut self, command: &str, tx: &mut Tx) {
        let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
        match name {
            "type" => self.input.replace_text(argument),
            "compose" => _ = self.input.ime(&Ime::Preedit(argument.to_string(), None, Vec::new())),
            "commit" => _ = self.input.finish_composition(),
            "next" if self.selected + 1 < self.rows.len() => self.select(self.selected + 1, tx),
            "enter" => self.open_selected(tx),
            "action" => self.perform(Some(argument.parse().unwrap_or(0)), tx),
            "toggle" => self.toggle(),
            "settings" => self.open_settings(),
            // `add aliases Safari\tsf`: a map's value follows a tab.
            "add" => {
                let (field, entry) = argument.split_once(' ').unwrap_or((argument, ""));
                let (key, value) = entry.split_once('\t').unwrap_or((entry, ""));
                settings::add(field, key, value);
            }
            "remove" => {
                let (field, key) = argument.split_once(' ').unwrap_or((argument, ""));
                settings::remove(field, key);
            }
            "set" => {
                // The value is JSON, or else a plain string: `set theme light`, `set menu_bar false`.
                let (field, value) = argument.split_once(' ').unwrap_or((argument, ""));
                let json = serde_json::from_str(value).unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
                config::set(field, json);
            }
            "key" => _ = self.on_key(&key_event(argument), tx),
            "open" => self.open_url(argument),
            "note-type" => {
                let text = argument.to_string();
                self.notes.update(move |notes, tx| notes.type_text(&text, tx));
            }
            "note-key" => {
                let event = key_event(argument);
                self.notes.update(move |notes, tx| _ = notes.on_key(&event, tx));
            }
            "menubar" => self.menu_item(argument, tx),
            "hotkey" => {
                if let Some(hotkey) = config::current().hotkeys.get(argument) {
                    self.press(hotkey);
                }
            }
            "snapshot" => {
                let rows: Vec<_> = self
                    .rows
                    .iter()
                    .map(|row| {
                        // An extension's icon counts as soon as it is named; an application's once it is drawn.
                        let icon = self
                            .icon(row)
                            .filter(|(_, image)| row.icon.is_some() || image.size().is_some())
                            .map(|(path, _)| path);
                        let actions: Vec<_> = row.actions.iter().map(|action| &action.title).collect();
                        serde_json::json!({ "source": row.source, "title": row.title, "subtitle": row.subtitle, "icon": icon, "actions": actions, "score": row.score, "section": row.section })
                    })
                    .collect();
                let snapshot = serde_json::json!({
                    "status": self.status,
                    "statusEvents": self.status_events,
                    "query": self.typed(),
                    "composing": self.input.is_composing(),
                    "searching": self.searching,
                    "visible": self.visible,
                    "active": self.visible.then_some(self.active),
                    "rows": rows,
                    "selected": self.selected,
                    "menu": self.menu,
                    "actionsHint": self.selected_actions().is_some(),
                    "scale": self.scale,
                    "menuBar": self.tray.is_some(),
                    "expanded": self.expanded,
                    "layout": self.layout,
                    "position": self.placed.as_ref().map(|(_, [left, top], [x, y, ..])| [left + x, top + y]),
                    "settingsOpen": settings::OPEN.load(Ordering::SeqCst),
                    "welcome": settings::WELCOME.load(Ordering::SeqCst),
                    "theme": if self.dark.get() { "dark" } else { "light" },
                    "hotkey": self.hotkey.as_ref().map(|(hotkey, _)| hotkey),
                    "extensions": self.engine.loaded(),
                    "hotkeys": self.registered_searches.iter().map(|(accelerator, _)| accelerator).collect::<Vec<_>>(),
                });
                println!("{snapshot}");
            }
            _ => {}
        }
        self.search_typed();
    }
}

/// The mouse pointer in global top-left points, the space `rune::Display::native_bounds` uses on macOS.
fn pointer() -> (f64, f64) {
    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const std::ffi::c_void) -> *const std::ffi::c_void;
        fn CGEventGetLocation(event: *const std::ffi::c_void) -> CGPoint;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const std::ffi::c_void);
    }
    // SAFETY: an event made without a source only reads the current pointer, and is released once read.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return (0., 0.);
        }
        let CGPoint { x, y } = CGEventGetLocation(event);
        CFRelease(event);
        (x, y)
    }
}

/// Inserts a row where the launcher lists it and returns its index. Rows without a section come
/// first, then each section in the order it first appears; within either, after every row that
/// ranks as high, so equal scores keep their arrival order.
fn insert_ranked(rows: &mut Vec<Row>, row: Row) -> usize {
    let rank = |r: &Row| (!r.fallback, r.score);
    let same = |r: &Row| r.section == row.section;
    let start = match row.section {
        Some(_) => rows.iter().position(same).unwrap_or(rows.len()),
        None => 0,
    };
    let end = start + rows[start..].iter().take_while(|r| same(r)).count();
    let index = start + rows[start..end].partition_point(|r| rank(r) >= rank(&row));
    rows.insert(index, row);
    index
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

/// A key as the `key` control command names it: "down", "escape", "ctrl+n", "cmd+1".
fn key_event(name: &str) -> KeyEvent {
    let (mods, key) = name.rsplit_once('+').unwrap_or(("", name));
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
        key if mods.cmd => Key::Command(key.chars().next().unwrap_or(' ')),
        key => Key::Text(key.to_string()),
    };
    KeyEvent { key, mods }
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
            launcher.entries().len(),
            44.,
            |launcher: &Launcher, index| match launcher.entries()[index] {
                Entry::Heading(section) => format!("heading-{section}").into(),
                Entry::Row(index) => format!("row-{index}").into(),
            },
            |launcher, index| {
                // A heading is only as tall as its text; rows keep their measured heights.
                let (key, entry) = match launcher.entries()[index] {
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
    let actions = launcher.selected_actions();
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
    let item = &launcher.rows[index];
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
        .fill(if index == launcher.selected { selected } else { Color::TRANSPARENT })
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

enum Entry<'a> {
    Heading(&'a str),
    Row(usize),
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
