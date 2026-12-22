// SPDX-License-Identifier: GPL-3.0-only
//! Playing a composition with its sound.
//!
//! The sound card is the clock: the playhead is wherever the sample being heard is, and
//! pictures follow it (docs/ARCHITECTURE.md). Playback loops over the work area. Without
//! an output device the system clock stands in, and the status bar says the sound is off.

use mish_audio::{Device, FootageAudio, Mixer, NoPcm, Pcm, Player, Program};
use mish_core::{Id, Project, Time};
use std::sync::Arc;
use std::time::Instant;

/// Where playback started: the frame on screen then and the moment it was heard.
enum Clock {
    Sound {
        player: Player,
        mixer: Mixer,
    },
    /// No sound: frames advance with the system clock.
    Silent {
        from: Time,
        at: Instant,
    },
}

pub struct Playback {
    pub comp: Id,
    clock: Clock,
    /// The work area, where playback loops.
    range: [Time; 2],
    /// Why there is no sound, if there is none.
    pub silent_because: Option<String>,
    /// Sound was asked for.
    pub sound: bool,
}

impl Playback {
    /// Start playing `comp` of `project` at `from`, inside `range`, with its sound or
    /// without.
    // FIXME: every turn of a loop comes here, so it opens the device, starts a media helper
    // and opens every file again, on the interface's thread: a gap in the sound, and dropping
    // the old player waits for a mix that may be reading a slow file.
    // FIXME: when the device goes away (headphones pulled out) its clock stops and playback
    // stands still; go on without sound, or with the new device.
    pub fn start(
        project: &Project,
        comp: Id,
        from: Time,
        range: [Time; 2],
        sound: bool,
    ) -> Playback {
        let from = if from < range[0] || from >= range[1] {
            range[0]
        } else {
            from
        };
        if !sound {
            return Playback {
                silent_because: None,
                sound: false,
                ..Playback::silent(comp, from, range, String::new())
            };
        }
        let sound = Device::default_output()
            .map_err(|e| e.to_string())
            .and_then(|device| {
                let mixer = Mixer::new(device.rate()).map_err(|e| e.to_string())?;
                // Footage sound comes from its own media helper, read on the mixing thread.
                let pcm: Arc<dyn Pcm + Send + Sync> = match mish_media::client::MediaClient::new() {
                    Ok(c) => {
                        let a = FootageAudio::new(c, device.rate());
                        a.sync(project);
                        Arc::new(a)
                    }
                    Err(_) => Arc::new(NoPcm),
                };
                let program = Program {
                    project: Arc::new(project.clone()),
                    comp,
                };
                let player = Player::start(&device, program, mixer.sample_at(from), pcm)
                    .map_err(|e| e.to_string())?;
                Ok(Clock::Sound { player, mixer })
            });
        match sound {
            Ok(clock) => Playback {
                comp,
                clock,
                range,
                silent_because: None,
                sound: true,
            },
            Err(why) => Playback::silent(comp, from, range, why),
        }
    }

    /// Playback without sound, timed by the system clock.
    pub fn silent(comp: Id, from: Time, range: [Time; 2], why: String) -> Playback {
        Playback {
            comp,
            clock: Clock::Silent {
                from,
                at: Instant::now(),
            },
            range,
            silent_because: Some(why),
            sound: true,
        }
    }

    /// The composition time being heard (or shown, without sound). `None` until the
    /// device has started; `Some(None)` means playback passed the work area's end and
    /// must start over at its beginning.
    pub fn now(&self) -> Option<Option<Time>> {
        let t = match &self.clock {
            Clock::Sound { player, mixer } => {
                let s = player.clock().heard()?;
                mixer.time_of(s.floor() as i64)
            }
            Clock::Silent { from, at } => {
                let dt = at.elapsed().as_secs_f64();
                Time(from.0 + (dt * mish_core::time::FLICKS_PER_SECOND as f64) as i64)
            }
        };
        Some((t < self.range[1]).then_some(t))
    }

    /// Edits made while playing are heard from now on.
    // FIXME: but not footage that was added or changed: its reader is not told (`sync`).
    pub fn update(&self, project: &Project) {
        if let Clock::Sound { player, .. } = &self.clock {
            player.set_program(Program {
                project: Arc::new(project.clone()),
                comp: self.comp,
            });
        }
    }

    /// The peaks being played, left and right, in dBFS. None without a sound device.
    pub fn peak_db(&self) -> Option<[f32; 2]> {
        match &self.clock {
            Clock::Sound { player, .. } => Some(player.meters().peak_db()),
            Clock::Silent { .. } => None,
        }
    }

    pub fn range(&self) -> [Time; 2] {
        self.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::time::FLICKS_PER_SECOND;

    #[test]
    fn silent_playback_runs_on_the_system_clock_and_ends_at_the_work_area() {
        let sec = Time(FLICKS_PER_SECOND);
        let pb = Playback::silent(Id(1), Time::ZERO, [Time::ZERO, sec], "test".into());
        std::thread::sleep(std::time::Duration::from_millis(60));
        let t = pb.now().expect("started").expect("inside the work area");
        assert!(
            t.as_seconds_f64() >= 0.05 && t.as_seconds_f64() < 0.5,
            "{t:?}"
        );
        // Started near the end: it asks to start over.
        let near = Time(sec.0 - FLICKS_PER_SECOND / 100);
        let pb = Playback::silent(Id(1), near, [Time::ZERO, sec], "test".into());
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(pb.now(), Some(None));
    }
}
