// Snippet keyword expansion. A listen-only keyboard event tap hands each key press to a
// worker thread, which keeps the last typed characters. When they end with a snippet's
// `keyword:`, the worker deletes the keyword with backspaces and pastes the snippet's body.
// Off unless the config has `"snippet_expansion": true`; the tap stays installed so that
// turning the setting on takes effect at once, but ignores every key while it is off.
//
// The same tap watches for a double tap of one modifier key alone, for a `double:` hotkey.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;

use crate::{config, mac};

const MAX_TYPED: usize = 256;
const IDLE_RESET: Duration = Duration::from_secs(15);
const BACKSPACE: u16 = 51;
const ARROWS: [u16; 4] = [123, 124, 125, 126];
const SHIFT: u64 = 1 << 17;
const CONTROL: u64 = 1 << 18;
const OPTION: u64 = 1 << 19;
const COMMAND: u64 = 1 << 20;
const MODIFIERS: u64 = CONTROL | OPTION | COMMAND;
/// A modifier held longer than this is not a tap.
const TAP_MAX: Duration = Duration::from_millis(250);
/// The second tap must start this soon after the first one ends.
const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(300);

struct Key {
    code: u16,
    flags: u64,
    text: String,
}

static KEYS: OnceLock<mpsc::Sender<Key>> = OnceLock::new();
static TAP: OnceLock<usize> = OnceLock::new();
static DOUBLE_TAP: Mutex<Option<DoubleTap>> = Mutex::new(None);

/// The `double:` hotkey: which modifier, what it does, and the taps seen so far.
struct DoubleTap {
    flag: u64,
    action: Box<dyn Fn() + Send>,
    /// The modifiers held after the last modifier change.
    held: u64,
    /// When the modifier went down alone, if no other key has come since.
    down: Option<Instant>,
    /// When the last tap ended, while it waits for a second one.
    tapped: Option<Instant>,
}

/// Runs `action` on a double tap of `modifier` (`cmd`, `option`, `control` or `shift`) on
/// its own; `None` turns the double tap off.
pub fn double_tap(modifier: Option<&str>, action: impl Fn() + Send + 'static) -> Result<(), String> {
    let flag = match modifier {
        None => None,
        Some("cmd") => Some(COMMAND),
        Some("option") => Some(OPTION),
        Some("control") => Some(CONTROL),
        Some("shift") => Some(SHIFT),
        Some(other) => return Err(format!("no modifier {other:?}; use cmd, option, control or shift")),
    };
    *DOUBLE_TAP.lock().unwrap() =
        flag.map(|flag| DoubleTap { flag, action: Box::new(action), held: 0, down: None, tapped: None });
    Ok(())
}

pub fn start() {
    let (keys, received) = mpsc::channel();
    _ = KEYS.set(keys);
    thread::spawn(move || expand(received));
    thread::spawn(|| unsafe {
        // Session tap, head, listen only: key downs, modifier changes, and clicks, which spoil a double tap.
        let mask = (1 << KEY_DOWN) | (1 << FLAGS_CHANGED) | (1 << LEFT_MOUSE_DOWN) | (1 << RIGHT_MOUSE_DOWN);
        let Some(tap) = NonNull::new(CGEventTapCreate(1, 0, 1, mask, on_key, ptr::null_mut())) else {
            return eprintln!("1search: no keyboard event tap for snippet expansion and double-tap hotkeys");
        };
        _ = TAP.set(tap.as_ptr() as usize);
        let source = CFMachPortCreateRunLoopSource(ptr::null(), tap.as_ptr(), 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CGEventTapEnable(tap.as_ptr(), true);
        CFRunLoopRun();
    });
}

/// Runs on the tap's thread for every event it watches: copies what it needs and returns at once.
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
    if ours {
        return event;
    }
    on_double_tap(kind, unsafe { CGEventGetFlags(event) });
    if kind != KEY_DOWN || !config::current().snippet_expansion {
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

/// Counts taps of the double-tap modifier: pressed and released alone, quickly, twice.
fn on_double_tap(kind: u32, flags: u64) {
    let mut double = DOUBLE_TAP.lock().unwrap();
    let Some(double) = double.as_mut() else { return };
    let held = flags & (SHIFT | MODIFIERS);
    let before = std::mem::replace(&mut double.held, held);
    match kind {
        FLAGS_CHANGED if held == double.flag && before == 0 => double.down = Some(Instant::now()),
        FLAGS_CHANGED if held == 0 => {
            let Some(down) = double.down.take().filter(|down| down.elapsed() < TAP_MAX) else { return };
            if double.tapped.take().is_some_and(|tapped| down.duration_since(tapped) < DOUBLE_TAP_WINDOW) {
                (double.action)();
            } else {
                double.tapped = Some(Instant::now());
            }
        }
        // Any other key, or another modifier, spoils the taps so far.
        _ => (double.down, double.tapped) = (None, None),
    }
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

const LEFT_MOUSE_DOWN: u32 = 1;
const RIGHT_MOUSE_DOWN: u32 = 3;
const KEY_DOWN: u32 = 10;
const FLAGS_CHANGED: u32 = 12;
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
