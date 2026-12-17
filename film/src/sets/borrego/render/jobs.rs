//! Worker threads that sample the world off the frame: terrain chunks and the
//! plants around the eye take milliseconds each, too long to do while drawing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// A job, and what to hand back instead if it panics, so whoever waits for
/// it hears that it is lost rather than waiting forever.
type Job<T> = (Box<dyn FnOnce() -> T + Send>, T);

pub struct Jobs<T> {
    /// `None` only while dropping, to tell the workers to stop.
    todo: Option<Sender<Job<T>>>,
    done: Receiver<T>,
    /// Set when dropping: queued jobs are skipped, not run.
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl<T: Send + 'static> Jobs<T> {
    /// Starts the workers: all cores but one for the frame, at most four.
    /// Fails only if the system starts none.
    pub fn new() -> std::io::Result<Self> {
        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get().saturating_sub(1))
            .clamp(1, 4);
        let (todo, queue) = channel::<Job<T>>();
        let (finished, done) = channel();
        let queue = Arc::new(Mutex::new(queue));
        let stop = Arc::new(AtomicBool::new(false));
        let mut workers = Vec::new();
        let mut refused = None;
        for i in 0..threads {
            let queue = Arc::clone(&queue);
            let finished = finished.clone();
            let stop = Arc::clone(&stop);
            let started = std::thread::Builder::new()
                .name(format!("borrego-worker-{i}"))
                .spawn(move || work(&queue, &finished, &stop));
            match started {
                Ok(worker) => workers.push(worker),
                Err(e) => refused = Some(e),
            }
        }
        match (workers.is_empty(), refused) {
            (true, Some(e)) => Err(e),
            (_, refused) => {
                if let Some(e) = refused {
                    eprintln!("started {} of {threads} worker threads: {e}", workers.len());
                }
                Ok(Self {
                    todo: Some(todo),
                    done,
                    stop,
                    workers,
                })
            }
        }
    }

    /// Runs `job` on a worker; if it panics, `lost` is handed back instead.
    pub fn spawn(&self, job: impl FnOnce() -> T + Send + 'static, lost: T) {
        if let Some(todo) = &self.todo {
            // Fails only if every worker is gone; the work is then simply not done.
            let _ = todo.send((Box::new(job), lost));
        }
    }

    /// The results finished so far, without waiting.
    pub fn finished(&self) -> Vec<T> {
        self.done.try_iter().collect()
    }

    /// Waits up to `timeout` for the next result.
    pub fn wait(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
        self.done.recv_timeout(timeout)
    }
}

fn work<T>(queue: &Mutex<Receiver<Job<T>>>, finished: &Sender<T>, stop: &AtomicBool) {
    loop {
        // Hold the lock only to take a job, not while running it.
        let job = match queue.lock() {
            Ok(queue) => queue.recv(),
            Err(_) => return,
        };
        let Ok((job, lost)) = job else { return };
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let result = catch_unwind(AssertUnwindSafe(job)).unwrap_or(lost);
        if finished.send(result).is_err() {
            return;
        }
    }
}

impl<T> Drop for Jobs<T> {
    fn drop(&mut self) {
        // Workers finish the job in hand and skip the rest of the queue.
        self.stop.store(true, Ordering::Relaxed);
        self.todo = None;
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_job_comes_back_once_even_if_it_panics() {
        let jobs = Jobs::new();
        assert!(jobs.is_ok(), "no worker threads");
        let Ok(jobs) = jobs else { return };
        for i in 0..100u32 {
            jobs.spawn(
                move || {
                    assert!(i % 10 != 3, "job {i} fails on purpose");
                    i
                },
                1000 + i,
            );
        }
        let mut got: Vec<u32> = (0..100)
            .filter_map(|_| jobs.wait(Duration::from_secs(10)).ok())
            .collect();
        got.sort_unstable();
        let mut want: Vec<u32> = (0..100)
            .map(|i| if i % 10 == 3 { 1000 + i } else { i })
            .collect();
        want.sort_unstable();
        assert_eq!(got, want);
        assert!(jobs.finished().is_empty());
    }
}
