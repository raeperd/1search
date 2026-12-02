// The bundled emoji extension, loaded from app/extensions/emoji. Run with scripts/test-e2e.sh emoji.

mod support;

use std::path::Path;
use std::process::{Child, Command};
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

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// A window in an app of its own: osascript running AppKit through JavaScript, with a
/// text view. Dropping it kills the process, so a test never touches the user's windows.
struct TestWindow(Child);

impl TestWindow {
    fn open(dir: &Path, title: &str) -> Self {
        let script = dir.join("window.js");
        std::fs::write(&script, WINDOW_JS).unwrap();
        let child = Command::new("osascript").args(["-l", "JavaScript"]).arg(&script).arg(title).spawn().unwrap();
        let window = Self(child);
        wait_until("the test window to be in front", || front_pid() == window.0.id());
        window
    }

    /// The text in the window's text view.
    fn text(&self) -> String {
        let read = format!(
            r#"tell application "System Events" to get value of text area 1 of window 1 of (first process whose unix id is {})"#,
            self.0.id()
        );
        let output = Command::new("osascript").args(["-e", &read]).output().unwrap();
        String::from_utf8_lossy(&output.stdout).trim_end_matches('\n').to_string()
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

fn front_pid() -> u32 {
    let asn = String::from_utf8(Command::new("lsappinfo").arg("front").output().unwrap().stdout).unwrap();
    let info = Command::new("lsappinfo").args(["info", "-only", "pid", asn.trim()]).output().unwrap().stdout;
    String::from_utf8(info).unwrap().trim().rsplit('=').next().unwrap().parse().unwrap_or(0)
}

const WINDOW_JS: &str = r#"ObjC.import('Cocoa');
function run(argv) {
  const app = $.NSApplication.sharedApplication;
  app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
  const window = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
    $.NSMakeRect(200, 200, 400, 300), 15, $.NSBackingStoreBuffered, false);
  window.title = argv[0];
  const text = $.NSTextView.alloc.initWithFrame($.NSMakeRect(0, 0, 400, 300));
  window.contentView = text;
  // Cmd+V reaches the text view through a Paste menu item.
  const edit = $.NSMenu.alloc.initWithTitle('Edit');
  edit.addItemWithTitleActionKeyEquivalent('Paste', 'paste:', 'v');
  const item = $.NSMenuItem.new;
  item.submenu = edit;
  app.mainMenu = $.NSMenu.new;
  app.mainMenu.addItem(item);
  window.makeKeyAndOrderFront(null);
  window.makeFirstResponder(text);
  app.activateIgnoringOtherApps(true);
  app.run;
}"#;
