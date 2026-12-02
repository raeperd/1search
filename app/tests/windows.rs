// The bundled window management extension. Run with scripts/test-e2e.sh windows.
// Opens a window in a process of its own, moves only that window, and reads frames back through System Events.

mod support;

use std::path::Path;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use support::*;

type Frame = (i64, i64, i64, i64);

#[test]
fn commands_are_ranked_by_how_well_their_name_matches() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("windows");
    let mut listed = |query: &str| -> Vec<String> {
        launcher.type_text(query);
        let rows = launcher.results(query).rows;
        rows.into_iter()
            .filter(|row| row.source == "windows" && row.subtitle == "Window")
            .map(|row| row.title)
            .collect()
    };
    assert_eq!(listed("half"), ["Left Half", "Right Half", "Top Half", "Bottom Half", "Center Half"]);
    assert_eq!(listed("full screen"), ["Maximize", "Toggle Fullscreen"]);
    assert_eq!(listed("two thirds"), ["First Two Thirds", "Last Two Thirds", "Center Two Thirds"]);
    // Name start, then a word of the name, then a search word; at most 6.
    assert_eq!(
        listed("right"),
        [
            "Right Half",
            "Top Right Quarter",
            "Bottom Right Quarter",
            "Move Right",
            "Move to Right Edge",
            "Last Three Fourths"
        ]
    );
}

#[test]
fn one_character_lists_no_command_in_any_script() {
    let mut launcher = Launcher::start_with_config(
        r#"{ "window_sizes": [{ "name": "왼쪽 창", "width": "50%", "height": "300", "position": "top-left" }] }"#,
    );
    launcher.install_bundled("windows");
    let mut listed = |query: &str| -> Vec<String> {
        launcher.type_text(query);
        let rows = launcher.results(query).rows;
        rows.into_iter().filter(|row| row.source == "windows").map(|row| row.title).collect()
    };
    assert_eq!(listed("왼쪽"), ["왼쪽 창"]);
    // One Hangul syllable is three bytes, and still one character.
    assert_eq!(listed("왼"), [""; 0]);
}

#[test]
fn left_half_restore_and_right_edge_move_the_frontmost_window() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("windows");
    let title = format!("1search-windows-{}", std::process::id());
    let window = TestWindow::open(&launcher.home, &title);
    let pid = window.0.id();
    let original = (120, 140, 500, 400);
    wait_until("the starting frame", || {
        osascript(&format!(
            r#"tell application "System Events" to tell (first process whose unix id is {pid}) to tell window 1
                 set position to {{120, 140}}
                 set size to {{500, 400}}
               end tell"#
        ));
        frame(pid) == Some(original)
    });

    let (x, y, w, h) = usable_area((120, 140));
    run(&mut launcher, "left half", "Left Half");
    wait_until("the left half", || frame(pid) == Some((x, y, (w as f64 / 2.0).round() as i64, h)));
    run(&mut launcher, "restore window", "Restore Window");
    wait_until("the original frame", || frame(pid) == Some(original));
    run(&mut launcher, "move to right edge", "Move to Right Edge");
    wait_until("the right edge", || frame(pid) == Some((x + w - 500, 140, 500, 400)));
}

#[test]
fn the_gap_cycling_and_custom_sizes_come_from_the_config() {
    let mut launcher = Launcher::start_with_config(
        r#"{ "window_gap": 10, "window_cycling": "sizes",
             "window_sizes": [{ "name": "Reading", "width": "50%", "height": "300", "position": "top-right" }] }"#,
    );
    launcher.install_bundled("windows");
    let window = TestWindow::open(&launcher.home, &format!("1search-windows-config-{}", std::process::id()));
    let pid = window.0.id();
    let (x, y, w, h) = usable_area(frame(pid).map(|(x, y, ..)| (x, y)).unwrap());

    // The full gap at the screen's border, half of it on the inner edge.
    run(&mut launcher, "left half", "Left Half");
    let half = (w as f64 / 2.0).round() as i64;
    wait_until("the left half with gaps", || frame(pid) == Some((x + 10, y + 10, half - 15, h - 20)));
    run(&mut launcher, "left half", "Left Half");
    let third = (w as f64 / 3.0).round() as i64;
    wait_until("the left third", || frame(pid) == Some((x + 10, y + 10, third - 15, h - 20)));
    run(&mut launcher, "left half", "Left Half");
    let two_thirds = (w as f64 * 2.0 / 3.0).round() as i64;
    wait_until("the left two thirds", || frame(pid) == Some((x + 10, y + 10, two_thirds - 15, h - 20)));
    // Another command in between starts the cycle over.
    run(&mut launcher, "right half", "Right Half");
    wait_until("the right half", || frame(pid) == Some((x + half + 5, y + 10, w - half - 15, h - 20)));
    run(&mut launcher, "reading", "Reading");
    wait_until("the custom size", || frame(pid) == Some((x + w - w / 2, y, w / 2, 300)));
}

