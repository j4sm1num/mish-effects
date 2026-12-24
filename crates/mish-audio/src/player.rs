// SPDX-License-Identifier: GPL-3.0-only
//! Playback through the system's audio device.
//!
//! A mixing thread renders the composition ahead of time into a lock-free ring; the
//! device callback only copies from the ring, measures levels and tells the [`Clock`]
//! which mix sample its buffer starts with and when it will be heard. When the mix falls
//! behind, the device plays silence and the clock holds still, so pictures wait for
//! sound instead of running ahead of it.

use crate::clock::{Clock, SystemTime};
use crate::levels::Meters;
use crate::mix::{Mixer, Pcm};
use crate::track::{Track, Turn};
use cpal::ErrorKind;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mish_core::{Id, Project};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Samples mixed per step of the mixing thread.
const BLOCK: usize = 1024;
/// Ring size in stereo samples: about 170 ms at 48 kHz.
const RING: usize = 8192;
/// A device that asks for nothing for this long is gone, whether it says so or not.
const SILENT: Duration = Duration::from_secs(1);
/// The same for its very first request: some take their time to wake up.
const WAKING: Duration = Duration::from_secs(4);

#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("no audio output device")]
    NoDevice,
    #[error("audio device: {0}")]
    Device(String),
    #[error("the device runs at {0} Hz, which MISH cannot mix at")]
    Rate(u32),
}

/// The output device and its format.
pub struct Device {
    device: cpal::Device,
    config: cpal::SupportedStreamConfig,
    pub name: String,
}

impl std::fmt::Debug for Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Device")
            .field("name", &self.name)
            .field("rate", &self.rate())
            .finish()
    }
}

impl Device {
    /// The system's default output.
    pub fn default_output() -> Result<Device, PlayError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(PlayError::NoDevice)?;
        let config = device
            .default_output_config()
            .map_err(|e| PlayError::Device(e.to_string()))?;
        let name = device
            .description()
            .map(|d| d.name().to_owned())
            .unwrap_or_else(|_| "output".to_owned());
        Ok(Device {
            device,
            config,
            name,
        })
    }

    pub fn rate(&self) -> u32 {
        self.config.sample_rate()
    }

    pub fn channels(&self) -> u16 {
        self.config.channels()
    }
}

/// What the mixing thread plays; swapped by the interface while playing.
#[derive(Clone, Debug)]
pub struct Program {
    pub project: Arc<Project>,
    pub comp: Id,
    /// Go round in these samples of the composition.
    pub turn: Option<Turn>,
}

/// The device will not play any more. Other errors are passing: a buffer came late, or
/// the system moved the stream to another output by itself.
fn is_fatal(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::Xrun
            | ErrorKind::DeviceChanged
            | ErrorKind::RealtimeDenied
            | ErrorKind::DeviceBusy
    )
}

pub struct Player {
    _stream: cpal::Stream,
    clock: Arc<Clock>,
    meters: Arc<Meters>,
    program: Arc<Mutex<Program>>,
    _stop: Stopper,
    underruns: Arc<AtomicU64>,
    track: Arc<Track>,
    lost: Arc<AtomicBool>,
    started: Instant,
}

impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Player")
            .field("clock", &self.clock)
            .finish()
    }
}

