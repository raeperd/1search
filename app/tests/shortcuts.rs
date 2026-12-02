// The bundled Apple Shortcuts extension, against this Mac's real Shortcuts library.
// Run with scripts/test-e2e.sh shortcuts. Asserts on rows only: Enter would run a real shortcut.

mod support;

use support::*;

#[test]
fn the_first_shortcut_is_listed_by_name() {
    let list = std::process::Command::new("/usr/bin/shortcuts").arg("list").output().unwrap().stdout;
    let mut launcher = Launcher::start();
    launcher.install_bundled("shortcuts");
    let Some(name) = String::from_utf8(list).unwrap().lines().next().map(str::to_string) else {
        // No shortcuts on this Mac: the keyword lists nothing.
        launcher.type_text("shortcut ");
        let rows = launcher.results("shortcut ").rows;
        assert!(rows.iter().all(|row| row.source != "shortcuts"), "{rows:?}");
        return;
    };
    let query = format!("shortcut {name}");
    launcher.type_text(&query);
    let rows = launcher.results(&query).rows;
    assert_eq!(rows.iter().find(|row| row.title == name).expect("the shortcut is listed").subtitle, "Shortcut");
}
