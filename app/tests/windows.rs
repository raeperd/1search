// The bundled window management extension. Run with scripts/test-e2e.sh windows.
// Opens its own TextEdit document, moves only that window, and reads frames back through System Events.

mod support;

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use support::*;

type Frame = (i64, i64, i64, i64);

#[test]
fn commands_are_listed_by_name_and_word_prefix() {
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
fn left_half_restore_and_right_edge_move_the_frontmost_window() {
    let file = std::env::temp_dir().join(format!("1search-windows-{}.txt", std::process::id()));
    std::fs::write(&file, "window test").unwrap();
    let mut launcher = Launcher::start();
    launcher.install_bundled("windows");
    Command::new("open").args(["-a", "TextEdit"]).arg(&file).status().unwrap();
    let title = file.file_name().unwrap().to_str().unwrap().to_string();
    let _opened = Opened { file: file.clone(), title: title.clone() };
    wait_until("the TextEdit window", || front_app().contains("TextEdit.app") && frame(&title).is_some());
    float_in_aerospace(&title);
    let original = (120, 140, 500, 400);
    osascript(&format!(
        r#"tell application "System Events" to tell process "TextEdit" to tell window "{title}"
             set position to {{120, 140}}
             set size to {{500, 400}}
           end tell"#
    ));
    wait_until("the starting frame", || frame(&title) == Some(original));

    let (x, y, w, h) = usable_area((120, 140));
    run(&mut launcher, "left half", "Left Half");
    wait_until("the left half", || frame(&title) == Some((x, y, (w as f64 / 2.0).round() as i64, h)));
    run(&mut launcher, "restore window", "Restore Window");
    wait_until("the original frame", || frame(&title) == Some(original));
    run(&mut launcher, "move to right edge", "Move to Right Edge");
    wait_until("the right edge", || frame(&title) == Some((x + w - 500, 140, 500, 400)));
}

/// Closes the test's TextEdit window and deletes its file, also when an assertion fails.
struct Opened {
    file: std::path::PathBuf,
    title: String,
}

impl Drop for Opened {
    fn drop(&mut self) {
        // Through System Events: scripting TextEdit itself can wait on an Automation prompt.
        osascript(&format!(
            r#"tell application "System Events" to tell process "TextEdit" to click (first button of window "{}" whose subrole is "AXCloseButton")"#,
            self.title
        ));
        _ = std::fs::remove_file(&self.file);
    }
}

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

/// The TextEdit window's position and size, or None while it has not opened.
fn frame(title: &str) -> Option<Frame> {
    let out = osascript(&format!(
        r#"tell application "System Events" to tell process "TextEdit" to tell window "{title}"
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
