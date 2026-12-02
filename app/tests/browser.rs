// The bundled Open in Browser extension. Run with scripts/test-e2e.sh browser.
// Asserts on rows only: pressing Enter would open a real browser.

mod support;

use support::*;

#[test]
fn a_full_url_is_used_as_typed() {
    assert_eq!(opens("http://example.com/a?b=1"), ["http://example.com/a?b=1"]);
}

#[test]
fn a_bare_domain_with_a_path_gets_https() {
    assert_eq!(opens("github.com/user/repo"), ["https://github.com/user/repo"]);
}

#[test]
fn localhost_gets_http() {
    assert_eq!(opens("localhost:3000"), ["http://localhost:3000"]);
}

#[test]
fn an_ordinary_word_is_not_an_address() {
    assert!(opens("calculator").is_empty());
}

/// The subtitles of the `Open in Browser` rows for `query`.
fn opens(query: &str) -> Vec<String> {
    let mut launcher = Launcher::start();
    let after = launcher.snapshot().status_events;
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/extensions/browser"),
        launcher.extensions().join("browser"),
    )
    .unwrap();
    launcher.status("Loaded browser", after);
    launcher.type_text(query);
    launcher
        .results(query)
        .rows
        .into_iter()
        .filter(|row| row.title == "Open in Browser")
        .map(|row| row.subtitle)
        .collect()
}
