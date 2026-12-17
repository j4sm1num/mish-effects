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
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mish_core::{Id, Project};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Samples mixed per step of the mixing thread.
const BLOCK: usize = 1024;
/// Ring size in stereo samples: about 170 ms at 48 kHz.
const RING: usize = 8192;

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
}

pub struct Player {
    _stream: cpal::Stream,
    clock: Arc<Clock>,
    meters: Arc<Meters>,
    program: Arc<Mutex<Program>>,
    stop: Arc<AtomicBool>,
    underruns: Arc<AtomicU64>,
    mixer: Option<JoinHandle<()>>,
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
    /// deliver footage at the device's rate too.
    pub fn start(
        device: &Device,
        program: Program,
        from: i64,
        pcm: Arc<dyn Pcm + Send + Sync>,
    ) -> Result<Player, PlayError> {
        let rate = device.rate();
        let mixer = Mixer::new(rate).map_err(|_| PlayError::Rate(rate))?;
        let channels = usize::from(device.channels().max(1));
        let (mut tx, mut rx) = rtrb::RingBuffer::<f32>::new(2 * RING);
        let clock = Arc::new(Clock::new(rate, Box::new(SystemTime::default())));
        let meters = Arc::new(Meters::default());
        let program = Arc::new(Mutex::new(program));
        let stop = Arc::new(AtomicBool::new(false));
        let underruns = Arc::new(AtomicU64::new(0));

        let thread = {
            let program = program.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("mish-audio-mix".into())
                .spawn(move || {
                    let mut pos = from;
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
                        mixer.render(&p.project, p.comp, pos, &mut block, pcm.as_ref());
                        if let Ok(mut chunk) = tx.write_chunk(block.len()) {
                            let (a, b) = chunk.as_mut_slices();
                            let split = a.len();
                            a.copy_from_slice(&block[..split]);
                            b.copy_from_slice(&block[split..]);
                            chunk.commit_all();
                        }
                        pos += BLOCK as i64;
                    }
                })
                .map_err(|e| PlayError::Device(e.to_string()))?
        };

        let cb_clock = clock.clone();
        let cb_meters = meters.clone();
        let cb_under = underruns.clone();
        let mut popped = 0i64;
        let err_stop = stop.clone();
        let config: cpal::StreamConfig = device.config.config();
        let stream = device
            .device
            .build_output_stream::<f32, _, _>(
                config,
                move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let ts = info.timestamp();
                    let latency = ts.playback.duration_since(ts.callback);
                    let frames = data.len() / channels;
                    let first = from + popped;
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
                move |_err| err_stop.store(true, Ordering::Release),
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
            stop,
            underruns,
            mixer: Some(thread),
        })
    }

    /// The master clock: which mix sample is being heard.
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

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.clock.stop();
        if let Some(t) = self.mixer.take() {
            let _ = t.join();
        }
    }
}