/// A resizable window in an app of its own: osascript running AppKit. Dropping it kills the
/// process, so the test never touches another app's windows.
struct TestWindow(Child);

impl TestWindow {
    fn open(dir: &Path, title: &str) -> Self {
        let script = dir.join("window.js");
        std::fs::write(&script, WINDOW_JS).unwrap();
        let window =
            Self(Command::new("osascript").args(["-l", "JavaScript"]).arg(&script).arg(title).spawn().unwrap());
        wait_until("the test window", || front_app().contains("osascript") && frame(window.0.id()).is_some());
        float_in_aerospace(title);
        window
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
  window.makeKeyAndOrderFront(null);
  app.activateIgnoringOtherApps(true);
  app.run;
}"#;

/// A tiling window manager such as AeroSpace puts a moved window back; floating the window frees it.
fn float_in_aerospace(title: &str) {
    let Ok(out) =
        Command::new("aerospace").args(["list-windows", "--all", "--format", "%{window-id}|%{window-title}"]).output()
    else {
        return;
    };
    let out = String::from_utf8(out.stdout).unwrap();
    if let Some((id, _)) = out.lines().filter_map(|line| line.split_once('|')).find(|(_, t)| *t == title) {
        Command::new("aerospace").args(["layout", "floating", "--window-id", id]).status().unwrap();
    }
}

/// Types `query` and presses Enter on the first row, which must be `title`.
fn run(launcher: &mut Launcher, query: &str, title: &str) {
    launcher.type_text(query);
    assert_eq!(launcher.results(query).titles().first(), Some(&title));
    launcher.send("enter");
}

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// The position and size of the test window in process `pid`, or None while it has not opened.
fn frame(pid: u32) -> Option<Frame> {
    let out = osascript(&format!(
        r#"tell application "System Events" to tell (first process whose unix id is {pid}) to tell window 1
             set {{x, y}} to position
             set {{w, h}} to size
             return (x as text) & " " & y & " " & w & " " & h
           end tell"#
    ));
    let v: Vec<i64> = out.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    (v.len() == 4).then(|| (v[0], v[1], v[2], v[3]))
}

/// The visible frame of the display containing `point`, flipped to a top-left origin, as AppKit reports it.
fn usable_area(point: (i64, i64)) -> Frame {
    let out = osascript_js(
        r#"ObjC.import('AppKit');
           const screens = $.NSScreen.screens.js, top = screens[0].frame.size.height;
           screens.map(s => [s.frame, s.visibleFrame].map(r =>
             [r.origin.x, top - r.origin.y - r.size.height, r.size.width, r.size.height].join(' ')).join(' ')).join('\n')"#,
    );
    out.lines()
        .map(|line| line.split_whitespace().map(|n| n.parse::<f64>().unwrap().round() as i64).collect::<Vec<_>>())
        .find(|v| (v[0]..v[0] + v[2]).contains(&point.0) && (v[1]..v[1] + v[3]).contains(&point.1))
        .map(|v| (v[4], v[5], v[6], v[7]))
        .unwrap()
}

fn osascript(script: &str) -> String {
    String::from_utf8(Command::new("osascript").args(["-e", script]).output().unwrap().stdout).unwrap()
}

fn osascript_js(script: &str) -> String {
    String::from_utf8(Command::new("osascript").args(["-l", "JavaScript", "-e", script]).output().unwrap().stdout)
        .unwrap()
}
