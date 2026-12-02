// The settings window: the config file's fields as controls. Every control changes its
// field through `config::set`, as the `set` control command does, which saves the file and
// makes it current at once; the file watcher then applies it everywhere.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::{
    App, AppSpec, Color, Cx, El, MacWindowOptions, ScrollSpec, TextEdit, TextStyle, col, el, row, text, text_input,
};
use serde_json::Value;

use crate::Palette;
use crate::config::{self, Theme};
use crate::extensions::Engine;

/// Whether the window is open, for the launcher's snapshot.
pub static OPEN: AtomicBool = AtomicBool::new(false);
/// Whether the window leads with the first run's Welcome section, until it closes.
pub static WELCOME: AtomicBool = AtomicBool::new(false);

pub struct Settings {
    engine: Arc<Engine>,
    hotkey: TextEdit,
    keep_query_seconds: TextEdit,
    /// The fields of each list's add row, in `LISTS` order: the entry, and a map's value.
    adding: Vec<(TextEdit, TextEdit)>,
}

/// A list setting: field, heading, and for a map the placeholders of key and value.
type List = (&'static str, &'static str, Option<(&'static str, &'static str)>);

const LISTS: [List; 6] = [
    ("favorites", "Favorites, first on an empty search", None),
    ("hidden", "Hidden apps", None),
    ("app_dirs", "More app folders", None),
    ("aliases", "Aliases", Some(("App name", "Alias"))),
    ("hotkeys", "Hotkeys", Some(("Shortcut", "Search text, or run: search"))),
    ("disabled", "Turned-off extensions", None),
];

impl Settings {
    pub fn new(engine: Arc<Engine>) -> Self {
        let config = config::current();
        Self {
            engine,
            hotkey: TextEdit::new(&config.hotkey),
            keep_query_seconds: TextEdit::new(config.keep_query_seconds.to_string()),
            adding: LISTS.iter().map(|_| (TextEdit::new(""), TextEdit::new(""))).collect(),
        }
    }

    /// Shows the file's values in the text fields, dropping anything left unsaved, for a
    /// window that opens again.
    pub fn reset(&mut self) {
        self.hotkey.focused = false;
        self.keep_query_seconds.focused = false;
        self.sync();
    }

    /// Adds what the add row of the list at `index` holds, then empties the row.
    fn add_typed(&mut self, index: usize) {
        let (key, value) = &mut self.adding[index];
        add(LISTS[index].0, &key.text, &value.text);
        key.replace_text("");
        value.replace_text("");
    }

    /// Shows the file's values in the text fields, except the one being typed in.
    pub fn sync(&mut self) {
        let config = config::current();
        for (field, value) in [
            (&mut self.hotkey, config.hotkey.clone()),
            (&mut self.keep_query_seconds, config.keep_query_seconds.to_string()),
        ] {
            if !field.focused && field.text != value {
                field.replace_text(&value);
            }
        }
    }
}

