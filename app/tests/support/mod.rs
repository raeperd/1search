// The harness every e2e test file shares: `mod support;` then `use support::*;`.
// The app runs with NATIVECAST_CONTROL, so it reads test commands on stdin and
// prints its state as JSON on `snapshot`. Each test starts its own app in its
// own folder. Run with scripts/test-e2e.sh: one app at a time on the machine,
// since each registers the global shortcut and uses the system clipboard.

// Each test file uses only some of these helpers.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// The app's own declaration of what `snapshot` prints.
#[path = "../../src/snapshot.rs"]
mod snapshot;
pub use snapshot::*;

impl Snapshot {
    pub fn titles(&self) -> Vec<&str> {
        self.rows.iter().map(|row| row.title.as_str()).collect()
    }

    /// The rows that `source` listed, in the list's order.
    pub fn rows_from(&self, source: &str) -> Vec<&Row> {
        self.rows.iter().filter(|row| row.source == source).collect()
    }
}

pub struct Launcher {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    pub home: PathBuf,
    /// How many of the app's opens `opened` has returned.
    opens: usize,
}

impl Launcher {
    pub fn start() -> Self {
        Self::start_with_opened(&[])
    }

    pub fn start_with_opened(opened: &[&str]) -> Self {
        Self::launch(opened, &[], None, |_| {})
    }

    /// Starts with these bundled extensions, as (file name, source).
    pub fn start_with_bundled(bundled: &[(&str, &str)]) -> Self {
        Self::launch(&[], bundled, None, |_| {})
    }

    /// Starts the way a user gets the app: every extension in the repo's `app/extensions` loaded.
    pub fn start_with_every_bundled() -> Self {
        Self::start_with_every_bundled_and_config(None)
    }

