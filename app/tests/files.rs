// The bundled file search extension. Run with scripts/test-e2e.sh files.
// Looks for the Downloads folder, which every home folder has and Spotlight already knows.
// Asserts on rows only: pressing Enter would open a real Finder window.

mod support;

use support::*;

#[test]
fn the_keyword_lists_matching_files_in_the_home_folder() {
    let rows = files("file Downloads");
    assert!(rows.len() <= 20, "{rows:?}");
    assert_eq!(rows.first(), Some(&("Downloads".to_string(), "~".to_string())), "{rows:?}");
}

#[test]
fn an_ordinary_search_lists_a_few_files_under_the_apps() {
    let rows = files("Downloads");
    assert!(rows.len() <= 5, "{rows:?}");
    assert!(rows.contains(&("Downloads".to_string(), "~".to_string())), "{rows:?}");
}

/// The (title, subtitle) rows the files extension lists for `query`.
fn files(query: &str) -> Vec<(String, String)> {
    let mut launcher = Launcher::start();
    launcher.install_bundled("files");
    launcher.type_text(query);
    launcher
        .results(query)
        .rows
        .into_iter()
        .filter(|row| row.source == "files")
        .map(|row| (row.title, row.subtitle))
        .collect()
}
