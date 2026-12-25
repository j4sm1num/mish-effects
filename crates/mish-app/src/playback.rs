// SPDX-License-Identifier: GPL-3.0-only
//! Playing a composition with its sound.
//!
//! The sound card is the clock: the playhead is wherever the sample being heard is, and
//! pictures follow it (docs/ARCHITECTURE.md). Playback goes over a range, once or round
//! and round. Without an output device the system clock stands in, and the status bar says
//! the sound is off.

use mish_audio::{Device, FootageAudio, Mixer, NoPcm, Pcm, Player, Program};
use mish_core::{Id, Project, Time};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A device lost sooner than this after the start is not tried again.
const SETTLED: Duration = Duration::from_secs(2);

enum Clock {
    Sound {
        player: Box<Player>,
        mixer: Mixer,
        project: Arc<Project>,
    },
    /// No sound: frames advance with the system clock, from `from` at `at`.
    Silent { from: Time, at: Instant },
}

pub struct Playback {
    pub comp: Id,
    clock: Clock,
    /// What is played.
    range: [Time; 2],
    /// Start over at the end of the range.
    repeat: bool,
    started: Instant,
    /// Why there is no sound, if there is none.
    pub silent_because: Option<String>,
    /// Sound was asked for.
    pub sound: bool,
}

/// How to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub range: [Time; 2],
    pub repeat: bool,
    pub sound: bool,
}

/// The range in samples, for the mixing thread to go round in.
fn turn(mixer: &Mixer, range: [Time; 2], repeat: bool) -> Option<[i64; 2]> {
    repeat.then(|| range.map(|t| mixer.sample_at(t)))
}

/// Where a clock that never stops is in a range that starts over.
fn around(t: Time, [a, b]: [Time; 2]) -> Time {
    if t < b || b <= a {
        t
    } else {
        Time(a.0 + (t.0 - a.0) % (b.0 - a.0))
    }
}

impl Playback {
    /// Start playing `comp` of `project` at `from`.
    pub fn start(project: &Project, comp: Id, from: Time, o: Options) -> Playback {
        let [a, b] = o.range;
        let from = if from < a || from >= b { a } else { from };
        let mut why = None;
        let mut clock = Clock::Silent {
            from,
            at: Instant::now(),
        };
        if o.sound {
            match Playback::with_sound(project, comp, from, o) {
                Ok(c) => clock = c,
                Err(e) => why = Some(e),
            }
        }
        Playback {
            comp,
            clock,
            range: o.range,
            repeat: o.repeat,
            started: Instant::now(),
            silent_because: why,
            sound: o.sound,
        }
    }

    fn with_sound(project: &Project, comp: Id, from: Time, o: Options) -> Result<Clock, String> {
        let device = Device::default_output().map_err(|e| e.to_string())?;
        let host = mish_render::plan::host();
        let mixer = Mixer::new(device.rate()).map_err(|e| e.to_string())?;
        // Footage sound comes from its own media helper, which starts and is read on the
        // mixing thread.
        let pcm: Arc<dyn Pcm + Send + Sync> = match mish_media::client::MediaClient::new() {
            Ok(c) => Arc::new(FootageAudio::new(c, device.rate())),
            Err(_) => Arc::new(NoPcm),
        };
        let project = Arc::new(project.clone());
        let program = Program {
            project: project.clone(),
            comp,
            turn: turn(&mixer, o.range, o.repeat),
        };
        let player = Player::start(&device, program, mixer.sample_at(from), pcm, host)
            .map_err(|e| e.to_string())?;
        Ok(Clock::Sound {
            player: Box::new(player),
            mixer,
            project,
        })
    }

    /// The composition time being heard (or shown, without sound). `None` until the
    /// device has started; `Some(None)` means the range has been played to its end.
    pub fn now(&self) -> Option<Option<Time>> {
        let t = match &self.clock {
            Clock::Sound { player, mixer, .. } => mixer.time_of(player.heard()?.floor() as i64),
            Clock::Silent { from, at } => {
                let dt = at.elapsed().as_secs_f64();
                let t = Time(from.0 + (dt * mish_core::time::FLICKS_PER_SECOND as f64) as i64);
                if self.repeat {
                    around(t, self.range)
                } else {
                    t
                }
            }
        };
        Some((t < self.range[1]).then_some(t))
    }

    /// Edits made while playing are heard from now on, also other files for footage.
    pub fn update(&mut self, next: &Project) {
        if let Clock::Sound { project, .. } = &mut self.clock {
            *project = Arc::new(next.clone());
            self.tell();
        }
    }

