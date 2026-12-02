// Clipboard history: a background thread checks the pasteboard's change count twice a
// second and records each new plain-text copy, newest first, in <data dir>/clipboard.json.
// Extensions read it through `onesearch.clipboard.history()` and `forget(text)`.

use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mlua::{Lua, LuaSerdeExt, Table};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use serde::{Deserialize, Serialize};

const POLL: Duration = Duration::from_millis(500);
const LIMIT: usize = 200;
const LONGEST: usize = 32_000;
/// Types that password managers and other apps add to a copy that should not be kept.
const PRIVATE: [&str; 2] = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];

/// Held while the file is read or rewritten, so the recorder and `forget` do not undo each other
/// and `history` never reads a half-written file.
static FILE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Entry {
    text: String,
    at: u64,
}

pub fn start() {
    thread::spawn(|| {
        let pasteboard = NSPasteboard::generalPasteboard();
        let mut seen = pasteboard.changeCount();
        loop {
            thread::sleep(POLL);
            let count = pasteboard.changeCount();
            if count == seen {
                continue;
            }
            seen = count;
            if let Some(text) = autoreleasepool(|_| copied_text(&pasteboard)) {
                record(text);
            }
        }
    });
}

pub fn install(lua: &Lua, clipboard: &Table) -> mlua::Result<()> {
    clipboard.set(
        "history",
        lua.create_function(|lua, ()| {
            let _file = FILE.lock().unwrap();
            lua.to_value(&load().map_err(mlua::Error::external)?)
        })?,
    )?;
    clipboard.set(
        "forget",
        lua.create_function(|_, text: String| {
            update(|entries| entries.retain(|entry| entry.text != text)).map_err(mlua::Error::external)
        })?,
    )
}

fn copied_text(pasteboard: &NSPasteboard) -> Option<String> {
    let types = pasteboard.types()?;
    if types.iter().any(|kind| PRIVATE.iter().any(|private| kind.to_string() == *private)) {
        return None;
    }
    let text = pasteboard.stringForType(unsafe { NSPasteboardTypeString })?.to_string();
    (!text.is_empty() && text.chars().count() <= LONGEST).then_some(text)
}

fn record(text: String) {
    let result = update(|entries| {
        entries.retain(|entry| entry.text != text);
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        entries.insert(0, Entry { text, at });
        entries.truncate(LIMIT);
    });
    if let Err(error) = result {
        eprintln!("1search: could not save the clipboard history: {error}");
    }
}

/// A file that cannot be read is an error, so a change never writes over it.
fn update(change: impl FnOnce(&mut Vec<Entry>)) -> std::io::Result<()> {
    let _file = FILE.lock().unwrap();
    let mut entries = load()?;
    change(&mut entries);
    save(&entries)
}

fn load() -> std::io::Result<Vec<Entry>> {
    match std::fs::read(path()) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn save(entries: &[Entry]) -> std::io::Result<()> {
    let path = path();
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, serde_json::to_vec(entries)?)
}

fn path() -> PathBuf {
    std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
        .join("clipboard.json")
}
