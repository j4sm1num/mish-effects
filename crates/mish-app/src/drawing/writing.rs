// SPDX-License-Identifier: GPL-3.0-only
//! Writing a text in the viewer: a cursor among the letters where they are in the picture, also
//! if the layer is turned or stretched, and letters that are marked.
//!
//! For the rest of the program it is a text field: while it has the focus, keys that type are its
//! own. What is typed without moving the cursor in between is one step to undo.

use super::*;
use crate::text_panel;
use egui::text_edit::TextEditState;
use egui::{Event, EventFilter, ImeEvent, Key, Modifiers};
use mish_core::LayerKind;
use mish_core::letters::Letters;
use mish_text::{Laid, Step};
use std::ops::Range;

/// The text that is being written, and where in it.
#[derive(Clone, Debug)]
pub(super) struct Writing {
    comp: Id,
    layer: Id,
    /// The text with all that was typed in this frame; the layer has it in the next one.
    text: String,
    letters: Letters,
    caret: usize,
    /// The other end of what is marked.
    anchor: usize,
    /// Where the cursor would be across, as it goes up and down past shorter lines.
    aim: Option<f64>,
    /// What is marked is not written yet: an input method still works on it.
    composing: bool,
    /// The pointer is marking letters.
    pulling: bool,
    /// The pointer went down beside the text: when it is up, this is over.
    leaving: bool,
    /// The layer is there from the next frame on.
    fresh: bool,
    gesture: Gesture,
    /// When something was done last: the cursor does not blink right after it.
    active: f64,
}

/// What the arrows, Home and End do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Left(Step),
    Right(Step),
    Up,
    Down,
    LineStart,
    LineEnd,
    Start,
    End,
}

/// The arrow that does in a text on level lines what this one does where the lines go down, the
/// first one at the right.
fn turned(key: Key) -> Key {
    match key {
        Key::ArrowDown => Key::ArrowRight,
        Key::ArrowUp => Key::ArrowLeft,
        Key::ArrowLeft => Key::ArrowDown,
        Key::ArrowRight => Key::ArrowUp,
        key => key,
    }
}

impl Way {
    fn of(key: Key, m: Modifiers, mac: bool) -> Option<Way> {
        let word = if mac { m.alt } else { m.ctrl };
        let far = mac && m.mac_cmd;
        let step = if word { Step::Word } else { Step::Letter };
        Some(match key {
            Key::ArrowLeft if far => Way::LineStart,
            Key::ArrowRight if far => Way::LineEnd,
            Key::ArrowUp if far => Way::Start,
            Key::ArrowDown if far => Way::End,
            Key::ArrowLeft => Way::Left(step),
            Key::ArrowRight => Way::Right(step),
            Key::ArrowUp => Way::Up,
            Key::ArrowDown => Way::Down,
            Key::Home if m.command => Way::Start,
            Key::End if m.command => Way::End,
            Key::Home => Way::LineStart,
            Key::End => Way::LineEnd,
            _ => return None,
        })
    }
}

impl Writing {
    /// Begin with everything marked, so that what is typed takes its place.
    pub fn all(h: &Handles<'_>, layer: Id, text: &str) -> Writing {
        Writing {
            comp: h.comp_id,
            layer,
            text: text.to_owned(),
            letters: Letters::default(),
            caret: text.len(),
            anchor: 0,
            aim: None,
            composing: false,
            pulling: false,
            leaving: false,
            fresh: true,
            gesture: Gesture::fresh(),
            active: 0.0,
        }
    }

    /// Begin at the letter that is nearest to a point of the composition. If the button is still
    /// `down`, a drag marks letters from there.
    pub fn at(h: &Handles<'_>, layer: Id, q: Point, down: bool) -> Option<Writing> {
        let l = h.drawn.layers.get(&layer)?;
        let LayerKind::Text { text, letters } = &l.kind else {
            return None;
        };
        let mut w = Writing::all(h, layer, text);
        w.letters = letters.clone();
        let p = inverse(&affine(&h.world(layer)))? * q;
        let laid = w.laid(h, l);
        w.caret = laid.nearest(text, straight(h, l, &laid, p));
        w.anchor = w.caret;
        w.pulling = down;
        Some(w)
    }

