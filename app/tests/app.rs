// The bundled `app` extension: 1search's own commands. Run with scripts/test-e2e.sh app.
// Only the backup commands run here; the others would open Finder, an editor or a browser.

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use support::*;

#[test]
fn config_lists_open_config_file() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("app");
    launcher.type_text("config");
    let rows = launcher.results("config").rows;
    let row = rows.iter().find(|row| row.title == "Open Config File").expect("the command is listed");
    assert_eq!(row.subtitle, "1search");
}

#[test]
fn export_backup_zips_the_data_folder() {
    let (mut launcher, backups) = start("no");
    std::fs::write(launcher.home.join("notes.txt"), "kept").unwrap();
    let zip = export(&mut launcher, &backups);
    let listing = std::process::Command::new("/usr/bin/unzip").arg("-l").arg(&zip).output().unwrap().stdout;
    assert!(String::from_utf8(listing).unwrap().contains("notes.txt"));
}

#[test]
fn import_backup_restores_only_when_confirmed() {
    for (answer, restored) in [("no", false), ("yes", true)] {
        let (mut launcher, backups) = start(answer);
        let notes = launcher.home.join("notes.txt");
        std::fs::write(&notes, "kept").unwrap();
        export(&mut launcher, &backups);
        std::fs::remove_file(&notes).unwrap();
        run(&mut launcher, "Import Backup");
        assert_eq!(notes.exists(), restored, "NATIVECAST_CONFIRM={answer}");
    }
}

#[test]
fn settings_opens_the_settings_window() {
    let (mut launcher, _) = start("yes");
    launcher.type_text("settings");
    assert_eq!(launcher.results("settings").titles(), ["1search Settings"]);
    launcher.type_text("1search settings");
    assert_eq!(launcher.results("1search settings").titles(), ["1search Settings"]);
    launcher.send("enter");
    launcher.wait_for("the settings window", |s| s.settings_open);
}

/// A launcher whose confirm dialogs answer `answer`, with backups going to a fresh folder.
fn start(answer: &str) -> (Launcher, PathBuf) {
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env("NATIVECAST_CONFIRM", answer));
    launcher.install_bundled("app");
    let backups = launcher.home.with_extension("backups");
    _ = std::fs::remove_dir_all(&backups);
    std::fs::create_dir_all(&backups).unwrap();
    launcher.write_config(&serde_json::json!({ "backup_dir": backups }).to_string());
    (launcher, backups)
}

fn export(launcher: &mut Launcher, backups: &Path) -> PathBuf {
    run(launcher, "Export Backup");
    let zip = std::fs::read_dir(backups).unwrap().next().expect("a backup was written").unwrap().path();
    let name = zip.file_name().unwrap().to_str().unwrap().to_string();
    assert!(name.starts_with("1search-backup-") && name.ends_with(".zip"), "{name}");
    zip
}

/// Runs the command and returns once it finished: the extension searches only after its run returns.
fn run(launcher: &mut Launcher, title: &str) {
    launcher.type_text(title);
    launcher.listed(title);
    launcher.send("enter");
    launcher.type_text("config");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !launcher.results("config").titles().contains(&"Open Config File") {
        assert!(Instant::now() < deadline, "{title} did not finish");
    }
}
