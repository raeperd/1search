// The bundled notes extension, against real Markdown files in the test's notes folder.
// Run with scripts/test-e2e.sh notes.

mod support;

use std::thread;
use std::time::{Duration, Instant, SystemTime};

use support::*;

#[test]
fn the_keyword_lists_every_note_newest_first() {
    let mut launcher = with_notes();
    launcher.type_text("note");
    let rows = notes(launcher.results("note"));
    assert_eq!(
        rows,
        [
            ("groceries".to_string(), "# Groceries".to_string()),
            ("ideas".to_string(), "A launcher for notes".to_string())
        ]
    );
}

#[test]
fn a_word_in_the_body_finds_the_note() {
    let mut launcher = with_notes();
    launcher.type_text("note launcher");
    let rows = notes(launcher.results("note launcher"));
    assert_eq!(
        rows,
        [
            ("ideas".to_string(), "A launcher for notes".to_string()),
            ("Create note \"launcher\"".to_string(), "Note".to_string())
        ]
    );
}

#[test]
fn a_plus_appends_the_line_to_today_s_note() {
    let mut launcher = with_notes();
    launcher.type_text("note + buy milk");
    assert_eq!(launcher.results("note + buy milk").titles(), ["Add to today's note"]);
    launcher.send("enter");
    let today = std::process::Command::new("date").arg("+%Y-%m-%d").output().unwrap().stdout;
    let file = launcher.home.join("notes").join(format!("{}.md", String::from_utf8(today).unwrap().trim()));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !file.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(std::fs::read_to_string(file).unwrap(), "- buy milk\n");
}

#[test]
fn enter_on_a_note_opens_it_in_the_notes_window() {
    let mut launcher = with_notes();
    launcher.type_text("note ideas");
    assert_eq!(launcher.results("note ideas").titles(), ["ideas"]);
    launcher.send("enter");
    assert_eq!(window(&mut launcher, "ideas").switcher, None);
}

#[test]
fn typing_in_the_notes_window_saves_the_note() {
    let mut launcher = with_notes();
    // What Enter on a note does through `onesearch.notes.open`, in the control commands' order.
    launcher.send("open onesearch://note/ideas");
    launcher.send("note-type typed in the window");
    let file = launcher.home.join("notes/ideas.md");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !std::fs::read_to_string(&file).unwrap().contains("typed in the window") && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("A launcher for notes") && text.contains("typed in the window"), "{text:?}");
    launcher.send("note-key escape");
}

#[test]
fn a_new_note_is_named_by_its_first_line() {
    let mut launcher = with_notes();
    launcher.send("open onesearch://note/ideas");
    launcher.send("note-key cmd+n");
    launcher.send("note-type Shopping list");
    launcher.send("note-key escape");
    assert_eq!(saved(&launcher, "Shopping list", "Shopping list"), "Shopping list");
}

#[test]
fn the_switcher_opens_a_note_by_part_of_its_name() {
    let mut launcher = with_notes();
    launcher.send("open onesearch://note/ideas");
    launcher.send("note-key cmd+p");
    launcher.send("note-type cer");
    launcher.send("note-key enter");
    launcher.send("note-type switched ");
    assert!(saved(&launcher, "groceries", "switched ").contains("switched "));
}

#[test]
fn the_switcher_lists_the_notes_the_keyword_lists() {
    let mut launcher = with_notes();
    launcher.send("open onesearch://note/ideas");
    launcher.send("note-key cmd+p");
    let shows = |s: &Snapshot| s.notes_window.as_ref().is_some_and(|window| window.switcher.is_some());
    let window = launcher.wait_for("the switcher", shows).notes_window.unwrap();
    assert_eq!(window.switcher.unwrap(), ["groceries", "ideas"]);
}

#[test]
fn a_slash_in_a_new_note_s_name_becomes_a_dash() {
    let mut launcher = with_notes();
    launcher.type_text("note a/b");
    assert_eq!(launcher.results("note a/b").titles(), ["Create note \"a/b\""]);
    launcher.send("enter");
    window(&mut launcher, "a-b");
    assert_eq!(std::fs::read_to_string(launcher.home.join("notes/a-b.md")).unwrap(), "# a/b\n");
    assert!(!launcher.home.join("notes/a").exists());
}

#[test]
fn the_window_s_commands_are_listed_without_the_keyword() {
    let mut launcher = with_notes();
    launcher.type_text("notes");
    let rows = notes(launcher.results("notes"));
    assert!(rows.contains(&("Show Notes".to_string(), "Notes".to_string())), "{rows:?}");
}

/// The notes window once it shows the note called `name`.
fn window(launcher: &mut Launcher, name: &str) -> NotesWindow {
    let shows = |s: &Snapshot| s.notes_window.as_ref().is_some_and(|window| window.note == name);
    launcher.wait_for(&format!("the notes window on {name:?}"), shows).notes_window.unwrap()
}

/// The text of the note called `name` once it contains `expected`, waiting up to 5 seconds.
fn saved(launcher: &Launcher, name: &str, expected: &str) -> String {
    let file = launcher.home.join("notes").join(format!("{name}.md"));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if text.contains(expected) || Instant::now() > deadline {
            return text;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// A launcher with the notes extension and two notes, `groceries` changed after `ideas`, next to a
/// hidden file that is not a note.
fn with_notes() -> Launcher {
    let mut launcher = Launcher::start();
    let notes = launcher.home.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("ideas.md"), "\nA launcher for notes\nmore\n").unwrap();
    std::fs::write(notes.join("groceries.md"), "# Groceries\n- eggs\n").unwrap();
    std::fs::write(notes.join(".draft.md"), "# Draft\n").unwrap();
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options().write(true).open(notes.join("ideas.md")).unwrap().set_modified(hour_ago).unwrap();
    launcher.install_bundled("notes");
    launcher
}

/// The (title, subtitle) rows the notes extension listed.
fn notes(snapshot: Snapshot) -> Vec<(String, String)> {
    snapshot.rows.into_iter().filter(|row| row.source == "notes").map(|row| (row.title, row.subtitle)).collect()
}
