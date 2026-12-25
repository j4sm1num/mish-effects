// SPDX-License-Identifier: GPL-3.0-only
//! Choosing a colour: a button that shows it, and under it a window with a field of its
//! shades, a strip of hues, one for opacity, and the numbers.
//!
//! It works with what the screen shows. Projects without colour management keep such values
//! themselves (`encoded`), the others linear ones, which are converted on the way.

use crate::fields::{self, Format};
use crate::i18n::tr;
use crate::widgets;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2};

/// Width of the window.
const WIDTH: f32 = 240.0;

/// A stored colour as the screen shows it, not yet limited to what it can show.
pub fn to_display(c: [f64; 4], encoded: bool) -> [f64; 4] {
    let f = |v: f64| {
        if encoded {
            v
        } else {
            mish_color::linear_to_srgb(v)
        }
    };
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

pub fn from_display(c: [f64; 4], encoded: bool) -> [f64; 4] {
    let f = |v: f64| {
        if encoded {
            v
        } else {
            mish_color::srgb_to_linear(v)
        }
    };
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// For the painter.
pub fn on_screen(c: [f64; 4], encoded: bool) -> Color32 {
    let [r, g, b, a] = to_display(c, encoded).map(byte);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Hue in turns, saturation and value, each from 0 to 1.
fn to_hsv(c: [f64; 4]) -> [f64; 3] {
    let [r, g, b] = [c[0], c[1], c[2]].map(|v| v.clamp(0.0, 1.0));
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    if d <= 0.0 {
        return [0.0, 0.0, hi];
    }
    let h = if hi == r {
        (g - b) / d
    } else if hi == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [(h / 6.0).rem_euclid(1.0), d / hi, hi]
}

fn from_hsv([h, s, v]: [f64; 3]) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n: f64| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

fn opaque(c: [f64; 3]) -> Color32 {
    let [r, g, b] = c.map(byte);
    Color32::from_rgb(r, g, b)
}

/// `#RRGGBB`, with or without the sign, or three digits for short.
fn from_hex(text: &str) -> Option<[f64; 3]> {
    let t = text.trim().trim_start_matches('#');
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 => t.to_owned(),
        _ => return None,
    };
    let n = u32::from_str_radix(&long, 16).ok()?;
    Some([16, 8, 0].map(|shift| f64::from((n >> shift) & 0xFF) / 255.0))
}

fn to_hex(c: [f64; 4]) -> String {
    let [r, g, b, _] = c.map(byte);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Squares that are seen through what is not opaque.
fn checkers(ui: &Ui, r: Rect) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, CornerRadius::ZERO, Color32::from_gray(0x5A));
    let step = 5.0;
    let (nx, ny) = ((r.width() / step).ceil(), (r.height() / step).ceil());
    for y in 0..ny as i32 {
        for x in (y % 2..nx as i32).step_by(2) {
            let at = r.min + Vec2::new(x as f32, y as f32) * step;
            let square = Rect::from_min_size(at, Vec2::splat(step));
            p.rect_filled(square, CornerRadius::ZERO, Color32::from_gray(0x46));
        }
    }
}

/// A chip of the colour, half of it opaque if it is not.
pub fn chip(ui: &Ui, r: Rect, c: [f64; 4], encoded: bool) {
    let color = on_screen(c, encoded);
    if color.is_opaque() {
        ui.painter().rect_filled(r, CornerRadius::same(2), color);
        return;
    }
    checkers(ui, r);
    ui.painter().rect_filled(r, CornerRadius::ZERO, color);
    let [r8, g8, b8, _] = to_display(c, encoded).map(byte);
    let half = r.with_max_x(r.center().x);
    let solid = Color32::from_rgb(r8, g8, b8);
    ui.painter().rect_filled(half, CornerRadius::ZERO, solid);
}

/// The colour as a button; the new one while it changes in the window under it.
pub fn button(ui: &mut Ui, c: [f64; 4], encoded: bool) -> Option<[f64; 4]> {
    button_with(ui, c, encoded, true)
}

/// The same with or without a choice of opacity.
pub fn button_with(ui: &mut Ui, c: [f64; 4], encoded: bool, opacity: bool) -> Option<[f64; 4]> {
    button_of(ui, c, None, encoded, opacity)
}

/// The colour of several things. If they do not have the same, `other` is a second one: both
/// are on the button, side by side, and the new one is for all of them.
pub fn button_of(
    ui: &mut Ui,
    c: [f64; 4],
    other: Option<[f64; 4]>,
    encoded: bool,
    opacity: bool,
) -> Option<[f64; 4]> {
    let p = widgets::palette(ui);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(36.0, 18.0), Sense::click());
    match other {
        Some(other) => {
            let (left, right) = r.split_left_right_at_x(r.center().x);
            chip(ui, left, c, encoded);
            chip(ui, right, other, encoded);
        }
        None => chip(ui, r, c, encoded),
    }
    let edge = if resp.hovered() { p.text_dim } else { p.line };
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, edge), inside);
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ColorWell, true, tr("prop-color"));
        let hex = |c| to_hex(to_display(c, encoded));
        info.current_text_value = Some(match other {
            Some(other) => format!("{}: {}, {}", tr("values-mixed"), hex(c), hex(other)),
            None => hex(c),
        });
        info
    });
    let id = resp.id.with("picker");
    let shown = egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| picker(ui, id, c, encoded, opacity));
    shown.and_then(|s| s.inner)
}

