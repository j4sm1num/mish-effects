// SPDX-License-Identifier: GPL-3.0-only
//! Drags in the timeline: each change of position is a command, all of one drag are one
//! undo step.

use super::*;

#[derive(Clone, Debug)]
pub(super) enum Drag {
    Scrub,
    /// Moving or trimming a layer bar. `last` is the frame delta sent last.
    Bar {
        layer: Id,
        part: BarPart,
        orig: (Time, Time, Time),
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarPart {
    Move,
    In,
    Out,
}

/// The candidate closest to `x` within `limit`, if any.
pub fn snap_to(x: f64, candidates: &[f64], limit: f64) -> Option<f64> {
    candidates
        .iter()
        .copied()
        .filter(|c| (c - x).abs() <= limit)
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}

/// Continue the drag in progress: send its command, end it when the button is up.
pub(super) fn drags(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, cx: &mut Ctx<'_>, len: i64) {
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
    let snap_points = |skip: Id| -> Vec<f64> {
        let mut v = vec![*cx.frame as f64, 0.0, len as f64];
        for (id, l) in &cx.comp.layers {
            if *id != skip {
                v.push(fr.time_to_frame(l.in_point) as f64);
                v.push(fr.time_to_frame(l.out_point) as f64);
            }
        }
        v.push(fr.time_to_frame(cx.comp.work_area[0]) as f64);
        v.push(fr.time_to_frame(cx.comp.work_area[1]) as f64);
        v
    };
    if !down {
        // Released: moved keys stay selected at their new times.
        if let Drag::Keys { last, orig, .. } = &drag {
            let of = |r: &KeyRef| orig.iter().any(|(l, p, _)| *l == r.layer && *p == r.path);
            st.keys = keyboard::follow_keys(cx.comp, &st.keys, *last, of);
        }
        return;
    }
    match &mut drag {
        Drag::Scrub => {}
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
            let (in0, out0, start0) = *orig;
            let mut delta = (frame_now - *from).round() as i64;
            let (fi, fo) = (fr.time_to_frame(in0), fr.time_to_frame(out0));
            if snapping {
                let pts = snap_points(*layer);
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
                let (in_point, out_point, start_time) =
                    keyboard::retimed(fr, (in0, out0, start0), *part, delta);
                if let Some(l) = cx.comp.layers.get(layer) {
                    cx.edits.push((
                        Command::SetTiming {
                            at: cx.at(*layer),
                            in_point,
                            out_point,
                            start_time,
                            stretch: l.stretch,
                        },
                        Some(*gesture),
                    ));
                }
            }
        }
        Drag::Keys {
            from,
            last,
            orig,
            gesture,
        } => {
            let delta = (frame_now - *from).round() as i64;
            if delta != *last {
                *last = delta;
                let command = keyboard::moved_keys(cx.comp_id, cx.comp, orig, &st.keys, delta);
                cx.edits.extend(command.map(|c| (c, Some(*gesture))));
            }
        }
        Drag::Navigator { grab } => {
            let k = len as f64 / f64::from(geo.nav.width().max(1.0));
            let span = f64::from(geo.time.width() / geo.ppf);
            st.start = (f64::from(q.x - geo.nav.left()) * k - *grab).clamp(-span * 0.5, len as f64);
        }
    }
    st.drag = Some(drag);
}
