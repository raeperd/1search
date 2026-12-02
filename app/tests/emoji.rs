// The bundled emoji extension, loaded from app/extensions/emoji. Run with scripts/test-e2e.sh emoji.

mod support;

use std::thread;
use std::time::{Duration, Instant};

use support::*;

fn with_emoji() -> Launcher {
    let mut launcher = Launcher::start();
    launcher.install_bundled("emoji");
    launcher
}

#[test]
fn the_keyword_lists_matching_emoji() {
    let mut launcher = with_emoji();
    launcher.type_text("emoji grin");
    launcher.listed("😀 grinning face");
}

#[test]
fn enter_copies_the_emoji_alone() {
    let saved = clipboard();
    let mut launcher = with_emoji();
    launcher.type_text("emoji rocket");
    let results = launcher.results("emoji rocket");
    assert_eq!(results.titles().first(), Some(&"🚀 rocket"));
    launcher.send("enter");
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != "🚀" && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, "🚀");
}

#[test]
fn without_the_keyword_no_emoji_are_listed() {
    let mut launcher = with_emoji();
    launcher.type_text("rocket");
    let results = launcher.results("rocket");
    assert!(results.rows.iter().all(|row| row.source != "emoji" && !row.title.contains('🚀')), "{results:?}");
}
