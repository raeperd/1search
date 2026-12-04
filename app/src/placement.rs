// Where the launcher opens and where a drag left it (saved in position.json next to config.json).

use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSWindow};
use objc2_foundation::NSPoint;
use rune::{DisplayId, DisplayTarget, OverlayPlacement};
use serde_json::{Value, json};

use crate::config;

pub struct Placement {
    display: DisplayId,
    origin: [f32; 2],
    opened: [f32; 2],
    at: [f32; 2],
    scale: f32,
}

impl Placement {
    pub fn choose(cfg: &config::Raw) -> Option<Self> {
        let displays = rune::displays();
        let showing = |x: f32, y: f32| {
            displays.iter().find(move |d| {
                let [l, t, w, h] = d.native_bounds().map(|v| v as f32);
                (l..l + w).contains(&x) && (t..t + h).contains(&y)
            })
        };
        let saved = config::bool_or(cfg, "drag_to_move", false)
            .then(|| serde_json::from_slice::<Value>(&std::fs::read(file()).ok()?).ok())
            .flatten()
            .and_then(|v| Some([v.get("x")?.as_f64()? as f32, v.get("y")?.as_f64()? as f32]));
        let at_saved = saved.and_then(|p| Some((showing(p[0], p[1])?, p)));
        if saved.is_some() && at_saved.is_none() {
            _ = std::fs::remove_file(file());
        }
        let (px, py) = MainThreadMarker::new().and_then(primary_height).map_or((0., 0.), |h| {
            let p = NSEvent::mouseLocation();
            (p.x as f32, (h - p.y) as f32)
        });
        let d = at_saved.map(|(d, _)| d).or_else(|| showing(px, py)).or_else(|| displays.iter().find(|d| d.primary))?;
        let [left, top, width, height] = d.native_bounds().map(|v| v as f32);
        let scale = config::scale(cfg);
        let at = at_saved.map_or([left + (width - 640. * scale) / 2., top + (height - 420. * scale) / 2.], |(_, p)| p);
        Some(Self { display: d.id.clone()?, origin: [left, top], opened: at, at, scale })
    }

    pub fn target(&self, expanded: bool) -> (DisplayTarget, OverlayPlacement) {
        let rect = OverlayPlacement::Rect {
            x: self.at[0] - self.origin[0],
            y: self.at[1] - self.origin[1],
            width: 640. * self.scale,
            height: if expanded { 420. } else { 54. } * self.scale,
        };
        (DisplayTarget::Id(self.display.clone()), rect)
    }

    pub fn resized(&mut self) {
        if let Some(p) = self.dragged() {
            self.at = p;
        }
    }

    pub fn hidden(&self) {
        if let Some([x, y]) = self.dragged() {
            _ = std::fs::write(file(), serde_json::to_vec(&json!({ "x": x, "y": y })).unwrap());
        }
    }

    pub fn top_left(&self) -> [f32; 2] {
        self.at
    }

    fn dragged(&self) -> Option<[f32; 2]> {
        let (win, top) = window()?;
        let f = win.frame();
        let now = [f.origin.x as f32, (top - f.origin.y - f.size.height) as f32];
        (config::bool_or(&config::raw(), "drag_to_move", false)
            && ((now[0] - self.opened[0]).abs() > 1. || (now[1] - self.opened[1]).abs() > 1.))
            .then_some(now)
    }
}

pub fn drag(x: f32, y: f32) {
    if let Some((win, top)) = window() {
        win.setFrameOrigin(NSPoint::new(x as f64, top - y as f64 - win.frame().size.height));
    }
}

fn primary_height(mtm: MainThreadMarker) -> Option<f64> {
    Some(NSScreen::screens(mtm).firstObject()?.frame().size.height)
}

fn window() -> Option<(Retained<NSWindow>, f64)> {
    let mtm = MainThreadMarker::new()?;
    let win = NSApplication::sharedApplication(mtm).windows().iter().find(|w| w.title().to_string() == "1search")?;
    Some((win, primary_height(mtm)?))
}

fn file() -> PathBuf {
    config::path().with_file_name("position.json")
}
