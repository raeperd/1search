// The bundled `app` extension: 1search's own commands. Run with scripts/test-e2e.sh app.
// Only the backup, settings and quit commands run here; the others would open Finder, an editor or a browser.

mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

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
fn export_backup_leaves_out_the_clipboard_history() {
    let saved = clipboard();
    let (mut launcher, backups) = start("no");
    std::fs::write(launcher.home.join("notes.txt"), "kept").unwrap();
    // A copied image is saved in the data folder, next to the history's list.
    let image = launcher.home.join("image.png");
    std::fs::write(&image, PNG).unwrap();
    let script = r#"ObjC.import("AppKit");
        function run([path]) {
            const board = $.NSPasteboard.generalPasteboard;
            board.clearContents;
            board.setDataForType($.NSData.dataWithContentsOfFile(path), $.NSPasteboardTypePNG);
            // Stays until the recorder has read the copy.
            delay(1);
        }"#;
    let copied = Command::new("osascript").args(["-l", "JavaScript", "-e", script]).arg(&image).status().unwrap();
    set_clipboard(&saved);
    assert!(copied.success());
    assert_eq!(std::fs::read_dir(launcher.home.join("clipboard")).expect("the image was recorded").count(), 1);
    let zip = export(&mut launcher, &backups);
    let names =
        String::from_utf8(Command::new("/usr/bin/unzip").arg("-Z1").arg(&zip).output().unwrap().stdout).unwrap();
    let names: Vec<&str> = names.lines().collect();
    assert!(names.contains(&"notes.txt"), "{names:?}");
    assert_eq!(names.iter().filter(|name| name.starts_with("clipboard")).count(), 0, "{names:?}");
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

#[test]
fn quit_1search_quits_the_app() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("app");
    launcher.send("toggle");
    launcher.type_text("quit 1search");
    launcher.listed("Quit 1search");
    launcher.send("enter");
    launcher.wait_for_exit();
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

/// A 3×2 red PNG.
const PNG: [u8; 73] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 3, 0, 0, 0, 2, 8, 2, 0, 0, 0, 18, 22, 241,
    77, 0, 0, 0, 16, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 0, 65, 12, 112, 22, 0, 65, 210, 5, 251, 135, 240,
    185, 72, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// Runs the command and returns once it finished.
fn run(launcher: &mut Launcher, title: &str) {
    launcher.type_text(title);
    let after = launcher.listed(title).runs_finished;
    launcher.send("enter");
    launcher.ran(after);
}
