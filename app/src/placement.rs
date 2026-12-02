// Where the launcher opens, and where a drag left it: the top-left of a dragged launcher, in
// global top-left points, is kept next to the config file so the next show opens it there.

use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSScreen};
use rune::{DisplayId, DisplayTarget, OverlayPlacement};
use serde::{Deserialize, Serialize};

use crate::config::Config;

/// The height of a compact launcher, just its search field.
const COMPACT_HEIGHT: f32 = 54.;

/// The display the launcher opened on and its frame there.
pub struct Placement {
    display: DisplayId,
    /// The display's top-left, in global points.
    origin: [f32; 2],
    /// The full launcher from the display's top-left: x, y, width, height.
    frame: [f32; 4],
    /// The height of the compact launcher.
    compact: f32,
}

impl Placement {
    /// Where the launcher opens: where a drag left it, or else the middle of the display the pointer is on.
    pub fn open(config: &Config) -> Option<Placement> {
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
        let saved = config
            .drag_to_move
            .then(|| serde_json::from_slice(&std::fs::read(file()).ok()?).ok())
            .flatten()
            .map(|Position { x, y }| (x, y));
        let at_saved = saved.and_then(|(x, y)| Some((showing(x, y)?, (x, y))));
        if saved.is_some() && at_saved.is_none() {
            _ = std::fs::remove_file(file());
        }
        let display = at_saved.map(|(display, _)| display).or_else(|| showing(x as f32, y as f32));
        let display = display.or_else(|| displays.iter().find(|display| display.primary))?;
        let [left, top, width, height] = display.native_bounds().map(|bound| bound as f32);
        let scale = config.size.scale();
        let (w, h) = (640. * scale, 420. * scale);
        let (x, y) = match at_saved {
            Some((_, (x, y))) => (x - left, y - top),
            None => ((width - w) / 2., (height - h) / 2.),
        };
        Some(Placement {
            display: display.id.clone()?,
            origin: [left, top],
            frame: [x, y, w, h],
            compact: COMPACT_HEIGHT * scale,
        })
    }

    /// What to hand Rune to put the launcher there. A compact launcher is the top of the full
    /// one, so growing keeps the field in place.
    pub fn target(&self, expanded: bool) -> (DisplayTarget, OverlayPlacement) {
        let [x, y, width, height] = self.frame;
        let height = if expanded { height } else { self.compact };
        (DisplayTarget::Id(self.display.clone()), OverlayPlacement::Rect { x, y, width, height })
    }

    /// Moves the frame to where a drag left the launcher, so placing it again keeps it there.
    pub fn follow(&mut self) {
        if let Some((x, y)) = self.dragged() {
            (self.frame[0], self.frame[1]) = (x - self.origin[0], y - self.origin[1]);
        }
    }

    /// Keeps where a drag left the launcher, for the next `open`.
    pub fn remember(&self) {
        if let Some((x, y)) = self.dragged() {
            _ = std::fs::write(file(), serde_json::to_vec(&Position { x, y }).unwrap());
        }
    }

    /// The top-left the launcher opened at or was last placed at, in global points.
    pub fn position(&self) -> [f32; 2] {
        [self.origin[0] + self.frame[0], self.origin[1] + self.frame[1]]
    }

    /// Where the launcher is now, in global points, when `drag_to_move` is on and it was dragged
    /// away from where it was placed.
    fn dragged(&self) -> Option<(f32, f32)> {
        let main_thread = MainThreadMarker::new()?;
        let window = NSApplication::sharedApplication(main_thread)
            .windows()
            .iter()
            .find(|window| window.title().to_string() == "1search")?;
        // AppKit counts up from the bottom of the primary display, the first screen.
        let primary = NSScreen::screens(main_thread).firstObject()?.frame();
        let frame = window.frame();
        let now = (frame.origin.x as f32, (primary.size.height - frame.origin.y - frame.size.height) as f32);
        let moved =
            (now.0 - self.origin[0] - self.frame[0]).abs() > 1. || (now.1 - self.origin[1] - self.frame[1]).abs() > 1.;
        (moved && crate::config::current().drag_to_move).then_some(now)
    }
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
