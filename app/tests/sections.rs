// Section headings on an empty or keyword search. Run with scripts/test-e2e.sh sections.

mod support;
use support::*;

fn sections(snapshot: &Snapshot) -> Vec<(&str, Option<&str>)> {
    snapshot.rows.iter().map(|row| (row.title.as_str(), row.section.as_deref())).collect()
}

#[test]
fn an_empty_search_lists_favorites_then_suggestions_and_down_skips_the_heading() {
    let mut launcher = Launcher::start_with(&["Calendar.app"], |command| {
        let file = command.get_envs().find(|(key, _)| *key == "NATIVECAST_CONFIG_FILE").unwrap().1.unwrap();
        std::fs::write(file, r#"{ "favorites": ["Calculator"] }"#).unwrap();
    });
    launcher.send("toggle");
    let snapshot = launcher.results("");
    assert_eq!(sections(&snapshot), [("Calculator", Some("Favorites")), ("Calendar", Some("Suggestions"))]);
    launcher.send("key down");
    assert_eq!(launcher.snapshot().selected, 1);
}

#[test]
fn a_keyword_search_keeps_sections_together_and_a_typed_search_is_flat() {
    let mut launcher = Launcher::start();
    launcher.install(
        "grouped.lua",
        r#"return { keyword = "g", search = function(q) return {
            { title = "a", section = "One" }, { title = "b", section = "Two" }, { title = "c", section = "One" },
        } end }"#,
    );
    launcher.install(
        "plain.lua",
        r#"return { search = function(q) return { { title = "x " .. q, section = "Ignored" } } end }"#,
    );
    launcher.type_text("g it");
    let snapshot = launcher.results("g it");
    assert_eq!(sections(&snapshot), [("a", Some("One")), ("c", Some("One")), ("b", Some("Two"))]);
    launcher.type_text("hello");
    let snapshot = launcher.results("hello");
    assert!(snapshot.rows.iter().all(|row| row.section.is_none()), "{snapshot:?}");
}
