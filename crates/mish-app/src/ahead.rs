// SPDX-License-Identifier: GPL-3.0-only
//! Rendering ahead: while nothing is being done, the frames around the current one and then
//! the rest of the range are drawn and kept in memory; in playback, those that come next.
//!
//! It has threads, engines and a media helper of its own, so what the user asks for never
//! waits behind it. Any change to the picture cancels it at once. Each thread has at most
//! one frame on the graphics card, so the window keeps its pace.

use crate::keeper::{Copy, Keeper};
use crate::viewer::{self, FrameKey};
use crate::worker::Worker;
use mish_core::{Project, Time};
use mish_render::{CancelToken, Engine, FootageMedia, NoMedia, Place, frame_key};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Frames drawn at once, beside the one on screen.
const THREADS: usize = 2;
/// How long nothing may have happened before it begins.
const QUIET: Duration = Duration::from_millis(300);
/// How far it goes in playback.
const NEXT: i64 = 48;
/// How far back the frames next to the current one go.
const BACK: i64 = 8;
/// Graphics memory is given back when there was nothing to do for so long.
const REST: Duration = Duration::from_secs(3);

/// The current frame, and what is worth having ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim {
    pub key: FrameKey,
    /// First frame and the one after the last.
    pub range: [i64; 2],
    pub playing: bool,
}

/// The project and the way it is viewed; the same for all its frames.
struct Goal {
    project: Project,
    of: FrameKey,
    cancel: CancelToken,
    /// Keys found so far: they are asked for again with every step of the playhead.
    keys: Mutex<HashMap<i64, Option<u64>>>,
}

#[derive(Default)]
struct State {
    aim: Option<Aim>,
    goal: Option<Arc<Goal>>,
    order: VecDeque<i64>,
    doing: Vec<i64>,
    /// Not before this.
    start: Option<Instant>,
    /// Bytes of the frames gone through: the first must not be pushed out by the last.
    bytes: u64,
    quit: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    /// Held while the footage of a goal is told to the media source.
    turn: Mutex<()>,
    /// Bytes of graphics memory each engine may keep.
    budget: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Ahead {
    shared: Arc<Shared>,
    _threads: Vec<Worker>,
}

/// What the threads draw with.
pub struct Tools {
    pub engine: Engine,
    pub keeper: Arc<Keeper>,
    pub media: Option<Arc<FootageMedia>>,
    /// Hands a frame to the window, which submits it.
    pub send: Box<dyn Fn(Copy) + Send>,
}

/// How many threads this machine gets.
pub fn threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    THREADS.min((cores / 4).max(1))
}

impl Ahead {
    pub fn new(tools: Vec<Tools>, budget: u64) -> Ahead {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            wake: Condvar::new(),
            turn: Mutex::default(),
            budget: AtomicU64::new(budget),
        });
        let threads = tools
            .into_iter()
            .filter_map(|t| {
                let shared = shared.clone();
                Worker::spawn("mish-ahead", move || work(&shared, t)).ok()
            })
            .collect();
        Ahead {
            shared,
            _threads: threads,
        }
    }

    /// Bytes of graphics memory for each thread.
    pub fn set_budget(&self, bytes: u64) {
        self.shared.budget.store(bytes, Ordering::SeqCst);
    }

    /// Draw no more until something changes: the cache was cleared by hand.
    pub fn rest(&self) {
        lock(&self.shared.state).order.clear();
    }

    /// What is on screen now; `None` to stop. Called with every frame of the window.
    pub fn aim(&self, project: &Project, aim: Option<Aim>) {
        let mut s = lock(&self.shared.state);
        if s.aim == aim {
            return;
        }
        s.aim = aim;
        let Some(a) = aim else {
            if let Some(g) = s.goal.take() {
                g.cancel.cancel();
            }
            s.order.clear();
            return;
        };
        let of = FrameKey { frame: 0, ..a.key };
        if s.goal.as_ref().is_none_or(|g| g.of != of) {
            if let Some(g) = s.goal.take() {
                g.cancel.cancel();
            }
            s.doing.clear();
            s.goal = Some(Arc::new(Goal {
                project: project.clone(),
                of,
                cancel: CancelToken::new(),
                keys: Mutex::default(),
            }));
        }
        let len = project
            .comp(of.comp)
            .map_or(0, |c| c.settings.duration_frames());
        s.order = order(a.key.frame, a.range, len, a.playing);
        s.bytes = 0;
        let wait = if a.playing { Duration::ZERO } else { QUIET };
        s.start = Some(Instant::now() + wait);
        drop(s);
        self.shared.wake.notify_all();
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        let mut s = lock(&self.shared.state);
        s.quit = true;
        if let Some(g) = s.goal.take() {
            g.cancel.cancel();
        }
        drop(s);
        self.shared.wake.notify_all();
    }
}

