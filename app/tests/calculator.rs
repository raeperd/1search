// The bundled calculator extension, loaded from app/extensions/calculator.
// Run with scripts/test-e2e.sh calculator.

mod support;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use support::*;

fn launcher_with_calculator() -> Launcher {
    let mut launcher = Launcher::start();
    let staged = launcher.home.join("calculator");
    std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/extensions/calculator"), &staged).unwrap();
    launcher.move_in(&staged, "calculator");
    launcher
}

fn calculator_rows(snapshot: &Snapshot) -> Vec<(&str, &str)> {
    snapshot
        .rows
        .iter()
        .filter(|row| row.source == "calculator")
        .map(|row| (row.title.as_str(), row.subtitle.as_str()))
        .collect()
}

#[test]
fn arithmetic_shows_the_result_and_enter_copies_it() {
    let saved = clipboard();
    let mut launcher = launcher_with_calculator();
    launcher.type_text("(3 + 4)*2");
    assert_eq!(calculator_rows(&launcher.listed("14")), [("14", "(3 + 4) × 2")]);
    launcher.send("enter");
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard() != "14" && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(100));
    }
    let copied = clipboard();
    set_clipboard(&saved);
    assert_eq!(copied, "14");
}

#[test]
fn a_percent_phrase_is_calculated() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("12% of 80");
    assert_eq!(calculator_rows(&launcher.listed("9.6")), [("9.6", "12% of 80")]);
}

#[test]
fn a_unit_conversion_is_calculated() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("5 km to mi");
    assert_eq!(calculator_rows(&launcher.listed("3.106855961 mi")), [("3.106855961 mi", "5 km to mi")]);
}

#[test]
fn a_plain_word_shows_no_calculator_row() {
    let mut launcher = launcher_with_calculator();
    launcher.type_text("calendar");
    let snapshot = launcher.listed("Calendar");
    assert!(calculator_rows(&snapshot).is_empty(), "{snapshot:?}");
}

/// Serves the same exchange rates, per US dollar, to every request; returns the URL.
fn serve_rates() -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            _ = stream.read(&mut [0; 4096]).unwrap();
            let body = r#"{"result":"success","rates":{"USD":1,"KRW":1400,"EUR":0.8,"JPY":150}}"#;
            let response =
                format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    format!("http://127.0.0.1:{port}/latest")
}

fn launcher_with_rates_url(url: &str) -> Launcher {
    Launcher::start_with_config(&serde_json::json!({ "rates_url": url }).to_string())
}

#[test]
fn currencies_convert_with_fetched_rates() {
    let mut launcher = launcher_with_rates_url(&serve_rates());
    launcher.install_bundled("calculator");
    for (query, title, subtitle) in [
        ("100 usd to krw", "140000.00 KRW", "100 USD to KRW · rates under an hour old"),
        ("€50 to usd", "62.50 USD", "50 EUR to USD · rates under an hour old"),
        ("1500 jpy in usd", "10.00 USD", "1500 JPY to USD · rates under an hour old"),
    ] {
        launcher.type_text(query);
        assert_eq!(calculator_rows(&launcher.listed(title)), [(title, subtitle)]);
    }
}

#[test]
fn stored_rates_are_used_when_the_fetch_fails() {
    // Nothing listens on a port that was bound and dropped.
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut launcher = launcher_with_rates_url(&format!("http://127.0.0.1:{closed}/latest"));
    let three_days_ago = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() - 3 * 86400;
    std::fs::create_dir_all(launcher.data()).unwrap();
    std::fs::write(
        launcher.data().join("calculator.json"),
        serde_json::json!({ "rates": { "fetched": three_days_ago, "rates": { "USD": 1, "KRW": 1400 } } }).to_string(),
    )
    .unwrap();
    launcher.install_bundled("calculator");
    launcher.type_text("₩14000 to usd");
    assert_eq!(calculator_rows(&launcher.listed("10.00 USD")), [("10.00 USD", "14000 KRW to USD · rates 3 days old")]);
}
