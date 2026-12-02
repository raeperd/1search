// Clipboard history: a background thread checks the pasteboard's change count twice a
// second and records each new copy of plain text, files or an image, newest first, in
// <data dir>/clipboard.json. An image is saved as <data dir>/clipboard/<hash>.png, and its file is
// deleted when its entry leaves the history.
// Extensions read it through `onesearch.clipboard.history()`, `forget(text)`, `pin(text, pinned)`,
// and put an entry from `history()` back with `copy(entry)` or `paste(entry)`. `files()` names what
// the history keeps in the data folder, for a backup to leave out.
// Setting `clipboard_history` to false in the config stops recording and hides the history.

use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mlua::{Lua, LuaSerdeExt, Table};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_foundation::{NSDictionary, NSURL};
use serde::{Deserialize, Serialize};

use crate::config;
use crate::mac::{self, Clip};

const POLL: Duration = Duration::from_millis(500);
const LIMIT: usize = 200;
const LONGEST: usize = 32_000;
/// The most files one copy records.
const MOST_FILES: usize = 32;
/// Types that password managers and other apps add to a copy that should not be kept.
const PRIVATE: [&str; 2] = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];

/// Everything the history keeps, by name in the data folder: its list, and its folder of copied
/// images, where the `clip` extension keeps its colour swatches too.
const LIST: &str = "clipboard.json";
const FOLDER: &str = "clipboard";

/// Held while the file is read or rewritten, so the recorder and `forget` do not undo each other
/// and `history` never reads a half-written file.
static FILE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Entry {
    /// The text, the files' paths one per line, or the image's PNG file. `forget` and `pin` name an
    /// entry by it.
    text: String,
    #[serde(default)]
    kind: Kind,
    /// An image's size in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<Size>,
    at: u64,
    /// Listed first, never moved by a new copy and never dropped by the limit.
    #[serde(default)]
    pinned: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Text,
    File,
    Image,
}

#[derive(Serialize, Deserialize)]
struct Size {
    width: isize,
    height: isize,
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
            if !enabled() {
                continue;
            }
            if let Some(entry) = autoreleasepool(|_| copied(&pasteboard)) {
                record(entry);
            }
        }
    });
}

pub fn install(lua: &Lua, clipboard: &Table) -> mlua::Result<()> {
    clipboard.set("files", lua.create_function(|_, ()| Ok([LIST, FOLDER]))?)?;
    clipboard.set(
        "history",
        lua.create_function(|lua, ()| {
            if !enabled() {
                return lua.create_table().map(mlua::Value::Table);
            }
            let _file = FILE.lock().unwrap();
            let mut entries = load().map_err(mlua::Error::external)?;
            entries.sort_by_key(|entry| !entry.pinned);
            lua.to_value(&entries)
        })?,
    )?;
    clipboard.set(
        "pin",
        lua.create_function(|_, (text, pinned): (String, bool)| {
            update(|entries| {
                entries.iter_mut().filter(|entry| entry.text == text).for_each(|entry| entry.pinned = pinned)
            })
            .map_err(mlua::Error::external)
        })?,
    )?;
    clipboard.set(
        "forget",
        lua.create_function(|_, text: String| {
            update(|entries| entries.retain(|entry| entry.text != text)).map_err(mlua::Error::external)
        })?,
    )?;
    clipboard.set(
        "copy",
        lua.create_function(|lua, entry: mlua::Value| {
            put(lua.from_value(entry)?);
            Ok(())
        })?,
    )?;
    clipboard.set(
        "paste",
        lua.create_function(|lua, entry: mlua::Value| {
            let entry = lua.from_value(entry)?;
            if let Some(events) = crate::native_api::EVENTS.get() {
                _ = events.send_blocking(crate::Event::Hide);
            }
            put(entry);
            mac::paste();
            Ok(())
        })?,
    )
}

/// Puts an entry from `history()` on the pasteboard: files as file references, an image as PNG
/// data, text as text.
fn put(Entry { text, kind, .. }: Entry) {
    match kind {
        Kind::Text => mac::copy(Clip::Text(&text)),
        Kind::File => mac::copy(Clip::Files(&text)),
        Kind::Image => mac::copy(Clip::Png(&std::fs::read(&text).unwrap_or_default())),
    }
}

