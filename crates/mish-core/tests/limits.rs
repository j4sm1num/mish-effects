// SPDX-License-Identifier: GPL-3.0-only
//! Values at the edges, as a damaged or hostile file may have them.

use mish_core::layer::{Layer, LayerKind, Marker, Stretch};
use mish_core::project::CompSettings;
use mish_core::{CmdError, Command, FrameRate, Id, LayerRef, Project, Time};

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

fn settings(duration: Time) -> CompSettings {
    CompSettings {
        width: 16,
        height: 16,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration,
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: Default::default(),
    }
}

fn with_comp(id: Id) -> Result<Project, CmdError> {
    let mut p = Project::new();
    Command::AddComp {
        id,
        name: "c".into(),
        parent: None,
        settings: settings(Time(10 * S)),
    }
    .apply(&mut p)?;
    Ok(p)
}

#[test]
fn a_shorter_composition_keeps_a_work_area_to_play() {
    let comp = Id(1);
    for (before, after) in [
        ([2, 9], [2, 4]),
        ([1, 3], [1, 3]),
        // All of it was after the new end.
        ([5, 9], [0, 4]),
        ([4, 9], [0, 4]),
    ] {
        let mut p = with_comp(comp).expect("comp");
        let range = before.map(|s| Time(s * S));
        let set = Command::SetWorkArea { comp, range };
        set.apply(&mut p).expect("work area");
        Command::SetCompSettings {
            comp,
            settings: settings(Time(4 * S)),
        }
        .apply(&mut p)
        .expect("settings");
        let got = p.comp(comp).expect("comp").work_area;
        assert_eq!(got, after.map(|s| Time(s * S)), "{before:?}");
    }
}

#[test]
fn the_last_id_is_refused() {
    assert!(with_comp(Id(u64::MAX - 1)).is_ok());
    assert_eq!(
        with_comp(Id(u64::MAX)).err(),
        Some(CmdError::IdInUse(Id(u64::MAX)))
    );
}

#[test]
fn times_that_calculations_overflow_with_are_refused() {
    let comp = Id(1);
    let far = Time(Time::MAX.0 + 1);
    let mut p = with_comp(comp).expect("comp");
    let mut refused = |c: Command| assert!(c.apply(&mut p).is_err(), "{c:?}");
    refused(Command::SetCompSettings {
        comp,
        settings: settings(far),
    });
    refused(Command::SetCompMarkers {
        comp,
        markers: vec![Marker {
            time: Time(i64::MIN),
            duration: Time::ZERO,
            comment: String::new(),
            label: 0,
        }],
    });
    let layer = |start, end| Layer::new("l", LayerKind::Null, start, end);
    let add = |l| Command::AddLayer {
        comp,
        id: Id(2),
        index: 0,
        layer: Box::new(l),
    };
    refused(add(layer(Time(i64::MIN), Time::ZERO)));
    refused(add(layer(Time::ZERO, Time(i64::MAX))));
    let mut l = layer(Time::ZERO, Time::MAX);
    l.stretch = Stretch {
        num: i32::MIN,
        den: 1,
    };
    refused(add(l.clone()));
    l.stretch = Stretch::NORMAL;
    add(l).apply(&mut p).expect("the limit itself is fine");
    let at = LayerRef { comp, layer: Id(2) };
    let reversed = mish_core::Command::SetTiming {
        at,
        in_point: Time(-Time::MAX.0),
        out_point: Time::MAX,
        start_time: Time::MAX,
        stretch: Stretch::REVERSED,
    };
    assert!(reversed.apply(&mut p).is_ok());
}
