// SPDX-License-Identifier: GPL-3.0-only
//! For the tests of this crate.

use crate::svg::{Drawing, Error, Names};
use mish_core::project::{CompSettings, Footage, MotionBlur};
use mish_core::{FrameRate, Project, Time};

/// A file as the composition "film" of a project of its own.
pub fn film(data: &[u8]) -> Result<(Project, Drawing), Error> {
    let d = crate::read(data, &Names::default())?;
    let mut p = Project::new();
    let like = CompSettings {
        width: 1,
        height: 1,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_30,
        duration: FrameRate::FPS_30.frame_to_time(30),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: MotionBlur::default(),
    };
    let there: Vec<_> = (0..d.pictures.len())
        .map(|i| Some(Footage::file(i.to_string())))
        .collect();
    for c in d.commands(p.peek_id(), "film", None, &like, &there) {
        c.apply(&mut p).expect("the project takes it");
    }
    Ok((p, d))
}
