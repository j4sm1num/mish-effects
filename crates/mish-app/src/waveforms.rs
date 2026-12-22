// SPDX-License-Identifier: GPL-3.0-only
//! Waveforms of footage for the timeline, read in the background with a media helper of
//! their own, so that neither the interface nor playback waits for them.

use crate::worker::Worker;
use mish_audio::{FootageAudio, Pcm, Waveform, WaveformBuilder};
use mish_core::project::{Footage, ItemKind};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Id, Project};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

/// Samples per second of what is read, and per entry of the waveform.
pub const RATE: u32 = 48_000;
const BUCKET: usize = 128;

struct Job {
    item: Id,
    footage: Footage,
    project: Project,
    /// Nobody wants it any more.
    stop: Arc<AtomicBool>,
}

/// A piece of news: the waveform of an item as far as it is read.
type News = (Id, Footage, Arc<Waveform>);

struct Reader {
    jobs: mpsc::Sender<Job>,
    news: mpsc::Receiver<News>,
    /// Dropped last: it ends once nobody can give it work.
    _worker: Worker,
}

pub struct Waveforms {
    ctx: egui::Context,
    /// By item, with the footage they are of: footage that changes is read again.
    known: HashMap<Id, (Footage, Option<Arc<Waveform>>)>,
    /// Started with the first request.
    reader: Option<Reader>,
    /// Ends what is being read for this project.
    stop: Arc<AtomicBool>,
}

impl Waveforms {
    pub fn new(ctx: egui::Context) -> Waveforms {
        Waveforms {
            ctx,
            known: HashMap::new(),
            reader: None,
            stop: Arc::default(),
        }
    }

    /// The waveform of a footage item, as far as it is known. Asks for it the first time.
    pub fn get(&mut self, p: &Project, item: Id) -> Option<Arc<Waveform>> {
        let ItemKind::Footage(footage) = &p.items.get(&item)?.kind else {
            return None;
        };
        if let Some(r) = &self.reader {
            while let Ok((id, of, wave)) = r.news.try_recv() {
                // News about footage that was replaced meanwhile is old.
                if let Some((now, slot)) = self.known.get_mut(&id)
                    && *now == of
                {
                    *slot = Some(wave);
                }
            }
        }
        if let Some((now, wave)) = self.known.get(&item)
            && now == footage
        {
            return wave.clone();
        }
        self.known.insert(item, (footage.clone(), None));
        if footage.meta.as_ref().is_none_or(|m| m.has_audio) {
            if self.reader.is_none() {
                self.reader = Reader::start(self.ctx.clone());
            }
            if let Some(r) = &self.reader {
                let _ = r.jobs.send(Job {
                    item,
                    footage: footage.clone(),
                    project: p.clone(),
                    stop: self.stop.clone(),
                });
            }
        }
        None
    }

    /// Another project: its items have nothing to do with these.
    pub fn clear(&mut self) {
        self.known.clear();
        std::mem::take(&mut self.stop).store(true, Ordering::Relaxed);
    }
}

impl Drop for Waveforms {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Reader {
    fn start(ctx: egui::Context) -> Option<Reader> {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (tell, news) = mpsc::channel();
        let worker = Worker::spawn("waveforms", move || {
            let Ok(client) = mish_media::client::MediaClient::new() else {
                return;
            };
            let sound = FootageAudio::new(client, RATE);
            while let Ok(job) = todo.recv() {
                sound.sync(&job.project);
                read(&sound, &job, |wave| {
                    let sent = tell.send((job.item, job.footage.clone(), Arc::new(wave)));
                    ctx.request_repaint();
                    sent.is_ok()
                });
            }
        });
        Some(Reader {
            jobs,
            news,
            _worker: worker.ok()?,
        })
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // The thread waits for jobs: without a sender there are none.
        let (none, _) = mpsc::channel();
        self.jobs = none;
    }
}

/// Read all of a job's sound a second at a time. `show` gets the waveform each time it has
/// become twice as long, and at the end; it says whether anybody still wants it.
fn read(sound: &dyn Pcm, job: &Job, mut show: impl FnMut(Waveform) -> bool) {
    let Some(m) = &job.footage.meta else { return };
    let passes = i64::from(job.footage.loops.max(1));
    let samples = i128::from(m.duration.0) * i128::from(RATE) / i128::from(FLICKS_PER_SECOND);
    let samples = (samples as i64).saturating_mul(passes);
    let mut wave = WaveformBuilder::new(BUCKET);
    let mut piece = vec![0.0; 2 * RATE as usize];
    let (mut at, mut next) = (0, i64::from(RATE));
    while at < samples {
        if job.stop.load(Ordering::Relaxed) {
            return;
        }
        let n = (samples - at).min(i64::from(RATE));
        let piece = &mut piece[..2 * n as usize];
        if !sound.read(job.item, at, piece) && at == 0 {
            return;
        }
        wave.push(piece);
        at += n;
        if (at >= next || at >= samples) && !show(wave.waveform()) {
            return;
        }
        if at >= next {
            next = at * 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::project::FootageMeta;
    use mish_core::{FrameRate, Time};

    /// One loud sample at the start of every second.
    struct Ticks;

    impl Pcm for Ticks {
        fn read(&self, _: Id, start: i64, out: &mut [f32]) -> bool {
            for (i, p) in out.chunks_exact_mut(2).enumerate() {
                let tick = (start + i as i64) % i64::from(RATE) == 0;
                p.fill(if tick { 1.0 } else { 0.0 });
            }
            true
        }
    }

    fn job(seconds: i64) -> Job {
        let mut footage = Footage::file("/ticks.wav");
        footage.meta = Some(FootageMeta {
            width: 0,
            height: 0,
            frames: 0,
            frame_rate: FrameRate::FPS_25,
            duration: Time(seconds * FLICKS_PER_SECOND),
            has_video: false,
            has_audio: true,
            still: false,
        });
        Job {
            item: Id(1),
            footage,
            project: Project::new(),
            stop: Arc::default(),
        }
    }

    #[test]
    fn the_waveform_grows_while_the_sound_is_read() {
        let mut waves = Vec::new();
        read(&Ticks, &job(5), |w| {
            waves.push(w);
            true
        });
        // After one second, two, four, and all five.
        assert_eq!(waves.len(), 4);
        let loud = |w: &Waveform| {
            let n = 6 * RATE as usize / BUCKET;
            let columns = w.columns(0.0, BUCKET as f64, n);
            columns.iter().filter(|c| c[1] == 1.0).count()
        };
        assert_eq!(waves.iter().map(loud).collect::<Vec<_>>(), [1, 2, 4, 5]);
        // Told to stop, it reads nothing more.
        let stopped = job(5);
        stopped.stop.store(true, Ordering::Relaxed);
        read(&Ticks, &stopped, |_| panic!("stopped"));
    }
}
