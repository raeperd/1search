// The launcher's state as the `snapshot` control command prints it: one line of JSON. The test
// harness includes this file too (`app/tests/support/mod.rs`), so the tests read what the app writes.
// `scripts/verify-hotkey-focus.sh` greps that line, so the keys keep their names and their order.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub status: String,
    /// Counts status changes, so a test can tell a repeated status from a new one.
    pub status_events: u64,
    /// Counts the runs that ended, failed or not: a row's `run` callback or an app row's action.
    pub runs_finished: u64,
    /// The text of the search field, with the text an input method is still composing.
    pub query: String,
    pub composing: bool,
    pub searching: bool,
    pub visible: bool,
    /// Whether the launcher has key focus; none while it is hidden.
    pub active: Option<bool>,
    pub rows: Vec<Row>,
    pub selected: usize,
    /// The selected entry of the open ⌘K action menu.
    pub menu: Option<usize>,
    /// Whether the status bar shows the ⌘K Actions hint.
    pub actions_hint: bool,
    /// The window and text scale from the config's `size`, as of the last show.
    pub scale: f32,
    /// Whether the menu bar item exists.
    pub menu_bar: bool,
    /// Whether the list shows; false while a compact launcher is just its search field.
    pub expanded: bool,
    /// Where each heading (`heading-<section>`) and row (`row-<index>`) was last laid out: x, y, width, height.
    pub layout: HashMap<String, [f32; 4]>,
    /// The launcher's top-left in global points, as it last opened.
    pub position: Option<[f32; 2]>,
    /// Whether the settings window is open.
    pub settings_open: bool,
    /// Whether the settings window leads with the first run's Welcome section.
    pub welcome: bool,
    /// The palette the last frame drew: "dark" or "light".
    pub theme: String,
    /// The registered global shortcut, as the config names it.
    pub hotkey: Option<String>,
    /// The loaded extensions, by name.
    pub extensions: Vec<Extension>,
    /// The registered search hotkeys' accelerators.
    pub hotkeys: Vec<String>,
    /// The config file as the app last loaded it; empty when it is missing or does not parse.
    pub config: serde_json::Map<String, serde_json::Value>,
    /// The notes window; none while it is closed.
    pub notes_window: Option<NotesWindow>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NotesWindow {
    /// The open note's name; empty for a new note that has no name yet.
    pub note: String,
    /// The switcher's rows as last drawn; none while the switcher is closed.
    pub switcher: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Row {
    pub source: String,
    pub title: String,
    pub subtitle: String,
    /// The image the row shows: the file an extension named, or an application once its icon is drawn.
    pub icon: Option<String>,
    /// The titles of the row's extra actions.
    pub actions: Vec<String>,
    /// What the list is sorted by, highest first.
    pub score: f64,
    /// The heading the row is listed under, on an empty or keyword search.
    pub section: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Extension {
    pub name: String,
    /// Ships with the app, rather than a user extension.
    pub bundled: bool,
}
