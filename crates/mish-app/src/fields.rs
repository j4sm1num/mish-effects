// SPDX-License-Identifier: GPL-3.0-only
//! Number fields: drag sideways to change the value, click to type one.
//!
//! Typing accepts arithmetic: `1920/2`, `(100 - 8) * 1.5`, `2^8`. Input that starts with
//! `+`, `*` or `/` applies to the value already there (`*2` doubles it, `+10` adds ten);
//! a leading `-` is a negative number, as people expect. Dragging sends one change per
//! frame under one gesture, so a whole drag is one undo step.

use crate::i18n::tr;
use crate::widgets;
use egui::{CornerRadius, FontId, Sense, Stroke, Ui, Vec2};
use mish_core::history::Gesture;

/// The value of an arithmetic expression, or why it has none.
pub fn eval(text: &str) -> Result<f64, String> {
    let tokens = lex(text)?;
    let mut p = Parser { t: &tokens, i: 0 };
    let v = p.sum()?;
    if p.i != tokens.len() {
        return Err(format!("unexpected {:?}", tokens[p.i]));
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err("not a finite number".into())
    }
}

/// What typed text means for a field holding `current`.
pub fn eval_typed(text: &str, current: f64) -> Result<f64, String> {
    let t = text.trim();
    // `,` is the decimal separator in Russian and many other languages.
    let t = t.replace(',', ".");
    match t.chars().next() {
        Some('+' | '*' | '/' | '^') => eval(&format!("({current}){t}")),
        _ => eval(&t),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            // Exponent: 1e3, 2.5E-2.
            if i < b.len() && (b[i] == 'e' || b[i] == 'E') {
                let mut j = i + 1;
                if j < b.len() && (b[j] == '+' || b[j] == '-') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let text: String = b[start..i].iter().collect();
            out.push(Tok::Num(
                text.parse().map_err(|_| format!("not a number: {text}"))?,
            ));
        } else if "+-*/^()%".contains(c) {
            out.push(Tok::Op(c));
            i += 1;
        } else {
            return Err(format!("unexpected {c}"));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Tok> {
        self.t.get(self.i).copied()
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut v = self.product()?;
        while let Some(Tok::Op(c @ ('+' | '-'))) = self.peek() {
            self.i += 1;
            let r = self.product()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Ok(v)
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        while let Some(Tok::Op(c @ ('*' | '/' | '%'))) = self.peek() {
            self.i += 1;
            let r = self.power()?;
            v = match c {
                '*' => v * r,
                '/' => v / r,
                _ => v % r,
            };
        }
        Ok(v)
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.unary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.i += 1;
            // Right-associative: 2^3^2 = 2^9.
            let e = self.power()?;
            return Ok(base.powf(e));
        }
        Ok(base)
    }

    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Num(n)) => {
                self.i += 1;
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.i += 1;
                let v = self.sum()?;
                if self.peek() != Some(Tok::Op(')')) {
                    return Err("missing )".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("empty".into()),
        }
    }
}

/// Height of a field: what stands next to one is as high.
pub const HEIGHT: f32 = 20.0;

/// How a field shows its number.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    pub decimals: usize,
    pub suffix: &'static str,
    /// Change per point dragged.
    pub speed: f64,
    pub min: f64,
    pub max: f64,
    /// It stands for several numbers that are not the same: a dash is shown, and what is
    /// typed is for all of them.
    pub mixed: bool,
}

impl Format {
    pub const fn plain(speed: f64) -> Format {
        Format {
            decimals: 1,
            suffix: "",
            speed,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            mixed: false,
        }
    }

    pub const fn mixed(mut self, mixed: bool) -> Format {
        self.mixed = mixed;
        self
    }

    pub const fn suffix(mut self, s: &'static str) -> Format {
        self.suffix = s;
        self
    }

    pub const fn range(mut self, min: f64, max: f64) -> Format {
        self.min = min;
        self.max = max;
        self
    }

    pub fn text(&self, v: f64) -> String {
        let s = if (v - v.round()).abs() < 0.5 * 10f64.powi(-(self.decimals as i32)) {
            format!("{v:.0}")
        } else {
            format!("{v:.*}", self.decimals)
        };
        // No "-0".
        let s = if s == "-0" { "0".to_owned() } else { s };
        format!("{s}{}", self.suffix)
    }
}

/// A change a field asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub value: f64,
    /// Set while dragging: all changes of one drag share it.
    pub gesture: Option<Gesture>,
}

