// The bundled quicklinks extension. Run with scripts/test-e2e.sh quicklinks.
// Asserts on rows only: pressing Enter would open a real browser.

mod support;

use support::*;

const QUICKLINKS: &str = r#"{ "quicklinks": [
  { "name": "gh", "link": "https://github.com/search?q={argument}" },
  { "name": "Rust docs", "link": "doc.rust-lang.org/std" }
] }"#;

#[test]
fn a_name_match_lists_the_quicklink() {
    assert_eq!(rows("docs"), [("Rust docs".into(), "https://doc.rust-lang.org/std".into())]);
}

#[test]
fn text_after_the_name_fills_the_argument() {
    assert!(rows("gh rust lang").contains(&("gh".into(), "https://github.com/search?q=rust%20lang".into())));
}

#[test]
fn unrelated_text_offers_a_fallback() {
    assert_eq!(
        rows("tokio"),
        [(r#"Search gh for "tokio""#.into(), "https://github.com/search?q=tokio".into())]
    );
}

/// The (title, subtitle) of each quicklinks row for `query`.
fn rows(query: &str) -> Vec<(String, String)> {
    let mut launcher = Launcher::start();
    std::fs::write(launcher.home.join("quicklinks.json"), QUICKLINKS).unwrap();
    launcher.install_bundled("quicklinks");
    launcher.type_text(query);
    launcher
        .results(query)
        .rows
        .into_iter()
        .filter(|row| row.source == "quicklinks")
        .map(|row| (row.title, row.subtitle))
        .collect()
}
