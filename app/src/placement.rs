// Where the launcher opens, and where a drag left it (saved as position.json next to config.json).

use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSWindow};
use objc2_foundation::NSPoint;
use rune::{DisplayId, DisplayTarget, OverlayPlacement};
use serde::{Deserialize, Serialize};

use crate::config::Config;

const COMPACT_HEIGHT: f32 = 54.;

pub struct Placement {
    display: DisplayId,
    origin: [f32; 2],
    opened: [f32; 2],
    frame: [f32; 4],
    compact_height: f32,
}

#[derive(Serialize, Deserialize)]
struct Position {
    x: f32,
    y: f32,
}

impl Placement {
    /// Opens where a drag left the launcher, or centered on the display holding the pointer.
    pub fn choose(config: &Config) -> Option<Placement> {
        let displays = rune::displays();
        let showing = |x: f32, y: f32| {
            displays.iter().find(move |d| {
                let [l, t, w, h] = d.native_bounds().map(|v| v as f32);
                (l..l + w).contains(&x) && (t..t + h).contains(&y)
            })
        };
        let saved: Option<Position> =
            config.drag_to_move.then(|| serde_json::from_slice(&std::fs::read(file()).ok()?).ok()).flatten();
        let at_saved = saved.as_ref().and_then(|at| Some((showing(at.x, at.y)?, at)));
        if saved.is_some() && at_saved.is_none() {
            _ = std::fs::remove_file(file());
        }
        let (px, py) = pointer().unwrap_or((0., 0.));
        let display =
            at_saved.map(|(d, _)| d).or_else(|| showing(px, py)).or_else(|| displays.iter().find(|d| d.primary))?;
        let [left, top, width, height] = display.native_bounds().map(|v| v as f32);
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

    pub fn target(&self, expanded: bool) -> (DisplayTarget, OverlayPlacement) {
        let [x, y, width, height] = self.frame;
        let height = if expanded { height } else { self.compact_height };
        (DisplayTarget::Id(self.display.clone()), OverlayPlacement::Rect { x, y, width, height })
    }

    pub fn resized(&mut self) {
        if let Some(Position { x, y }) = self.dragged() {
            (self.frame[0], self.frame[1]) = (x - self.origin[0], y - self.origin[1]);
        }
    }

    pub fn hidden(&self) {
        if let Some(now) = self.dragged() {
            _ = std::fs::write(file(), serde_json::to_vec(&now).unwrap());
        }
    }

    pub fn top_left(&self) -> [f32; 2] {
        [self.origin[0] + self.frame[0], self.origin[1] + self.frame[1]]
    }

    fn dragged(&self) -> Option<Position> {
        let (window, top) = window()?;
        let f = window.frame();
        let now = Position { x: f.origin.x as f32, y: (top - f.origin.y - f.size.height) as f32 };
        (crate::config::current().drag_to_move
            && ((now.x - self.opened[0]).abs() > 1. || (now.y - self.opened[1]).abs() > 1.))
            .then_some(now)
    }
}

/// Moves the launcher's window to `(x, y)` in global top-left points, for the `drag` control command.
pub fn drag(x: f32, y: f32) {
    if let Some((window, top)) = window() {
        window.setFrameOrigin(NSPoint::new(x as f64, top - y as f64 - window.frame().size.height));
    }
}

fn primary_height(mtm: MainThreadMarker) -> Option<f64> {
    Some(NSScreen::screens(mtm).firstObject()?.frame().size.height)
}

fn pointer() -> Option<(f32, f32)> {
    let top = primary_height(MainThreadMarker::new()?)?;
    let p = NSEvent::mouseLocation();
    Some((p.x as f32, (top - p.y) as f32))
}

fn window() -> Option<(Retained<NSWindow>, f64)> {
    let mtm = MainThreadMarker::new()?;
    let win = NSApplication::sharedApplication(mtm).windows().iter().find(|w| w.title().to_string() == "1search")?;
    Some((win, primary_height(mtm)?))
}

fn file() -> PathBuf {
    crate::config::path().with_file_name("position.json")
}
