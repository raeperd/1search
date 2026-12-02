// The bundled calculator extension, loaded from app/extensions/calculator.
// Run with scripts/test-e2e.sh calculator.

mod support;

use std::thread;
use std::time::{Duration, Instant};

use support::*;

fn launcher_with_calculator() -> Launcher {
    let mut launcher = Launcher::start();
    let after = launcher.snapshot().status_events;
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/extensions/calculator"),
        launcher.extensions().join("calculator"),
    )
    .unwrap();
    launcher.status("Loaded calculator", after);
    launcher
}

fn calculator_rows(snapshot: &Snapshot) -> Vec<(&str, &str)> {
    snapshot
        .rows
        .iter()
        .filter(|row| row.source == "calculator")
        .map(|row| (row.title.as_str(), row.subtitle.as_str()))
        .collect()
}

#[test]
fn arithmetic_shows_the_result_and_enter_copies_it() {
    let saved = clipboard();
    let mut launcher = launcher_with_calculator();
    launcher.type_text("(3 + 4)*2");
    let snapshot = launcher.listed("14");
    assert_eq!(calculator_rows(&snapshot), [("14", "(3 + 4) × 2")]);
    launcher.send("enter");
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != "14" && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, "14");
}

#[test]
fn a_percent_phrase_is_calculated() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("12% of 80");
    let snapshot = launcher.listed("9.6");
    assert_eq!(calculator_rows(&snapshot), [("9.6", "12% of 80")]);
}

#[test]
fn a_unit_conversion_is_calculated() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("5 km to mi");
    let snapshot = launcher.listed("3.106855961 mi");
    assert_eq!(calculator_rows(&snapshot), [("3.106855961 mi", "5 km to mi")]);
}

#[test]
fn a_plain_word_shows_no_calculator_row() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("calendar");
    let snapshot = launcher.listed("Calendar");
    assert!(calculator_rows(&snapshot).is_empty(), "{snapshot:?}");
}
