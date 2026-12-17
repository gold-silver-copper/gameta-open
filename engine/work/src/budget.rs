//! How many builds may run at once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// A number of turns that work takes one at a time and gives back:
/// whatever holds a turn may use a core. Clones share the same turns.
#[derive(Clone)]
pub struct Budget(Arc<Turns>);

struct Turns {
    free: Mutex<usize>,
    given_back: Condvar,
    all: usize,
}

impl Budget {
    /// `turns` at once (at least one).
    pub fn of(turns: usize) -> Budget {
        let all = turns.max(1);
        Budget(Arc::new(Turns {
            free: Mutex::new(all),
            given_back: Condvar::new(),
            all,
        }))
    }

    /// The process's one budget: its share of the machine's cores, less one
    /// left to the drawing thread (one turn at least).
    ///
    /// The share is every core, unless the process is one of several a test
    /// runner runs at once and the runner says how many: then it is the
    /// cores divided among them. A runner says so in `NEXTEST_TEST_THREADS`
    /// or, failing that, `RUST_TEST_THREADS` (a whole number above 0;
    /// anything else is not a count and is passed over). nextest runs each
    /// test in a process of its own, so without this every test of eight at
    /// once would take a turn for every core.
    pub fn process() -> Budget {
        static ONE: OnceLock<Budget> = OnceLock::new();
        ONE.get_or_init(|| {
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            let runners = ["NEXTEST_TEST_THREADS", "RUST_TEST_THREADS"]
                .into_iter()
                .find_map(|name| at_once(std::env::var(name).ok()?.as_str()));
            Budget::of(share(cores, runners))
        })
        .clone()
    }

    /// How many turns there are.
    pub fn turns(&self) -> usize {
        self.0.all
    }

    /// How many are taken right now.
    pub fn taken(&self) -> usize {
        self.0.all - *crate::lock(&self.0.free)
    }

    /// A turn if one is free now, without waiting.
    pub(crate) fn try_take(&self) -> Option<Turn<'_>> {
        let mut free = crate::lock(&self.0.free);
        if *free == 0 {
            return None;
        }
        *free -= 1;
        Some(Turn(self))
    }

    /// Waits for a turn (given back when the [`Turn`] is dropped), or
    /// until `stop` is set: then None. Whoever sets `stop` calls
    /// [`Budget::wake`], so the wait looks again.
    pub(crate) fn take_unless(&self, stop: &AtomicBool) -> Option<Turn<'_>> {
        let mut free = crate::lock(&self.0.free);
        loop {
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            if *free > 0 {
                *free -= 1;
                return Some(Turn(self));
            }
            free = self
                .0
                .given_back
                .wait(free)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// Wakes every wait for a turn, to look at its `stop` again.
    pub(crate) fn wake(&self) {
        // (Under the lock: a wait between its look and its sleep is not missed.)
        let _free = crate::lock(&self.0.free);
        self.0.given_back.notify_all();
    }
}

/// A turn of a [`Budget`], given back when dropped (a panic unwinding past
/// it gives it back too).
pub(crate) struct Turn<'a>(&'a Budget);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *crate::lock(&self.0.0.free) += 1;
        self.0.0.given_back.notify_one();
    }
}

/// A test runner's count of tests run at once, if `said` is one.
fn at_once(said: &str) -> Option<usize> {
    said.trim().parse().ok().filter(|&n: &usize| n > 0)
}

/// The turns of a process given its part of `cores` (all of them, or an
/// even share among `runners` processes run at once), less one left to the
/// drawing thread.
fn share(cores: usize, runners: Option<usize>) -> usize {
    (cores / runners.unwrap_or(1).max(1)).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::{at_once, share};

    /// A runner's count is a whole number above 0; nextest's other spellings
    /// (`num-cpus`, a negative count) and an empty value are not counts.
    #[test]
    fn only_a_count_of_tests_is_a_count() {
        assert_eq!(at_once("8"), Some(8));
        assert_eq!(at_once(" 3\n"), Some(3));
        for not in ["", "0", "-2", "num-cpus", "8.0", "eight"] {
            assert_eq!(at_once(not), None, "{not:?}");
        }
    }

    /// Alone, a process takes every core but one; one of eight run at once
    /// on 32 cores takes its 4 less one; more runners than cores leaves
    /// none (and `Budget::of` makes that one).
    #[test]
    fn a_process_takes_its_share_of_the_cores() {
        assert_eq!(share(32, None), 31);
        assert_eq!(share(32, Some(8)), 3);
        assert_eq!(share(6, Some(4)), 0);
        assert_eq!(share(1, None), 0);
    }
}