/// A strip or a field that the pointer sets values on: how far across and down it is.
fn pad(ui: &mut Ui, size: Vec2, name: &str, value: f64) -> (Rect, Option<[f64; 2]>) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, value, name));
    let down = resp.is_pointer_button_down_on();
    let q = resp
        .interact_pointer_pos()
        .filter(|_| down || resp.clicked());
    let part = |v: f32, lo: f32, long: f32| f64::from(((v - lo) / long).clamp(0.0, 1.0));
    let at = q.map(|q| {
        [
            part(q.x, r.left(), r.width()),
            part(q.y, r.top(), r.height()),
        ]
    });
    (r, at)
}

/// Colours over a rectangle, `nx` by `ny` patches.
fn field(ui: &Ui, r: Rect, nx: u32, ny: u32, color: impl Fn(f64, f64) -> Color32) {
    let mut mesh = egui::Mesh::default();
    for y in 0..=ny {
        for x in 0..=nx {
            let (u, v) = (f64::from(x) / f64::from(nx), f64::from(y) / f64::from(ny));
            let at = r.min + Vec2::new(u as f32 * r.width(), v as f32 * r.height());
            mesh.colored_vertex(at, color(u, v));
            if x < nx && y < ny {
                let i = y * (nx + 1) + x;
                mesh.add_triangle(i, i + 1, i + nx + 1);
                mesh.add_triangle(i + 1, i + nx + 1, i + nx + 2);
            }
        }
    }
    ui.painter().add(mesh);
}

fn knob(ui: &Ui, at: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_filled(at, 6.0, color);
    p.circle_stroke(at, 6.0, Stroke::new(3.0, Color32::from_black_alpha(140)));
    p.circle_stroke(at, 6.0, Stroke::new(1.5, Color32::WHITE));
}

/// What was chosen on the field and the strip, and the colour that made. Black has no
/// saturation and grey has no hue: they stay what they were set to.
type Kept = ([f64; 3], [f64; 4]);

