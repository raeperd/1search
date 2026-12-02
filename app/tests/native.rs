mod support;
use support::*;

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Installs an extension whose row runs `body`, picks it, and returns what `body` wrote to `out`.
fn run(launcher: &mut Launcher, body: &str) -> String {
    let out = launcher.home.join("out");
    launcher.install(
        "native.lua",
        &format!(
            r#"local function write(text) local f = io.open("{}", "w") f:write(text) f:close() end
            return {{ keyword = "native", search = function()
                return {{ {{ title = "go", run = function() {body} end }} }}
            end }}"#,
            out.display()
        ),
    );
    launcher.send("toggle");
    launcher.type_text("native go");
    launcher.listed("go");
    launcher.send("enter");
    launcher.wait_for("the run callback to write", |_| out.exists());
    std::fs::read_to_string(out).unwrap()
}

#[test]
fn set_frame_moves_the_frontmost_window_inside_its_screen() {
    let mut launcher = Launcher::start();
    let _window = TestWindow::open(&launcher.home, "native-frame");
    let written = run(
        &mut launcher,
        r#"
        assert(onesearch.mac.trusted(), "no Accessibility permission")
        local s = onesearch.window.screen()
        local moved = onesearch.window.set_frame(s.x + 40, s.y + 30, 500, 360)
        local w = onesearch.window.frontmost()
        write(string.format("%s|%s|%s|%g %g %g %g|%d", w.app, w.title, tostring(moved),
            w.x - s.x, w.y - s.y, w.w, w.h, #onesearch.window.screens()))
        "#,
    );
    let fields: Vec<&str> = written.split('|').collect();
    assert_eq!(fields[..4], ["osascript", "native-frame", "true", "40 30 500 360"], "{written}");
    assert!(fields[4].parse::<u32>().unwrap() >= 1, "{written}");
}

#[test]
fn list_shows_both_windows_and_focus_brings_the_back_one_to_front() {
    let mut launcher = Launcher::start();
    let back = TestWindow::open(&launcher.home, "native-back");
    let front = TestWindow::open(&launcher.home, "native-front");
    let written = run(
        &mut launcher,
        r#"
        local found = {}
        for _, w in ipairs(onesearch.window.list()) do
            if w.title == "native-back" or w.title == "native-front" then
                found[#found + 1] = w.title .. ":" .. w.pid .. ":" .. w.app
                if w.title == "native-back" then back = w.id end
            end
        end
        write(table.concat(found, ",") .. "|" .. tostring(onesearch.window.focus(back)))
        "#,
    );
    let (back_pid, front_window_pid) = (back.0.id(), front.0.id());
    assert_eq!(
        written,
        format!("native-front:{front_window_pid}:osascript,native-back:{back_pid}:osascript|true"),
        "front to back, then focus"
    );
    wait_until("the back window's app to be in front", || front_pid() == back_pid);
}

#[test]
fn paste_types_the_text_into_the_frontmost_window() {
    let mut launcher = Launcher::start();
    let window = TestWindow::open(&launcher.home, "native-paste");
    run(&mut launcher, r#"onesearch.paste("pasted by 1search") write("done")"#);
    wait_until("the text to arrive", || window.text() == "pasted by 1search");
}

#[test]
fn a_typed_snippet_keyword_expands_when_the_config_allows_it() {
    let launcher = Launcher::start_with_config(r#"{ "snippet_expansion": true }"#);
    write_snippet(&launcher);
    let window = TestWindow::open(&launcher.home, "native-expand");
    window.keystroke("hi ZQsig");
    wait_until("the keyword to expand", || window.text() == "hi Best regards,\nRae");
}

#[test]
fn a_typed_snippet_keyword_stays_when_expansion_is_off() {
    let launcher = Launcher::start();
    write_snippet(&launcher);
    let window = TestWindow::open(&launcher.home, "native-no-expand");
    window.keystroke("hi zqsig");
    wait_until("the typing to arrive", || window.text() == "hi zqsig");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(window.text(), "hi zqsig");
}

fn write_snippet(launcher: &Launcher) {
    std::fs::create_dir_all(launcher.home.join("snippets")).unwrap();
    std::fs::write(
        launcher.home.join("snippets/signature.md"),
        "---\nname: Signature\nkeyword: zqsig\n---\nBest regards,\nRae\n",
    )
    .unwrap();
}

#[test]
fn define_finds_a_common_word_and_not_a_made_up_one() {
    let mut launcher = Launcher::start();
    launcher.install(
        "define.lua",
        r#"return { search = function(q)
            local found = onesearch.dictionary.define("apple")
            local missing = onesearch.dictionary.define("qzxvbnmwk")
            return { { title = tostring(found ~= nil and found:lower():find("fruit") ~= nil) .. " " .. tostring(missing) } }
        end }"#,
    );
    launcher.type_text("x");
    launcher.listed("true nil");
}

#[test]
fn menu_lists_the_front_apps_commands_and_enter_clicks_one() {
    let mut launcher = Launcher::start();
    launcher.install_bundled("menu");
    let window = TestWindow::open(&launcher.home, "native-menu");
    set_clipboard("from the menu");
    launcher.send("toggle");
    launcher.type_text("menu paste");
    let snapshot = launcher.listed("Paste");
    assert_eq!(snapshot.rows[0].subtitle, "Edit > Paste  ⌘V");
    launcher.send("enter");
    wait_until("the menu item to paste", || window.text() == "from the menu");
}

#[test]
fn a_double_tap_of_the_hotkey_modifier_toggles_the_launcher() {
    let mut launcher = Launcher::start_with_config(r#"{ "hotkey": "double:control" }"#);
    assert!(!launcher.snapshot().visible);
    // The hotkey is set up a moment after start, so tap again until it shows.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !launcher.snapshot().visible {
        assert!(Instant::now() < deadline, "a double tap did not show the launcher");
        tap_control_twice(&launcher.home, 0.05);
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[test]
fn two_taps_too_far_apart_do_not_toggle_the_launcher() {
    let mut launcher = Launcher::start_with_config(r#"{ "hotkey": "double:control" }"#);
    tap_control_twice(&launcher.home, 0.6);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!launcher.snapshot().visible);
}

/// Taps Control alone twice, `gap` seconds apart, as modifier-change events from another process.
fn tap_control_twice(dir: &Path, gap: f64) {
    let script = dir.join("tap.js");
    std::fs::write(
        &script,
        format!(
            r#"ObjC.import('CoreGraphics');
function tap() {{
  for (const flags of [{control}, 0]) {{
    const event = $.CGEventCreateKeyboardEvent(null, 59, flags != 0);
    $.CGEventSetType(event, 12);
    $.CGEventSetFlags(event, flags);
    $.CGEventPost(0, event);
    delay(0.03);
  }}
}}
tap(); delay({gap}); tap();"#,
            control = 1 << 18
        ),
    )
    .unwrap();
    assert!(Command::new("osascript").args(["-l", "JavaScript"]).arg(&script).status().unwrap().success());
}
