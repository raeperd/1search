// The settings window: the config file's fields as controls. Every control changes its
// field through `config::set`, as the `set` control command does, which saves the file and
// makes it current at once; the file watcher then applies it everywhere.

use std::sync::atomic::{AtomicBool, Ordering};

use rune::{App, AppSpec, Color, Cx, El, TextEdit, TextStyle, col, el, row, text, text_input};

use crate::Palette;
use crate::config::{self, Theme};

/// Whether the window is open, for the launcher's snapshot.
pub static OPEN: AtomicBool = AtomicBool::new(false);

pub struct Settings {
    hotkey: TextEdit,
    keep_query_seconds: TextEdit,
}

pub fn app() -> App<Settings> {
    App::new(AppSpec::new("1search Settings", (520., 400.), || unreachable!(), view))
        .windowless()
        .on_close(|_, _| OPEN.store(false, Ordering::SeqCst))
}

impl Settings {
    pub fn new() -> Self {
        let config = config::current();
        Self {
            hotkey: TextEdit::new(&config.hotkey),
            keep_query_seconds: TextEdit::new(config.keep_query_seconds.to_string()),
        }
    }

    /// Shows the file's values in the text fields, dropping anything left unsaved, for a
    /// window that opens again.
    pub fn reset(&mut self) {
        self.hotkey.focused = false;
        self.keep_query_seconds.focused = false;
        self.sync();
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
    let switch = |field: &'static str, on: bool| {
        el().w(40.)
            .h(22.)
            .radius(11.)
            .fill(if on { palette.accent } else { palette.border })
            .on_press(move |_: &mut Settings| config::set(field, !on))
            .child(el().size(18., 18.).radius(9.).fill(palette.background).absolute(if on { 20. } else { 2. }, 2.))
    };
    col()
        .w_full()
        .h_full()
        .px(24.)
        .py(20.)
        .gap(14.)
        .fill(palette.background)
        // Room for the window's own title bar, which Rune draws over the content.
        .child(el().h(16.))
        .child(setting(
            "Hotkey",
            field(&settings.hotkey)
                .key("hotkey")
                .on_edit(|settings: &mut Settings| &mut settings.hotkey)
                .on_submit(|settings: &mut Settings, _| config::set("hotkey", &settings.hotkey.text)),
        ))
        .child(setting(
            "Appearance",
            choice("theme", &spelled(config.theme), &[("dark", "Dark"), ("light", "Light"), ("system", "System")]),
        ))
        .child(setting(
            "Interface size",
            choice("size", &spelled(config.size), &[("default", "Default"), ("large", "Large"), ("larger", "Larger")]),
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
        .child(setting("Show in menu bar", switch("menu_bar", config.menu_bar)))
        .child(setting("Expand snippets", switch("snippet_expansion", config.snippet_expansion)))
        .child(
            row().w_full().child(
                el().px(12.)
                    .py(6.)
                    .radius(6.)
                    .border(1., palette.border)
                    .on_press(|_: &mut Settings| config::edit())
                    .child(text("Open Config File").font(body).color(palette.text)),
            ),
        )
}

/// A setting's value as the config file spells it, such as `light` for `Theme::Light`.
fn spelled(value: impl serde::Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|value| value.as_str().map(str::to_string)).unwrap_or_default()
}