    /// Every bundled extension loaded, with this text in the config file when given.
    pub fn start_with_every_bundled_and_config(config: Option<&str>) -> Self {
        Self::launch(&[], &[], config, |command| {
            command.env("NATIVECAST_BUILTIN_DIR", Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions"));
        })
    }

    /// `configure` runs last on the app's command, so it can change the environment set here.
    pub fn start_with(opened: &[&str], configure: impl FnOnce(&mut Command)) -> Self {
        Self::launch(opened, &[], None, configure)
    }

    /// Starts with this text in the config file; without it the file does not exist.
    pub fn start_with_config(config: &str) -> Self {
        Self::launch(&[], &[], Some(config), |_| {})
    }

    /// Starts with these apps opened before and this text in the config file.
    pub fn start_with_opened_and_config(opened: &[&str], config: &str) -> Self {
        Self::launch(opened, &[], Some(config), |_| {})
    }

    fn launch(
        opened: &[&str],
        bundled: &[(&str, &str)],
        config: Option<&str>,
        configure: impl FnOnce(&mut Command),
    ) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let home = std::env::temp_dir().join(format!(
            "1search-e2e-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("extensions")).unwrap();
        // Bundled extensions stay out of a test unless it asks for them, all but the applications.
        std::fs::create_dir_all(home.join("bundled")).unwrap();
        std::os::unix::fs::symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions/apps"),
            home.join("bundled/apps"),
        )
        .unwrap();
        for (name, source) in bundled {
            std::fs::write(home.join("bundled").join(name), source).unwrap();
        }
        // Links to real system apps, so results do not depend on what this machine has installed.
        std::fs::create_dir_all(home.join("apps")).unwrap();
        for app in ["Calculator", "Calendar", "Utilities/Activity Monitor"] {
            let name = app.rsplit('/').next().unwrap();
            std::os::unix::fs::symlink(
                format!("/System/Applications/{app}.app"),
                home.join(format!("apps/{name}.app")),
            )
            .unwrap();
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as f64;
        let usage: serde_json::Map<String, serde_json::Value> = opened
            .iter()
            .map(|app| {
                (home.join("apps").join(app).display().to_string(), serde_json::json!({ "count": 1, "at": now }))
            })
            .collect();
        std::fs::write(home.join("usage.json"), serde_json::to_vec(&usage).unwrap()).unwrap();

        if let Some(config) = config {
            std::fs::write(home.join("config.json"), config).unwrap();
        }

        let mut command = Command::new(env!("CARGO_BIN_EXE_1search"));
        command
            .env("NATIVECAST_LAUNCH_AGENTS_DIR", home.join("LaunchAgents"))
            .env("NATIVECAST_CONTROL", "1")
            .env("NATIVECAST_BUILTIN_DIR", home.join("bundled"))
            .env("NATIVECAST_DATA_DIR", &home)
            .env("NATIVECAST_APP_DIRS", home.join("apps"))
            // Run in place of /usr/bin/open: it opens nothing and writes down what it was asked.
            .env("NATIVECAST_OPEN", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/open"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        configure(&mut command);
        let mut child = command.spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut launcher = Self { child, stdin, lines, home, opens: 0 };
        launcher.wait_for("the extensions to load", |s| s.status == "Ready");
        launcher
    }

    /// Replaces the config file in one step, as an editor saving it would, and returns once the app has loaded it.
    pub fn write_config(&mut self, config: &str) {
        let staged = self.home.join("config.json.new");
        std::fs::write(&staged, config).unwrap();
        std::fs::rename(staged, self.home.join("config.json")).unwrap();
        let written: serde_json::Map<String, serde_json::Value> = serde_json::from_str(config).unwrap_or_default();
        self.wait_for("the config to load", |s| s.config == written);
    }

    /// Where `onesearch.store` keeps each extension's JSON file; `onesearch.dir` is `home`.
    pub fn data(&self) -> PathBuf {
        self.home.join("data")
    }

    pub fn extensions(&self) -> PathBuf {
        self.home.join("extensions")
    }

    pub fn send(&mut self, command: &str) {
        writeln!(self.stdin, "{command}").unwrap();
    }

    pub fn snapshot(&mut self) -> Snapshot {
        self.send("snapshot");
        let line = self.lines.next().unwrap().unwrap();
        // A line that is not a snapshot is the app refusing a command sent since the last one.
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{line}\nis not a snapshot: {error}"))
    }

    pub fn wait_for(&mut self, what: &str, check: impl Fn(&Snapshot) -> bool) -> Snapshot {
        self.wait_within(Duration::from_secs(5), what, check)
    }

    fn wait_within(&mut self, limit: Duration, what: &str, check: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let deadline = Instant::now() + limit;
        loop {
            let snapshot = self.snapshot();
            if check(&snapshot) {
                return snapshot;
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}; last state: {snapshot:?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Waits for the app to open one more thing and returns the arguments it gave `open`, such as
    /// `["-R", "/a/file"]`. Nothing really opens: `tests/support/open` stands in for `/usr/bin/open`.
    pub fn opened(&mut self) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let log = std::fs::read_to_string(self.home.join("opened")).unwrap_or_default();
            if let Some(call) = log.lines().nth(self.opens) {
                self.opens += 1;
                return call.split('\t').map(String::from).collect();
            }
            assert!(Instant::now() < deadline, "the app opened nothing more; so far: {log:?}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.send(&format!("type {text}"));
    }

    pub fn listed(&mut self, title: &str) -> Snapshot {
        self.wait_for(&format!("row {title:?}"), |s| s.titles().contains(&title))
    }

    pub fn results(&mut self, query: &str) -> Snapshot {
        self.wait_for(&format!("results for {query:?}"), |s| s.query == query && !s.searching)
    }

    pub fn status(&mut self, prefix: &str, after: u64) -> Snapshot {
        self.wait_for(&format!("status {prefix:?}"), |s| s.status_events > after && s.status.starts_with(prefix))
    }

    /// Waits for a run to end, failed or not, past the `runs_finished` read before starting it: a
    /// row's `run` callback or an app row's action. A failed run's status is in the snapshot returned.
    pub fn ran(&mut self, after: u64) -> Snapshot {
        // The app gives a `run` callback 30 seconds.
        self.wait_within(Duration::from_secs(35), "a run to finish", |s| s.runs_finished > after)
    }

    /// Built outside and moved in, so the watcher sees one change and loads once.
    pub fn install(&mut self, name: &str, source: &str) {
        let staged = self.home.join(name);
        std::fs::write(&staged, source).unwrap();
        self.move_in(&staged, name);
    }

    pub fn move_in(&mut self, staged: &Path, name: &str) {
        let after = self.snapshot().status_events;
        std::fs::rename(staged, self.extensions().join(name)).unwrap();
        self.status(&format!("Loaded {name} in"), after);
    }

    /// Links `app/extensions/<name>`, a file or a folder, into the user extensions folder.
    pub fn install_bundled(&mut self, name: &str) {
        let after = self.snapshot().status_events;
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("extensions").join(name);
        std::os::unix::fs::symlink(source, self.extensions().join(name)).unwrap();
        self.status(&format!("Loaded {name} in"), after);
    }

    /// Waits for the app to quit on its own.
    pub fn wait_for_exit(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "the app did not quit");
            thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn uninstall(&mut self, name: &str) {
        let after = self.snapshot().status_events;
        let path = self.extensions().join(name);
        if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }.unwrap();
        self.status(&format!("Removed {name}"), after);
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
        _ = std::fs::remove_dir_all(&self.home);
    }
}

pub fn echo(prefix: &str) -> String {
    format!(
        r#"return {{ search = function(q) return {{ {{ title = "{prefix} " .. q, copy = "{prefix} copied " .. q }} }} end }}"#
    )
}

pub fn front_app() -> String {
    let asn = Command::new("lsappinfo").arg("front").output().unwrap().stdout;
    let asn = String::from_utf8(asn).unwrap();
    let info = Command::new("lsappinfo").args(["info", "-only", "bundlepath", asn.trim()]).output().unwrap().stdout;
    String::from_utf8(info).unwrap()
}

pub fn clipboard() -> String {
    String::from_utf8(Command::new("pbpaste").output().unwrap().stdout).unwrap()
}

pub fn set_clipboard(text: &str) {
    let mut copy = Command::new("pbcopy").stdin(Stdio::piped()).spawn().unwrap();
    copy.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    copy.wait().unwrap();
}

/// The clipboard's text as a test found it, put back on drop: also when a wait times out or an
/// assertion fails. Saved on a test's first line, it is put back after the launcher has quit.
pub struct SavedClipboard(String);

impl SavedClipboard {
    pub fn save() -> Self {
        Self(clipboard())
    }
}

impl Drop for SavedClipboard {
    fn drop(&mut self) {
        set_clipboard(&self.0);
    }
}

/// A window in front, in an app of its own: osascript running AppKit through JavaScript, with a
/// text view that Edit > Paste and Cmd+V paste into. Dropping it ends that app, so a test never
/// touches the user's windows.
pub struct TestWindow(Child);

impl TestWindow {
    /// Returns once the window's app is the frontmost one.
    pub fn open(title: &str) -> Self {
        let window =
            Self(Command::new("osascript").args(["-l", "JavaScript", "-e", WINDOW_JS, title]).spawn().unwrap());
        wait_until("the test window to be in front", || window.in_front());
        window
    }

    fn in_front(&self) -> bool {
        let asn = String::from_utf8(Command::new("lsappinfo").arg("front").output().unwrap().stdout).unwrap();
        let info = Command::new("lsappinfo").args(["info", "-only", "pid", asn.trim()]).output().unwrap().stdout;
        String::from_utf8(info).unwrap().trim().rsplit('=').next().unwrap().parse() == Ok(self.0.id())
    }

    /// The text in the window's text view.
    pub fn text(&self) -> String {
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
  item.title = 'Edit';
  item.submenu = edit;
  app.mainMenu = $.NSMenu.new;
  app.mainMenu.addItem($.NSMenuItem.new);
  app.mainMenu.itemAtIndex(0).submenu = $.NSMenu.new;
  app.mainMenu.addItem(item);
  window.makeKeyAndOrderFront(null);
  window.makeFirstResponder(text);
  app.activateIgnoringOtherApps(true);
  app.run;
}"#;

/// Waits for what a snapshot does not show: a file, the clipboard, another app's window.
pub fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}