#[derive(Clone, Debug, Default)]
struct State {
    /// Text being typed, when the field is in typing mode.
    editing: Option<String>,
    error: bool,
    /// Value at the start of a drag, and the drag's gesture.
    drag: Option<(f64, Gesture)>,
    /// Changing the value with the arrow keys, one undo step until the field is left.
    step: Option<Gesture>,
}

/// A number in `width` points, and whether something had to go for that: first its unit, then
/// the size of its figures. None of these is left out, for that would be another number.
fn fitted(
    ui: &Ui,
    text: &str,
    unit: &str,
    width: f32,
    color: egui::Color32,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let line = |t: &str, size: f32| {
        let font = FontId::monospace(size);
        ui.painter().layout_no_wrap(t.to_owned(), font, color)
    };
    let whole = line(text, 12.0);
    if whole.size().x <= width {
        return (whole, false);
    }
    let figures = text.strip_suffix(unit).unwrap_or(text);
    let short = line(figures, 12.0);
    let wide = short.size().x;
    if wide <= width {
        return (short, true);
    }
    (line(figures, (12.0 * width / wide).max(5.0)), true)
}

/// A dotted line around `y`, with dots of a point and gaps of two, all on whole pixels. Lines
/// as short as a dot would not do: their ends are rounded to pixels too, often to the same one,
/// and nothing is left of them.
fn dots(ui: &Ui, [left, right]: [f32; 2], y: f32, color: egui::Color32) {
    let scale = ui.pixels_per_point();
    let pixels = |points: f32| (points * scale).round();
    let (dot, step) = (pixels(1.0).max(1.0), pixels(3.0).max(2.0));
    let top = pixels(y - 0.5);
    let mut line = egui::Mesh::default();
    let mut x = pixels(left);
    while x + dot <= pixels(right) {
        let place = egui::Rect::from_min_size(egui::pos2(x, top), Vec2::splat(dot));
        line.add_colored_rect(place / scale, color);
        x += step;
    }
    ui.painter().add(line);
}

