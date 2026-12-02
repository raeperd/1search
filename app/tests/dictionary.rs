// The bundled dictionary extension, loaded from app/extensions/dictionary.
// Run with scripts/test-e2e.sh dictionary.

mod support;

use std::thread;
use std::time::{Duration, Instant};

use support::*;

fn with_dictionary() -> Launcher {
    let mut launcher = Launcher::start();
    launcher.install_bundled("dictionary");
    launcher
}

#[test]
fn define_lists_the_definition_and_enter_copies_it() {
    let saved = clipboard();
    let mut launcher = with_dictionary();
    launcher.type_text("define apple");
    let snapshot = launcher.listed("apple");
    let rows: Vec<_> = snapshot.rows.iter().filter(|row| row.source == "dictionary").collect();
    assert_eq!(rows[0].title, "apple", "{snapshot:?}");
    assert!(!rows[0].subtitle.is_empty(), "{snapshot:?}");
    assert_eq!(rows[1].title, "Open in Dictionary", "{snapshot:?}");
    launcher.send("enter");
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() == saved && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied.split_whitespace().collect::<Vec<_>>().join(" "), rows[0].subtitle);
}

#[test]
fn an_unknown_word_has_no_definition() {
    let mut launcher = with_dictionary();
    launcher.type_text("define qzxvbnmwk");
    launcher.listed("No definition for \"qzxvbnmwk\"");
}
