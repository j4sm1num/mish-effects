// SPDX-License-Identifier: GPL-3.0-only
//! Markers of the composition, on the ruler, and of layers, on their bars: dragging them,
//! and the window with their comment, colour and length.

use super::*;
use crate::fields::{self, Format};
use mish_core::layer::Marker;

/// Whose markers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Comp,
    Layer(Id),
}

/// One marker by its number.
pub type MarkerRef = (Owner, usize);

/// The markers of `owner`, with their composition times.
fn list(comp: &Comp, owner: Owner) -> Vec<(Marker, Time)> {
    match owner {
        Owner::Comp => comp.markers.iter().map(|m| (m.clone(), m.time)).collect(),
        Owner::Layer(id) => comp.layers.get(&id).map_or_else(Vec::new, |l| {
            let at = |m: &Marker| (m.clone(), comp_time(l, m.time));
            l.markers.iter().map(at).collect()
        }),
    }
}

fn set_markers(comp_id: Id, owner: Owner, markers: Vec<Marker>) -> Command {
    match owner {
        Owner::Comp => Command::SetCompMarkers {
            comp: comp_id,
            markers,
        },
        Owner::Layer(layer) => Command::SetLayerMarkers {
            at: LayerRef {
                comp: comp_id,
                layer,
            },
            markers,
        },
    }
}

/// `f` applied to the marker `r`; without it if `f` says so.
fn changed(
    comp_id: Id,
    comp: &Comp,
    (owner, i): MarkerRef,
    f: impl FnOnce(&mut Marker) -> bool,
) -> Option<Command> {
    let mut all: Vec<Marker> = list(comp, owner).into_iter().map(|(m, _)| m).collect();
    if !f(all.get_mut(i)?) {
        all.remove(i);
    }
    Some(set_markers(comp_id, owner, all))
}

/// Marks composition time `t`: on the selected layers, or on the composition if none is
/// selected or `on_comp`. If everything is marked there already, that marker is opened.
pub fn mark(
    comp_id: Id,
    comp: &Comp,
    st: &mut TimelineState,
    t: Time,
    on_comp: bool,
) -> Option<Command> {
    let fr = comp.settings.frame_rate;
    let free = |id: &&Id| comp.layers.get(*id).is_some_and(|l| !l.switches.lock);
    let layers = st.selected.iter().filter(free).map(|id| Owner::Layer(*id));
    let mut owners: Vec<Owner> = if on_comp {
        Vec::new()
    } else {
        layers.collect()
    };
    if owners.is_empty() {
        if !on_comp && !st.selected.is_empty() {
            // Only locked layers are selected.
            return None;
        }
        owners.push(Owner::Comp);
    }
    let frame = fr.time_to_frame(t);
    let mut commands = Vec::new();
    for owner in &owners {
        let all = list(comp, *owner);
        if all.iter().any(|(_, at)| fr.time_to_frame(*at) == frame) {
            continue;
        }
        let time = match owner {
            Owner::Comp => t,
            Owner::Layer(id) => layer_time(comp.layers.get(id)?, t),
        };
        let mut all: Vec<Marker> = all.into_iter().map(|(m, _)| m).collect();
        all.push(Marker {
            time,
            duration: Time::ZERO,
            comment: String::new(),
            label: 0,
        });
        all.sort_by_key(|m| m.time);
        commands.push(set_markers(comp_id, *owner, all));
    }
    if commands.is_empty() {
        let at = |(_, t): &(Marker, Time)| fr.time_to_frame(*t) == frame;
        let i = list(comp, owners[0]).iter().position(at)?;
        st.open_marker = Some((owners[0], i));
        return None;
    }
    Some(Command::Batch {
        label: "cmd-markers".into(),
        commands,
    })
}

/// The nearest frame with a marker of the composition or a selected layer after `frame`,
/// or before it.
pub fn marker_frame(comp: &Comp, st: &TimelineState, frame: i64, forward: bool) -> Option<i64> {
    let fr = comp.settings.frame_rate;
    let owners = st.selected.iter().map(|id| Owner::Layer(*id));
    let frames = owners
        .chain([Owner::Comp])
        .flat_map(|o| list(comp, o))
        .map(|(_, t)| fr.time_to_frame(t))
        .filter(|f| (0..comp.settings.duration_frames()).contains(f));
    if forward {
        frames.filter(|f| *f > frame).min()
    } else {
        frames.filter(|f| *f < frame).max()
    }
}

/// A marker being dragged.
#[derive(Clone, Debug)]
pub(super) struct MarkerDrag {
    marker: MarkerRef,
    /// The frame it was at, and where the pointer took it.
    at: i64,
    from: f64,
    last: i64,
    gesture: Gesture,
}

impl MarkerDrag {
    /// The marker under the pointer at frame `to`, which `snap` may pull somewhere.
    pub fn go(&mut self, cx: &mut Ctx<'_>, to: f64, snap: impl Fn(f64) -> Option<f64>) {
        let to = self.at as f64 + to - self.from;
        let frame = snap(to).unwrap_or(to).round() as i64;
        if frame == self.last {
            return;
        }
        self.last = frame;
        let t = cx.fr().frame_to_time(frame);
        let layer = match self.marker.0 {
            Owner::Comp => None,
            Owner::Layer(id) => cx.comp.layers.get(&id),
        };
        let time = layer.map_or(t, |l| layer_time(l, t));
        let command = changed(cx.comp_id, cx.comp, self.marker, |m| {
            m.time = time;
            true
        });
        cx.edits.extend(command.map(|c| (c, Some(self.gesture))));
    }
}