/// A number field of `width` points, named `label` for screen readers. Returns the
/// value to set, if it changed.
pub fn number(
    ui: &mut Ui,
    id: egui::Id,
    value: f64,
    fmt: Format,
    width: f32,
    highlight: bool,
    label: &str,
) -> Option<Change> {
    let p = widgets::palette(ui);
    let key = id.with("number-field");
    let mut st: State = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let size = Vec2::new(width, HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::slider(ui.is_enabled(), value, label);
        if fmt.mixed {
            info.value = None;
            info.current_text_value = Some(tr("values-mixed").to_owned());
        }
        info
    });
    let mut out = None;

    if let Some(text) = st.editing.as_mut() {
        let edit_id = key.with("edit");
        let r = ui.put(
            rect,
            egui::TextEdit::singleline(text)
                .id(edit_id)
                .font(FontId::monospace(12.0))
                .margin(egui::Margin::symmetric(4, 2))
                .text_color(if st.error { p.error } else { p.text }),
        );
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
            // Select everything on entry, so typing replaces the value.
            if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), edit_id) {
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(text.chars().count()),
                )));
                s.store(ui.ctx(), edit_id);
            }
        }
        let (enter, escape) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if escape {
            st.editing = None;
            st.error = false;
            resp.request_focus();
        } else if fmt.mixed && text.trim().is_empty() && (r.lost_focus() || enter) {
            // Nothing was typed: they stay as they are.
            st.editing = None;
            st.error = false;
            if enter {
                resp.request_focus();
            }
        } else if r.lost_focus() || enter {
            match eval_typed(text, value) {
                Ok(v) => {
                    let v = v.clamp(fmt.min, fmt.max);
                    // The first of several may have it already, the others do not.
                    if v != value || fmt.mixed {
                        out = Some(Change {
                            value: v,
                            gesture: None,
                        });
                    }
                    st.editing = None;
                    st.error = false;
                    // Back on the field, so that Tab goes on from here.
                    if enter {
                        resp.request_focus();
                    }
                }
                Err(_) if enter => {
                    st.error = true;
                    r.request_focus();
                }
                // Clicking elsewhere with bad text gives up on it.
                Err(_) => {
                    st.editing = None;
                    st.error = false;
                }
            }
        }
        if st.error {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.0, p.error),
                egui::StrokeKind::Inside,
            );
        }
    } else {
        let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if resp.drag_started() {
            st.drag = Some((value, Gesture::fresh()));
        }
        if resp.dragged()
            && let Some((start, gesture)) = st.drag
        {
            let m = ui.input(|i| i.modifiers);
            let k = if m.shift {
                10.0
            } else if m.alt {
                0.1
            } else {
                1.0
            };
            let total = f64::from(resp.total_drag_delta().map_or(0.0, |d| d.x));
            let v = (start + total * fmt.speed * k).clamp(fmt.min, fmt.max);
            // Round to what the field shows, so the number does not jitter.
            let q = 10f64.powi(fmt.decimals as i32);
            let v = (v * q).round() / q;
            if v != value {
                out = Some(Change {
                    value: v,
                    gesture: Some(gesture),
                });
            }
        }
        if resp.drag_stopped() {
            st.drag = None;
        }
        // The arrow keys change the value while the keyboard is used.
        if resp.has_focus() && crate::focus::visible(ui.ctx()) {
            let filter = egui::EventFilter {
                vertical_arrows: true,
                horizontal_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
            let (steps, m) = ui.input(|i| {
                let n = |k| i.num_presses(k) as f64;
                (n(egui::Key::ArrowUp) - n(egui::Key::ArrowDown), i.modifiers)
            });
            let base = if fmt.speed < 0.25 { 0.1 } else { 1.0 };
            let k = if m.shift {
                10.0
            } else if m.alt {
                0.1
            } else {
                1.0
            };
            let v = (value + steps * base * k).clamp(fmt.min, fmt.max);
            if steps != 0.0 && v != value {
                out = Some(Change {
                    value: v,
                    gesture: Some(*st.step.get_or_insert_with(Gesture::fresh)),
                });
            }
        } else {
            st.step = None;
        }
        if resp.clicked() {
            let text = fmt.text(value);
            let text = text.trim_end_matches(fmt.suffix);
            st.editing = Some(if fmt.mixed { "" } else { text }.to_owned());
        }
        if ui.is_rect_visible(rect) {
            let bg = if resp.dragged() {
                p.pressed
            } else if resp.hovered() {
                p.hover
            } else {
                egui::Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, CornerRadius::same(3), bg);
            let text = if fmt.mixed {
                "—".to_owned()
            } else {
                fmt.text(value)
            };
            let color = if highlight { p.accent } else { p.text };
            let (line, short) = fitted(ui, &text, fmt.suffix, rect.width() - 4.0, color);
            let at = egui::pos2(rect.left() + 4.0, rect.center().y - line.size().y / 2.0);
            ui.painter().galley(at, line, color);
            if short {
                resp.clone().on_hover_text(text);
            }
            // A dotted underline says "drag me".
            let left = rect.left() + 4.0;
            let right = (left + width * 0.6).min(rect.right() - 4.0);
            dots(ui, [left, right], rect.bottom() - 2.0, p.text_faint);
        }
    }
    ui.data_mut(|d| d.insert_temp(key, st));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(eval("1920/2"), Ok(960.0));
        assert_eq!(eval("(100 - 8) * 1.5"), Ok(138.0));
        assert_eq!(eval("2^3^2"), Ok(512.0));
        assert_eq!(eval("-3 + 5"), Ok(2.0));
        assert_eq!(eval("1e3 + 2.5E-1"), Ok(1000.25));
        assert_eq!(eval("7 % 4"), Ok(3.0));
        assert!(eval("1/0").is_err());
        assert!(eval("2 +").is_err());
        assert!(eval("(1").is_err());
        assert!(eval("abc").is_err());
        assert!(eval("").is_err());
    }

    #[test]
    fn typing_relative_to_the_value() {
        assert_eq!(eval_typed("*2", 50.0), Ok(100.0));
        assert_eq!(eval_typed("+10", 50.0), Ok(60.0));
        assert_eq!(eval_typed("/4", 100.0), Ok(25.0));
        // A leading minus is a negative number, not "subtract".
        assert_eq!(eval_typed("-10", 50.0), Ok(-10.0));
        // A decimal comma, as written in Russian.
        assert_eq!(eval_typed("12,5", 0.0), Ok(12.5));
        assert_eq!(eval_typed(" 42 ", 0.0), Ok(42.0));
    }

    #[test]
    fn numbers_read_well() {
        let f = Format::plain(1.0);
        assert_eq!(f.text(960.0), "960");
        assert_eq!(f.text(12.34), "12.3");
        assert_eq!(f.text(-0.01), "0");
        assert_eq!(Format::plain(1.0).suffix(" %").text(50.0), "50 %");
    }
}

