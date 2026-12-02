// The bundled Switch Windows extension. Run with scripts/test-e2e.sh switcher.
// Opens a TextEdit document with a distinctive name and Calculator, then ends both unless they were already running.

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
    // Ends the apps this test launched, and removes the file, also when an assertion fails, so a
    // failure here does not leave Calculator running for the next test file.
    let _cleanup = Cleanup {
        running: ["TextEdit", "Calculator"]
            .map(|app| (app, Command::new("pgrep").args(["-x", app]).status().unwrap().success())),
        file: file.clone(),
    };
    open(&["-a", "TextEdit", file.to_str().unwrap()]);
    wait_until("TextEdit to be frontmost", || front_app().contains("TextEdit.app"));
    open(&["-a", "Calculator"]);
    wait_until("Calculator to be frontmost", || front_app().contains("Calculator.app"));

    let mut launcher = Launcher::start();
    launcher.install_bundled("switcher");
    // TextEdit turns frontmost before its document window exists, and the window list shows the
    // window only once it does, so search again until it is listed.
    let query = format!("win {name}");
    let title = format!("{name}.txt");
    let deadline = Instant::now() + Duration::from_secs(10);
    let row = loop {
        launcher.type_text(&query);
        if let Some(row) = launcher.results(&query).rows.into_iter().find(|row| row.title == title) {
            break row;
        }
        assert!(Instant::now() < deadline, "{title} was never listed");
        launcher.type_text("");
        thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(row.subtitle, "Window · TextEdit");
    launcher.send("enter");
    wait_until("TextEdit to be frontmost", || front_app().contains("TextEdit.app"));
}

struct Cleanup {
    running: [(&'static str, bool); 2],
    file: std::path::PathBuf,
}

// AppleScript would wait on an Automation prompt, so apps this test launched are ended instead.
impl Drop for Cleanup {
    fn drop(&mut self) {
        for (app, was_running) in self.running {
            if !was_running {
                _ = Command::new("pkill").args(["-x", app]).status();
                // Gone before the next test file checks whether it is running.
                let deadline = Instant::now() + Duration::from_secs(5);
                while Command::new("pgrep").args(["-x", app]).status().unwrap().success() && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
        _ = std::fs::remove_file(&self.file);
    }
}

fn open(args: &[&str]) {
    assert!(Command::new("open").args(args).status().unwrap().success());
}

fn wait_until(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(100));
    }
}
