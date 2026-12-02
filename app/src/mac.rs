// The macOS calls behind `onesearch.window`, `onesearch.paste`, `onesearch.dictionary`
// and `onesearch.mac`, and the one place that writes the clipboard. Coordinates are
// points with the origin at the top-left of the primary display, as the Accessibility
// API uses; AppKit's bottom-left screen frames are flipped to match.

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString,
    NSRunningApplication, NSScreen, NSWorkspace,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRange, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
use objc2_foundation::{NSArray, NSData, NSRect, NSString, NSURL};

pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct ListedWindow {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub pid: i32,
}

pub struct MenuItem {
    /// The menu titles down to the item, joined with ` > `.
    pub path: String,
    pub shortcut: Option<String>,
    pub element: MenuElement,
}

/// A menu item as an Accessibility element, opaque outside this module.
pub struct MenuElement(CFRetained<CFType>);

pub struct Window {
    pub app: String,
    pub title: String,
    pub frame: Frame,
}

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

/// The focused window of the frontmost app.
pub fn frontmost() -> Option<Window> {
    let (app, window) = front_window()?;
    Some(Window {
        app: app.localizedName().map(|name| name.to_string()).unwrap_or_default(),
        title: title(&window),
        frame: frame(&window)?,
    })
}

/// On-screen windows of regular apps, front to back.
pub fn list() -> Vec<ListedWindow> {
    let mut apps = HashMap::new();
    on_screen()
        .into_iter()
        .filter_map(|(id, pid)| {
            let (app, windows) = apps
                .entry(pid)
                .or_insert_with(|| {
                    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
                        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)?;
                    Some((app.localizedName()?.to_string(), windows_of(pid)))
                })
                .as_ref()?;
            // A window the app does not list in AXWindows is no window the user can focus.
            let (_, window) = windows.iter().find(|(window_id, _)| *window_id == id)?;
            Some(ListedWindow { id, app: app.clone(), title: title(window), pid })
        })
        .collect()
}

