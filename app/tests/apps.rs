mod support;
use support::*;

#[test]
fn the_default_scopes_find_finder_core_services_apps_and_safari_once() {
    let mut launcher = Launcher::start_with(&[], |command| {
        command.env_remove("NATIVECAST_APP_DIRS");
    });
    for (query, path) in [
        ("Finder", "/System/Library/CoreServices/Finder.app"),
        ("Keychain Access", "/System/Library/CoreServices/Applications/Keychain Access.app"),
    ] {
        launcher.type_text(query);
        let rows = launcher.results(query).rows;
        assert!(rows.iter().any(|row| row.title == query && row.subtitle == path), "{query}: {rows:?}");
    }
    launcher.type_text("Safari");
    let safari: Vec<String> = launcher
        .results("Safari")
        .rows
        .into_iter()
        .filter(|row| row.title == "Safari")
        .map(|row| row.subtitle)
        .collect();
    assert_eq!(safari, ["/Applications/Safari.app"]);
}
