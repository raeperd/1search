// The bundled fallbacks extension and `onesearch.search`. Run with scripts/test-e2e.sh fallbacks.

mod support;
use support::*;

const FILES: &str = r#"Search Files for "zqxreadme""#;

fn with_fallbacks() -> Launcher {
    let mut launcher = Launcher::start();
    launcher.install_bundled("files");
    launcher.install_bundled("fallbacks");
    launcher.install("echo.lua", &echo("echo"));
    launcher
}

#[test]
fn search_files_sits_at_the_bottom_and_enter_searches_files_with_the_launcher_open() {
    let mut launcher = with_fallbacks();
    launcher.send("toggle");
    launcher.type_text("zqxreadme");
    let snapshot = launcher.results("zqxreadme");
    // Only the extensions loaded here get a fallback: files, not the dictionary or the shell.
    assert_eq!(snapshot.titles(), ["echo zqxreadme", FILES]);

    launcher.send("next");
    launcher.send("enter");
    let snapshot = launcher.wait_for("the file search", |s| s.query == "file zqxreadme" && !s.searching);
    assert!(snapshot.visible, "{snapshot:?}");
    assert!(!snapshot.titles().contains(&FILES), "{snapshot:?}");
}

#[test]
fn disabling_files_removes_its_fallback() {
    let mut launcher = with_fallbacks();
    let after = launcher.snapshot().status_events;
    launcher.write_config(r#"{ "disabled": ["files"] }"#);
    launcher.status("Disabled files", after);
    launcher.type_text("zqxreadme");
    assert_eq!(launcher.results("zqxreadme").titles(), ["echo zqxreadme"]);
}

#[test]
fn the_config_orders_and_picks_the_fallbacks() {
    let mut launcher = Launcher::start_with_config(r#"{ "fallbacks": ["Run Shell Command", "Search Files"] }"#);
    for name in ["files", "dictionary", "commands", "fallbacks"] {
        launcher.install_bundled(name);
    }
    launcher.type_text("zqxreadme");
    let snapshot = launcher.results("zqxreadme");
    let fallbacks: Vec<_> =
        snapshot.rows.iter().filter(|row| row.source == "fallbacks").map(|row| &row.title).collect();
    assert_eq!(fallbacks, [r#"Run "zqxreadme" in Shell"#, FILES]);
}
