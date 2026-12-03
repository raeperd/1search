// Turning extensions off with the config's `disabled` list. Run with scripts/test-e2e.sh disabled.

mod support;
use support::*;

#[test]
fn a_disabled_bundled_extension_returns_no_rows_until_it_is_enabled_again() {
    let mut launcher = Launcher::start_with_bundled(&[("greet.lua", &echo("bundled"))]);
    let apps = || Extension { name: "apps".into(), bundled: true };
    let loaded = launcher.snapshot().extensions;
    assert_eq!(loaded, [apps(), Extension { name: "greet.lua".into(), bundled: true }]);

    let after = launcher.snapshot().status_events;
    launcher.write_config(r#"{ "disabled": ["greet.lua"] }"#);
    launcher.status("Disabled greet.lua", after);
    launcher.type_text("hi");
    let snapshot = launcher.results("hi");
    assert!(snapshot.rows.is_empty(), "{snapshot:?}");
    assert_eq!(snapshot.extensions, [apps()]);

    let after = launcher.snapshot().status_events;
    launcher.write_config("{}");
    launcher.status("Loaded greet.lua", after);
    launcher.type_text("hey");
    launcher.listed("bundled hey");
}

#[test]
fn a_user_extension_is_listed_as_not_bundled() {
    let mut launcher = Launcher::start();
    launcher.install("mine.lua", &echo("mine"));
    // The harness always loads the applications, which ship with the app.
    assert_eq!(
        launcher.snapshot().extensions,
        [Extension { name: "apps".into(), bundled: true }, Extension { name: "mine.lua".into(), bundled: false }]
    );
}

#[test]
fn disabling_the_applications_lists_no_apps() {
    let mut launcher = Launcher::start_with_config(r#"{ "disabled": ["apps"] }"#);
    launcher.type_text("calcu");
    assert!(launcher.results("calcu").rows.is_empty());
    let after = launcher.snapshot().status_events;
    launcher.write_config("{}");
    launcher.status("Loaded apps", after);
    launcher.type_text("calc");
    assert_eq!(launcher.results("calc").titles(), ["Calculator"]);
}