/// Draw the markers of `owner` with their tips at the height `top`, inside `clip`, and let
/// them be dragged and opened.
pub(super) fn markers_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    owner: Owner,
    top: f32,
    clip: Rect,
) {
    let all = list(cx.comp, owner);
    if all.is_empty() {
        return;
    }
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let x_at = |t: Time| geo.x_of(fr.time_to_frame(t) as f64);
    let layer = match owner {
        Owner::Comp => None,
        Owner::Layer(id) => cx.comp.layers.get(&id),
    };
    let locked = layer.is_some_and(|l| l.switches.lock);
    for (i, (m, t)) in all.iter().enumerate() {
        let x = x_at(*t);
        // Its length, and the comment as far as the next marker.
        let after = Time(m.time.0.saturating_add(m.duration.0));
        let end = x_at(layer.map_or(after, |l| comp_time(l, after)));
        let c = label_color(m.label).unwrap_or(p.text);
        let painter = ui.painter().with_clip_rect(clip);
        if end > x + 1.0 {
            let y = top + 1.0;
            painter.line_segment([pos2(x, y), pos2(end, y)], Stroke::new(2.0, c));
        }
        let tip = vec![
            pos2(x - 4.0, top),
            pos2(x + 4.0, top),
            pos2(x + 4.0, top + 4.0),
            pos2(x, top + 8.0),
            pos2(x - 4.0, top + 4.0),
        ];
        painter.add(egui::Shape::convex_polygon(tip, c, Stroke::NONE));
        let line = m.comment.lines().next().unwrap_or_default();
        if !line.is_empty() {
            let next = all.get(i + 1).map_or(clip.right(), |(_, t)| x_at(*t) - 6.0);
            let room = Rect::from_min_max(pos2(x + 6.0, clip.top()), pos2(next, clip.bottom()));
            painter.with_clip_rect(room.intersect(clip)).text(
                pos2(x + 7.0, top - 2.0),
                Align2::LEFT_TOP,
                line,
                FontId::proportional(10.0),
                p.text,
            );
        }
        let hit = Rect::from_center_size(pos2(x, top + 4.0), Vec2::new(10.0, 12.0));
        let hit = hit.intersect(clip);
        if hit.width() <= 0.0 {
            continue;
        }
        let sense = if locked {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };
        let resp = ui.interact(
            hit,
            egui::Id::unique(("tl-marker", cx.comp_id, owner, i)),
            sense,
        );
        resp.widget_info(|| {
            let frame = fr.time_to_frame(*t);
            let name = crate::i18n::trf("a11y-marker", &[("frame", frame.into())]);
            egui::WidgetInfo::labeled(egui::Role::Button, !locked, name)
        });
        let open = egui::Popup::default_response_id(&resp);
        if st.open_marker == Some((owner, i)) {
            st.open_marker = None;
            egui::Popup::open_id(ui.ctx(), open);
        }
        if resp.drag_started()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            let at = fr.time_to_frame(*t);
            st.drag = Some(Drag::Marker(MarkerDrag {
                marker: (owner, i),
                at,
                from: geo.frame_at(q.x),
                last: at,
                gesture: Gesture::fresh(),
            }));
        }
        egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| edit(ui, cx, (owner, i), m));
        if !m.comment.is_empty() && !egui::Popup::is_id_open(ui.ctx(), open) {
            resp.on_hover_text(&m.comment);
        }
    }
}

/// Comment, colour and length of a marker. All changes while this is open are one step.
fn edit(ui: &mut Ui, cx: &mut Ctx<'_>, r: MarkerRef, m: &Marker) {
    ui.set_max_width(230.0);
    let key = ui.scope_id().with("marker_edit");
    let kept: Option<Gesture> = ui.data(|d| d.get_temp(key));
    // A window that was not there in the last frame begins a new step.
    let shown = ui.scope_id().with("marker_frame");
    let now = ui.ctx().cumulative_pass_nr();
    let last: Option<u64> = ui.data(|d| d.get_temp(shown));
    let fresh = last.is_none_or(|l| now > l + 1);
    let gesture = kept.filter(|_| !fresh).unwrap_or_else(Gesture::fresh);
    ui.data_mut(|d| {
        d.insert_temp(key, gesture);
        d.insert_temp(shown, now);
    });
    let mut next = m.clone();
    let field = ui.add(
        egui::TextEdit::multiline(&mut next.comment)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .hint_text(tr("marker-comment")),
    );
    crate::focus::name(&field, tr("marker-comment"));
    if fresh {
        field.request_focus();
    }
    if let Some(label) = menus::label_chips(ui, m.label) {
        next.label = label;
    }
    ui.horizontal(|ui| {
        ui.label(tr("marker-length"));
        let fmt = Format::plain(0.05)
            .suffix(tr("unit-seconds"))
            .range(0.0, 86_400.0);
        let seconds = m.duration.as_seconds_f64();
        let id = egui::Id::unique("marker_length");
        let name = tr("marker-length");
        if let Some(c) = fields::number(ui, id, seconds, fmt, 90.0, false, name) {
            let long = c.value * mish_core::time::FLICKS_PER_SECOND as f64;
            next.duration = Time(long.round() as i64);
        }
    });
    ui.separator();
    let mut keep = true;
    if widgets::menu_item(ui, tr("marker-delete"), None, true).clicked() {
        keep = false;
        ui.close();
    }
    if !keep || next != *m {
        let command = changed(cx.comp_id, cx.comp, r, |m| {
            *m = next;
            keep
        });
        cx.edits.extend(command.map(|c| (c, Some(gesture))));
    }
}
