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
fn an_empty_fallbacks_list_in_the_config_shows_none() {
    let mut launcher = Launcher::start_with_config(r#"{ "fallbacks": [] }"#);
    launcher.install_bundled("files");
    launcher.install_bundled("fallbacks");
    launcher.install("echo.lua", &echo("echo"));
    launcher.type_text("zqxreadme");
    assert_eq!(launcher.results("zqxreadme").titles(), ["echo zqxreadme"]);
}