fn view(settings: &Settings, cx: &mut Cx<Settings>) -> El {
    let config = config::current();
    let dark = match config.theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => cx.system_dark(),
    };
    let palette = Palette::new(dark);
    let body = TextStyle::new(14., 400.).lh(20.);
    let setting = |name: &str, control: El| {
        row()
            .w_full()
            .gap(12.)
            .center_y()
            .child(text(name.to_string()).font(body).color(palette.text).w(180.))
            .child(control)
    };
    let field = |edit: &TextEdit| {
        text_input(edit, body)
            .single_line()
            .grow(1.)
            .px(8.)
            .py(4.)
            .radius(6.)
            .border(1., palette.border)
            .color(palette.text)
            .caret(palette.accent, palette.accent.alpha(0.3))
    };
    let choice = |field: &'static str, current: &str, options: &[(&'static str, &'static str)]| {
        options.iter().fold(row().gap(4.), |choices, &(value, name)| {
            choices.child(
                el().px(10.)
                    .py(4.)
                    .radius(6.)
                    .fill(if value == current { palette.selected } else { Color::TRANSPARENT })
                    .border(1., palette.border)
                    .on_press(move |_: &mut Settings| config::set(field, value))
                    .child(text(name.to_string()).font(body).color(palette.text)),
            )
        })
    };
    let switch_with = |on: bool, toggle: Box<dyn Fn(&mut Settings)>| {
        el().w(40.)
            .h(22.)
            .radius(11.)
            .fill(if on { palette.accent } else { palette.border })
            .on_press(toggle)
            .child(el().size(18., 18.).radius(9.).fill(palette.background).absolute(if on { 20. } else { 2. }, 2.))
    };
    let switch =
        |field: &'static str, on: bool| switch_with(on, Box::new(move |_: &mut Settings| config::set(field, !on)));
    let button = |name: &str| {
        el().px(12.)
            .py(4.)
            .radius(6.)
            .border(1., palette.border)
            .child(text(name.to_string()).font(body).color(palette.text))
    };
    let entries = serde_json::to_value(&*config).unwrap();
    let lists = LISTS.iter().enumerate().fold(col().w_full().gap(14.), |lists, (index, &(name, heading, map))| {
        let rows: Vec<(String, Option<String>)> = match &entries[name] {
            Value::Array(items) => {
                items.iter().map(|item| (item.as_str().unwrap_or_default().to_string(), None)).collect()
            }
            Value::Object(map) => {
                // A `run` hotkey shows as `run: <search>`, as it is typed in the add row.
                map.iter()
                    .map(|(key, value)| {
                        let run = value["run"].as_str().map(|run| format!("run: {run}"));
                        (key.clone(), value.as_str().map(str::to_string).or(run))
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let list = rows.into_iter().fold(col().w_full().gap(4.), |list, (key, value)| {
            let shown = match value {
                Some(value) => format!("{key}  →  {value}"),
                None => key.clone(),
            };
            list.child(
                row()
                    .w_full()
                    .gap(8.)
                    .center_y()
                    .child(text(shown).font(body).color(palette.text).truncate().grow(1.))
                    .child(button("Remove").on_press(move |_: &mut Settings| _ = remove(name, &key))),
            )
        });
        let (key, value) = &settings.adding[index];
        let mut adding = row().w_full().gap(8.).center_y().child(
            field(key)
                .placeholder(map.map_or("Add…", |(key, _)| key), palette.placeholder)
                .on_edit(move |settings: &mut Settings| &mut settings.adding[index].0)
                .on_submit(move |settings: &mut Settings, _| settings.add_typed(index)),
        );
        if let Some((_, placeholder)) = map {
            adding = adding.child(
                field(value)
                    .placeholder(placeholder, palette.placeholder)
                    .on_edit(move |settings: &mut Settings| &mut settings.adding[index].1)
                    .on_submit(move |settings: &mut Settings, _| settings.add_typed(index)),
            );
        }
        let adding = adding.child(button("Add").on_press(move |settings: &mut Settings| settings.add_typed(index)));
        lists.child(
            col()
                .w_full()
                .gap(6.)
                .child(text(heading.to_string()).font(TextStyle::new(14., 600.).lh(20.)).color(palette.text))
                .child(list)
                .child(adding),
        )
    });
    // The loaded extensions and the turned-off ones, which are not loaded, each with a switch.
    let mut names: Vec<String> = settings.engine.loaded().into_iter().map(|loaded| loaded.name).collect();
    names.extend(config.disabled.iter().cloned());
    names.sort();
    names.dedup();
    let extensions = names.into_iter().fold(
        col()
            .w_full()
            .gap(6.)
            .child(text("Extensions".to_string()).font(TextStyle::new(14., 600.).lh(20.)).color(palette.text)),
        |extensions, name| {
            let on = !config.disabled.contains(&name);
            extensions.child(
                row()
                    .w_full()
                    .gap(8.)
                    .center_y()
                    .child(text(name.clone()).font(body).color(palette.text).truncate().grow(1.))
                    .child(switch_with(
                        on,
                        Box::new(move |_: &mut Settings| {
                            _ = if on { add("disabled", &name, "") } else { remove("disabled", &name) }
                        }),
                    )),
            )
        },
    );
    let page = col()
        .w_full()
        .h_full()
        .px(24.)
        .py(20.)
        .gap(14.)
        .scroll(ScrollSpec::default())
        .fill(palette.background)
        // Room for the window's own title bar, which Rune draws over the content.
        .child(el().h(16.));
    let hotkey = setting(
        "Hotkey",
        field(&settings.hotkey)
            .key("hotkey")
            .on_edit(|settings: &mut Settings| &mut settings.hotkey)
            .on_submit(|settings: &mut Settings, _| config::set("hotkey", &settings.hotkey.text)),
    );
    let launch_at_login = setting("Launch at login", switch("launch_at_login", config.launch_at_login));
    let heading = |name: &str| text(name.to_string()).font(TextStyle::new(14., 600.).lh(20.)).color(palette.text);
    let permissions = col()
        .w_full()
        .gap(6.)
        .child(heading("Permissions"))
        .child(
            row()
                .w_full()
                .gap(8.)
                .center_y()
                .child(text("Accessibility".to_string()).font(body).color(palette.text).grow(1.))
                .child(
                    text(if crate::mac::trusted() { "Granted" } else { "Not granted" }.to_string())
                        .font(body)
                        .color(palette.muted),
                )
                .child(button("Open System Settings").on_press(|_: &mut Settings| {
                    // Rune opens only web and mail links, so System Settings' own link goes to `open`.
                    let pane = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
                    _ = std::process::Command::new("open").arg(pane).spawn();
                })),
        )
        .child(text("Accessibility is needed for:".to_string()).font(body).color(palette.muted))
        .children(
            [
                "Pasting clipboard history, snippets and emoji",
                "Window commands that move and resize windows",
                "Snippet expansion as you type",
            ]
            .map(|need| text(format!("· {need}")).font(body).color(palette.muted)),
        );
    let general = |page: El| {
        page.child(setting(
            "Appearance",
            choice("theme", &spelled(config.theme), &[("dark", "Dark"), ("light", "Light"), ("system", "System")]),
        ))
        .child(setting(
            "Interface size",
            choice("size", &spelled(config.size), &[("default", "Default"), ("large", "Large"), ("larger", "Larger")]),
        ))
        .child(setting(
            "Window mode",
            choice("window_mode", &spelled(config.window_mode), &[("expanded", "Expanded"), ("compact", "Compact")]),
        ))
        .child(setting(
            "Keep search for (seconds)",
            field(&settings.keep_query_seconds)
                .key("keep_query_seconds")
                .on_edit(|settings: &mut Settings| &mut settings.keep_query_seconds)
                .on_input_change(|settings: &mut Settings, _| {
                    if let Ok(seconds) = settings.keep_query_seconds.text.parse::<u64>() {
                        config::set("keep_query_seconds", seconds);
                    }
                }),
        ))
        .child(setting("Drag to move", switch("drag_to_move", config.drag_to_move)))
        .child(setting("Show in menu bar", switch("menu_bar", config.menu_bar)))
        .child(setting("Expand snippets", switch("snippet_expansion", config.snippet_expansion)))
    };
    // On first run a Welcome section leads with what to set up first.
    let page = if WELCOME.load(Ordering::SeqCst) {
        let welcome = page
            .child(heading("Welcome to 1search"))
            .child(
                text("Press the hotkey in any app to open the launcher.".to_string()).font(body).color(palette.muted),
            )
            .child(hotkey)
            .child(launch_at_login)
            .child(permissions)
            .child(heading("Settings"));
        general(welcome).child(lists).child(extensions)
    } else {
        general(page.child(hotkey)).child(launch_at_login).child(lists).child(extensions).child(permissions)
    };
    page.child(row().w_full().child(button("Open Config File").on_press(|_: &mut Settings| config::edit())))
}

/// A setting's value as the config file spells it, such as `light` for `Theme::Light`.
fn spelled(value: impl serde::Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_string)).unwrap_or_default()
}

/// Adds an entry to a list setting, or for a map sets `key` to `value`. The add rows and the
/// `add` control command both use this. A hotkey's value is kept as typed, since a search's
/// trailing space matters, and `run: <search>` is stored as `{ "run": "<search>" }`. False when
/// there is no key or `field` is neither a list nor a map, which the control command refuses.
pub fn add(field: &str, key: &str, value: &str) -> bool {
    let key = key.trim();
    if key.is_empty() {
        return false;
    }
    let value = match (field, value.trim_start().strip_prefix("run:")) {
        ("hotkeys", Some(run)) => serde_json::json!({ "run": run.trim() }),
        ("hotkeys", None) => value.into(),
        _ => value.trim().into(),
    };
    let mut list = serde_json::to_value(&*config::current()).unwrap()[field].take();
    match &mut list {
        Value::Array(items) if items.contains(&key.into()) => return true,
        Value::Array(items) => items.push(key.into()),
        Value::Object(map) => _ = map.insert(key.to_string(), value),
        _ => return false,
    }
    config::set(field, list);
    true
}

/// Removes an entry, or a map's key, from a list setting, as its row's remove button does. False
/// when `field` is neither a list nor a map.
pub fn remove(field: &str, key: &str) -> bool {
    let mut list = serde_json::to_value(&*config::current()).unwrap()[field].take();
    match &mut list {
        Value::Array(items) => items.retain(|item| item != key),
        Value::Object(map) => _ = map.remove(key),
        _ => return false,
    }
    config::set(field, list);
    true
}

pub fn app() -> App<Settings> {
    App::new(AppSpec::new("1search Settings", (560., 640.), || unreachable!(), view))
        .windowless()
        // Rune's content runs under the title bar, which hides the title unless asked to show it.
        .macos_window(MacWindowOptions::default().show_title(true))
        .on_close(|_, _| {
            OPEN.store(false, Ordering::SeqCst);
            WELCOME.store(false, Ordering::SeqCst);
        })
        // Permission may have changed in System Settings meanwhile; coming back redraws.
        .on_focus(|_, _, _| {})
}
