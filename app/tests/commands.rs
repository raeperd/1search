// The bundled commands extension: custom commands from commands.json, `> <text>`, and
// Import Raycast Scripts.
// Run with scripts/test-e2e.sh commands.

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::*;

#[test]
fn enter_runs_a_command_and_copies_what_it_prints() {
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("ran");
    let command = format!(r#"echo ran > {}; echo "  copied  ""#, marker.display());
    write_commands(&launcher, json!([{ "name": "Touch marker", "command": command, "confirm": false }]));
    launcher.install_bundled("commands");
    set_clipboard("before");
    run(&mut launcher, "touch", "Touch marker");
    wait_for_file(&marker);
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != "copied" {
        assert!(Instant::now() < deadline, "clipboard is {:?}", clipboard());
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn env_loads_the_zshrc() {
    let zdotdir = std::env::temp_dir().join(format!("1search-zdotdir-{}", std::process::id()));
    std::fs::create_dir_all(&zdotdir).unwrap();
    std::fs::write(zdotdir.join(".zshrc"), "export FROM_ZSHRC=loaded\n").unwrap();
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env("ZDOTDIR", &zdotdir));
    let out = launcher.home.join("out");
    let command = format!(r#"echo "$FROM_ZSHRC" > {}"#, out.display());
    write_commands(&launcher, json!([{ "name": "Shell env", "command": command, "confirm": false, "env": true }]));
    launcher.install_bundled("commands");
    run(&mut launcher, "shell env", "Shell env");
    assert_eq!(wait_for_file(&out), "loaded\n");
    std::fs::remove_dir_all(zdotdir).unwrap();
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
    write_commands(
        &launcher,
        json!([{ "name": "Deploy", "command": "true", "confirm": false, "arguments": ["Environment", "Tag?"] }]),
    );
    launcher.install_bundled("commands");
    run(&mut launcher, "deploy", "Deploy Environment… Tag…");
    launcher.wait_for("the name to be typed back", |s| s.query == "Deploy " && s.visible);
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

#[test]
fn raycast_scripts_import_once_and_run() {
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env("NATIVECAST_CONFIRM", "yes"));
    let scripts = launcher.home.join("raycast");
    let out = launcher.home.join("out");
    std::fs::create_dir_all(scripts.join("images")).unwrap();
    for (name, text) in [
        (
            "hello.sh",
            format!(
                "#!/bin/sh\n# @raycast.title Hello\n# @raycast.argument1 {{ \"type\": \"text\", \"placeholder\": \"Name\" }}\necho \"hi $1\" > {}\n",
                out.display()
            ),
        ),
        (
            "loud.sh",
            "#!/bin/sh\n# @raycast.title Loud\n# @raycast.mode fullOutput\n# @raycast.needsConfirmation true\n".into(),
        ),
        ("old.sh", "#!/bin/sh\n# @raycast.title Old\n".into()),
        ("helper.sh", "#!/bin/sh\necho helper\n".into()),
        ("notes.txt", "# @raycast.title Notes\n".into()),
    ] {
        std::fs::write(scripts.join(name), text).unwrap();
        std::fs::set_permissions(scripts.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    launcher.write_config(&json!({ "raycast_scripts_dir": scripts }).to_string());
    write_commands(&launcher, json!([{ "name": "Old", "command": "true" }]));
    launcher.install_bundled("commands");

    run(&mut launcher, "import raycast", "Import Raycast Scripts");
    let file = launcher.home.join("commands.json");
    launcher.wait_for("the import", |_| std::fs::read_to_string(&file).unwrap().contains("Hello"));
    let commands: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let hello = format!("'{}' \"$@\"", scripts.join("hello.sh").display());
    let loud = format!("'{}' \"$@\"", scripts.join("loud.sh").display());
    assert_eq!(
        commands["commands"],
        json!([
            { "name": "Old", "command": "true" },
            { "name": "Hello", "command": hello, "dir": scripts, "confirm": false, "output": false, "arguments": ["Name"] },
            { "name": "Loud", "command": loud, "dir": scripts, "confirm": true, "output": true, "arguments": [] },
        ])
    );

    let after = launcher.snapshot().status_events;
    run(&mut launcher, "import raycast", "Import Raycast Scripts");
    launcher.status("Error in commands: runtime error: No new Raycast scripts", after);

    run(&mut launcher, "hello bob", "Hello");
    assert_eq!(wait_for_file(&out), "hi bob\n");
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

/// Waits for text in the file at `path` and returns it.
fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if !text.is_empty() {
            return text;
        }
        assert!(Instant::now() < deadline, "nothing wrote {}", path.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}
