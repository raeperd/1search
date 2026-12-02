// The launcher window and its settings, driven through the harness in support/.
// Run with scripts/test-e2e.sh ui.

mod support;

use support::*;

#[test]
fn without_a_config_file_the_defaults_apply() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the launcher to show", |s| s.visible);
    assert_eq!(snapshot.theme, "dark");
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+space"), "{snapshot:?}");
}

#[test]
fn the_config_file_sets_theme_and_hotkey_and_changes_apply_while_running() {
    let mut launcher = Launcher::start_with_config(r#"{ "theme": "light", "hotkey": "ctrl+alt+shift+space" }"#);
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the light theme", |s| s.visible && s.theme == "light");
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+shift+space"));

    launcher.write_config(r#"{ "theme": "dark" }"#);
    let snapshot = launcher.wait_for("the dark theme", |s| s.theme == "dark");
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+space"), "{snapshot:?}");
}
