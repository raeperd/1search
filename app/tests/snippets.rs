// The bundled snippets extension, loaded from app/extensions/snippets.
// Run with scripts/test-e2e.sh snippets.

mod support;

use std::thread;
use std::time::{Duration, Instant};

use support::*;

fn launcher_with_snippets(snippets: &[(&str, &str)]) -> Launcher {
    let mut launcher = Launcher::start();
    let dir = launcher.home.join("snippets");
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in snippets {
        std::fs::write(dir.join(file), text).unwrap();
    }
    launcher.install_bundled("snippets");
    launcher
}

fn snippet_rows(snapshot: &Snapshot) -> Vec<(&str, &str)> {
    snapshot
        .rows
        .iter()
        .filter(|row| row.source == "snippets")
        .map(|row| (row.title.as_str(), row.subtitle.as_str()))
        .collect()
}

#[test]
fn a_name_match_is_listed_with_the_first_line() {
    let mut launcher =
        launcher_with_snippets(&[("Email Signature.md", "Best regards,\nRae"), ("Address.txt", "1 Main Street")]);
    launcher.type_text("sig");
    let snapshot = launcher.listed("Email Signature");
    assert_eq!(snippet_rows(&snapshot), [("Email Signature", "Best regards,")]);
}

#[test]
fn enter_copies_the_body_with_the_clipboard_filled_in() {
    let saved = clipboard();
    set_clipboard("the old clip");
    let mut launcher =
        launcher_with_snippets(&[("reply.md", "---\nname: \"Quick Reply\"\n---\nYou said: {clipboard} {unknown}")]);
    launcher.type_text("quick");
    launcher.listed("Quick Reply");
    launcher.send("enter");
    let expected = "You said: the old clip {unknown}";
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != expected && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, expected);
}

#[test]
fn the_keyword_finds_a_snippet_by_a_word_in_its_body() {
    let mut launcher = launcher_with_snippets(&[("Greeting.md", "Hello from the launcher"), ("Bye.md", "See you")]);
    launcher.type_text("snip launcher");
    let snapshot = launcher.results("snip launcher");
    assert_eq!(snippet_rows(&snapshot), [("Greeting", "Hello from the launcher")]);
}
