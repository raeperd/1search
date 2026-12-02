// Where a dragged launcher was left: its top-left in global top-left points, kept next to the
// config file so the next show opens it there.

use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSScreen};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Position {
    x: f32,
    y: f32,
}

pub fn load() -> Option<(f32, f32)> {
    let position: Position = serde_json::from_slice(&std::fs::read(file()).ok()?).ok()?;
    Some((position.x, position.y))
}

pub fn save((x, y): (f32, f32)) {
    _ = std::fs::write(file(), serde_json::to_vec(&Position { x, y }).unwrap());
}

pub fn forget() {
    _ = std::fs::remove_file(file());
}

/// The launcher window's top-left as AppKit has it now, after any drag.
pub fn current() -> Option<(f32, f32)> {
    let main_thread = MainThreadMarker::new()?;
    let window = NSApplication::sharedApplication(main_thread)
        .windows()
        .iter()
        .find(|window| window.title().to_string() == "1search")?;
    // AppKit counts up from the bottom of the primary display, the first screen.
    let primary = NSScreen::screens(main_thread).firstObject()?.frame();
    let frame = window.frame();
    Some((frame.origin.x as f32, (primary.size.height - frame.origin.y - frame.size.height) as f32))
}

fn file() -> PathBuf {
    crate::config::path().with_file_name("position.json")
}
