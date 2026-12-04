// The macOS calls behind `onesearch.paste` and the settings window's permission check, and the
// one place that writes the clipboard.

use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{self, NonNull};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString};
use objc2_core_foundation::{CFRetained, CFType};
use objc2_foundation::{NSArray, NSData, NSString, NSURL};

/// What `copy` puts on the clipboard.
pub enum Clip<'a> {
    Text(&'a str),
    /// File paths, one per line; apps that take files receive the files.
    Files(&'a str),
    Png(&'a [u8]),
}

/// True when this process has Accessibility permission.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Replaces what is on the clipboard.
pub fn copy(clip: Clip) {
    // Callers run on long-lived threads without an autorelease pool of their own.
    autoreleasepool(|_| {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        match clip {
            Clip::Text(text) => {
                pasteboard.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
            }
            Clip::Files(paths) => {
                let urls: Vec<_> = paths
                    .lines()
                    .map(|path| ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(path))))
                    .collect();
                pasteboard.writeObjects(&NSArray::from_retained_slice(&urls));
            }
            Clip::Png(png) => {
                pasteboard.setData_forType(Some(&NSData::with_bytes(png)), unsafe { NSPasteboardTypePNG });
            }
        }
    });
}

/// Pastes what is on the clipboard into the app in front: waits for the launcher to give up the
/// keyboard, then sends Cmd+V. Hiding the launcher is the caller's job, because only the UI can.
pub fn paste() {
    let deadline = Instant::now() + Duration::from_secs(1);
    while dispatch2::run_on_main(|mtm| NSApplication::sharedApplication(mtm).keyWindow().is_some())
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(10));
    }
    // Key code 9 is V on an ANSI keyboard.
    press(9, COMMAND);
}

/// Presses and releases the key with this virtual key code, holding the modifier `flags`.
pub fn press(code: u16, flags: u64) {
    for down in [true, false] {
        let Some(event) = NonNull::new(unsafe { CGEventCreateKeyboardEvent(ptr::null(), code, down) }) else { return };
        let event = unsafe { CFRetained::from_raw(event) };
        unsafe {
            CGEventSetFlags(&event, flags);
            CGEventPost(HID_EVENT_TAP, &event);
        }
    }
}

const COMMAND: u64 = 1 << 20;
const HID_EVENT_TAP: u32 = 0;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const c_void, key: u16, down: bool) -> *mut CFType;
    fn CGEventSetFlags(event: &CFType, flags: u64);
    fn CGEventPost(tap: u32, event: &CFType);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

/// When `path` was last modified and its Date Added, which macOS sets when it is created in or
/// moved into its folder, as Finder shows them: in seconds since 1970.
pub fn times(path: &Path) -> Option<(f64, f64)> {
    #[repr(C, packed(4))]
    struct Reply {
        length: u32,
        modified: libc::timespec,
        added: libc::timespec,
    }
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut wanted = libc::attrlist {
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
    // SAFETY: both pointers are to live values, and the buffer size is the reply's size.
    let status = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut wanted).cast(),
            (&raw mut reply).cast(),
            std::mem::size_of::<Reply>(),
            0,
        )
    };
    let seconds = |time: libc::timespec| time.tv_sec as f64 + time.tv_nsec as f64 / 1e9;
    (status == 0 && reply.length as usize == std::mem::size_of::<Reply>())
        .then(|| (seconds(reply.modified), seconds(reply.added)))
}
