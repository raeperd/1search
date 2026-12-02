// The notes window: one note's Markdown in a floating editor. Every edit saves the note's
// file under `<data dir>/notes/`, and so does closing the window; there is no save command.

use std::path::PathBuf;

use rune::{
    App, AppSpec, Cx, El, Key, KeyEvent, TextEdit, TextStyle, Tx, WindowOptions, WindowSpec, col, el, text_input,
};

use crate::Palette;
use crate::config::{self, Theme};

#[derive(Default)]
pub struct Notes {
    /// The open note's name, its file name without `.md`; empty before the first note opens.
    name: String,
    edit: TextEdit,
}

impl Notes {
    /// Shows the note called `name`, saving the one shown before. A missing file is an empty note.
    pub fn open(&mut self, name: &str, tx: &mut Tx) {
        self.save();
        self.name = name.to_string();
        self.edit.replace_text(std::fs::read_to_string(path(name)).unwrap_or_default());
        self.edit.focused = true;
        tx.set_title(name);
    }

    /// Types `text` at the cursor, as the keyboard does; the `note-type` control command uses it.
    pub fn type_text(&mut self, text: &str) {
        self.edit.insert(text);
        self.save();
    }

    /// Saves the note and forgets it, so a later open never writes this text over the file
    /// after something else changed it.
    fn close(&mut self) {
        self.save();
        self.name.clear();
    }

    fn save(&self) {
        if self.name.is_empty() {
            return;
        }
        let file = path(&self.name);
        if let Err(error) =
            std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(&file, &self.edit.text))
        {
            eprintln!("1search: could not save {}: {error}", file.display());
        }
    }

    /// Escape and ⌘W close the window. The `note-key` control command feeds this too.
    pub fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if event.key == Key::Escape || event.is_command('w') {
            tx.close_window();
            return true;
        }
        false
    }
}

fn path(name: &str) -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".1search"))
        .join("notes")
        .join(format!("{name}.md"))
}

fn view(notes: &Notes, cx: &mut Cx<Notes>) -> El {
    let dark = match config::current().theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => cx.system_dark(),
    };
    let palette = Palette::new(dark);
    col()
        .w_full()
        .h_full()
        .px(20.)
        .py(12.)
        .fill(palette.background)
        // Room for the window's own title bar, which Rune draws over the content.
        .child(el().h(20.))
        .child(
            text_input(&notes.edit, TextStyle::new(14., 400.).lh(20.))
                .key("note")
                .label("Note")
                .w_full()
                .grow(1.)
                .color(palette.text)
                .caret(palette.accent, palette.accent.alpha(0.3))
                .placeholder("Start writing…", palette.placeholder)
                .on_edit(|notes: &mut Notes| &mut notes.edit)
                // Plain Return submits by default; in a note it breaks the line.
                .on_submit(|notes: &mut Notes, _| notes.type_text("\n"))
                .on_input_key(Notes::on_key)
                .on_input_change(|notes: &mut Notes, _| notes.save()),
        )
}

pub fn app() -> App<Notes> {
    App::new(AppSpec::new("Notes", (480., 420.), || unreachable!(), view))
        .windowless()
        .on_close(|notes, _| notes.close())
}

/// The window for `app`, floating above other apps' windows.
pub fn window(app: App<Notes>) -> WindowSpec<Notes> {
    WindowSpec::from_app("notes", app.init(Notes::default))
        .options(WindowOptions { always_on_top: true, ..Default::default() })
}