    pub fn marked(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn id(&self) -> egui::Id {
        egui::Id::unique(("text_in_viewer", self.comp, self.layer))
    }

    /// The layer with the text as it is here.
    fn written(&self, l: &Layer) -> Layer {
        let mut l = l.clone();
        l.kind = LayerKind::Text {
            text: self.text.clone(),
            letters: self.letters.clone(),
        };
        l
    }

    fn laid(&self, h: &Handles<'_>, l: &Layer) -> Laid {
        let l = self.written(l);
        mish_text::layout(
            &self.text,
            &mish_render::text_style(&l, layer_time(&l, h.t)),
        )
    }

    /// The text can have changed elsewhere: in the Properties panel, or by undoing.
    fn follow(&mut self, text: &str, letters: &Letters) {
        if self.text != text {
            self.text = text.to_owned();
            self.composing = false;
            for at in [&mut self.caret, &mut self.anchor] {
                *at = (*at).min(text.len());
                while !text.is_char_boundary(*at) {
                    *at -= 1;
                }
            }
        }
        self.letters = letters.clone();
    }

    /// Put letters in the place of those that are marked, or in front of the cursor.
    fn put(&mut self, new: &str) {
        let range = self.marked();
        self.text.replace_range(range.clone(), new);
        self.letters.replace(range.clone(), new.len());
        self.caret = range.start + new.len();
        self.anchor = self.caret;
        self.aim = None;
    }

    /// Move the cursor. The letters on the way are marked if `mark`, otherwise none are.
    fn to(&mut self, at: usize, mark: bool) {
        self.caret = at;
        if !mark {
            self.anchor = at;
        }
        self.aim = None;
        self.composing = false;
        self.gesture = Gesture::fresh();
    }

    /// The place that `way` leads to from the cursor.
    fn after(&self, laid: &Laid, way: Way) -> usize {
        let (text, at) = (&self.text, self.caret);
        let line = laid.caret(text, at).map_or(0, |c| c.line);
        match way {
            // In writing from the right to the left the arrows still go where they point.
            Way::Left(s) if laid.goes_left(at) => s.next(text, at),
            Way::Right(s) if laid.goes_left(at) => s.back(text, at),
            Way::Left(s) => s.back(text, at),
            Way::Right(s) => s.next(text, at),
            Way::Up if line == 0 => 0,
            Way::Down if line + 1 >= laid.lines.len() => text.len(),
            Way::Up => laid.on_line(text, line - 1, self.aimed(laid)),
            Way::Down => laid.on_line(text, line + 1, self.aimed(laid)),
            Way::LineStart => laid.ends(line).start,
            Way::LineEnd => laid.ends(line).end,
            Way::Start => 0,
            Way::End => text.len(),
        }
    }

    fn aimed(&self, laid: &Laid) -> f64 {
        let here = || laid.caret(&self.text, self.caret).map_or(0.0, |c| c.x);
        self.aim.unwrap_or_else(here)
    }

    fn go(&mut self, laid: &Laid, way: Way, mark: bool) {
        let marked = self.marked();
        let aim = matches!(way, Way::Up | Way::Down).then(|| self.aimed(laid));
        // The first press only takes the marking away, on the side it goes to.
        let at = match way {
            Way::Left(Step::Letter) if !mark && !marked.is_empty() => marked.start,
            Way::Right(Step::Letter) if !mark && !marked.is_empty() => marked.end,
            _ => self.after(laid, way),
        };
        self.to(at, mark);
        self.aim = aim;
    }

    /// Take out what is marked, or else what is between the cursor and where `way` leads.
    fn take_out(&mut self, laid: &Laid, way: Way) {
        if self.marked().is_empty() {
            self.anchor = match way {
                // Along the text, whichever way it is written.
                Way::Left(s) => s.back(&self.text, self.caret),
                Way::Right(s) => s.next(&self.text, self.caret),
                way => self.after(laid, way),
            };
        }
        self.put("");
    }

    fn compose(&mut self, e: &ImeEvent) {
        match e {
            ImeEvent::Preedit { text, .. } if text != "\n" && text != "\r" => {
                if text.is_empty() && !self.composing {
                    return;
                }
                let from = self.marked().start;
                self.put(&clean(text));
                self.anchor = from;
                self.composing = self.caret > from;
            }
            ImeEvent::Commit(text) if text != "\n" && text != "\r" => {
                if text.is_empty() && !self.composing {
                    return;
                }
                self.put(&clean(text));
                self.composing = false;
            }
            ImeEvent::DeleteSurrounding {
                before_chars,
                after_chars,
            } => {
                let r = self.marked();
                let before = self.text[..r.start].chars().rev().take(*before_chars);
                let from = r.start - before.map(char::len_utf8).sum::<usize>();
                let after = self.text[r.end..].chars().take(*after_chars);
                let to = r.end + after.map(char::len_utf8).sum::<usize>();
                (self.anchor, self.caret) = (r.end, to);
                self.put("");
                (self.anchor, self.caret) = (from, r.start);
                self.put("");
                (self.anchor, self.caret) = (from, from + r.len());
            }
            _ => {}
        }
    }

    /// One thing from the keyboard; the lines go `down` or are level. False if this was the end
    /// of writing.
    fn event(
        &mut self,
        ctx: &egui::Context,
        e: &Event,
        down: bool,
        laid: &dyn Fn(&Writing) -> Laid,
    ) -> bool {
        let mac = ctx.os() == egui::os::OperatingSystem::Mac;
        match e {
            Event::Copy | Event::Cut if !self.marked().is_empty() => {
                ctx.copy_text(self.text[self.marked()].to_owned());
                if matches!(e, Event::Cut) {
                    self.put("");
                }
            }
            Event::Paste(new) => self.put(&clean(new)),
            // Enter comes as a key.
            Event::Text(new) if new != "\n" && new != "\r" => {
                let new = clean(new);
                if !new.is_empty() {
                    self.put(&new);
                }
            }
            Event::Ime(e) => self.compose(e),
            Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } => match key {
                Key::Escape => return false,
                Key::Enter if m.command => return false,
                Key::Enter => self.put("\n"),
                Key::A if m.command => {
                    self.to(self.text.len(), false);
                    self.anchor = 0;
                }
                Key::Backspace | Key::Delete => {
                    let arrow = match key {
                        Key::Backspace => Key::ArrowLeft,
                        _ => Key::ArrowRight,
                    };
                    if let Some(way) = Way::of(arrow, *m, mac) {
                        self.take_out(&laid(self), way);
                    }
                }
                key => {
                    let key = if down { turned(*key) } else { *key };
                    if let Some(way) = Way::of(key, *m, mac) {
                        self.go(&laid(self), way, m.shift);
                    }
                }
            },
            _ => {}
        }
        true
    }
}

