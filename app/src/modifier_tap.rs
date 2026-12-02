// The double-tap hotkey. A listen-only event tap watches for a double tap of one modifier key
// alone, for a `double:` hotkey.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const SHIFT: u64 = 1 << 17;
const CONTROL: u64 = 1 << 18;
const OPTION: u64 = 1 << 19;
const COMMAND: u64 = 1 << 20;
const MODIFIERS: u64 = CONTROL | OPTION | COMMAND;
/// A modifier held longer than this is not a tap.
const TAP_MAX: Duration = Duration::from_millis(250);
/// The second tap must start this soon after the first one ends.
const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(300);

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
    thread::spawn(|| unsafe {
        // Session tap, head, listen only: key downs, modifier changes, and clicks, which spoil a double tap.
        let mask = (1 << KEY_DOWN) | (1 << FLAGS_CHANGED) | (1 << LEFT_MOUSE_DOWN) | (1 << RIGHT_MOUSE_DOWN);
        let Some(tap) = NonNull::new(CGEventTapCreate(1, 0, 1, mask, on_key, ptr::null_mut())) else {
            return eprintln!("1search: no keyboard event tap for double-tap hotkeys");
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
    // Our own Cmd+V comes back through the tap; it is not typing.
    let ours = unsafe { CGEventGetIntegerValueField(event, EVENT_SOURCE_PID) } == std::process::id() as i64;
    if ours {
        return event;
    }
    on_double_tap(kind, unsafe { CGEventGetFlags(event) });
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

const LEFT_MOUSE_DOWN: u32 = 1;
const RIGHT_MOUSE_DOWN: u32 = 3;
const KEY_DOWN: u32 = 10;
const FLAGS_CHANGED: u32 = 12;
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
