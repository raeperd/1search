// The clipboard recorder: a background thread checks the pasteboard's change count twice a second
// and hands each new copy of plain text, files or an image to the extensions that have a `copied`
// hook. An image is first saved as <data dir>/clipboard/<hash>.png. The bundled `clipboard`
// extension keeps the history; it puts an entry back with `onesearch.clipboard.write(text, kind)`
// or `onesearch.paste(text, kind)`.
// Setting `clipboard_history` to false in the config stops the recorder.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_foundation::{NSDictionary, NSURL};
use serde_json::json;

use crate::config;
use crate::extensions::Engine;

const POLL: Duration = Duration::from_millis(500);
const LONGEST: usize = 32_000;
/// The most files one copy records.
const MOST_FILES: usize = 32;
/// Types that password managers and other apps add to a copy that should not be kept.
const PRIVATE: [&str; 2] = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];

pub fn start(engine: Arc<Engine>) {
    thread::spawn(move || {
        let pasteboard = NSPasteboard::generalPasteboard();
        let mut seen = pasteboard.changeCount();
        loop {
            thread::sleep(POLL);
            let count = pasteboard.changeCount();
            if count == seen {
                continue;
            }
            seen = count;
            if config::raw().get("clipboard_history").and_then(serde_json::Value::as_bool).unwrap_or(true) {
                engine.copied(|| autoreleasepool(|_| copied(&pasteboard)));
            }
        }
    });
}

/// What is on the pasteboard, as the `copied` hook gets it: `text` is the text, the files' paths one
/// per line, or the PNG file an image was saved as, whose `size` is in pixels.
fn copied(pasteboard: &NSPasteboard) -> Option<serde_json::Value> {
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
    if !paths.is_empty() {
        return Some(json!({ "text": paths.join("\n"), "kind": "file" }));
    }
    if let Some(text) = pasteboard.stringForType(unsafe { NSPasteboardTypeString }) {
        let text = text.to_string();
        if text.is_empty() || text.chars().count() > LONGEST {
            return None;
        }
        return Some(json!({ "text": text, "kind": "text" }));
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
    let file = config::data_dir().join("clipboard").join(format!("{hash:016x}.png"));
    std::fs::create_dir_all(file.parent()?).ok()?;
    std::fs::write(&file, bytes).ok()?;
    let size = json!({ "width": image.pixelsWide(), "height": image.pixelsHigh() });
    Some(json!({ "text": file.display().to_string(), "kind": "image", "size": size }))
}