/// The frames of a play range in whole numbers.
pub fn frames_of(range: [Time; 2], rate: mish_core::FrameRate) -> [i64; 2] {
    range.map(|t| rate.time_to_frame(t))
}

/// Frames in the order they are wanted, without the current one.
fn order(at: i64, [first, end]: [i64; 2], len: i64, playing: bool) -> VecDeque<i64> {
    let (first, end) = (first.clamp(0, len), end.clamp(0, len));
    let mut out: Vec<i64> = Vec::new();
    if playing {
        let n = end - first;
        if n > 0 {
            // Past the end playback starts over.
            let next = (1..=NEXT.min(n - 1)).map(|i| first + (at + i - first).rem_euclid(n));
            out.extend(next);
        }
        return out.into();
    }
    // Two steps forward for each one back.
    for i in 1..=BACK {
        out.extend([at + 2 * i - 1, at + 2 * i, at - i]);
    }
    out.retain(|f| (0..len).contains(f));
    let near = at - BACK..=at + 2 * BACK;
    let rest = (at.max(first)..end).chain(first..at.min(end));
    out.extend(rest.filter(|f| !near.contains(f)));
    out.into()
}

struct Task {
    goal: Arc<Goal>,
    frame: i64,
}

/// The next frame to draw. `None` at the end.
fn take(shared: &Shared, engine: &mut Engine) -> Option<Task> {
    let mut s = lock(&shared.state);
    let mut rested = false;
    loop {
        if s.quit {
            return None;
        }
        let now = Instant::now();
        let ready = s.start.is_none_or(|t| t <= now);
        if ready
            && let Some(goal) = s.goal.clone()
            && let Some(frame) = s.order.pop_front()
        {
            if s.doing.contains(&frame) {
                continue;
            }
            s.doing.push(frame);
            return Some(Task { goal, frame });
        }
        s = if !ready && let Some(t) = s.start {
            wait(shared, s, t - now).0
        } else if rested {
            shared.wake.wait(s).unwrap_or_else(PoisonError::into_inner)
        } else {
            let (s, late) = wait(shared, s, REST);
            if late {
                engine.clear_cache();
                engine.drop_spares();
                rested = true;
            }
            s
        };
    }
}

/// True if nothing happened for so long.
fn wait<'a>(
    shared: &Shared,
    s: MutexGuard<'a, State>,
    long: Duration,
) -> (MutexGuard<'a, State>, bool) {
    let (s, r) = shared
        .wake
        .wait_timeout(s, long)
        .unwrap_or_else(PoisonError::into_inner);
    (s, r.timed_out())
}

fn work(shared: &Shared, mut t: Tools) {
    while let Some(task) = take(shared, &mut t.engine) {
        t.engine
            .set_cache_budget(shared.budget.load(Ordering::SeqCst));
        let bytes = draw(shared, &mut t, &task);
        if task.goal.cancel.is_cancelled() {
            // It may have been drawn with the footage of the next project.
            t.engine.clear_cache();
            continue;
        }
        let limit = t.keeper.frames.memory_limit();
        let mut s = lock(&shared.state);
        if s.goal.as_ref().is_some_and(|g| Arc::ptr_eq(g, &task.goal)) {
            s.doing.retain(|f| *f != task.frame);
            s.bytes += bytes;
            // Leave room for what is made while working.
            if s.bytes > limit / 4 * 3 {
                s.order.clear();
            }
        }
    }
}

