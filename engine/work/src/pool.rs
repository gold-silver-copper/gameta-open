//! A pool that builds the keys a game asks for.

use crate::Budget;
use crate::budget::Turn;
use std::collections::{HashSet, VecDeque};
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use web_time::Instant;

/// How long a pool with no threads builds for each time it is asked what is
/// done, before it leaves the rest for the next time.
const SLICE: Duration = Duration::from_millis(6);

/// What came of a key.
#[derive(Debug, PartialEq)]
pub enum Done<K, T> {
    Built(K, T),
    /// Its build panicked (a bug, an overflow in a debug build). The pool
    /// went on; asking for the key again builds it again.
    Lost(K),
}

impl<K, T> Done<K, T> {
    /// The key, built or lost.
    pub fn key(&self) -> &K {
        match self {
            Done::Built(k, _) | Done::Lost(k) => k,
        }
    }
}

/// Builds keys on threads of its own, the nearest first.
///
/// [`ask`](Pool::ask) says which keys are wanted, nearest first; it
/// replaces whatever was still waiting, so a camera that jumped never
/// waits behind what it left (a thread takes a key only when it has a
/// budget turn to build it with, so no key is taken early and built late). A key being built, or built and not yet
/// [`take`](Pool::take)n, is not built again. Every build takes a turn of
/// the pool's [`Budget`]. Dropping the pool lets the builds under way
/// finish, builds nothing more, and waits for its threads (one waiting
/// for a turn stops waiting: whoever drops the pool may hold every turn).
/// A pool with no threads (in a browser, always) builds on the thread that
/// [`take`](Pool::take)s, a few milliseconds of builds each time.
pub struct Pool<K, T> {
    shared: Arc<Shared<K, T>>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared<K, T> {
    state: Mutex<State<K, T>>,
    /// Something was asked for, or the pool is closing.
    asked: Condvar,
    /// Nothing is waiting or being built any more.
    settled: Condvar,
    build: Box<dyn Fn(&K) -> T + Send + Sync>,
    budget: Budget,
    /// The pool is being dropped (set under the state's lock).
    closing: AtomicBool,
}

struct State<K, T> {
    /// Asked for and not started, nearest first.
    waiting: VecDeque<K>,
    /// Started and not finished.
    building: HashSet<K>,
    /// Finished and not taken, with the keys they are of.
    done: Vec<Done<K, T>>,
    held: HashSet<K>,
}

impl<K, T> Pool<K, T>
where
    K: Eq + Hash + Clone + Send + 'static,
    T: Send + 'static,
{
    /// A pool of `threads` threads named `name`, building with `build`,
    /// a build at a time per turn of `budget`. Threads the system refuses
    /// are not there ([`threads`](Pool::threads) says how many are); with
    /// none, the keys are built by whoever takes them.
    pub fn new(
        name: &str,
        threads: usize,
        budget: Budget,
        build: impl Fn(&K) -> T + Send + Sync + 'static,
    ) -> Pool<K, T> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                waiting: VecDeque::new(),
                building: HashSet::new(),
                done: Vec::new(),
                held: HashSet::new(),
            }),
            asked: Condvar::new(),
            settled: Condvar::new(),
            build: Box::new(build),
            budget,
            closing: AtomicBool::new(false),
        });
        let name = crate::thread_name(name);
        let threads = if cfg!(target_family = "wasm") {
            0
        } else {
            threads
        };
        let threads = (0..threads)
            .filter_map(|i| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("{name} {i}"))
                    .spawn(move || work(&shared))
                    .ok()
            })
            .collect();
        Pool { shared, threads }
    }

    /// How many threads the pool has.
    pub fn threads(&self) -> usize {
        self.threads.len()
    }

    /// The keys wanted now, nearest first, in place of whatever was still
    /// waiting. Keys being built, or built and not taken, are left out, and
    /// a key given twice is asked for once.
    pub fn ask(&self, keys: impl IntoIterator<Item = K>) {
        let mut state = crate::lock(&self.shared.state);
        let state = &mut *state;
        state.waiting.clear();
        // (A game asks for hundreds of keys a frame: each is looked up
        // once, and none is copied.)
        let keys: Vec<K> = keys.into_iter().collect();
        let mut given = HashSet::new();
        let fresh: Vec<bool> = keys
            .iter()
            .map(|key| {
                !state.building.contains(key) && !state.held.contains(key) && given.insert(key)
            })
            .collect();
        drop(given);
        for (key, fresh) in keys.into_iter().zip(fresh) {
            if fresh {
                state.waiting.push_back(key);
            }
        }
        self.shared.asked.notify_all();
    }

    /// With no threads, builds what is waiting here: one key at least,
    /// and on for as long as `more` says.
    fn build_here(&self, more: impl Fn() -> bool) {
        if !self.threads.is_empty() {
            return;
        }
        loop {
            let Some(key) = ({
                let mut state = crate::lock(&self.shared.state);
                state.waiting.pop_front()
            }) else {
                return;
            };
            crate::lock(&self.shared.state).building.insert(key.clone());
            build(&self.shared, key, None);
            if !more() {
                return;
            }
        }
    }

    /// What has finished since the last time, in the order it finished.
    /// A key taken may be asked for again.
    pub fn take(&self) -> Vec<Done<K, T>> {
        if self.threads.is_empty() {
            let began = Instant::now();
            self.build_here(|| began.elapsed() < SLICE);
        }
        self.taken()
    }

    fn taken(&self) -> Vec<Done<K, T>> {
        let mut state = crate::lock(&self.shared.state);
        let done = std::mem::take(&mut state.done);
        for d in &done {
            state.held.remove(d.key());
        }
        done
    }

    /// How many keys asked for have not started (a loading screen's
    /// "so many to go").
    pub fn waiting(&self) -> usize {
        crate::lock(&self.shared.state).waiting.len()
    }

    /// Nothing is waiting and nothing is being built.
    pub fn idle(&self) -> bool {
        let state = crate::lock(&self.shared.state);
        state.waiting.is_empty() && state.building.is_empty()
    }

    /// Waits until the pool is [`idle`](Pool::idle), then [`take`](Pool::take)s
    /// (a loading screen, a test).
    pub fn finish(&self) -> Vec<Done<K, T>> {
        self.build_here(|| true);
        let mut state = crate::lock(&self.shared.state);
        while !(state.waiting.is_empty() && state.building.is_empty()) {
            state = self
                .shared
                .settled
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        drop(state);
        self.taken()
    }
}

