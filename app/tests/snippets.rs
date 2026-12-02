// The bundled snippets extension, loaded from app/extensions/snippets.
// Run with scripts/test-e2e.sh snippets.

mod support;

use support::*;

fn launcher_with_snippets(snippets: &[(&str, &str)]) -> Launcher {
    let mut launcher = Launcher::start();
    let dir = launcher.home.join("snippets");
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in snippets {
        std::fs::write(dir.join(file), text).unwrap();
    }
    launcher.install_bundled("snippets");
    launcher
}

fn snippet_rows(snapshot: &Snapshot) -> Vec<(&str, &str)> {
    snapshot
        .rows
        .iter()
        .filter(|row| row.source == "snippets")
        .map(|row| (row.title.as_str(), row.subtitle.as_str()))
        .collect()
}

#[test]
fn a_name_match_is_listed_with_the_first_line() {
    let mut launcher =
        launcher_with_snippets(&[("Email Signature.md", "Best regards,\nRae"), ("Address.txt", "1 Main Street")]);
    launcher.type_text("sig");
    let snapshot = launcher.listed("Email Signature");
    assert_eq!(snippet_rows(&snapshot), [("Email Signature", "Best regards,")]);
}

#[test]
fn copy_to_clipboard_copies_the_body_with_the_clipboard_filled_in() {
    let saved = clipboard();
    set_clipboard("the old clip");
    let mut launcher =
        launcher_with_snippets(&[("reply.md", "---\nname: \"Quick Reply\"\n---\nYou said: {clipboard} {unknown}")]);
    launcher.type_text("quick");
    let snapshot = launcher.listed("Quick Reply");
    assert_eq!(snapshot.rows[0].actions, ["Copy to Clipboard"]);
    launcher.send("action 1");
    let expected = "You said: the old clip {unknown}";
    wait_until("the body to be copied", || clipboard() == expected);
    set_clipboard(&saved);
}

#[test]
fn text_after_the_name_fills_the_argument_and_enter_pastes_it() {
    let saved = clipboard();
    let mut launcher = launcher_with_snippets(&[("sig.txt", "Thanks {argument name=\"who\"}!{cursor}")]);
    let window = TestWindow::open(&launcher.home, "snippets-paste");
    launcher.send("toggle");
    launcher.type_text("sig");
    launcher.listed("sig who…");
    launcher.type_text("sig Alice");
    let snapshot = launcher.results("sig Alice");
    assert_eq!(snippet_rows(&snapshot), [("sig", "Thanks Alice!{cursor}")]);
    launcher.send("enter");
    wait_until("the body to be pasted", || window.text() == "Thanks Alice!");
    set_clipboard(&saved);
}

#[test]
fn a_snippet_includes_another_ones_body() {
    let saved = clipboard();
    let mut launcher =
        launcher_with_snippets(&[("Signature.txt", "Best regards"), ("Reply.txt", "Got it.\n{snippet:Signature}")]);
    launcher.type_text("reply");
    launcher.listed("Reply");
    launcher.send("action 1");
    wait_until("the body to be copied", || clipboard() == "Got it.\nBest regards");
    set_clipboard(&saved);
}

#[test]
fn the_keyword_finds_a_snippet_by_a_word_in_its_body() {
    let mut launcher = launcher_with_snippets(&[("Greeting.md", "Hello from the launcher"), ("Bye.md", "See you")]);
    launcher.type_text("snip launcher");
    let snapshot = launcher.results("snip launcher");
    assert_eq!(snippet_rows(&snapshot), [("Greeting", "Hello from the launcher")]);
}
