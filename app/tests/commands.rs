// The bundled commands extension: custom commands from commands.json, and `> <text>`.
// Run with scripts/test-e2e.sh commands.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::*;

#[test]
fn enter_runs_a_command_without_confirmation() {
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("ran");
    let command = format!("/usr/bin/touch {}", marker.display());
    write_commands(&launcher, json!([{ "name": "Touch marker", "command": command, "confirm": false }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "touch", "Touch marker");
    wait_for_file(&marker);
}

#[test]
fn typed_text_after_the_name_arrives_as_arguments() {
    let mut launcher = Launcher::start();
    let out = launcher.home.join("out");
    let command = format!(r#"echo "$1" > {}"#, out.display());
    write_commands(&launcher, json!([{ "name": "Deploy", "command": command, "confirm": false }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "deploy staging", "Deploy");
    wait_for_file(&out);
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "staging\n");
}

#[test]
fn a_declined_confirmation_runs_nothing() {
    // SAFETY: tests run one at a time (--test-threads=1), and the app reads it at start.
    unsafe { std::env::set_var("NATIVECAST_CONFIRM", "no") };
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("ran");
    let command = format!("/usr/bin/touch {}", marker.display());
    write_commands(&launcher, json!([{ "name": "Touch marker", "command": command }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "touch", "Touch marker");
    // Runs and searches share the extension's thread, so this search finishes after the run.
    launcher.type_text("Touch");
    launcher.results("Touch");
    unsafe { std::env::remove_var("NATIVECAST_CONFIRM") };
    assert!(!marker.exists());
}

#[test]
fn run_shell_command_copies_its_output() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("commands");
    set_clipboard("before");
    run(&mut launcher, "> echo hi", r#"Run "echo hi""#);
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != "hi" {
        assert!(Instant::now() < deadline, "clipboard is {:?}", clipboard());
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn write_commands(launcher: &Launcher, commands: Value) {
    let file = json!({ "commands": commands }).to_string();
    std::fs::write(launcher.home.join("commands.json"), file).unwrap();
}

/// Types `query` and presses Enter on its first row, which must be `title`.
fn run(launcher: &mut Launcher, query: &str, title: &str) {
    launcher.send("toggle");
    launcher.type_text(query);
    assert_eq!(launcher.results(query).titles().first(), Some(&title));
    launcher.send("enter");
}

fn wait_for_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        assert!(Instant::now() < deadline, "nothing wrote {}", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}