/// Where a point of the layer is in its text as if that were straight: it can be on a path.
pub(super) fn straight(h: &Handles<'_>, l: &Layer, laid: &Laid, p: Point) -> [f64; 2] {
    let rails = mish_render::vector::rails_of(l, laid, layer_time(l, h.t));
    rails.map_or([p.x, p.y], |r| r.straight([p.x, p.y], laid))
}

/// If a point of the layer is on the lines of its text or in its box, with some room around: the
/// cursor also goes behind the last letter.
pub(super) fn is_over(h: &Handles<'_>, layer: Id, laid: &Laid, [x, y]: [f64; 2]) -> bool {
    let Some(back) = inverse(&affine(&h.world(layer))) else {
        return false;
    };
    let [a, b] = along(&back, [1.0, 0.0]);
    let points = h.scale.x.abs().max(h.scale.y.abs()).max(1e-6);
    let room = f64::from(NEAR / points) * a.hypot(b);
    let framed = laid.frame.map(|[x, y, w, h]| [x, y, x + w, y + h]);
    let lines = laid.lines.iter();
    let lines = lines.map(|l| [l.left, l.baseline - l.above, l.right, l.baseline + l.below]);
    lines.chain(framed).any(|[x0, y0, x1, y1]| {
        (x0 - room..=x1 + room).contains(&x) && (y0 - room..=y1 + room).contains(&y)
    })
}

impl Writing {
    /// The pointer puts the cursor among the letters, marks some, or leaves. True if a click or
    /// a drag on the image is for the text.
    fn point(&mut self, ui: &Ui, area: &Response, h: &Handles<'_>, l: &Layer) -> bool {
        let Some(back) = inverse(&affine(&h.world(self.layer))) else {
            return false;
        };
        let (q, down, shift) = ui.input(|i| {
            let p = &i.pointer;
            (p.interact_pos(), p.primary_down(), i.modifiers.shift)
        });
        // Both can come in one frame, if frames take long.
        let press = pressed(ui, area).is_some() || area.clicked() && !self.pulling && !self.leaving;
        if !self.pulling && !press {
            return false;
        }
        let Some(p) = q.map(|q| back * h.under(q)) else {
            return self.pulling;
        };
        let laid = self.laid(h, l);
        let p = straight(h, l, &laid, p);
        let near = laid.nearest(&self.text, p);
        if press {
            if !is_over(h, self.layer, &laid, p) {
                self.leaving = true;
                return false;
            }
            self.to(near, shift);
            self.pulling = true;
            ui.memory_mut(|m| m.request_focus(self.id()));
        }
        if area.double_clicked() || area.triple_clicked() {
            let r = if area.triple_clicked() {
                0..self.text.len()
            } else {
                laid.word(&self.text, p)
            };
            self.to(r.end, true);
            self.anchor = r.start;
        } else if !press && area.dragged() && near != self.caret {
            self.to(near, true);
        }
        let ours = self.pulling;
        self.pulling &= down;
        self.active = ui.input(|i| i.time);
        ours
    }
}

