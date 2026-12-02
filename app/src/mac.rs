// The macOS calls behind `onesearch.window` and `onesearch.mac`. Coordinates are
// points with the origin at the top-left of the primary display, as the
// Accessibility API uses; AppKit's bottom-left screen frames are flipped to match.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace};
use objc2_core_foundation::{CFRetained, CFString, CFType, CGPoint, CGSize};
use objc2_foundation::NSRect;

pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct Window {
    pub app: String,
    pub title: String,
    pub frame: Frame,
}

/// True when this process has Accessibility permission.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// The focused window of the frontmost app.
pub fn frontmost() -> Option<Window> {
    let (app, window) = front_window()?;
    Some(Window {
        app: app.localizedName().map(|name| name.to_string()).unwrap_or_default(),
        title: attribute(&window, "AXTitle")
            .and_then(|title| title.downcast::<CFString>().ok())
            .map(|title| title.to_string())
            .unwrap_or_default(),
        frame: frame(&window)?,
    })
}

/// Moves and resizes the focused window of the frontmost app; true when the window took both.
pub fn set_frame(frame: Frame) -> bool {
    let Some((_, window)) = front_window() else {
        return false;
    };
    let position = CGPoint { x: frame.x, y: frame.y };
    let size = CGSize { width: frame.w, height: frame.h };
    // Position first, so a window shrinking at the screen edge is not clamped by its old place.
    set(&window, "AXPosition", AX_POINT, &position) && set(&window, "AXSize", AX_SIZE, &size)
}

/// The usable area of the display the frontmost window is on, or of the primary display without one.
pub fn screen() -> Option<Frame> {
    let mut displays = displays();
    let index = front_window()
        .and_then(|(_, window)| frame(&window))
        .map(|f| (f.x + f.w / 2., f.y + f.h / 2.))
        .and_then(|(x, y)| displays.iter().position(|(f, _)| x >= f.x && x < f.x + f.w && y >= f.y && y < f.y + f.h))
        .unwrap_or(0);
    (index < displays.len()).then(|| displays.swap_remove(index).1)
}

/// The usable areas of every display, without the menu bar and Dock, primary first.
pub fn screens() -> Vec<Frame> {
    displays().into_iter().map(|(_, visible)| visible).collect()
}

/// Each display's full and usable frame. NSScreen is main-thread only, and lists the
/// primary display first, with its bottom-left corner at the origin.
fn displays() -> Vec<(Frame, Frame)> {
    dispatch2::run_on_main(|mtm| {
        let screens = NSScreen::screens(mtm);
        let primary_height = screens.iter().next().map_or(0., |screen| screen.frame().size.height);
        let flip = |r: NSRect| Frame {
            x: r.origin.x,
            y: primary_height - r.origin.y - r.size.height,
            w: r.size.width,
            h: r.size.height,
        };
        screens.iter().map(|screen| (flip(screen.frame()), flip(screen.visibleFrame()))).collect()
    })
}

/// The frontmost app and its focused window.
fn front_window() -> Option<(Retained<NSRunningApplication>, CFRetained<CFType>)> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let element = unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(app.processIdentifier()))?) };
    let window = attribute(&element, "AXFocusedWindow")?;
    Some((app, window))
}

fn frame(window: &CFType) -> Option<Frame> {
    let mut position = CGPoint { x: 0., y: 0. };
    let mut size = CGSize { width: 0., height: 0. };
    let read = |name, kind, out: *mut c_void| {
        attribute(window, name).is_some_and(|value| unsafe { AXValueGetValue(&value, kind, out) != 0 })
    };
    (read("AXPosition", AX_POINT, (&raw mut position).cast()) && read("AXSize", AX_SIZE, (&raw mut size).cast()))
        .then_some(Frame { x: position.x, y: position.y, w: size.width, h: size.height })
}

fn attribute(element: &CFType, name: &str) -> Option<CFRetained<CFType>> {
    let mut value = ptr::null();
    let error = unsafe { AXUIElementCopyAttributeValue(element, &CFString::from_str(name), &mut value) };
    if error != 0 {
        return None;
    }
    NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
}

fn set<T>(element: &CFType, name: &str, kind: u32, value: &T) -> bool {
    let Some(value) = NonNull::new(unsafe { AXValueCreate(kind, (value as *const T).cast()) }) else {
        return false;
    };
    let value = unsafe { CFRetained::from_raw(value) };
    unsafe { AXUIElementSetAttributeValue(element, &CFString::from_str(name), &value) == 0 }
}

const AX_POINT: u32 = 1;
const AX_SIZE: u32 = 2;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementCopyAttributeValue(element: &CFType, attribute: &CFString, value: *mut *const CFType) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *mut CFType;
    fn AXValueGetValue(value: &CFType, kind: u32, out: *mut c_void) -> u8;
}
