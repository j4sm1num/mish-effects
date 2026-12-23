// SPDX-License-Identifier: GPL-3.0-only
//! Background threads that use the GPU. The process must not exit under them: the
//! graphics driver is unloaded while they still call it, which crashes or hangs.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long closing waits for a thread that was told to stop. A decoder that does not
/// answer must not keep the window from closing.
const LIMIT: Duration = Duration::from_secs(5);

/// A thread that is waited for when this is dropped. Tell it to stop first.
#[derive(Debug, Default)]
pub struct Worker(Option<JoinHandle<()>>);

impl Worker {
    pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<Worker> {
        let t = std::thread::Builder::new().name(name.into()).spawn(work)?;
        Ok(Worker(Some(t)))
    }

    /// Wait up to `limit` for the thread to end. False if it is still running.
    fn finish(&mut self, limit: Duration) -> bool {
        let start = Instant::now();
        while self.0.as_ref().is_some_and(|t| !t.is_finished()) {
            if start.elapsed() >= limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // `is_finished` turns true just before the thread is gone; joining waits for that.
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
        true
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.finish(LIMIT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn dropping_waits_for_the_thread() {
        let ended = Arc::new(AtomicBool::new(false));
        let flag = ended.clone();
        let w = Worker::spawn("test", move || {
            std::thread::sleep(Duration::from_millis(80));
            flag.store(true, Ordering::SeqCst);
        })
        .expect("thread");
        drop(w);
        assert!(ended.load(Ordering::SeqCst));
    }

    #[test]
    fn a_stuck_thread_is_given_up() {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let mut w = Worker::spawn("test", move || {
            let _ = rx.recv();
        })
        .expect("thread");
        assert!(!w.finish(Duration::from_millis(20)));
        drop(tx);
        assert!(w.finish(Duration::from_secs(5)));
    }
}