/// What can be in a text: no signs that only steer, except new lines.
fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

const KEYS: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

/// Stop writing: the keys are for the program again.
fn end(ctx: &egui::Context, w: &Writing) {
    let id = w.id();
    ctx.memory_mut(|m| m.surrender_focus(id));
    ctx.data_mut(|d| d.remove::<TextEditState>(id));
}

/// If the cursor in the viewer has the keyboard.
pub(super) fn has_keys(ctx: &egui::Context, w: &Writing) -> bool {
    ctx.memory(|m| m.has_focus(w.id()))
}

/// Take what is typed and what the pointer does. True if the pointer is busy with the text, or
/// has just left it: then it does nothing else.
pub(super) fn input(ui: &Ui, area: &Response, h: &mut Handles<'_>) -> bool {
    let Some(mut w) = h.drawing.writing.take() else {
        return false;
    };
    let ctx = ui.ctx();
    // Its letters are where the picture has them; what they are is the same in both.
    let layer = h.drawn.layers.get(&w.layer);
    if w.fresh && layer.is_none() {
        w.fresh = false;
        h.drawing.writing = Some(w);
        return false;
    }
    let free = |l: &&Layer| !l.switches.lock && h.st.selected.contains(&w.layer);
    let (Some(l), true) = (layer.filter(free), w.comp == h.comp_id) else {
        end(ctx, &w);
        return false;
    };
    let LayerKind::Text { text, letters } = &l.kind else {
        end(ctx, &w);
        return false;
    };
    w.follow(text, letters);

    // It has the focus unless a field of a panel was gone to; when that is done, again.
    let id = w.id();
    if ctx.memory(|m| m.focused().is_none()) && h.drawing.keys || w.fresh {
        ctx.memory_mut(|m| m.request_focus(id));
    }
    w.fresh = false;
    // For `text_edit_focused`.
    TextEditState::default().store(ctx, id);
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, KEYS));

    let mut on = true;
    if h.drawing.keys && has_keys(ctx, &w) {
        let laid = |w: &Writing| w.laid(h, l);
        let down = mish_render::text_style(l, layer_time(l, h.t)).vertical;
        for e in ui.input(|i| i.filtered_events(&KEYS)) {
            w.active = ui.input(|i| i.time);
            if !w.event(ctx, &e, down, &laid) {
                on = false;
                break;
            }
        }
        if w.text != *text {
            let (text, letters) = (w.text.clone(), w.letters.clone());
            // Whether it is animated is known of the layer as it is written.
            let own = h.comp.layers.get(&w.layer).unwrap_or(l);
            let (at, tau) = (h.at(w.layer), layer_time(own, h.t));
            let set = text_panel::written(at, own, tau, text, letters);
            h.edits.push((set, Some(w.gesture)));
        }
    }
    let busy = w.point(ui, area, h, l);
    // Beside the text, a click only ends the writing. A drag there draws the next box.
    let left = w.leaving && (area.clicked() || !ui.input(|i| i.pointer.primary_down()));
    // The key that ended it is used up: it does not also put the tool away.
    let mut done = !on;
    if left || w.leaving && area.dragged() {
        on = false;
        let q = area.interact_pointer_pos().map(|q| h.under(q));
        done = left && q.is_some_and(|q| text::text_at(h, q).is_none());
    }
    if on {
        h.drawing.writing = Some(w);
    } else {
        end(ctx, &w);
    }
    busy || done
}

