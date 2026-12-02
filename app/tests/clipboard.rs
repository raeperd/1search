// Clipboard history: the recorder in the app and the bundled extension in
// app/extensions/clipboard. Run with scripts/test-e2e.sh clipboard.

mod support;

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use support::*;

#[test]
fn clip_lists_copies_newest_first() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first");
    copy(&launcher, "1search clip second");
    launcher.type_text("clip 1search clip");
    let results = launcher.results("clip 1search clip");
    set_clipboard(&saved);
    assert_eq!(results.titles(), ["1search clip second", "1search clip first"]);
    assert!(results.rows[0].subtitle.starts_with("just now · 1 line"), "{results:?}");
}

#[test]
fn copying_an_entry_again_moves_it_to_the_top() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first");
    copy(&launcher, "1search clip second");
    copy(&launcher, "1search clip first");
    launcher.type_text("clip 1search clip");
    let results = launcher.results("clip 1search clip");
    set_clipboard(&saved);
    assert_eq!(results.titles(), ["1search clip first", "1search clip second"]);
}

#[test]
fn enter_copies_the_entry() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first\nsecond line");
    copy(&launcher, "1search clip second");
    launcher.type_text("clip clip first");
    let results = launcher.results("clip clip first");
    assert_eq!(results.titles(), ["1search clip first"]);
    assert!(results.rows[0].subtitle.ends_with("2 lines"), "{results:?}");
    launcher.send("enter");
    wait_until("the entry to be the newest", || {
        newest(&launcher).as_deref() == Some("1search clip first\nsecond line")
    });
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, "1search clip first\nsecond line");
}

#[test]
fn a_concealed_copy_is_not_recorded() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    let script = r#"ObjC.import("AppKit");
        const board = $.NSPasteboard.generalPasteboard;
        board.clearContents;
        board.setStringForType("1search clip secret", $.NSPasteboardTypeString);
        board.setStringForType("", "org.nspasteboard.ConcealedType");"#;
    assert!(Command::new("osascript").args(["-l", "JavaScript", "-e", script]).output().unwrap().status.success());
    thread::sleep(Duration::from_secs(1));
    copy(&launcher, "1search clip after");
    launcher.type_text("clip 1search clip");
    let results = launcher.results("clip 1search clip");
    set_clipboard(&saved);
    assert_eq!(results.titles(), ["1search clip after"]);
}

#[test]
fn without_the_keyword_no_entries_are_listed() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first");
    launcher.type_text("1search clip");
    let results = launcher.results("1search clip");
    set_clipboard(&saved);
    assert!(results.rows.iter().all(|row| row.source != "clipboard"), "{results:?}");
}

fn with_clipboard() -> Launcher {
    let mut launcher = Launcher::start();
    launcher.install_bundled("clipboard");
    launcher
}

/// Copies `text` and waits for the recorder to save it.
fn copy(launcher: &Launcher, text: &str) {
    set_clipboard(text);
    wait_until(&format!("{text:?} to be recorded"), || newest(launcher).as_deref() == Some(text));
}

fn newest(launcher: &Launcher) -> Option<String> {
    let bytes = std::fs::read(launcher.home.join("clipboard.json")).ok()?;
    let entries: Vec<serde_json::Value> = serde_json::from_slice(&bytes).ok()?;
    Some(entries.first()?["text"].as_str()?.to_string())
}

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}
