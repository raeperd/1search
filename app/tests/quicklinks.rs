// The bundled quicklinks extension. Run with scripts/test-e2e.sh quicklinks.
// Asserts on rows only: pressing Enter would open a real browser.

mod support;

use support::*;

const QUICKLINKS: &str = r#"{ "quicklinks": [
  { "name": "gh", "link": "https://github.com/search?q={argument}" },
  { "name": "Rust docs", "link": "doc.rust-lang.org/std" }
] }"#;

#[test]
fn a_word_of_the_name_lists_the_quicklink() {
    assert_eq!(rows("docs")[0], ("Rust docs".into(), "https://doc.rust-lang.org/std".into()));
}

#[test]
fn text_after_the_name_fills_the_argument() {
    assert!(rows("gh rust lang").contains(&("gh".into(), "https://github.com/search?q=rust%20lang".into())));
}

#[test]
fn unrelated_text_offers_a_fallback() {
    assert_eq!(rows("tokio"), [(r#"Search gh for "tokio""#.into(), "https://github.com/search?q=tokio".into())]);
}

#[test]
fn fallback_rows_come_after_other_sources() {
    let mut launcher = launcher();
    launcher.install("echo.lua", &echo("echo"));
    launcher.type_text("tokio");
    assert_eq!(launcher.results("tokio").titles(), ["echo tokio", r#"Search gh for "tokio""#]);
}

const PLACEHOLDERS: &str = r#"[
  { "name": "repo", "link": "https://github.com/{argument name=\"Owner\"}/{argument name=\"Repository\"}" },
  { "name": "crates", "link": "https://crates.io/search?q={argument default=\"rust lang\"}" },
  { "name": "raw", "link": "https://example.com/{argument | raw}" },
  { "name": "journal", "link": "~/Journal/{date format=\"EEEE dd MMMM yyyy\"}.md" },
  { "name": "paste", "link": "https://example.com/?q={clipboard}" }
]"#;

#[test]
fn unfilled_named_arguments_show_in_the_title() {
    assert_eq!(rows_in(PLACEHOLDERS, "repo")[0], ("repo Owner… Repository…".into(), "https://github.com//".into()));
}

#[test]
fn arguments_fill_in_order_and_the_last_takes_the_rest() {
    assert!(
        rows_in(PLACEHOLDERS, "repo rust-lang rust book")
            .contains(&("repo".into(), "https://github.com/rust-lang/rust%20book".into()))
    );
}

#[test]
fn an_argument_uses_its_default_when_nothing_is_typed() {
    assert_eq!(rows_in(PLACEHOLDERS, "crates")[0], ("crates".into(), "https://crates.io/search?q=rust%20lang".into()));
}

#[test]
fn raw_leaves_a_value_unencoded() {
    assert!(rows_in(PLACEHOLDERS, "raw a/b c").contains(&("raw".into(), "https://example.com/a/b c".into())));
}

#[test]
fn a_date_format_fills_in_today() {
    let today = std::process::Command::new("date").env("LC_ALL", "C").arg("+%A %d %B %Y").output().unwrap().stdout;
    let home = std::env::var("HOME").unwrap();
    let path = format!("{home}/Journal/{}.md", String::from_utf8(today).unwrap().trim());
    assert_eq!(rows_in(PLACEHOLDERS, "journal")[0], ("journal".into(), path));
}

#[test]
fn an_empty_clipboard_keeps_the_quicklink_from_opening() {
    set_clipboard("");
    assert_eq!(rows_in(PLACEHOLDERS, "paste")[0], ("paste".into(), "The clipboard is empty".into()));
}

/// The (title, subtitle) of each quicklinks row for `query`.
fn rows(query: &str) -> Vec<(String, String)> {
    rows_in(QUICKLINKS, query)
}

/// The (title, subtitle) of each quicklinks row for `query`, with `quicklinks` as the file.
fn rows_in(quicklinks: &str, query: &str) -> Vec<(String, String)> {
    let mut launcher = launcher_with(quicklinks);
    launcher.type_text(query);
    launcher
        .results(query)
        .rows
        .into_iter()
        .filter(|row| row.source == "quicklinks")
        .map(|row| (row.title, row.subtitle))
        .collect()
}

fn launcher() -> Launcher {
    launcher_with(QUICKLINKS)
}

fn launcher_with(quicklinks: &str) -> Launcher {
    let mut launcher = Launcher::start();
    std::fs::write(launcher.home.join("quicklinks.json"), quicklinks).unwrap();
    launcher.install_bundled("quicklinks");
    launcher
}
