// The bundled Switch Windows extension. Run with scripts/test-e2e.sh switcher.
// Opens a TextEdit document with a distinctive name and Calculator, then closes both.

mod support;

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use support::*;

#[test]
fn enter_on_a_listed_window_brings_its_app_to_the_front() {
    let name = format!("quokka{}", std::process::id());
    let file = std::env::temp_dir().join(format!("{name}.txt"));
    std::fs::write(&file, "switcher").unwrap();
    open(&["-a", "TextEdit", file.to_str().unwrap()]);
    wait_until("TextEdit to be frontmost", || front_app().contains("TextEdit.app"));
    open(&["-a", "Calculator"]);
    wait_until("Calculator to be frontmost", || front_app().contains("Calculator.app"));

    let mut launcher = Launcher::start();
    launcher.install_bundled("switcher");
    launcher.type_text(&format!("win {name}"));
    let listed = launcher.listed(&format!("{name}.txt"));
    let row = listed.rows.iter().find(|row| row.source == "switcher").unwrap();
    assert_eq!(row.subtitle, "Window · TextEdit");
    launcher.send("enter");
    wait_until("TextEdit to be frontmost", || front_app().contains("TextEdit.app"));

    let script = format!(r#"tell application "TextEdit" to close (every document whose name is "{name}.txt")"#);
    osascript(&script);
    osascript(r#"tell application "Calculator" to quit"#);
    _ = std::fs::remove_file(file);
}

fn open(args: &[&str]) {
    assert!(Command::new("open").args(args).status().unwrap().success());
}

fn osascript(script: &str) {
    _ = Command::new("osascript").args(["-e", script]).status();
}

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}
