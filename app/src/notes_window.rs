// The notes window: one note's Markdown in a floating editor. Every edit saves the note's
// file under `<data dir>/notes/`, and so does closing the window; there is no save command.
// ⌘P opens a switcher over the notes, ⌘N starts a new note.

use std::path::PathBuf;

use rune::{
    App, AppSpec, Color, Cx, El, Key, KeyEvent, MacWindowOptions, TextEdit, TextStyle, Tx, WindowOptions, WindowSpec,
    col, el, row, text, text_input,
};

use crate::Palette;
use crate::config::{self, Theme};

#[derive(Default)]
pub struct Notes {
    /// The open note's name, its file name without `.md`. Empty for a new note, which takes
    /// its first line as its name once that line is finished.
    name: String,
    edit: TextEdit,
    /// The switcher's filter and selected row, while it shows.
    switcher: Option<(TextEdit, usize)>,
}

impl Notes {
    /// Shows the note called `name`, saving the one shown before. A missing file is an empty
    /// note; an empty name starts a new note.
    pub fn open(&mut self, name: &str, tx: &mut Tx) {
        self.save(true, tx);
        self.switcher = None;
        self.name = name.to_string();
        let text = if name.is_empty() { None } else { std::fs::read_to_string(path(name)).ok() };
        self.edit.replace_text(text.unwrap_or_default());
        self.edit.focused = true;
        tx.set_title(if name.is_empty() { "New Note" } else { name });
    }

    /// Types `text` at the cursor of the switcher's filter, or else of the note, as the keyboard
    /// does; the `note-type` control command uses it.
    pub fn type_text(&mut self, text: &str, tx: &mut Tx) {
        match &mut self.switcher {
            Some((filter, selected)) => {
                filter.insert(text);
                *selected = 0;
            }
            None => {
                self.edit.insert(text);
                self.save(false, tx);
            }
        }
    }

    /// Saves the note and forgets it, so a later open never writes this text over the file
    /// after something else changed it.
    fn close(&mut self, tx: &mut Tx) {
        self.save(true, tx);
        self.name.clear();
        self.edit.replace_text("");
        self.switcher = None;
    }

    /// Writes the note's file. A new note is named first, by its first line once `finished` or
    /// once the line ends; a name already taken gets a number.
    fn save(&mut self, finished: bool, tx: &mut Tx) {
        if self.name.is_empty() {
            let text = &self.edit.text;
            let Some(first) = text.lines().find(|line| !line.trim().is_empty()) else { return };
            let ended = text[text.find(first).unwrap() + first.len()..].contains('\n');
            let name = first.trim_start_matches(['#', ' ']).trim().replace('/', "-");
            if name.is_empty() || !(finished || ended) {
                return;
            }
            self.name = (1..)
                .map(|n| if n == 1 { name.clone() } else { format!("{name} {n}") })
                .find(|name| !path(name).exists())
                .unwrap();
            tx.set_title(&self.name);
        }
        let file = path(&self.name);
        if let Err(error) =
            std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, &self.edit.text))
        {
            eprintln!("1search: could not save {}: {error}", file.display());
        }
    }

    /// Escape and ⌘W close the window, ⌘P opens the switcher, ⌘N starts a new note. The
    /// `note-key` control command feeds this too.
    pub fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if let Some((_, selected)) = self.switcher {
            return self.on_switcher_key(event, selected, tx);
        }
        if event.key == Key::Escape || event.is_command('w') {
            // `on_close` does not run for a window closed from its own key handler.
            self.close(tx);
            tx.close_window();
        } else if event.is_command('p') {
            let mut filter = TextEdit::new("");
            filter.focused = true;
            self.edit.focused = false;
            self.switcher = Some((filter, 0));
        } else if event.is_command('n') {
            self.open("", tx);
        } else {
            return false;
        }
        true
    }

    fn on_switcher_key(&mut self, event: &KeyEvent, selected: usize, tx: &mut Tx) -> bool {
        let matches = self.matches();
        if event.key == Key::Down || event.key == Key::Up {
            let next = if event.key == Key::Down { selected + 1 } else { selected.saturating_sub(1) };
            self.switcher.as_mut().unwrap().1 = next.min(matches.len().saturating_sub(1));
        } else if event.key == Key::Enter {
            if let Some(name) = matches.get(selected) {
                self.open(name, tx);
            }
        } else if event.key == Key::Escape || event.is_command('p') {
            self.switcher = None;
            self.edit.focused = true;
        } else {
            return false;
        }
        true
    }

    /// The notes whose name contains the switcher's filter, ignoring case, most recently edited first.
    fn matches(&self) -> Vec<String> {
        let filter = self.switcher.as_ref().map_or(String::new(), |(filter, _)| filter.text.to_lowercase());
        let mut notes: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(dir())
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().into_string().ok()?.strip_suffix(".md")?.to_string();
                Some((entry.metadata().ok()?.modified().ok()?, name))
            })
            .filter(|(_, name)| name.to_lowercase().contains(&filter))
            .collect();
        notes.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        notes.into_iter().map(|(_, name)| name).collect()
    }
}

fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.md"))
}

fn dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    std::env::var_os("NATIVECAST_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".1search")).join("notes")
}

fn view(notes: &Notes, cx: &mut Cx<Notes>) -> El {
    let dark = match config::current().theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => cx.system_dark(),
    };
    let palette = Palette::new(dark);
    let body = TextStyle::new(14., 400.).lh(20.);
    let window = col()
        .w_full()
        .h_full()
        .px(20.)
        .py(12.)
        .gap(8.)
        .fill(palette.background)
        // Room for the window's own title bar, which Rune draws over the content.
        .child(el().h(20.));
    if let Some((filter, selected)) = &notes.switcher {
        let field = text_input(filter, body)
            .key("switcher")
            .label("Switch to note")
            .single_line()
            .w_full()
            .px(8.)
            .py(4.)
            .radius(6.)
            .border(1., palette.border)
            .color(palette.text)
            .caret(palette.accent, palette.accent.alpha(0.3))
            .placeholder("Switch to note…", palette.placeholder)
            .on_edit(|notes: &mut Notes| &mut notes.switcher.as_mut().unwrap().0)
            .on_input_key(Notes::on_key)
            .on_input_change(|notes: &mut Notes, _| notes.switcher.as_mut().unwrap().1 = 0);
        return notes.matches().into_iter().enumerate().fold(window.child(field), |window, (index, name)| {
            window.child(
                row()
                    .w_full()
                    .px(8.)
                    .py(4.)
                    .radius(6.)
                    .fill(if index == *selected { palette.selected } else { Color::TRANSPARENT })
                    .on_press_tx({
                        let name = name.clone();
                        move |notes: &mut Notes, tx| notes.open(&name, tx)
                    })
                    .child(text(name).font(body).color(palette.text).truncate()),
            )
        });
    }
    window.child(
        text_input(&notes.edit, body)
            .key("note")
            .label("Note")
            .w_full()
            .grow(1.)
            .color(palette.text)
            .caret(palette.accent, palette.accent.alpha(0.3))
            .placeholder("Start writing…", palette.placeholder)
            .on_edit(|notes: &mut Notes| &mut notes.edit)
            // Plain Return submits by default; in a note it breaks the line.
            .on_submit(|notes: &mut Notes, tx| notes.type_text("\n", tx))
            .on_input_key(Notes::on_key)
            .on_input_change(|notes: &mut Notes, tx| notes.save(false, tx)),
    )
}

pub fn app() -> App<Notes> {
    App::new(AppSpec::new("Notes", (480., 420.), || unreachable!(), view))
        .windowless()
        .on_close(|notes, tx| notes.close(tx))
}

/// The window for `app`, floating above other apps' windows, with the note's name in its title
/// bar; Rune hides a macOS title unless asked to show it.
pub fn window(app: App<Notes>) -> WindowSpec<Notes> {
    WindowSpec::from_app("notes", app.init(Notes::default)).configured_options(
        WindowOptions { always_on_top: true, ..Default::default() }.macos(MacWindowOptions::default().show_title(true)),
    )
}