/// Fields driven by simulated input.
#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui::Rect;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    struct W {
        value: f64,
        changes: Vec<Change>,
        rect: Rect,
    }

    fn click(h: &mut Harness<'_, W>, at: egui::Pos2) {
        h.hover_at(at);
        h.step();
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        h.step();
    }

    fn harness(value: f64) -> Harness<'static, W> {
        harness_of(value, Format::plain(0.5))
    }

    fn harness_of(value: f64, fmt: Format) -> Harness<'static, W> {
        Harness::builder()
            .with_size(Vec2::new(300.0, 60.0))
            .build_ui_state(
                move |ui, w: &mut W| {
                    let before = ui.cursor().min;
                    if let Some(c) = number(
                        ui,
                        egui::Id::unique("f"),
                        w.value,
                        fmt,
                        120.0,
                        false,
                        "value",
                    ) {
                        w.value = c.value;
                        w.changes.push(c);
                    }
                    w.rect = Rect::from_min_size(before, Vec2::new(120.0, 20.0));
                },
                W {
                    value,
                    changes: Vec::new(),
                    rect: Rect::NOTHING,
                },
            )
    }

    /// In a narrow field the unit goes first, then the figures get smaller. All are there.
    #[test]
    fn a_number_stays_in_its_field() {
        for (value, width, shown) in [
            (100.0, 60.0, "100 %"),
            (100.0, 30.0, "100"),
            (-12345.5, 40.0, "-12345.5"),
        ] {
            let mut h = Harness::builder()
                .with_size(Vec2::new(300.0, 60.0))
                .build_ui(move |ui| {
                    let id = egui::Id::unique("f");
                    let fmt = Format::plain(0.5).suffix(" %");
                    number(ui, id, value, fmt, width, false, "n");
                });
            h.run_steps(2);
            let field = h.get_by_role_and_label(egui::Role::Slider, "n").rect();
            let text = h.output().shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            });
            let text = text.expect("a number");
            assert_eq!(text.galley.text(), shown);
            let r = text.visual_bounding_rect();
            assert!(r.right() <= field.right() + 0.5, "{shown}: {r} in {field}");
        }
    }

    /// Wherever the field is and whatever the scale: the dots under it are there, each on whole
    /// pixels. Looked for in the triangles, as short lines have got lost on the way to them.
    #[test]
    fn the_dots_are_on_whole_pixels_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for shift in [0.0, 0.3, 0.5, 0.84] {
                let mut h = Harness::builder()
                    .with_size(Vec2::new(300.0, 60.0))
                    .with_pixels_per_point(scale)
                    .build_ui(move |ui| {
                        let at = egui::pos2(10.0 + shift, 10.0 + shift);
                        let room = Rect::from_min_size(at, Vec2::new(200.0, HEIGHT));
                        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
                        let id = egui::Id::unique("f");
                        number(&mut ui, id, 5.0, Format::plain(0.5), 120.0, false, "n");
                    });
                h.run_steps(2);
                let field = h.get_by_role_and_label(egui::Role::Slider, "n").rect();
                let faint = widgets::palette_of(&h.ctx).text_faint;
                let mut dots = Vec::new();
                for part in h.ctx.tessellate(h.output().shapes.clone(), scale) {
                    let egui::epaint::Primitive::Mesh(mesh) = part.primitive else {
                        continue;
                    };
                    for t in mesh.indices.chunks(3) {
                        let v = [0, 1, 2].map(|k| mesh.vertices[t[k] as usize]);
                        let r = Rect::from_points(&v.map(|v| v.pos));
                        // The number has the colour of other texts.
                        if v.iter().all(|v| v.color == faint) && r.is_positive() {
                            dots.push(r);
                        }
                    }
                }
                let what = format!("scale {scale}, shifted by {shift}");
                // Two triangles each, one dot in three points of 72.
                assert!((40..=52).contains(&dots.len()), "{what}: {}", dots.len());
                for d in dots {
                    assert!(field.contains_rect(d), "{what}: {d} in {field}");
                    for v in [d.min.x, d.min.y, d.max.x, d.max.y] {
                        let pixels = v * scale;
                        assert!((pixels - pixels.round()).abs() < 1e-2, "{what}: {d}");
                    }
                }
            }
        }
    }

    #[test]
    fn dragging_changes_the_value_under_one_gesture() {
        let mut h = harness(100.0);
        h.run_steps(2);
        let c = h.state().rect.center();
        h.hover_at(c);
        h.step();
        h.drag_at(c);
        h.step();
        for k in 1..=5 {
            h.hover_at(c + Vec2::new(8.0 * k as f32, 0.0));
            h.step();
        }
        h.drop_at(c + Vec2::new(40.0, 0.0));
        h.run_steps(2);
        let w = h.state();
        assert_eq!(w.value, 120.0, "40 points at 0.5 per point");
        let gestures: std::collections::HashSet<_> = w.changes.iter().map(|c| c.gesture).collect();
        assert_eq!(gestures.len(), 1);
        assert!(gestures.iter().all(Option::is_some));
    }

    #[test]
    fn typing_an_expression_sets_the_value() {
        let mut h = harness(100.0);
        h.run_steps(2);
        let c = h.state().rect.center();
        click(&mut h, c);
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("*3+1".into()));
        h.step();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        let w = h.state();
        assert_eq!(w.value, 301.0);
        assert_eq!(w.changes.last().map(|c| c.gesture), Some(None));
    }

    /// What is typed is for all that the dash stands for, also what the first one has.
    #[test]
    fn a_dash_stands_for_several_numbers() {
        let mut h = harness_of(5.0, Format::plain(0.5).mixed(true));
        h.run_steps(2);
        let c = h.state().rect.center();
        for (typed, changes) in [("", 0), ("5", 1)] {
            click(&mut h, c);
            h.run_steps(2);
            h.event(egui::Event::Text(typed.into()));
            h.step();
            h.key_press(egui::Key::Enter);
            h.run_steps(2);
            assert_eq!(h.state().changes.len(), changes, "{typed:?}");
        }
        assert_eq!(h.state().value, 5.0);
        assert_eq!(h.state().changes[0].value, 5.0);
    }

    #[test]
    fn bad_text_is_kept_for_fixing_and_escape_cancels() {
        let mut h = harness(5.0);
        h.run_steps(2);
        let c = h.state().rect.center();
        click(&mut h, c);
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("2+".into()));
        h.step();
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().value, 5.0);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert_eq!(h.state().value, 5.0);
        assert!(h.state().changes.is_empty());
    }
}
