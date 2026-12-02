// The launcher window and its settings, driven through the harness in support/.
// Run with scripts/test-e2e.sh ui.

mod support;

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use support::*;

#[test]
fn without_a_config_file_the_defaults_apply() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    // The hotkey registers once the app's loop runs, a moment after start.
    let snapshot = launcher.wait_for("the launcher to show with a hotkey", |s| s.visible && s.hotkey.is_some());
    assert_eq!(snapshot.theme, "dark");
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+space"));
}

#[test]
fn the_config_file_sets_theme_and_hotkey_and_changes_apply_while_running() {
    let mut launcher = Launcher::start_with_config(r#"{ "theme": "light", "hotkey": "ctrl+alt+shift+space" }"#);
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the light theme", |s| s.visible && s.theme == "light" && s.hotkey.is_some());
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+shift+space"));

    launcher.write_config(r#"{ "theme": "dark" }"#);
    let snapshot = launcher.wait_for("the dark theme", |s| s.theme == "dark");
    assert_eq!(snapshot.hotkey.as_deref(), Some("ctrl+alt+space"), "{snapshot:?}");
}

#[test]
fn ctrl_n_and_ctrl_p_move_the_selection() {
    let mut launcher = Launcher::start();
    let rows = ["a", "b", "c"].map(|name| format!(r#"{{ title = "{name} " .. q, copy = "{name}" }}"#)).join(", ");
    launcher.install("rows.lua", &format!("return {{ search = function(q) return {{ {rows} }} end }}"));
    launcher.type_text("x");
    launcher.wait_for("three rows", |s| s.rows.len() == 3 && !s.searching);
    launcher.send("key ctrl+n");
    launcher.send("key ctrl+n");
    launcher.wait_for("the third row", |s| s.selected == 2);
    launcher.send("key ctrl+p");
    launcher.wait_for("the second row", |s| s.selected == 1);
}

#[test]
fn escape_clears_the_search_before_it_closes() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    launcher.type_text("calc");
    launcher.results("calc");
    launcher.send("key escape");
    let snapshot = launcher.results("");
    assert!(snapshot.visible);
    launcher.send("key escape");
    launcher.wait_for("the launcher to close", |s| !s.visible);
}

#[test]
fn cmd_comma_opens_the_settings_window() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    launcher.send("key cmd+,");
    launcher.wait_for("the settings window", |s| !s.visible && s.settings_open);
}

#[test]
fn cmd_digit_opens_that_row_of_an_empty_search() {
    let mut launcher = Launcher::start_with_opened(&["Calculator.app", "Activity Monitor.app"]);
    launcher.send("toggle");
    let snapshot = launcher.wait_for("two suggestions", |s| s.rows.len() == 2 && !s.searching);
    let second = snapshot.rows[1].title.clone();
    let running = || Command::new("pgrep").args(["-x", &second]).output().unwrap().status.success();
    assert!(!running(), "{second} is already running");
    launcher.send("key cmd+2");
    launcher.wait_for("the launcher to close", |s| !s.visible);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !running() {
        assert!(Instant::now() < deadline, "{second} did not open");
        thread::sleep(Duration::from_millis(100));
    }
    Command::new("pkill").args(["-x", &second]).status().unwrap();
}

const TWO_ACTIONS: &str = r#"return { search = function(q)
    return { { title = "row " .. q, copy = "main", actions = {
        { title = "First", copy = "first" },
        { title = "Second", copy = "second" },
    } } }
end }"#;

#[test]
fn cmd_k_opens_the_action_menu_and_enter_performs_the_chosen_action() {
    let mut launcher = Launcher::start();
    launcher.install("actions.lua", TWO_ACTIONS);
    launcher.send("toggle");
    launcher.type_text("x");
    assert!(launcher.listed("row x").actions_hint);
    launcher.send("key cmd+k");
    launcher.wait_for("the menu", |s| s.menu == Some(0));
    launcher.send("key escape");
    let snapshot = launcher.wait_for("the menu to close", |s| s.menu.is_none());
    assert!(snapshot.visible && snapshot.query == "x");

    set_clipboard("");
    launcher.send("key cmd+k");
    launcher.send("key ctrl+n");
    launcher.wait_for("the second action", |s| s.menu == Some(1));
    launcher.send("key enter");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    assert_eq!(clipboard(), "second");
}

#[test]
fn cmd_enter_performs_the_first_action() {
    let mut launcher = Launcher::start();
    launcher.install("actions.lua", TWO_ACTIONS);
    launcher.send("toggle");
    launcher.type_text("zq");
    launcher.listed("row zq");
    set_clipboard("");
    launcher.send("key cmd+enter");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    assert_eq!(clipboard(), "first");
}

#[test]
fn a_search_hotkey_opens_its_search_and_closes_it_again() {
    let mut launcher = Launcher::start_with_config(r#"{ "hotkeys": { "ctrl+alt+shift+9": "zq " } }"#);
    launcher.install(
        "zq.lua",
        r#"return { keyword = "zq", search = function(q) return { { title = "zq list", copy = "zq" } } end }"#,
    );
    launcher.wait_for("the hotkey to register", |s| s.hotkeys == ["ctrl+alt+shift+9"]);
    launcher.send("hotkey ctrl+alt+shift+9");
    let snapshot = launcher.wait_for("the search", |s| s.visible && s.query == "zq " && !s.searching);
    assert_eq!(snapshot.titles(), ["zq list"]);
    launcher.send("hotkey ctrl+alt+shift+9");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
}

#[test]
fn size_scales_the_launcher() {
    let mut launcher = Launcher::start_with_config(r#"{ "size": "larger" }"#);
    launcher.send("toggle");
    launcher.wait_for("the larger size", |s| s.visible && s.scale == 1.2);
    // A new size applies the next time the launcher opens, so window and text stay in step.
    // The hotkey change shows when the new file is loaded.
    launcher.write_config(r#"{ "size": "large", "hotkey": "ctrl+alt+shift+space" }"#);
    launcher.wait_for("the new config", |s| s.hotkey.as_deref() == Some("ctrl+alt+shift+space"));
    launcher.send("toggle");
    launcher.send("toggle");
    launcher.wait_for("the large size", |s| s.visible && s.scale == 1.1);
}

#[test]
fn reopening_starts_from_an_empty_search_by_default() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    launcher.type_text("calc");
    launcher.listed("Calculator");
    launcher.send("toggle");
    launcher.send("toggle");
    launcher.wait_for("an empty search", |s| s.visible && s.query.is_empty());
}

#[test]
fn reopening_soon_keeps_the_last_search_when_configured() {
    let mut launcher = Launcher::start_with_config(r#"{ "keep_query_seconds": 60 }"#);
    launcher.send("toggle");
    launcher.type_text("calc");
    launcher.listed("Calculator");
    launcher.send("toggle");
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the launcher to show", |s| s.visible);
    assert_eq!(snapshot.query, "calc");
    assert_eq!(snapshot.titles(), ["Calculator"]);
}

#[test]
fn a_search_link_opens_the_launcher_with_its_text() {
    let mut launcher = Launcher::start();
    launcher.send("open onesearch://search?text=activity%20mon");
    let snapshot = launcher.listed("Activity Monitor");
    assert!(snapshot.visible);
    assert_eq!(snapshot.query, "activity mon");
}

#[test]
fn the_menu_bar_menu_opens_the_launcher_and_clipboard_history() {
    let mut launcher = Launcher::start();
    launcher.send("menubar open");
    launcher.wait_for("the launcher to show", |s| s.visible && s.query.is_empty());
    launcher.send("toggle");
    launcher.send("menubar clipboard");
    launcher.wait_for("clipboard history", |s| s.visible && s.query == "clip ");
}

#[test]
fn the_menu_bar_item_follows_the_config() {
    let mut launcher = Launcher::start_with_config(r#"{ "menu_bar": false }"#);
    launcher.wait_for("the hotkey to register", |s| s.hotkey.is_some());
    assert!(!launcher.snapshot().menu_bar);
    launcher.write_config(r#"{ "menu_bar": true }"#);
    launcher.wait_for("the menu bar item", |s| s.menu_bar);
}

#[test]
fn a_setting_changed_in_the_settings_window_is_written_and_applied() {
    let mut launcher = Launcher::start_with_config(r#"{ "favorites": ["Calculator"] }"#);
    let file = launcher.home.join("config.json");
    launcher.send("menubar settings");
    launcher.wait_for("the settings window", |s| s.settings_open && s.menu_bar);
    launcher.send("set theme light");
    launcher.send("set menu_bar false");
    launcher.send("set keep_query_seconds 5");
    launcher.wait_for("the menu bar item to go", |s| !s.menu_bar);
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(config["theme"], "light");
    assert_eq!(config["menu_bar"], false);
    assert_eq!(config["keep_query_seconds"], 5);
    assert_eq!(config["favorites"], serde_json::json!(["Calculator"]));
    // A value of the wrong type is refused and leaves the file as it was.
    launcher.send("set size huge");
    launcher.snapshot();
    assert_eq!(
        std::fs::read(&file).unwrap(),
        serde_json::to_vec_pretty(&config).unwrap().into_iter().chain(*b"\n").collect::<Vec<_>>()
    );
    launcher.send("toggle");
    launcher.wait_for("the light theme", |s| s.visible && s.theme == "light");
}

#[test]
fn list_settings_take_entries_and_lose_them() {
    let mut launcher = Launcher::start_with_config(r#"{ "favorites": ["Calculator"] }"#);
    let file = launcher.home.join("config.json");
    launcher.send("settings");
    launcher.send("add favorites Activity Monitor");
    launcher.send("add aliases Calculator\tcc");
    launcher.send("add hotkeys ctrl+alt+shift+8\tzq ");
    launcher.wait_for("the search hotkey", |s| s.hotkeys == ["ctrl+alt+shift+8"]);
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(config["favorites"], serde_json::json!(["Calculator", "Activity Monitor"]));
    assert_eq!(config["aliases"], serde_json::json!({ "Calculator": "cc" }));

    launcher.send("remove favorites Calculator");
    launcher.send("remove hotkeys ctrl+alt+shift+8");
    launcher.wait_for("the search hotkey to go", |s| s.hotkeys.is_empty());
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(config["favorites"], serde_json::json!(["Activity Monitor"]));
    assert_eq!(config["hotkeys"], serde_json::json!({}));
}

#[test]
fn a_compact_launcher_grows_once_there_is_text_or_down() {
    let mut launcher = Launcher::start_with_config(r#"{ "window_mode": "compact" }"#);
    launcher.send("toggle");
    launcher.wait_for("the compact launcher", |s| s.visible && !s.expanded);
    launcher.type_text("calc");
    launcher.wait_for("the full list", |s| s.expanded && s.titles().contains(&"Calculator"));
    launcher.send("toggle");
    launcher.send("toggle");
    launcher.wait_for("the compact launcher again", |s| s.visible && !s.expanded);
    launcher.send("key down");
    launcher.wait_for("the full list", |s| s.expanded);
}

#[test]
fn an_expanded_launcher_always_shows_its_list() {
    let mut launcher = Launcher::start();
    launcher.send("toggle");
    launcher.wait_for("the full launcher", |s| s.visible && s.expanded);
}

#[test]
fn an_extension_switch_turns_the_extension_off_and_on() {
    let mut launcher = Launcher::start_with_bundled(&[("echo.lua", &echo("echo"))]);
    let file = launcher.home.join("config.json");
    let loaded = |s: &Snapshot| s.extensions.iter().any(|extension| extension.name == "echo.lua");
    launcher.wait_for("the extension to load", loaded);
    launcher.send("settings");
    launcher.send("add disabled echo.lua");
    launcher.wait_for("the extension to unload", |s| !loaded(s));
    let config: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(config["disabled"], serde_json::json!(["echo.lua"]));
    launcher.send("remove disabled echo.lua");
    launcher.wait_for("the extension to load again", loaded);
}

#[test]
fn a_run_hotkey_performs_the_top_row_without_showing_the_launcher() {
    let mut launcher = Launcher::start_with_config(
        r#"{ "hotkeys": { "ctrl+alt+shift+7": { "run": "zz go" }, "ctrl+alt+shift+6": { "run": "nothing matches" } } }"#,
    );
    let marker = launcher.home.join("ran");
    launcher.install(
        "zz.lua",
        &format!(
            r#"return {{ keyword = "zz", search = function(q)
                return {{ {{ title = "zz " .. q, run = function() onesearch.exec("/usr/bin/touch", {{ "{}" }}) end }} }}
            end }}"#,
            marker.display()
        ),
    );
    launcher.wait_for("the hotkeys to register", |s| s.hotkeys.len() == 2);
    launcher.send("hotkey ctrl+alt+shift+6");
    launcher.send("hotkey ctrl+alt+shift+7");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "the row's run callback did not run");
        thread::sleep(Duration::from_millis(50));
    }
    assert!(!launcher.snapshot().visible);
}

#[test]
fn the_settings_window_adds_a_run_hotkey() {
    let mut launcher = Launcher::start();
    launcher.send("add hotkeys ctrl+alt+shift+5\trun: left half");
    launcher.send("add hotkeys ctrl+alt+shift+4\tclip ");
    launcher.wait_for("the hotkeys to register", |s| s.hotkeys.len() == 2);
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(launcher.home.join("config.json")).unwrap()).unwrap();
    assert_eq!(
        config["hotkeys"],
        serde_json::json!({ "ctrl+alt+shift+5": { "run": "left half" }, "ctrl+alt+shift+4": "clip " })
    );
}

#[test]
fn launch_at_login_writes_and_removes_the_launch_agent() {
    let mut launcher = Launcher::start();
    let agent = launcher.home.join("LaunchAgents/dev.1search.app.plist");
    launcher.send("set launch_at_login true");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !agent.exists() {
        assert!(Instant::now() < deadline, "no LaunchAgent");
        thread::sleep(Duration::from_millis(50));
    }
    let plist = std::fs::read_to_string(&agent).unwrap();
    assert!(plist.contains(env!("CARGO_BIN_EXE_1search")), "{plist}");
    assert!(plist.contains("<key>RunAtLoad</key><true/>"));
    launcher.send("set launch_at_login false");
    let deadline = Instant::now() + Duration::from_secs(5);
    while agent.exists() {
        assert!(Instant::now() < deadline, "the LaunchAgent stayed");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_first_run_writes_the_defaults_and_welcomes() {
    let mut launcher = Launcher::start_with(&[], |app| _ = app.env("NATIVECAST_FIRST_RUN", "1"));
    launcher.wait_for("the welcome", |s| s.settings_open && s.welcome);
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(launcher.home.join("config.json")).unwrap()).unwrap();
    assert_eq!(config["hotkey"], "ctrl+alt+space");
}

#[test]
fn a_test_without_a_config_file_gets_no_welcome() {
    let mut launcher = Launcher::start();
    assert!(!launcher.snapshot().settings_open);
    assert!(!launcher.home.join("config.json").exists());
}

#[test]
fn a_dragged_launcher_opens_where_it_was_left() {
    let mut launcher = Launcher::start_with_config(r#"{ "drag_to_move": true }"#);
    std::fs::write(launcher.home.join("position.json"), r#"{ "x": 100, "y": 120 }"#).unwrap();
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the launcher to show", |s| s.visible);
    assert_eq!(snapshot.position, Some([100., 120.]));
    // Hiding where it opened is not a drag, so the saved place stays as it was.
    launcher.send("toggle");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(launcher.home.join("position.json")).unwrap()).unwrap();
    assert_eq!(saved, serde_json::json!({ "x": 100, "y": 120 }));
}

#[test]
fn a_compact_launcher_dragged_then_grown_opens_where_it_was_left() {
    let mut launcher = Launcher::start_with_config(r#"{ "window_mode": "compact", "drag_to_move": true }"#);
    launcher.send("toggle");
    let opened = launcher.wait_for("the compact launcher", |s| s.visible && !s.expanded);
    assert_ne!(opened.position, Some([140., 160.]));
    launcher.send("drag 140 160");
    launcher.type_text("calc");
    // It grows where the drag left it.
    let grown = launcher.wait_for("the full list", |s| s.expanded);
    assert_eq!(grown.position, Some([140., 160.]));
    launcher.send("toggle");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the launcher to show", |s| s.visible);
    assert_eq!(snapshot.position, Some([140., 160.]));
}

#[test]
fn a_position_no_display_shows_is_forgotten() {
    let mut launcher = Launcher::start_with_config(r#"{ "drag_to_move": true }"#);
    let file = launcher.home.join("position.json");
    std::fs::write(&file, r#"{ "x": -99999, "y": -99999 }"#).unwrap();
    launcher.send("toggle");
    let snapshot = launcher.wait_for("the launcher to show", |s| s.visible);
    assert_ne!(snapshot.position, Some([-99999., -99999.]));
    assert!(!file.exists());
}

#[test]
fn a_section_heading_is_as_tall_as_its_text() {
    let mut launcher = Launcher::start_with_opened_and_config(
        &["Calendar.app"],
        r#"{ "favorites": ["Calculator", "Activity Monitor"] }"#,
    );
    launcher.send("toggle");
    assert_headings_hug_their_rows(&mut launcher);
}

#[test]
fn a_section_heading_hugs_its_rows_at_a_larger_size() {
    let mut launcher = Launcher::start_with_opened_and_config(
        &["Calendar.app"],
        r#"{ "favorites": ["Calculator", "Activity Monitor"], "size": "large" }"#,
    );
    launcher.send("toggle");
    assert_headings_hug_their_rows(&mut launcher);
}

/// Each heading is only as tall as its text, and its section's first row starts right under it.
fn assert_headings_hug_their_rows(launcher: &mut Launcher) {
    let snapshot = launcher.wait_for("the headings and rows laid out", |s| {
        ["heading-Favorites", "row-0", "heading-Suggestions", "row-2"].iter().all(|key| s.layout.contains_key(*key))
    });
    for (heading, first) in [("heading-Favorites", "row-0"), ("heading-Suggestions", "row-2")] {
        let [_, y, _, height] = snapshot.layout[heading];
        let row = snapshot.layout[first];
        assert!(height <= 32., "{heading} is {height} tall: {:?}", snapshot.layout);
        assert!(
            (row[1] - (y + height)).abs() < 1.,
            "{first} starts at {}, not under {heading}: {:?}",
            row[1],
            snapshot.layout
        );
    }
}