/// Raises the window with this id and makes its app frontmost; true when both took.
pub fn focus(id: u32) -> bool {
    let Some((_, pid)) = on_screen().into_iter().find(|(window_id, _)| *window_id == id) else { return false };
    let Some((_, window)) = windows_of(pid).into_iter().find(|(window_id, _)| *window_id == id) else {
        return false;
    };
    let Some(app) = app_element(pid) else { return false };
    // Activate first, then raise: activating afterwards would bring the app's previous main window forward.
    let frontmost =
        unsafe { AXUIElementSetAttributeValue(&app, &CFString::from_str("AXFrontmost"), CFBoolean::new(true)) == 0 };
    let raised = unsafe { AXUIElementPerformAction(&window, &CFString::from_str("AXRaise")) == 0 };
    frontmost && raised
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

/// The macOS Dictionary definition of `word`, or None when it has none.
pub fn define(word: &str) -> Option<String> {
    let range = CFRange { location: 0, length: word.encode_utf16().count() as isize };
    let definition = NonNull::new(unsafe { DCSCopyTextDefinition(ptr::null(), &CFString::from_str(word), range) })?;
    Some(unsafe { CFRetained::from_raw(definition) }.to_string())
}

/// The frontmost app's menu bar commands: enabled leaf items, without the Apple menu.
pub fn menu_items() -> Vec<MenuItem> {
    let pid =
        autoreleasepool(|_| NSWorkspace::sharedWorkspace().frontmostApplication().map(|app| app.processIdentifier()));
    let Some(bar) = pid.and_then(app_element).and_then(|app| attribute(&app, "AXMenuBar")) else { return Vec::new() };
    let mut items = Vec::new();
    // The first menu bar item is the Apple menu.
    for top in elements(&bar, "AXChildren").into_iter().skip(1) {
        collect_menu(&top, &title(&top), &mut items);
    }
    items
}

/// Clicks a menu item from `menu_items`; true when the app took the click.
pub fn press_menu(item: &MenuElement) -> bool {
    unsafe { AXUIElementPerformAction(&item.0, &CFString::from_str("AXPress")) == 0 }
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
    let window = attribute(&*app_element(app.processIdentifier())?, "AXFocusedWindow")?;
    Some((app, window))
}

fn app_element(pid: i32) -> Option<CFRetained<CFType>> {
    Some(unsafe { CFRetained::from_raw(NonNull::new(AXUIElementCreateApplication(pid))?) })
}

/// Window ids and owner pids of the on-screen windows in the normal layer, front to back.
fn on_screen() -> Vec<(u32, i32)> {
    let options = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(info) = CGWindowListCopyWindowInfo(options, 0) else { return Vec::new() };
    (0..info.count())
        .filter_map(|index| {
            let entry = unsafe { &*info.value_at_index(index).cast::<CFDictionary>() };
            let number = |key: &str| {
                let value = unsafe { entry.value((&*CFString::from_str(key) as *const CFString).cast()) };
                unsafe { value.cast::<CFNumber>().as_ref() }?.as_i64()
            };
            (number("kCGWindowLayer")? == 0)
                .then_some((number("kCGWindowNumber")? as u32, number("kCGWindowOwnerPID")? as i32))
        })
        .collect()
}

/// The app's windows as Accessibility elements, with their window ids.
fn windows_of(pid: i32) -> Vec<(u32, CFRetained<CFType>)> {
    let Some(app) = app_element(pid) else { return Vec::new() };
    elements(&app, "AXWindows")
        .into_iter()
        .filter_map(|window| {
            let mut id = 0;
            (unsafe { _AXUIElementGetWindow(&window, &mut id) } == 0).then_some((id, window))
        })
        .collect()
}

/// Adds the enabled leaf items under `item`, a menu bar item or a menu item, to `items`.
fn collect_menu(item: &CFType, path: &str, items: &mut Vec<MenuItem>) {
    // A menu item's child, when it has one, is its submenu.
    for menu in elements(item, "AXChildren") {
        for child in elements(&menu, "AXChildren") {
            let name = title(&child);
            let enabled = attribute(&child, "AXEnabled")
                .and_then(|enabled| enabled.downcast::<CFBoolean>().ok())
                .is_some_and(|enabled| enabled.as_bool());
            // Separators have no title.
            if name.is_empty() || !enabled {
                continue;
            }
            let path = format!("{path} > {name}");
            if elements(&child, "AXChildren").is_empty() {
                items.push(MenuItem { shortcut: shortcut(&child), path, element: MenuElement(child) });
            } else {
                collect_menu(&child, &path, items);
            }
        }
    }
}

/// A menu item's key equivalent as the menus show it, such as `⇧⌘E`.
fn shortcut(item: &CFType) -> Option<String> {
    let key = attribute(item, "AXMenuItemCmdChar")?.downcast::<CFString>().ok()?.to_string();
    let modifiers = attribute(item, "AXMenuItemCmdModifiers")
        .and_then(|modifiers| modifiers.downcast::<CFNumber>().ok())
        .and_then(|modifiers| modifiers.as_i64())
        .unwrap_or(0);
    // Accessibility's bits: 1 Shift, 2 Option, 4 Control, 8 no Command.
    let symbols = [(4, '⌃', true), (2, '⌥', true), (1, '⇧', true), (8, '⌘', false)];
    let held: String =
        symbols.iter().filter(|(bit, _, set)| (modifiers & bit != 0) == *set).map(|(_, symbol, _)| symbol).collect();
    (!key.is_empty()).then(|| held + &key)
}

/// The elements in an array attribute, such as `AXChildren`.
fn elements(element: &CFType, name: &str) -> Vec<CFRetained<CFType>> {
    let Some(array) = attribute(element, name).and_then(|array| array.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    (0..array.count())
        .map(|index| unsafe { CFRetained::retain(NonNull::from(&*array.value_at_index(index).cast::<CFType>())) })
        .collect()
}

fn title(window: &CFType) -> String {
    attribute(window, "AXTitle")
        .and_then(|title| title.downcast::<CFString>().ok())
        .map(|title| title.to_string())
        .unwrap_or_default()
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

const COMMAND: u64 = 1 << 20;
const HID_EVENT_TAP: u32 = 0;
const AX_POINT: u32 = 1;
const AX_SIZE: u32 = 2;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateKeyboardEvent(source: *const c_void, key: u16, down: bool) -> *mut CFType;
    fn CGEventSetFlags(event: &CFType, flags: u64);
    fn CGEventPost(tap: u32, event: &CFType);
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn DCSCopyTextDefinition(dictionary: *const c_void, text: &CFString, range: CFRange) -> *mut CFString;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementCopyAttributeValue(element: &CFType, attribute: &CFString, value: *mut *const CFType) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *mut CFType;
    fn AXUIElementPerformAction(element: &CFType, action: &CFString) -> i32;
    /// Private, but the only way from an Accessibility window to its window id; window switchers rely on it.
    fn _AXUIElementGetWindow(element: &CFType, id: *mut u32) -> i32;
    fn AXValueGetValue(value: &CFType, kind: u32, out: *mut c_void) -> u8;
}
