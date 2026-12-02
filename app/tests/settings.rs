// The bundled settings extension lists System Settings panes. Run with
// scripts/test-e2e.sh settings.

mod support;

use support::*;

fn with_settings() -> Launcher {
    let mut launcher = Launcher::start();
    launcher.install_bundled("settings");
    launcher
}

fn panes(snapshot: &Snapshot) -> Vec<&str> {
    snapshot.rows.iter().filter(|row| row.source == "settings").map(|row| row.title.as_str()).collect()
}

#[test]
fn part_of_a_pane_name_lists_the_pane() {
    let mut launcher = with_settings();
    launcher.type_text("blue");
    assert_eq!(panes(&launcher.results("blue")), ["Bluetooth"]);
}

#[test]
fn an_extra_word_lists_the_pane() {
    let mut launcher = with_settings();
    launcher.type_text("monitor");
    assert_eq!(panes(&launcher.results("monitor")), ["Displays"]);
}

#[test]
fn a_later_word_of_an_extra_phrase_lists_the_pane() {
    let mut launcher = with_settings();
    launcher.type_text("disturb");
    assert_eq!(panes(&launcher.results("disturb")), ["Focus"]);
}

#[test]
fn one_character_lists_no_pane() {
    let mut launcher = with_settings();
    launcher.type_text("b");
    let results = launcher.results("b");
    assert!(panes(&results).is_empty(), "{results:?}");
}
