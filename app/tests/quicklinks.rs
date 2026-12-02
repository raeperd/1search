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

const SAVED: &str = r#"{ "quicklinks": [
  { "name": "beta", "link": "https://beta.example/{argument}" },
  { "name": "alpha", "link": "https://alpha.example" },
  { "name": "zeta", "link": "https://zeta.example", "pinned": true, "app": "Firefox" }
] }"#;

#[test]
fn ql_lists_pinned_quicklinks_first_then_by_name() {
    let mut launcher = launcher_with(SAVED);
    launcher.type_text("ql");
    assert_eq!(launcher.results("ql").titles(), ["zeta", "alpha", "beta"]);
    launcher.type_text("ql be");
    assert_eq!(launcher.results("ql be").titles(), ["beta"]);
}

#[test]
fn ql_add_creates_the_file() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("quicklinks");
    launcher.type_text("ql add Rust docs https://docs.rs");
    assert_eq!(launcher.results("ql add Rust docs https://docs.rs").titles(), [r#"Create quicklink "Rust docs""#]);
    launcher.send("enter");
    let saved = saved_when(&launcher, |list| list.len() == 1);
    assert_eq!(saved[0], serde_json::json!({ "name": "Rust docs", "link": "https://docs.rs" }));
}

#[test]
fn ql_add_refuses_a_duplicate_name() {
    let mut launcher = launcher_with(SAVED);
    launcher.type_text("ql add Alpha https://other.example");
    assert_eq!(launcher.results("ql add Alpha https://other.example").titles(), [r#""alpha" already exists"#]);
}

#[test]
fn copy_link_copies_the_link_as_written() {
    let mut launcher = launcher_with(SAVED);
    launcher.type_text("ql beta");
    launcher.results("ql beta");
    launcher.send("action 1");
    launcher.wait_for("the link on the clipboard", |_| clipboard() == "https://beta.example/{argument}");
}

#[test]
fn pin_and_delete_change_the_file() {
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env("NATIVECAST_CONFIRM", "yes"));
    std::fs::write(launcher.home.join("quicklinks.json"), SAVED).unwrap();
    launcher.install_bundled("quicklinks");
    launcher.type_text("ql alpha");
    assert_eq!(launcher.results("ql alpha").rows[0].actions, ["Copy Link", "Pin", "Duplicate", "Delete"]);
    launcher.send("action 2");
    saved_when(&launcher, |list| list[1]["pinned"] == true);
    launcher.type_text("ql beta");
    launcher.results("ql beta");
    launcher.send("action 4");
    saved_when(&launcher, |list| list.len() == 2 && list.iter().all(|item| item["name"] != "beta"));
}

#[test]
fn a_quicklink_with_an_app_can_open_with_the_default_app() {
    let mut launcher = launcher_with(SAVED);
    launcher.type_text("ql zeta");
    assert_eq!(
        launcher.results("ql zeta").rows[0].actions,
        ["Copy Link", "Unpin", "Duplicate", "Delete", "Open With Default App"]
    );
}

/// The saved quicklinks once `check` holds for them.
fn saved_when(launcher: &Launcher, check: impl Fn(&[serde_json::Value]) -> bool) -> Vec<serde_json::Value> {
    let path = launcher.home.join("quicklinks.json");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let list = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|data| data["quicklinks"].as_array().cloned());
        if let Some(list) = list.filter(|list| check(list)) {
            return list;
        }
        assert!(std::time::Instant::now() < deadline, "timed out; quicklinks.json is {text}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
