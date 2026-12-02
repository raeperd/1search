// The launcher as a user gets it: every extension in app/extensions loaded at once.
mod support;
use support::*;

use std::time::{Duration, Instant};

#[test]
fn every_bundled_extension_loads_without_an_error() {
    let mut launcher = Launcher::start_with_every_bundled();
    // The status line keeps only the last message, so each extension is loaded once more, as a
    // user extension of the same name, where a load error would show.
    for name in bundled_names() {
        launcher.install_bundled(&name);
    }
}

#[test]
fn an_app_name_lists_the_app_above_every_extension_row() {
    let mut launcher = Launcher::start_with_every_bundled();
    for app in ["Calculator", "Calendar", "Activity Monitor"] {
        launcher.type_text(app);
        let snapshot = launcher.results(app);
        assert_eq!((snapshot.rows[0].source.as_str(), snapshot.rows[0].title.as_str()), ("apps", app), "{snapshot:?}");
    }
}

#[test]
fn direct_answers_come_first() {
    let mut launcher = Launcher::start_with_every_bundled();
    for (query, first) in [("2+2", "4"), ("github.com", "Open in Browser")] {
        launcher.type_text(query);
        let snapshot = launcher.results(query);
        assert_eq!(snapshot.titles().first(), Some(&first), "{query}: {snapshot:?}");
    }
}

#[test]
fn settings_and_system_rows_are_listed() {
    let mut launcher = Launcher::start_with_every_bundled();
    for (query, source, title) in [("blue", "settings", "Bluetooth"), ("lock", "system", "Lock Screen")] {
        launcher.type_text(query);
        let snapshot = launcher.results(query);
        assert!(snapshot.rows.iter().any(|row| row.source == source && row.title == title), "{query}: {snapshot:?}");
    }
}

#[test]
fn a_keyword_lists_only_its_extension_rows() {
    let mut launcher = Launcher::start_with_every_bundled();
    let saved = clipboard();
    set_clipboard("all.rs clipboard entry");
    // The recorder saves a copy to clipboard.json within a moment.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !std::fs::read_to_string(launcher.home.join("clipboard.json"))
        .unwrap_or_default()
        .contains("all.rs clipboard entry")
    {
        assert!(Instant::now() < deadline, "the copy was not recorded");
        std::thread::sleep(Duration::from_millis(50));
    }
    for (query, source) in [("emoji rocket", "emoji"), ("clip", "clipboard"), ("define apple", "dictionary")] {
        launcher.type_text(query);
        let snapshot = launcher.results(query);
        assert!(!snapshot.rows.is_empty(), "{query}: no rows");
        assert!(snapshot.rows.iter().all(|row| row.source == source), "{query}: {snapshot:?}");
    }
    set_clipboard(&saved);
}

#[test]
fn an_ordinary_search_finishes_within_a_second() {
    let mut launcher = Launcher::start_with_every_bundled();
    for query in ["cal", "not", "saf"] {
        let started = Instant::now();
        launcher.type_text(query);
        launcher.results(query);
        assert!(started.elapsed() < Duration::from_secs(1), "{query} took {:?}", started.elapsed());
    }
}

fn bundled_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/extensions"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}
