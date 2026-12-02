// The bundled emoji extension, loaded from app/extensions/emoji. Run with scripts/test-e2e.sh emoji.

mod support;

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
fn enter_pastes_the_emoji_into_the_app_in_front() {
    let saved = clipboard();
    let mut launcher = with_emoji();
    let window = TestWindow::open(&launcher.home, "emoji-paste");
    choose(&mut launcher, &window, "rocket", "🚀 rocket");
    assert_eq!(window.text(), "🚀");
    set_clipboard(&saved);
}

#[test]
fn copy_to_clipboard_copies_the_emoji_alone() {
    let saved = clipboard();
    let mut launcher = with_emoji();
    launcher.type_text("emoji rocket");
    let results = launcher.results("emoji rocket");
    assert_eq!(results.rows[0].actions, ["Copy to Clipboard", "Pin"]);
    launcher.send("action 1");
    wait_until("the emoji to be copied", || clipboard() == "🚀");
    set_clipboard(&saved);
}

#[test]
fn emoji_chosen_twice_are_listed_without_text() {
    let saved = clipboard();
    let mut launcher = with_emoji();
    let window = TestWindow::open(&launcher.home, "emoji-frequent");
    choose(&mut launcher, &window, "grinning face", "😀 grinning face");
    choose(&mut launcher, &window, "rocket", "🚀 rocket");
    choose(&mut launcher, &window, "rocket", "🚀 rocket");
    set_clipboard(&saved);
    launcher.send("toggle");
    launcher.type_text("emoji");
    assert_eq!(launcher.results("emoji").titles(), ["🚀 rocket", "😀 grinning face"]);
}

#[test]
fn pinned_emoji_are_listed_first() {
    let saved = clipboard();
    let mut launcher = with_emoji();
    let window = TestWindow::open(&launcher.home, "emoji-pins");
    choose(&mut launcher, &window, "rocket", "🚀 rocket");
    set_clipboard(&saved);
    launcher.send("toggle");
    launcher.type_text("emoji grinning face");
    launcher.results("emoji grinning face");
    launcher.send("action 2");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    launcher.send("toggle");
    launcher.type_text("emoji");
    let results = launcher.results("emoji");
    assert_eq!(results.titles(), ["😀 grinning face", "🚀 rocket"]);
    assert_eq!(results.rows[0].actions, ["Copy to Clipboard", "Unpin"]);
}

#[test]
fn the_configured_skin_tone_is_applied() {
    let mut launcher = Launcher::start_with_config(r#"{ "skin_tone": "medium" }"#);
    launcher.install_bundled("emoji");
    launcher.type_text("emoji waving hand");
    launcher.listed("👋🏽 waving hand");
}

#[test]
fn without_the_keyword_no_emoji_are_listed() {
    let mut launcher = with_emoji();
    launcher.type_text("rocket");
    let results = launcher.results("rocket");
    assert!(results.rows.iter().all(|row| !row.title.contains('🚀')), "{results:?}");
}

/// Shows the launcher, searches `emoji <text>`, presses Enter on the first row, `title`, and
/// waits for the emoji to be pasted into `window`.
fn choose(launcher: &mut Launcher, window: &TestWindow, text: &str, title: &str) {
    let before = window.text();
    if !launcher.snapshot().visible {
        launcher.send("toggle");
    }
    let query = format!("emoji {text}");
    launcher.type_text(&query);
    assert_eq!(launcher.results(&query).titles().first(), Some(&title));
    launcher.send("enter");
    let emoji = title.split(' ').next().unwrap();
    wait_until("the emoji to be pasted", || window.text() == before.clone() + emoji);
}
