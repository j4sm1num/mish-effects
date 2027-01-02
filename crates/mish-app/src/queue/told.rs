// SPDX-License-Identifier: GPL-3.0-only
//! What the queue says of its renders, in the language of the window.

use super::Concern;
use crate::i18n::{tr, trf};
use mish_export::{Broken, Report, Unread, Warning, Wrote};
use std::time::Duration;

/// What a render wrote and what went wrong on the way, in the language of the window.
pub fn told(r: &Report) -> String {
    let frames = |n: i64| trf("comp-frames", &[("n", n.into())]);
    let mut said = match &r.wrote {
        Wrote::Frames(n) => frames(*n),
        Wrote::Movie {
            frames: n,
            video,
            audio,
        } => {
            let with = match audio {
                Some(audio) => format!("{video} + {audio}"),
                None => video.clone(),
            };
            let names = [("frames", frames(*n).into()), ("with", with.into())];
            trf("rq-with", &names)
        }
        Wrote::Sound { seconds } => {
            let seconds = (seconds * 100.0).round() / 100.0;
            let time = format!("{seconds}{}", tr("unit-seconds"));
            trf("rq-sound", &[("time", time.into())])
        }
    };
    let mut broken = 0_i64;
    let mut warnings = Vec::new();
    for w in &r.warnings {
        match w {
            Warning::Without(files) => warnings.push(named("rq-without", files)),
            Warning::Proxies(names) => {
                let names = ("files", names.join(", ").into());
                warnings.push(trf("rq-from-proxies", &[names]));
            }
            Warning::Expression(_) => broken += 1,
        }
    }
    if broken > 0 {
        warnings.push(trf("expression-problems", &[("n", broken.into())]));
    }
    for w in warnings {
        said = trf("rq-but", &[("what", said.into()), ("warning", w.into())]);
    }
    said
}

/// Which expressions did not work and why, one in a line: too much to be always there.
pub fn details(r: &Report) -> Vec<String> {
    const MOST: usize = 8;
    let broken = r.warnings.iter().filter_map(|w| match w {
        Warning::Expression(b) => Some(b),
        Warning::Without(_) | Warning::Proxies(_) => None,
    });
    let line = |b: &Broken| format!("{} ({}): {}", b.layer, b.comp, b.problem.message);
    let mut all: Vec<String> = broken.clone().take(MOST).map(line).collect();
    if broken.count() > MOST {
        all.push("…".into());
    }
    all
}

/// A message about footage, which goes by its names in the project.
pub fn named(key: &str, files: &[Unread]) -> String {
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    trf(key, &[("files", names.join(", ").into())])
}

/// How long something takes, as a clock shows it.
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// What should be known before the start.
pub fn concern(c: &Concern) -> String {
    match c {
        Concern::Files(names) => trf("rq-before-files", &[("files", names.join(", ").into())]),
        Concern::Proxies(names) => trf("rq-before-proxies", &[("files", names.join(", ").into())]),
        Concern::Fonts(names) => trf("rq-before-fonts", &[("fonts", names.join(", ").into())]),
        Concern::Room { needs, has } => {
            let size = crate::app::size;
            let both = [("needs", size(*needs).into()), ("has", size(*has).into())];
            trf("rq-before-room", &both)
        }
    }
}
