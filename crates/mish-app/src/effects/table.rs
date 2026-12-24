// SPDX-License-Identifier: GPL-3.0-only
//! The file of a colour table: a button with its name that asks for another one.

use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::widgets;
use egui::{Align2, CornerRadius, FontId, Sense, Stroke, Ui, Vec2, pos2};
use mish_core::Project;
use mish_core::effect::FILE;
use mish_core::value::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// What is wrong with the tables of the project, by their paths.
pub type Bad = Arc<HashMap<String, &'static str>>;

fn slot() -> egui::Id {
    egui::Id::unique("bad-tables")
}

/// Says what was found out in the background, for the buttons.
pub fn tell(ctx: &egui::Context, bad: Bad) {
    ctx.data_mut(|d| d.insert_temp(slot(), bad));
}

/// The key of what is wrong with a table. Reads all of it: not for the thread of the window.
pub fn look(path: &str) -> Option<&'static str> {
    use mish_color::ColorEngine as _;
    if !Path::new(path).exists() {
        return Some("table-missing");
    }
    let table = mish_color::Conversion::Lut {
        path: path.into(),
        inverse: false,
    };
    let read = mish_color::Ocio::new().apply(&table, &mut [0.0; 4]);
    read.is_err().then_some("table-unreadable")
}

/// The tables that the effects of the project have.
pub fn all(p: &Project) -> impl Iterator<Item = &String> {
    let layers = p.comps().flat_map(|(_, _, c)| c.layers.values());
    let own = layers.flat_map(|l| {
        l.effects.iter().filter_map(|e| {
            let path = mish_core::effect::Effect::prop(e.id, FILE);
            l.props.get(&path)
        })
    });
    own.flat_map(|p| std::iter::once(&p.value).chain(p.keys.iter().map(|k| &k.value)))
        .filter_map(|v| match v {
            Value::Text(path) if !path.is_empty() => Some(path),
            _ => None,
        })
}

/// The name of the file. A click asks for another one: its path.
pub fn button(ui: &mut Ui, name: &str, now: &str, width: f32) -> Option<String> {
    let p = widgets::palette(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
    let bad: Option<Bad> = ui.data(|d| d.get_temp(slot()));
    let bad = bad.and_then(|b| b.get(now).copied());
    let file = Path::new(now).file_name().map(|n| n.to_string_lossy());
    let text = file.as_deref().unwrap_or(tr("table-choose"));
    let edge = if resp.hovered() { p.text_dim } else { p.line };
    ui.painter().rect_filled(r, CornerRadius::same(2), p.raised);
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, edge), inside);
    let mut left = r.left() + 6.0;
    if bad.is_some() {
        let at =
            egui::Rect::from_center_size(pos2(r.left() + 11.0, r.center().y), Vec2::splat(12.0));
        icons::paint(ui, Icon::Warning, at, p.warn);
        left += 14.0;
    }
    let color = if now.is_empty() { p.text_dim } else { p.text };
    let clip = egui::Rect::from_min_max(pos2(left, r.top()), r.max - Vec2::new(4.0, 0.0));
    ui.painter().with_clip_rect(clip).text(
        pos2(left, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        color,
    );
    let said = match bad {
        Some(key) => trf(key, &[("file", text.into())]),
        None => text.to_owned(),
    };
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}: {said}"))
    });
    let clicked = resp.clicked();
    if bad.is_some() {
        resp.on_hover_text(said);
    } else if !now.is_empty() {
        resp.on_hover_text(now);
    }
    if !clicked {
        return None;
    }
    let chosen = crate::files::pick_table(now)?;
    let chosen = chosen.to_string_lossy().into_owned();
    (chosen != now).then_some(chosen)
}