/// Have a frame in memory. Gives its size there, 0 if it is not kept.
fn draw(shared: &Shared, t: &mut Tools, task: &Task) -> u64 {
    let g = &*task.goal;
    let key = FrameKey {
        frame: task.frame,
        ..g.of
    };
    let frames = &t.keeper.frames;
    let known = lock(&g.keys).get(&task.frame).copied();
    if let Some(k) = known
        && k.is_none_or(|k| frames.size(k).is_some())
    {
        // Those that come later must not push it out.
        return k.map_or(0, |k| {
            frames.touch(k);
            frames.size(k).unwrap_or(0)
        });
    }
    let Ok(plan) = viewer::plan_of(&g.project, &key) else {
        return 0;
    };
    let Ok(out) = viewer::output_of(&g.project, &key, t.engine.color()) else {
        return 0;
    };
    let id = frame_key(&g.project, &plan, &out, &t.keeper.stamps);
    lock(&g.keys).insert(task.frame, id);
    let Some(id) = id else { return 0 };
    if let [Some(p)] = frames.places(&[Some(id)])[..] {
        match p {
            Place::Disk => drop(frames.get(id)),
            Place::Memory => frames.touch(id),
        }
        return frames.size(id).unwrap_or(0);
    }
    if let Some(m) = &t.media {
        // Once a goal is cancelled the next one may have told its footage already, and
        // this one must not take that back.
        let _turn = lock(&shared.turn);
        if g.cancel.is_cancelled() {
            return 0;
        }
        m.sync(&g.project);
    }
    let frame = match &t.media {
        Some(m) => t.engine.render_plan(&plan, &**m, &g.cancel),
        None => t.engine.render_plan(&plan, &NoMedia, &g.cancel),
    };
    let Ok(frame) = frame else { return 0 };
    if !frame.complete {
        return 0;
    }
    let Ok(texture) = t.engine.output(&frame, &out) else {
        return 0;
    };
    let edition = (g.of.generation, g.of.revision);
    let (copy, packed) = loop {
        if g.cancel.is_cancelled() {
            return 0;
        }
        let device = &t.engine.gpu().device;
        match (t.keeper).copy(device, &texture, id, plan.work(), edition) {
            Some(mut c) => {
                let packed = c.watch();
                break (c, packed);
            }
            // The frames on screen go first.
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    drop(texture);
    (t.send)(copy);
    // The next one when this one is through.
    while !g.cancel.is_cancelled()
        && packed.recv_timeout(Duration::from_millis(20)) == Err(RecvTimeoutError::Timeout)
    {}
    t.keeper.frames.size(id).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_frames_come_first_and_every_frame_once() {
        let o: Vec<i64> = order(50, [0, 100], 100, false).into();
        assert_eq!(o[..6], [51, 52, 49, 53, 54, 48]);
        let mut all = o.clone();
        all.sort_unstable();
        let want: Vec<i64> = (0..100).filter(|f| *f != 50).collect();
        assert_eq!(all, want);
        // After those nearby, on to the end and then from the start.
        assert_eq!(o[24..26], [67, 68]);
        assert_eq!(o.last(), Some(&41));
    }

    #[test]
    fn outside_the_range_only_near_frames_are_drawn() {
        let o: Vec<i64> = order(2, [40, 43], 100, false).into();
        assert_eq!(o[..4], [3, 4, 1, 5]);
        assert_eq!(o[o.len() - 3..], [40, 41, 42]);
        assert!(!o.contains(&2) && !o.contains(&-1) && !o.contains(&30));
        assert!(order(0, [0, 1], 1, false).is_empty());
        assert!(order(0, [0, 0], 0, true).is_empty());
    }

    #[test]
    fn playback_wants_the_next_frames_and_starts_over() {
        let o: Vec<i64> = order(8, [5, 10], 100, true).into();
        assert_eq!(o, [9, 5, 6, 7]);
        let o: Vec<i64> = order(0, [0, 1000], 1000, true).into();
        assert_eq!((o.len() as i64, o[0]), (NEXT, 1));
    }
}