/// The cursor and what is marked, over the picture. Also tells the panels which letters are
/// marked, and the system where the text is that an input method is for.
pub(super) fn show(ui: &Ui, h: &Handles<'_>) {
    let marked = h.drawing.writing.as_ref().map(|w| (w.layer, w.marked()));
    text_panel::set_marked(ui.ctx(), marked.filter(|(_, r)| !r.is_empty()));
    let Some(w) = &h.drawing.writing else {
        return;
    };
    let Some(l) = h.drawn.layers.get(&w.layer) else {
        return;
    };
    let laid = w.laid(h, l);
    let place = h.to_screen() * affine(&h.world(w.layer));
    let rails = mish_render::vector::rails_of(l, &laid, layer_time(l, h.t));
    // From the straight text, on the line with this number.
    let on = |line: usize, x: f64, y: f64| {
        let own = rails
            .as_ref()
            .map_or(Affine::IDENTITY, |r| r.place(line, x));
        on_screen(place * own * Point::new(x, y))
    };
    let painter = ui
        .painter()
        .with_clip_rect(h.img.expand(24.0).intersect(ui.clip_rect()));
    let focused = has_keys(ui.ctx(), w);
    let lemon = crate::theme::LEMON;
    let marked = laid.marked(&w.text, w.marked()).into_iter();
    let marked = marked.flat_map(|[x0, y0, x1, y1]| {
        let line = laid.lines.iter().position(|l| y0 < l.baseline + l.below);
        // On a curve what is marked is bent with it.
        let n = if rails.is_some() {
            ((x1 - x0) / (y1 - y0).max(1.0) * 4.0)
                .ceil()
                .clamp(1.0, 400.0)
        } else {
            1.0
        };
        let x = move |i: f64| x0 + (x1 - x0) * i / n;
        let all = (0..n as usize).map(move |i| [x(i as f64), y0, x(i as f64 + 1.0), y1]);
        all.map(move |b| (line.unwrap_or(0), b))
    });
    for (line, [x0, y0, x1, y1]) in marked {
        let at = |x: f64, y: f64| on(line, x, y);
        if w.composing {
            // It is not marked, only not finished.
            let line = Stroke::new(1.5, lemon);
            painter.line_segment([at(x0, y1), at(x1, y1)], line);
            continue;
        }
        let corners = vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
        let fill = lemon.gamma_multiply(if focused { 0.35 } else { 0.2 });
        painter.add(egui::Shape::convex_polygon(corners, fill, Stroke::NONE));
    }
    let Some(c) = laid.caret(&w.text, w.caret) else {
        return;
    };
    let ends = [on(c.line, c.x, c.top), on(c.line, c.x, c.bottom)];
    let around = Rect::from_two_pos(ends[0], ends[1]);
    let resp = ui.interact(around, w.id(), Sense::focusable_noninteractive());
    let name = tr("a11y-write-text");
    resp.widget_info(|| egui::WidgetInfo::text_edit(true, w.text.clone(), w.text.clone(), name));
    if !focused {
        return;
    }
    const BLINK: f64 = 0.5;
    let since = ui.input(|i| i.time) - w.active;
    if ((since / BLINK) as u64).is_multiple_of(2) {
        // Seen on any picture.
        painter.line_segment(ends, Stroke::new(3.5, crate::theme::ON_IMAGE.base));
        painter.line_segment(ends, Stroke::new(1.5, lemon));
    }
    let left = BLINK - since.rem_euclid(BLINK);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(left));
    ui.output_mut(|o| {
        o.mutable_text_under_cursor = true;
        o.ime = Some(egui::output::IMEOutput {
            purpose: egui::IMEPurpose::Normal,
            rect: around,
            cursor_rect: around,
            should_interrupt_composition: false,
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_that_are_not_written_stay_out() {
        assert_eq!(clean("a\r\nb\rc\td\0\u{7}"), "a\nb\nc d");
    }

    #[test]
    fn keys_go_the_way_of_the_system() {
        let of = |key, m, mac| Way::of(key, m, mac);
        let (alt, ctrl) = (Modifiers::ALT, Modifiers::CTRL | Modifiers::COMMAND);
        let cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;
        let word = Some(Way::Left(Step::Word));
        assert_eq!(of(Key::ArrowLeft, alt, true), word);
        assert_eq!(of(Key::ArrowLeft, ctrl, false), word);
        assert_eq!(of(Key::ArrowLeft, cmd, true), Some(Way::LineStart));
        assert_eq!(of(Key::ArrowUp, cmd, true), Some(Way::Start));
        assert_eq!(of(Key::End, ctrl, false), Some(Way::End));
        assert_eq!(of(Key::End, Modifiers::NONE, false), Some(Way::LineEnd));
        assert_eq!(of(Key::B, Modifiers::NONE, false), None);
    }
}
