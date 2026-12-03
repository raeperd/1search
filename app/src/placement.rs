// Where the launcher opens, and where a drag left it: the top-left of a dragged launcher, in
// global top-left points, is kept next to the config file so the next show opens it there.
// The launcher says what happened to it (`choose` on showing, `resized`, `hidden`); whether that
// was a drag, and whether to keep it, is decided here.

use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSScreen, NSWindow};
use objc2_foundation::NSPoint;
use rune::{DisplayId, DisplayTarget, OverlayPlacement};
use serde::{Deserialize, Serialize};

use crate::config::Config;

/// The height of a compact launcher, just its search field.
const COMPACT_HEIGHT: f32 = 54.;

/// The display the launcher opens on and its frame there.
pub struct Placement {
    display: DisplayId,
    /// The display's top-left, in global points.
    origin: [f32; 2],
    /// The top-left the launcher opened at, in global points. A drag is measured from here.
    opened: [f32; 2],
    /// The full launcher where it was last placed, from the display's top-left: x, y, width, height.
    frame: [f32; 4],
    compact_height: f32,
}

impl Placement {
    /// Chooses where the launcher opens: where a drag left it, or else the middle of the display the pointer is on.
    pub fn choose(config: &Config) -> Option<Placement> {
        // AppKit's own centring sits higher. Rune does not say where the pointer is, so find its display here.
        let (x, y) = pointer();
        let displays = rune::displays();
        let showing = |x: f32, y: f32| {
            displays.iter().find(move |display| {
                let [left, top, width, height] = display.native_bounds().map(|bound| bound as f32);
                (left..left + width).contains(&x) && (top..top + height).contains(&y)
            })
        };
        // A dragged launcher opens where it was left, unless no display shows that spot any more.
        let saved: Option<Position> =
            config.drag_to_move.then(|| serde_json::from_slice(&std::fs::read(file()).ok()?).ok()).flatten();
        let at_saved = saved.as_ref().and_then(|at| Some((showing(at.x, at.y)?, at)));
        if saved.is_some() && at_saved.is_none() {
            _ = std::fs::remove_file(file());
        }
        let display = at_saved.map(|(display, _)| display).or_else(|| showing(x as f32, y as f32));
        let display = display.or_else(|| displays.iter().find(|display| display.primary))?;
        let [left, top, width, height] = display.native_bounds().map(|bound| bound as f32);
        let scale = config.size.scale();
        let (w, h) = (640. * scale, 420. * scale);
        let (x, y) = match at_saved {
            Some((_, at)) => (at.x - left, at.y - top),
            None => ((width - w) / 2., (height - h) / 2.),
        };
        Some(Placement {
            display: display.id.clone()?,
            origin: [left, top],
            opened: [left + x, top + y],
            frame: [x, y, w, h],
            compact_height: COMPACT_HEIGHT * scale,
        })
    }

    /// What to hand Rune to put the launcher there. A compact launcher is the top of the full
    /// one, so growing keeps the field in place.
    pub fn target(&self, expanded: bool) -> (DisplayTarget, OverlayPlacement) {
        let [x, y, width, height] = self.frame;
        let height = if expanded { height } else { self.compact_height };
        (DisplayTarget::Id(self.display.clone()), OverlayPlacement::Rect { x, y, width, height })
    }

    /// The launcher grew to the full one or shrank to its search field: `target` is now where a
    /// drag left it.
    pub fn resized(&mut self) {
        if let Some(Position { x, y }) = self.dragged() {
            (self.frame[0], self.frame[1]) = (x - self.origin[0], y - self.origin[1]);
        }
    }

    /// The launcher hid, or the app is quitting: the next `choose` opens it where a drag left it.
    pub fn hidden(&self) {
        if let Some(now) = self.dragged() {
            _ = std::fs::write(file(), serde_json::to_vec(&now).unwrap());
        }
    }

    /// The top-left the launcher opened at or was last placed at, in global points.
    pub fn top_left(&self) -> [f32; 2] {
        [self.origin[0] + self.frame[0], self.origin[1] + self.frame[1]]
    }

    /// Where the launcher is now, in global points, when `drag_to_move` is on and it was dragged
    /// away from where it opened.
    fn dragged(&self) -> Option<Position> {
        let (window, top) = window()?;
        let frame = window.frame();
        let now = Position { x: frame.origin.x as f32, y: (top - frame.origin.y - frame.size.height) as f32 };
        (crate::config::current().drag_to_move
            && ((now.x - self.opened[0]).abs() > 1. || (now.y - self.opened[1]).abs() > 1.))
            .then_some(now)
    }
}

/// Moves the launcher's window as a drag of its search bar does, so its top-left is here in
/// global points. The `drag` control command's.
pub fn drag(x: f32, y: f32) {
    if let Some((window, top)) = window() {
        window.setFrameOrigin(NSPoint::new(x as f64, top - y as f64 - window.frame().size.height));
    }
}

/// The launcher's window, and the height of the primary display: AppKit counts up from the
/// bottom of that display, the first screen.
fn window() -> Option<(Retained<NSWindow>, f64)> {
    let main_thread = MainThreadMarker::new()?;
    let window = NSApplication::sharedApplication(main_thread)
        .windows()
        .iter()
        .find(|window| window.title().to_string() == "1search")?;
    Some((window, NSScreen::screens(main_thread).firstObject()?.frame().size.height))
}

#[derive(Serialize, Deserialize)]
struct Position {
    x: f32,
    y: f32,
}

fn file() -> PathBuf {
    crate::config::path().with_file_name("position.json")
}

/// The mouse pointer in global top-left points, the space `rune::Display::native_bounds` uses on macOS.
fn pointer() -> (f64, f64) {
    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const std::ffi::c_void) -> *const std::ffi::c_void;
        fn CGEventGetLocation(event: *const std::ffi::c_void) -> CGPoint;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *const std::ffi::c_void);
    }
    // SAFETY: an event made without a source only reads the current pointer, and is released once read.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return (0., 0.);
        }
        let CGPoint { x, y } = CGEventGetLocation(event);
        CFRelease(event);
        (x, y)
    }
}