    /// Start over at the end of the range from now on, or not.
    pub fn set_repeat(&mut self, repeat: bool) {
        if self.repeat == repeat {
            return;
        }
        // The turns made so far are over.
        let now = self.now().flatten();
        if let (Clock::Silent { from, at }, Some(t)) = (&mut self.clock, now) {
            (*from, *at) = (t, Instant::now());
        }
        self.repeat = repeat;
        self.tell();
    }

    /// Give the mixing thread what it is to play now.
    fn tell(&self) {
        if let Clock::Sound {
            player,
            mixer,
            project,
        } = &self.clock
        {
            player.set_program(Program {
                project: project.clone(),
                comp: self.comp,
                turn: turn(mixer, self.range, self.repeat),
            });
        }
    }

    /// The sound device went away: carry on from `t` with the one there is now, or without
    /// sound if there is none or it did not last either. True if anything had to be done.
    pub fn recover(&mut self, t: Time) -> bool {
        let Clock::Sound {
            player, project, ..
        } = &self.clock
        else {
            return false;
        };
        if !player.is_lost() {
            return false;
        }
        let project = project.clone();
        let o = self.options();
        *self = if self.started.elapsed() < SETTLED {
            let quiet = Options { sound: false, ..o };
            Playback {
                sound: true,
                silent_because: Some(mish_audio::player::PlayError::NoDevice.to_string()),
                ..Playback::start(&project, self.comp, t, quiet)
            }
        } else {
            Playback::start(&project, self.comp, t, o)
        };
        true
    }

    pub fn options(&self) -> Options {
        Options {
            range: self.range,
            repeat: self.repeat,
            sound: self.sound,
        }
    }

    /// The peaks being played, left and right, in dBFS. None without a sound device.
    pub fn peak_db(&self) -> Option<[f32; 2]> {
        match &self.clock {
            Clock::Sound { player, .. } => Some(player.meters().peak_db()),
            Clock::Silent { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::time::FLICKS_PER_SECOND;

    fn ms(n: i64) -> Time {
        Time(FLICKS_PER_SECOND / 1000 * n)
    }

    fn quiet(from: Time, range: [Time; 2], repeat: bool) -> Playback {
        let o = Options {
            range,
            repeat,
            sound: false,
        };
        Playback::start(&Project::new(), Id(1), from, o)
    }

    #[test]
    fn silent_playback_runs_on_the_system_clock_and_ends_at_the_work_area() {
        let range = [Time::ZERO, ms(1000)];
        let pb = quiet(Time::ZERO, range, false);
        std::thread::sleep(Duration::from_millis(60));
        let t = pb.now().expect("started").expect("inside the work area");
        assert!(t >= ms(50) && t < ms(500), "{t:?}");
        let pb = quiet(ms(990), range, false);
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pb.now(), Some(None));
    }

    #[test]
    fn silent_playback_goes_round_and_can_stop_doing_so() {
        let range = [ms(100), ms(200)];
        assert_eq!(around(ms(199), range), ms(199));
        assert_eq!(around(ms(200), range), ms(100));
        assert_eq!(around(ms(430), range), ms(130));
        let mut pb = quiet(ms(100), range, true);
        std::thread::sleep(Duration::from_millis(250));
        let t = pb.now().expect("started").expect("still playing");
        assert!(t >= range[0] && t < range[1], "{t:?}");
        // It ends at the next end, not at one that is long past.
        pb.set_repeat(false);
        assert!(pb.now().flatten().is_some());
        std::thread::sleep(Duration::from_millis(110));
        assert_eq!(pb.now(), Some(None));
    }

    /// With the sound card of this computer, if it has one: a loop shorter than the sound
    /// that is mixed ahead. The composition is empty, so nothing is heard.
    #[test]
    fn a_loop_with_sound_keeps_its_device() {
        let o = Options {
            range: [ms(500), ms(600)],
            repeat: true,
            sound: true,
        };
        let mut pb = Playback::start(&Project::new(), Id(1), Time::ZERO, o);
        if let Some(why) = &pb.silent_because {
            eprintln!("skipping: {why}");
            return;
        }
        let (start, mut turns, mut last) = (Instant::now(), 0, Time::ZERO);
        while turns < 5 && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(3));
            let Some(now) = pb.now() else { continue };
            let t = now.expect("a loop has no end");
            assert!(t >= o.range[0] && t < o.range[1], "{t:?}");
            turns += usize::from(t < last);
            last = t;
            assert!(!pb.recover(t), "the device is there");
        }
        assert_eq!(turns, 5);
        pb.set_repeat(false);
        let start = Instant::now();
        while pb.now() != Some(None) && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(3));
        }
        assert_eq!(pb.now(), Some(None));
    }
}
