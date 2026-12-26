// SPDX-License-Identifier: GPL-3.0-only
//! Drags in the timeline: each change of position is a command, all of one drag are one
//! undo step.

use super::*;

#[derive(Clone, Debug)]
pub(super) enum Drag {
    Scrub,
    /// Moving layers up and down the stack.
    Order,
    /// Moving the selected masks or shapes of a layer; `item` is the one under the pointer.
    Items {
        layer: Id,
        item: mish_anim::drawing::Item,
    },
    /// Moving or trimming the bars of layers: `layer` is the one under the pointer, `orig`
    /// has the in, out and start times of all of them. `last` is the frame delta sent last.
    Bar {
        layer: Id,
        part: BarPart,
        orig: Vec<(Id, (Time, Time, Time))>,
        from: f64,
        last: i64,
        gesture: Gesture,
    },
    Keys {
        from: f64,
        last: i64,
        orig: Vec<(Id, Vec<String>, Property)>,
        gesture: Gesture,
    },
    WorkArea {
        end: bool,
        gesture: Gesture,
    },
    Navigator {
        grab: f64,
    },
    Marker(markers::MarkerDrag),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarPart {
    Move,
    In,
    Out,
}

/// How many times its distance from the edge the view goes in a second with a pointer beyond it.
const GO_ALONG: f32 = 8.0;

/// The candidate closest to `x` within `limit`, if any.
pub fn snap_to(x: f64, candidates: &[f64], limit: f64) -> Option<f64> {
    candidates
        .iter()
        .copied()
        .filter(|c| (c - x).abs() <= limit)
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}

/// Past an edge of the time area the view goes along with the pointer, faster the farther it is.
fn go_along(ui: &Ui, st: &mut TimelineState, geo: &Geo, x: f32, comp: &Comp, len: i64) {
    let past = (x - geo.time.right()).max(0.0) + (x - geo.time.left()).min(0.0);
    if past == 0.0 {
        return;
    }
    let before = st.start;
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    st.start += f64::from(past.clamp(-200.0, 200.0) * GO_ALONG * dt / geo.ppf);
    // Not farther than one can scroll, but not back from where the view is.
    st.hold(geo.time.width(), extent(comp, len));
    if past > 0.0 {
        st.start = st.start.max(before);
    } else {
        st.start = st.start.min(before);
    }
    if st.start != before {
        ui.ctx().request_repaint();
    }
}

/// Continue the drag in progress: send its command, end it when the button is up.
pub(super) fn drags(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    len: i64,
    rows: &[RowItem],
) {
    let Some(mut drag) = st.drag.take() else {
        return;
    };
    let down = ui.input(|i| i.pointer.primary_down());
    let Some(q) = ui.input(|i| i.pointer.interact_pos()) else {
        st.drag = Some(drag);
        return;
    };
    let fr = cx.fr();
    let frame_now = geo.frame_at(q.x);
    // Snap to what lines up: the playhead, the ends of every layer, the work area.
    let limit = f64::from(SNAP / geo.ppf);
    let snapping = st.snap != ui.input(|i| i.modifiers.command);
    let snap_points = |skip: &[(Id, (Time, Time, Time))]| -> Vec<f64> {
        let mut v = vec![*cx.frame as f64, 0.0, len as f64];
        for (id, l) in &cx.comp.layers {
            if !skip.iter().any(|(s, _)| s == id) {
                v.push(fr.time_to_frame(l.in_point) as f64);
                v.push(fr.time_to_frame(l.out_point) as f64);
            }
        }
        v.push(fr.time_to_frame(cx.comp.work_area[0]) as f64);
        v.push(fr.time_to_frame(cx.comp.work_area[1]) as f64);
        v
    };
    if !down {
        match &drag {
            // Released: moved keys stay selected at their new times.
            Drag::Keys { last, orig, .. } => {
                st.keys = keyboard::follow_keys(cx.comp, &st.keys, orig, &st.keys, *last);
            }
            Drag::Order => arrange::order_drop(st, geo, cx, q.y, rows),
            Drag::Items { layer, item } => {
                items::items_drag(ui, st, geo, cx, rows, (*layer, *item), q.y, true);
            }
            _ => {}
        }
        return;
    }
    let in_time = matches!(
        drag,
        Drag::Scrub
            | Drag::Keys { .. }
            | Drag::Bar { .. }
            | Drag::WorkArea { .. }
            | Drag::Marker(_)
    );
    if in_time {
        go_along(ui, st, geo, q.x, cx.comp, len);
    }
    match &mut drag {
        Drag::Scrub => {}
        Drag::Order => {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return;
            }
            arrange::order_drag(ui, st, geo, q.y, rows);
        }
        Drag::Items { layer, item } => {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return;
            }
            items::items_drag(ui, st, geo, cx, rows, (*layer, *item), q.y, false);
        }
        Drag::WorkArea { end, gesture } => {
            let f = frame_now.round().clamp(0.0, len as f64) as i64;
            let wa = cx.comp.work_area;
            let (a0, b0) = (fr.time_to_frame(wa[0]), fr.time_to_frame(wa[1]));
            let (a, b) = if *end {
                (a0, f.max(a0 + 1))
            } else {
                (f.min(b0 - 1), b0)
            };
            if (a, b) != (a0, b0) {
                cx.edits.push((
                    Command::SetWorkArea {
                        comp: cx.comp_id,
                        range: [fr.frame_to_time(a), fr.frame_to_time(b)],
                    },
                    Some(*gesture),
                ));
            }
        }
        Drag::Bar {
            layer,
            part,
            orig,
            from,
            last,
            gesture,
        } => {
            let Some((_, (in0, out0, _))) = orig.iter().find(|(id, _)| id == layer).copied() else {
                return;
            };
            let mut delta = (frame_now - *from).round() as i64;
            let (fi, fo) = (fr.time_to_frame(in0), fr.time_to_frame(out0));
            if snapping {
                let pts = snap_points(orig);
                let ends: &[i64] = match part {
                    BarPart::Move => &[fi, fo],
                    BarPart::In => &[fi],
                    BarPart::Out => &[fo],
                };
                // The end closest to something to snap to decides.
                let best = ends
                    .iter()
                    .filter_map(|e| {
                        let x = (e + delta) as f64;
                        snap_to(x, &pts, limit).map(|s| (s - x, *e))
                    })
                    .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
                if let Some((d, _)) = best {
                    delta += d.round() as i64;
                }
            }
            if delta != *last {
                *last = delta;
                let commands = orig.iter().filter_map(|(id, was)| {
                    let l = cx.comp.layers.get(id)?;
                    let (in_point, out_point, start_time) =
                        keyboard::retimed(fr, *was, *part, delta);
                    Some(Command::SetTiming {
                        at: cx.at(*id),
                        in_point,
                        out_point,
                        start_time,
                        stretch: l.stretch,
                    })
                });
                let timing = Command::Batch {
                    label: "cmd-layer-timing".into(),
                    commands: commands.collect(),
                };
                cx.edits.push((timing, Some(*gesture)));
            }
        }
        Drag::Keys {
            from,
            last,
            orig,
            gesture,
        } => {
            let delta = (frame_now - *from).round() as i64;
            let delta = keyboard::within(cx.comp, orig, &st.keys, delta);
            if delta != *last {
                *last = delta;
                let command = keyboard::moved_keys(cx.comp_id, cx.comp, orig, &st.keys, delta);
                cx.edits.extend(command.map(|c| (c, Some(*gesture))));
            }
        }
        Drag::Marker(m) => {
            let points = snap_points(&[]);
            m.go(cx, frame_now, |f| {
                snapping.then(|| snap_to(f, &points, limit)).flatten()
            });
        }
        Drag::Navigator { grab } => {
            let k = len as f64 / f64::from(geo.nav.width().max(1.0));
            st.start = f64::from(q.x - geo.nav.left()) * k - *grab;
            st.hold(geo.time.width(), extent(cx.comp, len));
        }
    }
    st.drag = Some(drag);
}