fn copied(pasteboard: &NSPasteboard) -> Option<Entry> {
    let types = pasteboard.types()?;
    if types.iter().any(|kind| PRIVATE.iter().any(|private| kind.to_string() == *private)) {
        return None;
    }
    // Finder puts each copied file on an item of its own, as a file URL.
    let paths: Vec<String> = pasteboard
        .pasteboardItems()?
        .iter()
        .filter_map(|item| item.stringForType(unsafe { NSPasteboardTypeFileURL }))
        .filter_map(|url| Some(NSURL::URLWithString(&url)?.path()?.to_string()))
        .take(MOST_FILES)
        .collect();
    let entry = |text, kind, size| Some(Entry { text, kind, size, at: 0, pinned: false });
    if !paths.is_empty() {
        return entry(paths.join("\n"), Kind::File, None);
    }
    if let Some(text) = pasteboard.stringForType(unsafe { NSPasteboardTypeString }) {
        let text = text.to_string();
        if text.is_empty() || text.chars().count() > LONGEST {
            return None;
        }
        return entry(text, Kind::Text, None);
    }
    // Screenshots come as PNG, and many apps copy images as TIFF only.
    let (image, png) = match pasteboard.dataForType(unsafe { NSPasteboardTypePNG }) {
        Some(png) => (NSBitmapImageRep::imageRepWithData(&png)?, png),
        None => {
            let image = NSBitmapImageRep::imageRepWithData(&*pasteboard.dataForType(unsafe { NSPasteboardTypeTIFF })?)?;
            let png =
                unsafe { image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
            (image, png)
        }
    };
    let bytes = png.to_vec();
    // FNV-1a, so the same image always gets the same file and stays one entry.
    let hash =
        bytes.iter().fold(0xcbf29ce484222325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3));
    let file = config::data_dir().join(FOLDER).join(format!("{hash:016x}.png"));
    std::fs::create_dir_all(file.parent()?).ok()?;
    std::fs::write(&file, bytes).ok()?;
    let size = Size { width: image.pixelsWide(), height: image.pixelsHigh() };
    entry(file.display().to_string(), Kind::Image, Some(size))
}

fn record(Entry { text, kind, size, .. }: Entry) {
    let result = update(|entries| {
        let known = entries.iter().position(|entry| entry.text == text);
        // Pasting a file entry as plain text copies its paths as text; that stays the file entry.
        let (kind, size) = match known {
            Some(index) if kind == Kind::Text => (entries[index].kind, entries[index].size.take()),
            _ => (kind, size),
        };
        if known.is_some_and(|index| entries[index].pinned) {
            return;
        }
        entries.retain(|entry| entry.text != text);
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        entries.insert(0, Entry { text, kind, size, at, pinned: false });
        let mut unpinned = 0;
        entries.retain(|entry| {
            unpinned += usize::from(!entry.pinned);
            entry.pinned || unpinned <= LIMIT
        });
    });
    if let Err(error) = result {
        eprintln!("1search: could not save the clipboard history: {error}");
    }
}

/// A file that cannot be read is an error, so a change never writes over it.
fn update(change: impl FnOnce(&mut Vec<Entry>)) -> std::io::Result<()> {
    let _file = FILE.lock().unwrap();
    let mut entries = load()?;
    let images: Vec<String> =
        entries.iter().filter(|entry| entry.kind == Kind::Image).map(|entry| entry.text.clone()).collect();
    change(&mut entries);
    for image in images.iter().filter(|image| !entries.iter().any(|entry| entry.text == **image)) {
        _ = std::fs::remove_file(image);
    }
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

/// `clipboard_history` in the config file, true unless it says false.
fn enabled() -> bool {
    config::raw().get("clipboard_history").and_then(serde_json::Value::as_bool).unwrap_or(true)
}

fn path() -> PathBuf {
    config::data_dir().join(LIST)
}
