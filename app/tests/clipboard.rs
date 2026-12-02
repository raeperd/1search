// Clipboard history: the recorder in the app and the bundled extension in
// app/extensions/clipboard. Run with scripts/test-e2e.sh clipboard.

mod support;

use std::path::Path;
use std::process::{Child, Command};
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
fn enter_pastes_the_entry_into_the_app_in_front() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    let window = TestWindow::open(&launcher.home, "clipboard-paste");
    copy(&launcher, "1search clip first\nsecond line");
    copy(&launcher, "1search clip second");
    launcher.send("toggle");
    launcher.type_text("clip clip first");
    let results = launcher.results("clip clip first");
    assert_eq!(results.titles(), ["1search clip first"]);
    assert!(results.rows[0].subtitle.ends_with("2 lines"), "{results:?}");
    launcher.send("enter");
    let read = format!(
        r#"tell application "System Events" to get value of text area 1 of window "clipboard-paste" of (first process whose unix id is {})"#,
        window.0.id()
    );
    wait_until("the entry to be pasted", || {
        let output = Command::new("osascript").args(["-e", &read]).output().unwrap();
        String::from_utf8_lossy(&output.stdout).trim_end() == "1search clip first\nsecond line"
    });
    wait_until("the entry to be the newest", || {
        newest(&launcher).as_deref() == Some("1search clip first\nsecond line")
    });
    set_clipboard(&saved);
}

#[test]
fn copy_to_clipboard_copies_the_entry() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first");
    copy(&launcher, "1search clip second");
    launcher.type_text("clip clip first");
    let results = launcher.results("clip clip first");
    assert_eq!(results.rows[0].actions, ["Copy to Clipboard", "Delete Entry"]);
    launcher.send("action 1");
    wait_until("the entry to be the newest", || newest(&launcher).as_deref() == Some("1search clip first"));
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, "1search clip first");
}

#[test]
fn delete_entry_removes_it_from_the_history() {
    let saved = clipboard();
    let mut launcher = with_clipboard();
    copy(&launcher, "1search clip first");
    copy(&launcher, "1search clip second");
    set_clipboard(&saved);
    launcher.type_text("clip clip first");
    launcher.results("clip clip first");
    launcher.send("action 2");
    wait_until("the entry to be deleted", || {
        std::fs::read_to_string(launcher.home.join("clipboard.json")).is_ok_and(|file| !file.contains("clip first"))
    });
    launcher.type_text("clip 1search clip");
    let results = launcher.results("clip 1search clip");
    assert_eq!(results.titles(), ["1search clip second"]);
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