/// The window under the button, open. The new colour, if it was changed.
pub fn picker(
    ui: &mut Ui,
    id: egui::Id,
    color: [f64; 4],
    encoded: bool,
    opacity: bool,
) -> Option<[f64; 4]> {
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
    let now = to_display(color, encoded);
    let kept: Option<Kept> = ui.data(|d| d.get_temp(id));
    let hsv = match kept {
        Some((hsv, of)) if of == color => hsv,
        _ => to_hsv(now),
    };
    let mut to = hsv;
    let [h, s, v] = hsv;
    let (r, at) = pad(ui, Vec2::new(WIDTH, 150.0), tr("colour-shade"), v);
    field(ui, r, 24, 16, |x, y| opaque(from_hsv([h, x, 1.0 - y])));
    if let Some([x, y]) = at {
        (to[1], to[2]) = (x, 1.0 - y);
    }
    let place =
        |r: Rect, x: f64, y: f64| r.min + Vec2::new(x as f32 * r.width(), y as f32 * r.height());
    knob(ui, place(r, s, 1.0 - v), opaque(from_hsv(hsv)));
    let strip = Vec2::new(WIDTH, 14.0);
    let (r, at) = pad(ui, strip, tr("colour-hue"), h);
    // Between these six colours hues change evenly.
    field(ui, r, 6, 1, |x, _| opaque(from_hsv([x, 1.0, 1.0])));
    if let Some([x, _]) = at {
        // The end of the strip is its beginning, and would jump there.
        to[0] = x.min(0.999_999);
    }
    knob(ui, place(r, h, 0.5), opaque(from_hsv([h, 1.0, 1.0])));
    let mut next = now;
    let mut picked = to != hsv;
    if picked {
        let [r, g, b] = from_hsv(to);
        next = [r, g, b, now[3]];
    }
    if opacity {
        let (r, at) = pad(ui, strip, tr("prop-opacity"), now[3]);
        checkers(ui, r);
        let [red, green, blue] = from_hsv(hsv).map(byte);
        field(ui, r, 16, 1, |x, _| {
            Color32::from_rgba_unmultiplied(red, green, blue, byte(x))
        });
        if let Some([x, _]) = at {
            next[3] = x;
        }
        let shown = Color32::from_rgb(red, green, blue);
        knob(ui, place(r, now[3].clamp(0.0, 1.0), 0.5), shown);
    }
    ui.horizontal(|ui| {
        if let Some([r, g, b]) = hex_field(ui, id.with("hex"), now) {
            next = [r, g, b, next[3]];
            picked = false;
        }
        let names = ["viewer-ch-red", "viewer-ch-green", "viewer-ch-blue"];
        for (i, name) in names.into_iter().enumerate() {
            let fmt = Format::plain(1.0).range(0.0, 255.0);
            let value = f64::from(byte(now[i]));
            let field = fields::number(ui, id.with(i), value, fmt, 36.0, false, tr(name));
            if let Some(c) = field {
                next[i] = c.value.round() / 255.0;
                picked = false;
            }
        }
        if opacity {
            let fmt = Format::plain(0.5).suffix(" %").range(0.0, 100.0);
            let value = now[3] * 100.0;
            let label = tr("prop-opacity");
            let field = fields::number(ui, id.with("opacity"), value, fmt, 46.0, false, label);
            if let Some(c) = field {
                next[3] = c.value / 100.0;
            }
        }
    });
    if next == now {
        // On black every place of the field's lower edge is the same colour.
        if picked {
            ui.data_mut(|d| d.insert_temp::<Kept>(id, (to, color)));
        }
        return None;
    }
    // What was not touched stays exactly as it was kept.
    let mut out = from_display(next, encoded);
    for i in 0..4 {
        if next[i] == now[i] {
            out[i] = color[i];
        }
    }
    let kept = if picked || next[..3] == now[..3] {
        to
    } else {
        to_hsv(next)
    };
    ui.data_mut(|d| d.insert_temp::<Kept>(id, (kept, out)));
    Some(out)
}

/// The colour as text, taken over with Enter or when the field is left.
fn hex_field(ui: &mut Ui, id: egui::Id, now: [f64; 4]) -> Option<[f64; 3]> {
    let draft: Option<String> = ui.data(|d| d.get_temp(id));
    let mut text = draft.unwrap_or_else(|| to_hex(now));
    let edit = egui::TextEdit::singleline(&mut text)
        .font(FontId::monospace(12.0))
        .desired_width(58.0)
        .margin(egui::Margin::symmetric(4, 2));
    let resp: Response = ui.add(edit);
    crate::focus::name(&resp, tr("colour-hex"));
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return None;
    }
    if !resp.lost_focus() {
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    // The same text is the same colour, whatever is behind its two digits.
    from_hex(&text).filter(|_| !escape && text != to_hex(now))
}

/// A gradient of colours along a bar.
pub fn bar(ui: &Ui, r: Rect, color: impl Fn(f64) -> [f64; 4], encoded: bool) {
    checkers(ui, r);
    field(ui, r, 64, 1, |x, _| on_screen(color(x), encoded));
    let line = Stroke::new(1.0, widgets::palette(ui).line);
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(r, CornerRadius::ZERO, line, inside);
}

