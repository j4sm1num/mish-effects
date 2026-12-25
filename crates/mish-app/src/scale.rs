// SPDX-License-Identifier: GPL-3.0-only
//! How large the interface is drawn.
//!
//! A window keeps its size on the screen when the scale changes, so it has room for fewer
//! points: 1440×900 at 300 % are 480×300, in which no panel can be used. The scale that is
//! chosen is therefore drawn only as far as the window leaves [`ROOM`], and comes back when
//! the window gets larger.

use crate::settings::{SCALE_MAX, SCALE_MIN, Settings};
use egui::{Context, Vec2, ViewportCommand, vec2};
use std::collections::HashMap;
use std::path::Path;

/// The smallest window in which everything can be used, in points.
pub const ROOM: Vec2 = vec2(800.0, 500.0);

/// What menus and the keys go through.
pub const STEPS: [f32; 9] = [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0];

/// The largest scale that leaves room in a window of this size, measured at 100 %. In steps
/// of 5 %, for else everything would creep while the window is made larger.
pub fn largest(window: Vec2) -> f32 {
    let most = (window.x / ROOM.x).min(window.y / ROOM.y);
    ((most * 20.0 + 0.01).floor() / 20.0).clamp(SCALE_MIN, SCALE_MAX)
}

/// The next step up or down from `now`, not beyond `most`.
pub fn step(now: f32, up: bool, most: f32) -> f32 {
    let near = 0.005;
    let next = if up {
        STEPS.iter().find(|s| **s > now + near)
    } else {
        STEPS.iter().rev().find(|s| **s < now - near)
    };
    let next = next.copied().unwrap_or(now);
    if up { next.min(most.max(now)) } else { next }
}

pub fn percent(scale: f32) -> i64 {
    (scale * 100.0).round() as i64
}

/// Draw at the scale that is wanted, or the largest there is room for. Gives the latter.
pub fn fit(ctx: &Context, wanted: f32) -> f32 {
    let zoom = ctx.zoom_factor();
    let most = largest(ctx.viewport_rect().size() * zoom);
    let scale = wanted.min(most);
    if (scale - zoom).abs() > 1e-3 {
        ctx.set_zoom_factor(scale);
        // It is given in points, and must stay the same on the screen. The command is carried
        // out with the scale that this frame still has.
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(ROOM / zoom));
    }
    most
}

/// A context for the window, at the scale the last one was closed with. The window's size is
/// kept in points: at another scale it would open larger or smaller than it was, and a little
/// smaller with every start.
pub fn context(settings: Option<&Path>) -> Context {
    let ctx = Context::default();
    // What eframe does for a context of its own.
    ctx.set_embed_viewports(false);
    if let Some(n) = std::num::NonZeroUsize::new(2) {
        ctx.options_mut(|o| o.max_passes = n);
    }
    if let Some(scale) = settings.and_then(kept) {
        // Not with `set_zoom_factor`, which waits for the first frame: the window comes before.
        ctx.options_mut(|o| o.zoom_factor = scale);
    }
    ctx
}

/// The scale in eframe's file, before eframe reads it: that happens after the window is made.
fn kept(file: &Path) -> Option<f32> {
    let text = std::fs::read_to_string(file).ok()?;
    let all: HashMap<String, String> = ron::from_str(&text).ok()?;
    // Without the window's size there is nothing to agree with.
    all.get("window")?;
    Some(Settings::from_json(all.get(crate::settings::KEY)?).drawn_scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_leaves_room_for_the_panels() {
        for (window, most) in [
            ([800.0, 500.0], 1.0),
            ([1440.0, 900.0], 1.8),
            ([1512.0, 860.0], 1.7),
            ([1920.0, 1080.0], 2.15),
            ([3840.0, 2160.0], 3.0),
            // Smaller than it should ever be.
            ([300.0, 200.0], 1.0),
        ] {
            let got = largest(window.into());
            assert!((got - most).abs() < 1e-4, "{window:?}: {got}");
            assert!(window[0] / got >= 799.0 || got == 1.0);
        }
    }

    #[test]
    fn steps_go_through_all_scales_and_stop_at_the_room() {
        let mut s = 1.0;
        let mut seen = vec![s];
        while step(s, true, 3.0) > s {
            s = step(s, true, 3.0);
            seen.push(s);
        }
        assert_eq!(seen, STEPS);
        assert_eq!(step(1.5, true, 1.6), 1.6);
        assert_eq!(step(1.6, true, 1.6), 1.6);
        // Down from a scale between the steps, and never below the first.
        assert_eq!(step(1.6, false, 1.6), 1.5);
        assert_eq!(step(1.0, false, 1.6), 1.0);
        // A window that got too small does not make a larger scale by itself.
        assert_eq!(step(2.0, true, 1.2), 2.0);
    }

    #[test]
    fn the_scale_is_known_before_the_window_is_made() {
        let dir = std::env::temp_dir().join(format!("mish-scale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("app.ron");
        let s = Settings {
            scale: 2.0,
            drawn_scale: 1.8,
            ..Settings::default()
        };
        let json = serde_json::to_string(&s).expect("json");
        let mut all = HashMap::from([("settings".to_owned(), json)]);
        let write = |all: &HashMap<String, String>| {
            let text = ron::ser::to_string_pretty(all, Default::default()).expect("ron");
            std::fs::write(&file, text).expect("written");
        };
        write(&all);
        assert_eq!(kept(&file), None, "no window was kept");
        all.insert("window".to_owned(), "()".to_owned());
        write(&all);
        assert_eq!(kept(&file), Some(1.8));
        std::fs::write(&file, "not ron").expect("written");
        assert_eq!(kept(&file), None);
        assert_eq!(kept(&dir.join("none")), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
