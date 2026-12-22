// SPDX-License-Identifier: GPL-3.0-only
use super::drag::snap_to;
use super::ruler::short_time;
use super::*;
use mish_core::layer::LayerKind;
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::time::FLICKS_PER_SECOND;

fn comp(n: usize) -> Comp {
    let mut c = Comp::new(CompSettings {
        width: 1920,
        height: 1080,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time(10 * FLICKS_PER_SECOND),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: MotionBlur::default(),
    });
    for i in 0..n {
        let id = Id(i as u64 + 1);
        let l = Layer::new(
            format!("Layer {i}"),
            LayerKind::Null,
            Time::ZERO,
            Time(10 * FLICKS_PER_SECOND),
        );
        c.layers.insert(id, l);
        c.order.push_back(id);
    }
    c
}

#[test]
fn rows_expand_and_filter() {
    let c = comp(3);
    let mut st = TimelineState::default();
    assert_eq!(rows(&c, &st).len(), 3);
    st.expanded.insert(Id(2));
    let r = rows(&c, &st);
    assert_eq!(r.len(), 3 + 5);
    assert_eq!(r[1].layer, Id(2));
    assert_eq!(r[2].kind, RowKind::Prop(0));
    st.search = "layer 2".into();
    let r = rows(&c, &st);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].layer, Id(3));
    // A property name finds that property on every layer.
    st.search = crate::i18n::tr("prop-opacity").to_lowercase();
    let r = rows(&c, &st);
    assert_eq!(r.len(), 6);
    assert!(
        r.iter()
            .filter(|x| matches!(x.kind, RowKind::Prop(_)))
            .count()
            == 3
    );
}

#[test]
fn only_rows_in_view_are_drawn() {
    assert_eq!(visible_range(500, 0.0, 240.0), (0, 11));
    assert_eq!(visible_range(500, 24.0 * 100.0 + 5.0, 240.0), (100, 11));
    assert_eq!(visible_range(500, 24.0 * 495.0, 240.0), (495, 5));
    assert_eq!(visible_range(3, 0.0, 240.0), (0, 3));
    assert_eq!(visible_range(0, 0.0, 240.0), (0, 0));
}

#[test]
fn easing_slows_the_start_and_the_end() {
    use mish_core::property::Keyframe;
    use mish_core::value::Value;
    let mut c = comp(1);
    let p = path(&[props::TRANSFORM, props::OPACITY]);
    let fr = FrameRate::FPS_25;
    {
        let l = c.layers.get_mut(&Id(1)).expect("layer");
        let prop = l.props.get_mut(&p).expect("opacity");
        prop.set_key(Keyframe::linear(Time::ZERO, Value::Scalar(0.0), 1));
        prop.set_key(Keyframe::linear(
            fr.frame_to_time(20),
            Value::Scalar(100.0),
            1,
        ));
    }
    let keys: BTreeSet<KeyRef> = [Time::ZERO, fr.frame_to_time(20)]
        .into_iter()
        .map(|time| KeyRef {
            layer: Id(1),
            path: p.clone(),
            time,
        })
        .collect();
    let cmd = interpolation_command(Id(9), &c, &keys, Interpolation::Ease).expect("command");
    let Command::Batch { commands, .. } = &cmd else {
        panic!("{cmd:?}");
    };
    assert_eq!(commands.len(), 2);
    let mut l = c.layers[&Id(1)].clone();
    for sub in commands {
        if let Command::SetKey { key, .. } = sub {
            assert_eq!(key.in_interp, mish_core::property::Interp::Bezier);
            assert!((key.out_ease[0].influence - 1.0 / 3.0).abs() < 1e-12);
            l.props.get_mut(&p).expect("opacity").set_key(key.clone());
        }
    }
    let at =
        |f: i64| mish_anim::eval::scalar_at(l.props.get(&p).expect("opacity"), fr.frame_to_time(f));
    // Linear would be 25 at a quarter of the way; eased it is well below.
    assert!(at(5) < 20.0, "eased start {}", at(5));
    assert!((at(10) - 50.0).abs() < 1.0, "symmetric middle {}", at(10));
    assert!(at(15) > 80.0, "eased end {}", at(15));
}

#[test]
fn ruler_steps_and_snapping() {
    assert_eq!(tick_step(10.0, 25), 10);
    assert_eq!(tick_step(1.0, 25), 125);
    assert_eq!(tick_step(64.0, 25), 1);
    assert_eq!(snap_to(10.3, &[0.0, 10.0, 12.0], 0.5), Some(10.0));
    assert_eq!(snap_to(11.2, &[0.0, 10.0, 12.0], 0.5), None);
    assert_eq!(short_time(25 * 61 + 3, FrameRate::FPS_25), "01:01:03");
}