/// Where something at `at`, from 0 to 1, is on a bar.
pub fn on_bar(r: Rect, at: f64) -> Pos2 {
    pos2(
        r.left() + r.width() * at.clamp(0.0, 1.0) as f32,
        r.center().y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    #[test]
    fn hues_and_shades_are_colours_and_back() {
        for (c, hsv) in [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 1.0]),
            ([1.0, 1.0, 0.0], [1.0 / 6.0, 1.0, 1.0]),
            ([0.0, 0.5, 0.0], [1.0 / 3.0, 1.0, 0.5]),
            ([0.25, 0.25, 0.5], [2.0 / 3.0, 0.5, 0.5]),
            ([0.5, 0.0, 0.5], [5.0 / 6.0, 1.0, 0.5]),
            ([0.3, 0.3, 0.3], [0.0, 0.0, 0.3]),
        ] {
            let got = to_hsv([c[0], c[1], c[2], 1.0]);
            assert!(
                got.iter().zip(hsv).all(|(a, b)| (a - b).abs() < 1e-9),
                "{c:?}: {got:?}"
            );
            let back = from_hsv(hsv);
            assert!(
                back.iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-9),
                "{hsv:?}"
            );
        }
    }

    #[test]
    fn colours_are_read_as_text() {
        assert_eq!(from_hex("#FF8000"), from_hex(" ff8000 "));
        assert_eq!(from_hex("#f80"), Some([1.0, 136.0 / 255.0, 0.0]));
        for bad in ["", "#12", "#12345", "red", "#12345678", "+12345"] {
            assert_eq!(from_hex(bad), None, "{bad}");
        }
        assert_eq!(to_hex([1.0, 0.5, 0.0, 0.2]), "#FF8000");
    }

    /// The button shows what the layer has, whichever way the project keeps it.
    #[test]
    fn the_button_shows_the_colour_there_is() {
        let c = [59.0 / 255.0, 156.0 / 255.0, 142.0 / 255.0, 1.0];
        assert_eq!(on_screen(c, true).to_array(), [59, 156, 142, 255]);
        let linear = [0.215_861, 0.0, 1.0, 1.0];
        assert_eq!(on_screen(linear, false).to_array(), [128, 0, 255, 255]);
        for encoded in [true, false] {
            let back = from_display(to_display(c, encoded), encoded);
            assert!(back.iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-9));
        }
    }

    struct State {
        color: [f64; 4],
        encoded: bool,
    }

    fn open(encoded: bool, color: [f64; 4]) -> Harness<'static, State> {
        let mut h = Harness::builder()
            .with_size(Vec2::new(300.0, 330.0))
            .build_ui_state(
                |ui, s: &mut State| {
                    crate::theme::install_fonts(
                        ui.ctx(),
                        crate::i18n::Lang::En,
                        &Default::default(),
                    );
                    if let Some(c) = button(ui, s.color, s.encoded) {
                        s.color = c;
                    }
                },
                State { color, encoded },
            );
        h.run_steps(3);
        h.get_by_label(tr("prop-color")).click();
        h.run_steps(3);
        h
    }

    fn press(h: &mut Harness<'_, State>, label: &str, x: f32, y: f32) {
        // The strip, not the number with the same name below it.
        let all = h.get_all_by_label(label).map(|n| n.rect());
        let r = all.max_by(|a, b| a.width().total_cmp(&b.width()));
        let r = r.expect("a strip");
        let at = r.min + Vec2::new(r.width() * x, r.height() * y);
        h.hover_at(at);
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        h.run_steps(2);
    }

    #[test]
    fn a_colour_is_chosen_with_the_pointer() {
        let mut h = open(true, [0.5, 0.5, 0.5, 1.0]);
        // A grey has no hue; the one chosen for it is there once it is coloured.
        press(&mut h, tr("colour-hue"), 1.0 / 3.0, 0.5);
        press(&mut h, tr("colour-shade"), 1.0, 0.0);
        let c = h.state().color;
        assert!(c[0] < 0.02 && c[1] > 0.98 && c[2] < 0.02, "{c:?}");
        // Through black and back it is the same hue.
        press(&mut h, tr("colour-shade"), 1.0, 1.0);
        press(&mut h, tr("colour-shade"), 1.0, 0.0);
        let c = h.state().color;
        assert!(c[0] < 0.02 && c[1] > 0.98 && c[2] < 0.02, "{c:?}");
        press(&mut h, tr("prop-opacity"), 0.5, 0.5);
        assert!((h.state().color[3] - 0.5).abs() < 0.01);
    }

    /// Colours brighter than the screen are kept while only their opacity changes.
    #[test]
    fn what_is_not_touched_stays() {
        let mut h = open(false, [4.0, 0.25, 0.1, 1.0]);
        press(&mut h, tr("prop-opacity"), 0.25, 0.5);
        assert_eq!(h.state().color[..3], [4.0, 0.25, 0.1]);
        assert!((h.state().color[3] - 0.25).abs() < 0.01);
    }
}