impl Player {
    /// Starts playing `program` from mix sample `from` (at the device's rate). `pcm` must
    /// deliver footage at the device's rate too; `host` answers expressions.
    pub fn start(
        device: &Device,
        program: Program,
        from: i64,
        pcm: Arc<dyn Pcm + Send + Sync>,
        host: mish_expr::Host,
    ) -> Result<Player, PlayError> {
        let rate = device.rate();
        let mixer = Mixer::new(rate).map_err(|_| PlayError::Rate(rate))?;
        let mixer = mixer.with_host(host);
        let channels = usize::from(device.channels().max(1));
        let (mut tx, mut rx) = rtrb::RingBuffer::<f32>::new(2 * RING);
        let clock = Arc::new(Clock::new(rate, Box::new(SystemTime::default())));
        let meters = Arc::new(Meters::default());
        let program = Arc::new(Mutex::new(program));
        let stop = Arc::new(AtomicBool::new(false));
        let underruns = Arc::new(AtomicU64::new(0));
        // What is asked about is in the ring or in the device's own buffers.
        let track = Arc::new(Track::new(from, i64::from(rate) * 4));
        let lost = Arc::new(AtomicBool::new(false));

        // Nobody waits for this thread: it may be reading a slow file when it is told to
        // stop, and it owns all it uses.
        {
            let program = program.clone();
            let stop = stop.clone();
            let track = track.clone();
            std::thread::Builder::new()
                .name("mish-audio-mix".into())
                .spawn(move || {
                    let mut played = 0;
                    let mut known: Option<Arc<Project>> = None;
                    let mut block = vec![0.0f32; 2 * BLOCK];
                    while !stop.load(Ordering::Acquire) {
                        if tx.slots() < block.len() {
                            std::thread::sleep(Duration::from_millis(2));
                            continue;
                        }
                        let p = match program.lock() {
                            Ok(p) => p.clone(),
                            Err(_) => break,
                        };
                        if known.as_ref().is_none_or(|k| !Arc::ptr_eq(k, &p.project)) {
                            pcm.follow(&p.project);
                            known = Some(p.project.clone());
                        }
                        track.fill(played, p.turn, &mut block, |pos, part| {
                            mixer.render(&p.project, p.comp, pos, part, pcm.as_ref());
                        });
                        if let Ok(mut chunk) = tx.write_chunk(block.len()) {
                            let (a, b) = chunk.as_mut_slices();
                            let split = a.len();
                            a.copy_from_slice(&block[..split]);
                            b.copy_from_slice(&block[split..]);
                            chunk.commit_all();
                        }
                        played += BLOCK as i64;
                    }
                })
                .map_err(|e| PlayError::Device(e.to_string()))?;
        }
        // From here on, whatever goes wrong stops the thread.
        let stopper = Stopper(stop);

        let cb_clock = clock.clone();
        let cb_meters = meters.clone();
        let cb_under = underruns.clone();
        let mut popped = 0i64;
        let err_lost = lost.clone();
        let config: cpal::StreamConfig = device.config.config();
        let stream = device
            .device
            .build_output_stream::<f32, _, _>(
                config,
                move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let ts = info.timestamp();
                    let latency = ts.playback.duration_since(ts.callback);
                    let frames = data.len() / channels;
                    let first = popped;
                    let mut got = 0u64;
                    let (mut peak, mut sum) = ([0.0f32; 2], [0.0f32; 2]);
                    for f in data.chunks_exact_mut(channels) {
                        let (l, r) = match (rx.pop(), rx.pop()) {
                            (Ok(l), Ok(r)) => {
                                got += 1;
                                (l, r)
                            }
                            _ => (0.0, 0.0),
                        };
                        f.fill(0.0);
                        f[0] = l;
                        if channels > 1 {
                            f[1] = r;
                        }
                        for (c, v) in [l, r].into_iter().enumerate() {
                            peak[c] = peak[c].max(v.abs());
                            sum[c] += v * v;
                        }
                    }
                    if (got as usize) < frames {
                        cb_under.fetch_add(1, Ordering::Relaxed);
                    }
                    let n = frames.max(1) as f32;
                    cb_meters.store(peak, sum.map(|s| (s / n).sqrt()));
                    cb_clock.buffer(first, got, latency);
                    popped += got as i64;
                },
                move |e| {
                    if is_fatal(e.kind()) {
                        err_lost.store(true, Ordering::Release);
                    }
                },
                None,
            )
            .map_err(|e| PlayError::Device(e.to_string()))?;
        stream
            .play()
            .map_err(|e| PlayError::Device(e.to_string()))?;
        Ok(Player {
            _stream: stream,
            clock,
            meters,
            program,
            _stop: stopper,
            underruns,
            track,
            lost,
            started: Instant::now(),
        })
    }

    /// The composition sample being heard now, in fractions of one. `None` until the
    /// device has started.
    pub fn heard(&self) -> Option<f64> {
        Some(self.track.comp_at(self.clock.heard()?))
    }

    /// The device is gone or has stopped asking for sound; the clock stands still.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
            || self.clock.silent_for() > SILENT
            || !self.clock.is_running() && self.started.elapsed() > WAKING
    }

    /// The master clock: which sample since the start of playback is being heard.
    pub fn clock(&self) -> &Arc<Clock> {
        &self.clock
    }

    pub fn meters(&self) -> &Arc<Meters> {
        &self.meters
    }

    /// Times the device found the mix not ready.
    pub fn underruns(&self) -> u64 {
        self.underruns.load(Ordering::Relaxed)
    }

    /// Play the new state of the project from now on (edits during playback).
    pub fn set_program(&self, p: Program) {
        if let Ok(mut g) = self.program.lock() {
            *g = p;
        }
    }
}

/// Tells the mixing thread to end when playback does, or could not begin.
struct Stopper(Arc<AtomicBool>);

impl Drop for Stopper {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts the projects it is told about.
    #[derive(Default)]
    struct Told(AtomicU64);

    impl Pcm for Told {
        fn read(&self, _: Id, _: i64, out: &mut [f32]) -> bool {
            out.fill(0.0);
            false
        }

        fn follow(&self, _: &Project) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// With the sound card of this computer, if it has one. Nothing is heard.
    #[test]
    fn footage_is_told_of_every_new_project_once() {
        let Ok(device) = Device::default_output() else {
            eprintln!("skipping: no sound device");
            return;
        };
        let program = || Program {
            project: Arc::new(Project::new()),
            comp: Id(1),
            turn: None,
        };
        let told = Arc::new(Told::default());
        let p = match Player::start(&device, program(), 0, told.clone(), Default::default()) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("skipping: {e}");
                return;
            }
        };
        let wait = |n: u64| {
            let start = Instant::now();
            while told.0.load(Ordering::SeqCst) < n && start.elapsed().as_secs() < 5 {
                std::thread::sleep(Duration::from_millis(2));
            }
            // More blocks of the same project are mixed meanwhile.
            std::thread::sleep(Duration::from_millis(60));
            assert_eq!(told.0.load(Ordering::SeqCst), n);
        };
        wait(1);
        p.set_program(program());
        wait(2);
        assert!(!p.is_lost());
    }

    #[test]
    fn a_late_buffer_does_not_end_the_sound() {
        for passing in [ErrorKind::Xrun, ErrorKind::DeviceChanged] {
            assert!(!is_fatal(passing));
        }
        for end in [ErrorKind::DeviceNotAvailable, ErrorKind::StreamInvalidated] {
            assert!(is_fatal(end));
        }
    }
}
