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
    _ = wait_for_file(&marker);
}

#[test]
fn typed_text_after_the_name_arrives_as_arguments() {
    let mut launcher = Launcher::start();
    let out = launcher.home.join("out");
    let command = format!(r#"echo "$1 $ONESEARCH" > {}"#, out.display());
    write_commands(&launcher, json!([{ "name": "Deploy", "command": command, "confirm": false }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "deploy staging", "Deploy");
    assert_eq!(wait_for_file(&out), "staging 1\n");
}

#[test]
fn a_declined_confirmation_runs_nothing() {
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env("NATIVECAST_CONFIRM", "no"));
    let marker = launcher.home.join("ran");
    let command = format!("/usr/bin/touch {}", marker.display());
    write_commands(&launcher, json!([{ "name": "Touch marker", "command": command }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "touch", "Touch marker");
    // Runs and searches share the extension's thread, so this search finishes after the run.
    launcher.type_text("Touch");
    launcher.results("Touch");
    assert!(!marker.exists());
}

#[test]
fn a_missing_argument_is_named_in_the_title_and_asked_for() {
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("ran");
    let command = format!("/usr/bin/touch {}", marker.display());
    write_commands(
        &launcher,
        json!([{ "name": "Deploy", "command": command, "confirm": false, "arguments": ["Environment", "Tag?"] }]),
    );
    launcher.install_bundled("commands");
    run(&mut launcher, "deploy", "Deploy Environment… Tag…");
    launcher.wait_for("the name to be typed back", |s| s.query == "Deploy " && s.visible);
    assert!(!marker.exists());
}

#[test]
fn output_goes_to_a_file_with_the_exit_status() {
    let mut launcher = Launcher::start();
    let command = "echo out; echo err >&2; exit 3";
    write_commands(&launcher, json!([{ "name": "Noisy", "command": command, "confirm": false, "output": true }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "noisy", "Noisy");
    let output = wait_for_file(&launcher.home.join("output/Noisy.txt"));
    assert!(output.starts_with(&format!("$ {command}\nExit status 3, ")), "{output}");
    assert!(output.ends_with("\n\nout\nerr\n"), "{output}");
}

#[test]
fn run_shell_command_writes_its_output_to_a_file() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("commands");
    run(&mut launcher, "> echo hi", r#"Run "echo hi""#);
    let output = wait_for_file(&launcher.home.join("output/Run Shell Command.txt"));
    assert!(output.starts_with("$ echo hi\nExit status 0, "), "{output}");
    assert!(output.ends_with("\n\nhi\n"), "{output}");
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

/// Waits for the file at `path` and returns its text.
fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        assert!(Instant::now() < deadline, "nothing wrote {}", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
    std::fs::read_to_string(path).unwrap()
}
