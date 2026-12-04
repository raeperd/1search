// macOS platform glue: pasteboard read/write, Cmd+V paste, Finder Date Added, and LaunchAgent.

use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF,
};
use objc2_core_foundation::{CFRetained, CFType};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL};
use serde_json::json;

use crate::config;
use crate::extensions::Engine;

const COMMAND: u64 = 1 << 20;
const HID_EVENT_TAP: u32 = 0;
const PRIVATE: [&str; 2] = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"];

/// Replaces the clipboard with `text`: plain text, newline-separated file paths (`"file"`), or a PNG path (`"image"`).
pub fn copy(text: &str, kind: Option<&str>) {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        match kind {
            Some("file") => {
                let urls: Vec<_> = text
                    .lines()
                    .map(|p| ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(p))))
                    .collect();
                pb.writeObjects(&NSArray::from_retained_slice(&urls));
            }
            Some("image") => {
                let png = std::fs::read(text).unwrap_or_default();
                pb.setData_forType(Some(&NSData::with_bytes(&png)), unsafe { NSPasteboardTypePNG });
            }
            _ => _ = pb.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }),
        }
    });
}

/// Waits for the launcher to give up the keyboard, then sends Cmd+V.
pub fn paste() {
    let deadline = Instant::now() + Duration::from_secs(1);
    while dispatch2::run_on_main(|mtm| NSApplication::sharedApplication(mtm).keyWindow().is_some())
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(10));
    }
    for down in [true, false] {
        // Key code 9 is V on an ANSI keyboard.
        let Some(event) = NonNull::new(unsafe { CGEventCreateKeyboardEvent(ptr::null(), 9, down) }) else { return };
        let event = unsafe { CFRetained::from_raw(event) };
        unsafe {
            CGEventSetFlags(&event, COMMAND);
            CGEventPost(HID_EVENT_TAP, &event);
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const c_void, key: u16, down: bool) -> *mut CFType;
    fn CGEventSetFlags(event: &CFType, flags: u64);
    fn CGEventPost(tap: u32, event: &CFType);
}

/// Polls the pasteboard twice a second and forwards each new copy to extensions with a `copied` hook.
pub fn watch_clipboard(engine: Arc<Engine>) {
    thread::spawn(move || {
        let pb = NSPasteboard::generalPasteboard();
        let mut seen = pb.changeCount();
        loop {
            thread::sleep(Duration::from_millis(500));
            let count = pb.changeCount();
            if count == seen {
                continue;
            }
            seen = count;
            if config::raw().get("clipboard_history").and_then(serde_json::Value::as_bool).unwrap_or(true) {
                engine.copied(|| autoreleasepool(|_| read_pasteboard(&pb)));
            }
        }
    });
}

fn read_pasteboard(pb: &NSPasteboard) -> Option<serde_json::Value> {
    if pb.types()?.iter().any(|k| PRIVATE.contains(&k.to_string().as_str())) {
        return None;
    }
    let paths: Vec<String> = pb
        .pasteboardItems()?
        .iter()
        .filter_map(|item| item.stringForType(unsafe { NSPasteboardTypeFileURL }))
        .filter_map(|url| Some(NSURL::URLWithString(&url)?.path()?.to_string()))
        .take(32)
        .collect();
    if !paths.is_empty() {
        return Some(json!({ "text": paths.join("\n"), "kind": "file" }));
    }
    if let Some(text) = pb.stringForType(unsafe { NSPasteboardTypeString }) {
        let text = text.to_string();
        return (!text.is_empty() && text.chars().count() <= 32_000).then(|| json!({ "text": text, "kind": "text" }));
    }
    let (image, png) = match pb.dataForType(unsafe { NSPasteboardTypePNG }) {
        Some(png) => (NSBitmapImageRep::imageRepWithData(&png)?, png),
        None => {
            let image = NSBitmapImageRep::imageRepWithData(&*pb.dataForType(unsafe { NSPasteboardTypeTIFF })?)?;
            let png =
                unsafe { image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
            (image, png)
        }
    };
    let bytes = png.to_vec();
    let hash = bytes.iter().fold(0xcbf29ce484222325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
    let file = config::data_dir().join("clipboard").join(format!("{hash:016x}.png"));
    std::fs::create_dir_all(file.parent()?).ok()?;
    std::fs::write(&file, bytes).ok()?;
    Some(
        json!({ "text": file.display().to_string(), "kind": "image", "size": { "width": image.pixelsWide(), "height": image.pixelsHigh() } }),
    )
}

/// Writes or removes the LaunchAgent plist for `launch_at_login`.
pub fn launch_at_login(on: bool) {
    let dir = std::env::var_os("NATIVECAST_LAUNCH_AGENTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join("Library/LaunchAgents"));
    let file = dir.join("dev.1search.app.plist");
    if !on {
        _ = std::fs::remove_file(file);
        return;
    }
    let exe = std::env::current_exe()
        .expect("own executable")
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
           <key>Label</key><string>dev.1search.app</string>\n\
           <key>ProgramArguments</key><array><string>{exe}</string></array>\n\
           <key>RunAtLoad</key><true/>\n\
         </dict></plist>\n"
    );
    _ = std::fs::create_dir_all(&dir);
    _ = std::fs::write(file, plist);
}

/// Returns `(modified, added)` timestamps in seconds since 1970 via `getattrlist`.
pub fn times(path: &Path) -> Option<(f64, f64)> {
    #[repr(C, packed(4))]
    struct Reply {
        length: u32,
        modified: libc::timespec,
        added: libc::timespec,
    }
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut attr = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_MODTIME | libc::ATTR_CMN_ADDEDTIME,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let zero = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let mut reply = Reply { length: 0, modified: zero, added: zero };
    let ok = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut attr).cast(),
            (&raw mut reply).cast(),
            std::mem::size_of::<Reply>(),
            0,
        )
    };
    let secs = |t: libc::timespec| t.tv_sec as f64 + t.tv_nsec as f64 / 1e9;
    (ok == 0 && reply.length as usize == std::mem::size_of::<Reply>())
        .then(|| (secs(reply.modified), secs(reply.added)))
}