/// A thread of the pool: a budget turn first, then the nearest key waiting
/// built with it, until closing. Taking the key only once it can be built
/// keeps every key waiting in the queue, where asking again replaces it.
fn work<K: Eq + Hash + Clone, T>(shared: &Shared<K, T>) {
    loop {
        // (A pool being dropped waits for no turn: whoever drops it may
        // hold every one.)
        let Some(turn) = shared.budget.take_unless(&shared.closing) else {
            return;
        };
        let mut state = crate::lock(&shared.state);
        if shared.closing.load(Ordering::SeqCst) {
            return;
        }
        let Some(key) = state.waiting.pop_front() else {
            // Nothing to build: the turn goes back until something is asked.
            drop(turn);
            while state.waiting.is_empty() && !shared.closing.load(Ordering::SeqCst) {
                state = shared
                    .asked
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            continue;
        };
        state.building.insert(key.clone());
        drop(state);
        build(shared, key, Some(turn));
    }
}

/// Builds `key` (already among those being built) and puts what came of it
/// with what is done; the turn it was built with goes back first.
fn build<K: Eq + Hash + Clone, T>(shared: &Shared<K, T>, key: K, turn: Option<Turn<'_>>) {
    let made = catch_unwind(AssertUnwindSafe(|| (shared.build)(&key)));
    drop(turn);
    let mut state = crate::lock(&shared.state);
    state.building.remove(&key);
    state.held.insert(key.clone());
    state.done.push(match made {
        Ok(thing) => Done::Built(key, thing),
        Err(_) => Done::Lost(key),
    });
    if state.waiting.is_empty() && state.building.is_empty() {
        shared.settled.notify_all();
    }
}

impl<K, T> Drop for Pool<K, T> {
    fn drop(&mut self) {
        {
            let mut state = crate::lock(&self.shared.state);
            self.shared.closing.store(true, Ordering::SeqCst);
            state.waiting.clear();
        }
        self.shared.asked.notify_all();
        self.shared.budget.wake();
        for thread in self.threads.drain(..) {
            // (A build that panicked was caught; a thread cannot end in one.)
            let _ = thread.join();
        }
    }
}
