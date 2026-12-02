// The harness every e2e test file shares: `mod support;` then `use support::*;`.
// The app runs with NATIVECAST_CONTROL, so it reads test commands on stdin and
// prints its state as JSON on `snapshot`. Each test starts its own app in its
// own folder. Run with scripts/test-e2e.sh: one app at a time on the machine,
// since each registers the global shortcut and a menu bar item and uses the
// system clipboard.

// Each test file uses only some of these helpers.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Lines, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub status: String,
    pub status_events: u64,
    pub query: String,
    pub composing: bool,
    pub searching: bool,
    pub visible: bool,
    pub active: Option<bool>,
    pub rows: Vec<Row>,
    /// The palette the last frame drew: "dark" or "light".
    pub theme: String,
    pub hotkey: Option<String>,
    pub selected: usize,
    /// The selected entry of the open ⌘K action menu.
    pub menu: Option<usize>,
    /// Whether the status bar shows the ⌘K Actions hint.
    pub actions_hint: bool,
    /// The registered search hotkeys' accelerators.
    pub hotkeys: Vec<String>,
    /// The window and text scale from the config's `size`, as of the last show.
    pub scale: f32,
    /// Whether the menu bar item exists.
    pub menu_bar: bool,
    /// Whether the settings window is open.
    pub settings_open: bool,
    /// Whether the settings window leads with the first run's Welcome section.
    pub welcome: bool,
    /// The loaded extensions, by name.
    pub extensions: Vec<Extension>,
    /// Whether the list shows; false while a compact launcher is just its search field.
    pub expanded: bool,
    /// The launcher's top-left in global points, as it last opened.
    pub position: Option<[f32; 2]>,
    /// Where each heading (`heading-<section>`) and row (`row-<index>`) was last laid out: x, y, width, height.
    pub layout: std::collections::HashMap<String, [f32; 4]>,
    /// The config file as the app last loaded it; empty when it is missing or does not parse.
    pub config: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize, Debug, PartialEq)]
pub struct Extension {
    pub name: String,
    /// Ships with the app, rather than a user extension.
    pub bundled: bool,
}

#[derive(Deserialize, Debug)]
pub struct Row {
    pub source: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<String>,
    /// What the list is sorted by, highest first.
    pub score: f64,
    /// The heading the row is listed under, on an empty or keyword search.
    pub section: Option<String>,
    /// The titles of the row's extra actions.
    #[serde(default)]
    pub actions: Vec<String>,
}

impl Snapshot {
    pub fn titles(&self) -> Vec<&str> {
        self.rows.iter().map(|row| row.title.as_str()).collect()
    }
}

pub struct Launcher {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    pub home: PathBuf,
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
        // Bundled extensions stay out of a test unless it asks for them.
        std::fs::create_dir_all(home.join("bundled")).unwrap();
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
            .env("NATIVECAST_CONFIG_FILE", home.join("config.json"))
            .env("NATIVECAST_LAUNCH_AGENTS_DIR", home.join("LaunchAgents"))
            .env("NATIVECAST_CONTROL", "1")
            .env("NATIVECAST_EXTENSIONS_DIR", home.join("extensions"))
            .env("NATIVECAST_BUILTIN_DIR", home.join("bundled"))
            .env("NATIVECAST_DATA_DIR", &home)
            .env("NATIVECAST_APP_DIRS", home.join("apps"))
            .env("NATIVECAST_USAGE_FILE", home.join("usage.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        configure(&mut command);
        let mut child = command.spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut launcher = Self { child, stdin, lines, home };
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
        serde_json::from_str(&self.lines.next().unwrap().unwrap()).unwrap()
    }

    pub fn wait_for(&mut self, what: &str, check: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let snapshot = self.snapshot();
            if check(&snapshot) {
                return snapshot;
            }
            assert!(Instant::now() < deadline, "timed out waiting for {what}; last state: {snapshot:?}");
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
