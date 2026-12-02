// Snippet keyword expansion. A listen-only keyboard event tap hands each key press to a
// worker thread, which keeps the last typed characters. When they end with a snippet's
// `keyword:`, the worker deletes the keyword with backspaces and pastes the snippet's body.
// Off unless the config has `"snippet_expansion": true`; the tap stays installed so that
// turning the setting on takes effect at once, but ignores every key while it is off.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::sync::{OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;

use crate::{config, mac};

const MAX_TYPED: usize = 256;
const IDLE_RESET: Duration = Duration::from_secs(15);
const BACKSPACE: u16 = 51;
const ARROWS: [u16; 4] = [123, 124, 125, 126];
const MODIFIERS: u64 = (1 << 18) | (1 << 19) | (1 << 20); // Control, Option, Command.

struct Key {
    code: u16,
    flags: u64,
    text: String,
}

static KEYS: OnceLock<mpsc::Sender<Key>> = OnceLock::new();
static TAP: OnceLock<usize> = OnceLock::new();

pub fn start() {
    let (keys, received) = mpsc::channel();
    _ = KEYS.set(keys);
    thread::spawn(move || expand(received));
    thread::spawn(|| unsafe {
        // Session tap, head, listen only, key down events.
        let Some(tap) = NonNull::new(CGEventTapCreate(1, 0, 1, 1 << 10, on_key, ptr::null_mut())) else {
            return eprintln!("1search: no keyboard event tap for snippet expansion");
        };
        _ = TAP.set(tap.as_ptr() as usize);
        let source = CFMachPortCreateRunLoopSource(ptr::null(), tap.as_ptr(), 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap.as_ptr(), true);
        CFRunLoopRun();
    });
}

/// Runs on the tap's thread for every key press: copies what it needs and returns at once.
extern "C" fn on_key(_: *mut c_void, kind: u32, event: *mut c_void, _: *mut c_void) -> *mut c_void {
    // macOS turns a tap off when it thinks the tap is too slow; turn it back on.
    if kind == TAP_DISABLED_BY_TIMEOUT || kind == TAP_DISABLED_BY_USER_INPUT {
        if let Some(&tap) = TAP.get() {
            unsafe { CGEventTapEnable(tap as *mut c_void, true) };
        }
        return event;
    }
    // Our own backspaces and Cmd+V come back through the tap; they are not typing.
    let ours = unsafe { CGEventGetIntegerValueField(event, EVENT_SOURCE_PID) } == std::process::id() as i64;
    if ours || !config::current().snippet_expansion {
        return event;
    }
    let mut text = [0u16; 8];
    let mut length = 0;
    let key = unsafe {
        CGEventKeyboardGetUnicodeString(event, text.len(), &mut length, text.as_mut_ptr());
        Key {
            code: CGEventGetIntegerValueField(event, KEYBOARD_EVENT_KEYCODE) as u16,
            flags: CGEventGetFlags(event),
            text: String::from_utf16_lossy(&text[..length]),
        }
    };
    if let Some(keys) = KEYS.get() {
        _ = keys.send(key);
    }
    event
}

fn expand(keys: mpsc::Receiver<Key>) {
    let mut typed = String::new();
    let mut last: Option<(Instant, i32)> = None;
    for key in keys {
        // This thread lives long and has no autorelease pool of its own.
        let app = autoreleasepool(|_| {
            NSWorkspace::sharedWorkspace().frontmostApplication().map_or(0, |app| app.processIdentifier())
        });
        let fresh = last.is_some_and(|(at, pid)| at.elapsed() < IDLE_RESET && pid == app);
        last = Some((Instant::now(), app));
        let reset =
            unsafe { IsSecureEventInputEnabled() } != 0 || key.flags & MODIFIERS != 0 || ARROWS.contains(&key.code);
        if !fresh || reset {
            typed.clear();
        }
        if reset {
            continue;
        }
        if key.code == BACKSPACE {
            typed.pop();
            continue;
        }
        typed.push_str(&key.text);
        while typed.chars().count() > MAX_TYPED {
            typed.remove(0);
        }
        let lower = typed.to_lowercase();
        let Some((keyword, body)) = snippets()
            .into_iter()
            .filter(|(keyword, _)| lower.ends_with(&keyword.to_lowercase()))
            .max_by_key(|(keyword, _)| keyword.chars().count())
        else {
            continue;
        };
        typed.clear();
        for _ in keyword.chars() {
            mac::press(BACKSPACE, 0);
        }
        mac::paste(&body);
    }
}

/// The (keyword, body) of every snippet whose front matter has a `keyword:` line.
fn snippets() -> Vec<(String, String)> {
    let dir = std::env::var_os("NATIVECAST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".1search"))
        .join("snippets");
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            path.extension().filter(|ext| *ext == "txt" || *ext == "md")?;
            let text = std::fs::read_to_string(path).ok()?;
            let rest = text.strip_prefix("---")?.trim_start_matches('\r').strip_prefix('\n')?;
            let (front, body) = rest.split_once("\n---")?;
            // As in the snippets extension, the body starts on the line after the closing `---`.
            let body = body.trim_start_matches('\r').strip_prefix('\n').unwrap_or(body);
            let keyword = front.lines().find_map(|line| line.strip_prefix("keyword:"))?.trim();
            let keyword = keyword.strip_prefix('"').and_then(|k| k.strip_suffix('"')).unwrap_or(keyword);
            (!keyword.is_empty()).then(|| (keyword.to_string(), body.to_string()))
        })
        .collect()
}

const KEYBOARD_EVENT_KEYCODE: u32 = 9;
const EVENT_SOURCE_PID: u32 = 41;
const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

type TapCallback = extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events: u64,
        callback: TapCallback,
        user_info: *mut c_void,
    ) -> *mut c_void;
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
    fn CGEventKeyboardGetUnicodeString(event: *mut c_void, max: usize, length: *mut usize, text: *mut u16);
    fn CGEventGetIntegerValueField(event: *mut c_void, field: u32) -> i64;
    fn CGEventGetFlags(event: *mut c_void) -> u64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFMachPortCreateRunLoopSource(allocator: *const c_void, port: *mut c_void, order: isize) -> *mut c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}
