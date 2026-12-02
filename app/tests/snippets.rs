// The bundled snippets extension, loaded from app/extensions/snippets.
// Run with scripts/test-e2e.sh snippets.

mod support;

use std::path::Path;
use std::process::{Child, Command};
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
fn copy_to_clipboard_copies_the_body_with_the_clipboard_filled_in() {
    let saved = clipboard();
    set_clipboard("the old clip");
    let mut launcher =
        launcher_with_snippets(&[("reply.md", "---\nname: \"Quick Reply\"\n---\nYou said: {clipboard} {unknown}")]);
    launcher.type_text("quick");
    let snapshot = launcher.listed("Quick Reply");
    assert_eq!(snapshot.rows[0].actions, ["Copy to Clipboard"]);
    launcher.send("action 1");
    let expected = "You said: the old clip {unknown}";
    wait_until("the body to be copied", || clipboard() == expected);
    set_clipboard(&saved);
}

#[test]
fn text_after_the_name_fills_the_argument_and_enter_pastes_it() {
    let saved = clipboard();
    let mut launcher = launcher_with_snippets(&[("sig.txt", "Thanks {argument name=\"who\"}!{cursor}")]);
    let window = TestWindow::open(&launcher.home, "snippets-paste");
    launcher.send("toggle");
    launcher.type_text("sig");
    launcher.listed("sig who…");
    launcher.type_text("sig Alice");
    let snapshot = launcher.results("sig Alice");
    assert_eq!(snippet_rows(&snapshot), [("sig", "Thanks Alice!{cursor}")]);
    launcher.send("enter");
    wait_until("the body to be pasted", || window.text() == "Thanks Alice!");
    set_clipboard(&saved);
}

#[test]
fn every_named_argument_still_to_type_shows_in_the_title() {
    let mut launcher =
        launcher_with_snippets(&[("trip.txt", "From {argument name=\"from\"} to {argument name=\"to\"}")]);
    launcher.type_text("trip");
    launcher.listed("trip from… to…");
    launcher.type_text("trip Seoul");
    let snapshot = launcher.results("trip Seoul");
    assert_eq!(snippet_rows(&snapshot), [("trip to…", "From Seoul to ")]);
}

#[test]
fn a_repeated_argument_shares_one_value_and_a_date_takes_either_format() {
    let saved = clipboard();
    let body = "{argument}-{argument} {date format=\"yyyy\"} {date format=\"%Y\"}";
    let mut launcher = launcher_with_snippets(&[("twice.txt", body)]);
    launcher.type_text("twice a b");
    let snapshot = launcher.results("twice a b");
    assert_eq!(snippet_rows(&snapshot), [("twice", "a b-a b {date format=\"yyyy\"} {date format=\"%Y\"}")]);
    launcher.send("action 1");
    let year = String::from_utf8(Command::new("date").arg("+%Y").output().unwrap().stdout).unwrap();
    let expected = format!("a b-a b {0} {0}", year.trim());
    wait_until("the body to be copied", || clipboard() == expected);
    set_clipboard(&saved);
}

#[test]
fn a_snippet_includes_another_ones_body() {
    let saved = clipboard();
    let mut launcher =
        launcher_with_snippets(&[("Signature.txt", "Best regards"), ("Reply.txt", "Got it.\n{snippet:Signature}")]);
    launcher.type_text("reply");
    launcher.listed("Reply");
    launcher.send("action 1");
    wait_until("the body to be copied", || clipboard() == "Got it.\nBest regards");
    set_clipboard(&saved);
}

#[test]
fn the_keyword_finds_a_snippet_by_a_word_in_its_body() {
    let mut launcher = launcher_with_snippets(&[("Greeting.md", "Hello from the launcher"), ("Bye.md", "See you")]);
    launcher.type_text("snip launcher");
    let snapshot = launcher.results("snip launcher");
    assert_eq!(snippet_rows(&snapshot), [("Greeting", "Hello from the launcher")]);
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
