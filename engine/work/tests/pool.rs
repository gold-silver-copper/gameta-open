//! What the pool promises, with builds held and let go through channels:
//! nothing here sleeps or reads a clock.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use work::{Budget, Done, Pool};

/// The finished builds as (key, value) pairs and lost keys, sorted.
fn sorted<T: Ord + Clone>(done: &[Done<u32, T>]) -> (Vec<(u32, T)>, Vec<u32>) {
    let mut built: Vec<(u32, T)> = Vec::new();
    let mut lost: Vec<u32> = Vec::new();
    for d in done {
        match d {
            Done::Built(k, t) => built.push((*k, t.clone())),
            Done::Lost(k) => lost.push(*k),
        }
    }
    built.sort();
    lost.sort();
    (built, lost)
}

/// A build that, for key `held`, says it started and then waits to be let
/// go; every key it builds is logged in order.
struct Gate {
    started: Receiver<u32>,
    go: Sender<()>,
    log: Arc<Mutex<Vec<u32>>>,
}

fn gated(threads: usize, held: u32) -> (Pool<u32, u32>, Gate) {
    let (started_tx, started) = channel();
    let (go, go_rx) = channel::<()>();
    let (started_tx, go_rx) = (Mutex::new(started_tx), Mutex::new(go_rx));
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);
    let pool = Pool::new("gated", threads, Budget::of(threads), move |k: &u32| {
        if *k == held {
            started_tx.lock().unwrap().send(*k).unwrap();
            go_rx.lock().unwrap().recv().unwrap();
        }
        seen.lock().unwrap().push(*k);
        k + 100
    });
    (pool, Gate { started, go, log })
}

/// Every key asked for is built once and comes back with its key.
#[test]
fn every_key_asked_for_comes_back_built_with_its_key() {
    let pool = Pool::new("squares", 4, Budget::of(4), |k: &u32| k * k);
    assert_eq!(pool.threads(), 4);
    pool.ask(0..20);
    let (built, lost) = sorted(&pool.finish());
    // 0, 1, 4, 9, ... 361: each key's square, worked out here.
    let expected: Vec<(u32, u32)> = (0..20u32).map(|k| (k, k * k)).collect();
    assert_eq!(built, expected);
    assert!(lost.is_empty());
    assert!(pool.take().is_empty(), "taken once");
}

/// A build that panics comes back as its key, lost; the other keys are
/// built, the pool keeps its threads, and the key asked for again is
/// built again.
#[test]
fn a_build_that_panics_comes_back_lost_and_the_pool_goes_on() {
    let pool = Pool::new("brittle", 2, Budget::of(2), |k: &u32| {
        if *k == 3 {
            panic!("key 3 cannot be built");
        }
        k + 1
    });
    pool.ask([1, 2, 3, 4]);
    let (built, lost) = sorted(&pool.finish());
    assert_eq!(built, [(1, 2), (2, 3), (4, 5)]);
    assert_eq!(lost, [3]);
    assert_eq!(pool.threads(), 2);
    pool.ask([3, 5, 6]);
    let (built, lost) = sorted(&pool.finish());
    assert_eq!(built, [(5, 6), (6, 7)]);
    assert_eq!(lost, [3]);
}

/// Asking again replaces what was still waiting: with the one thread
/// held on the first key, a new list puts its keys next, nearest first,
/// and the keys of the old list that had not started are never built.
#[test]
fn asking_again_replaces_what_was_waiting() {
    let (pool, gate) = gated(1, 10);
    pool.ask([10, 11, 12, 13]);
    assert_eq!(gate.started.recv().unwrap(), 10);
    pool.ask([21, 20, 22]);
    gate.go.send(()).unwrap();
    let (built, lost) = sorted(&pool.finish());
    assert_eq!(built, [(10, 110), (20, 120), (21, 121), (22, 122)]);
    assert!(lost.is_empty());
    assert_eq!(
        *gate.log.lock().unwrap(),
        [10, 21, 20, 22],
        "in the order asked"
    );
}

/// A key being built is not started again however often it is asked for,
/// and neither is one built and not yet taken; once taken it may be asked
/// for again.
#[test]
fn a_key_is_never_built_twice_at_once_nor_while_it_waits_to_be_taken() {
    let (pool, gate) = gated(1, 1);
    pool.ask([1]);
    assert_eq!(gate.started.recv().unwrap(), 1);
    pool.ask([1, 2, 1, 2]);
    pool.ask([2, 1]);
    gate.go.send(()).unwrap();
    let (built, _) = sorted(&pool.finish());
    assert_eq!(built, [(1, 101), (2, 102)]);
    assert_eq!(*gate.log.lock().unwrap(), [1, 2]);
    // Taken: 2 may be built again.
    pool.ask([2]);
    let (built, _) = sorted(&pool.finish());
    assert_eq!(built, [(2, 102)]);
    assert_eq!(*gate.log.lock().unwrap(), [1, 2, 2]);
}

/// Many threads and lists that overlap, asked again and again while
/// nothing is taken: every key is built exactly once.
#[test]
fn overlapping_lists_asked_again_and_again_build_each_key_once() {
    let counts: Arc<Mutex<HashMap<u32, u32>>> = Arc::new(Mutex::new(HashMap::new()));
    let seen = Arc::clone(&counts);
    let pool = Pool::new("busy", 8, Budget::of(8), move |k: &u32| {
        *seen.lock().unwrap().entry(*k).or_default() += 1;
        *k
    });
    for round in 0..200u32 {
        let from = round % 50;
        pool.ask(from..from + 30);
    }
    let done = pool.finish();
    let counts = counts.lock().unwrap();
    assert!(counts.values().all(|n| *n == 1), "{counts:?}");
    let mut keys: Vec<u32> = done.iter().map(|d| *d.key()).collect();
    keys.sort_unstable();
    let mut built: Vec<u32> = counts.keys().copied().collect();
    built.sort_unstable();
    assert_eq!(keys, built, "each built key came back once");
}

/// The pool is idle only when nothing waits and nothing is being built.
#[test]
fn idle_only_when_nothing_waits_and_nothing_is_being_built() {
    let (pool, gate) = gated(1, 5);
    assert!(pool.idle(), "a new pool");
    pool.ask([5, 6]);
    assert!(!pool.idle(), "two keys asked for");
    assert_eq!(gate.started.recv().unwrap(), 5);
    pool.ask([]);
    assert!(!pool.idle(), "5 is being built, nothing waits");
    gate.go.send(()).unwrap();
    let done = pool.finish();
    assert!(pool.idle());
    assert_eq!(sorted(&done).0, [(5, 105)]);
}

/// A key that says when it is dropped (its clones too).
#[derive(Clone)]
struct Told(u32, Sender<u32>);

impl PartialEq for Told {
    fn eq(&self, other: &Told) -> bool {
        self.0 == other.0
    }
}
impl Eq for Told {}
impl Hash for Told {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash(h);
    }
}
impl Drop for Told {
    fn drop(&mut self) {
        let _ = self.1.send(self.0);
    }
}

/// Dropping the pool lets the build under way finish and waits for it,
/// and builds none of the keys still waiting.
#[test]
fn dropping_the_pool_waits_for_the_build_under_way_and_builds_nothing_more() {
    let (dropped_tx, dropped) = channel::<u32>();
    let (started_tx, started) = channel::<u32>();
    let dropped = Mutex::new(dropped);
    let started_tx = Mutex::new(started_tx);
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);
    let pool = Pool::new("closing", 1, Budget::of(1), move |k: &Told| {
        if k.0 == 1 {
            started_tx.lock().unwrap().send(1).unwrap();
            // Held until key 2 is dropped from the queue: the pool is
            // closing by then.
            while dropped.lock().unwrap().recv().unwrap() != 2 {}
        }
        seen.lock().unwrap().push(k.0);
    });
    pool.ask([1, 2, 3].map(|n| Told(n, dropped_tx.clone())));
    assert_eq!(started.recv().unwrap(), 1);
    drop(pool);
    assert_eq!(
        *log.lock().unwrap(),
        [1],
        "1 finished, 2 and 3 never started"
    );
}

/// Dropping a pool never waits for a turn of its budget: work holding
/// every turn may drop it (a test whose worlds hold the process's turns
/// drops each world's pool) while its thread waits for one.
#[test]
fn dropping_a_pool_never_waits_for_a_turn() {
    let budget = Budget::of(1);
    let other: Arc<Mutex<Option<Pool<u32, u32>>>> = Arc::new(Mutex::new(Some(Pool::new(
        "waiting",
        1,
        budget.clone(),
        |k: &u32| *k,
    ))));
    let (dropped_tx, dropped) = channel::<()>();
    let dropped_tx = Mutex::new(dropped_tx);
    let slot = Arc::clone(&other);
    // (Its build holds the budget's one turn.)
    let holder = Pool::new("holding", 1, budget, move |_: &u32| {
        if let Some(other) = slot.lock().unwrap().take() {
            other.ask([1]);
            // Its thread is woken, and waits for the turn held here.
            std::thread::sleep(std::time::Duration::from_millis(50));
            drop(other);
        }
        dropped_tx.lock().unwrap().send(()).unwrap();
        0
    });
    holder.ask([0]);
    let done = dropped.recv_timeout(std::time::Duration::from_secs(10));
    if done.is_err() {
        // (The holder's thread is stuck in the drop: not waited for here.)
        std::mem::forget(holder);
        panic!("dropping the pool waited 10 s for a turn held by whoever dropped it");
    }
}

/// A pool with no thread builds on the thread that takes: at least the
/// nearest key each time, whatever it costs; a build that panics is lost and
/// the rest are built all the same.
#[test]
fn a_pool_without_threads_builds_for_whoever_takes() {
    let pool = Pool::new("empty", 0, Budget::of(1), |k: &u32| {
        assert_ne!(*k, 9);
        if *k == 7 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        *k
    });
    assert_eq!(pool.threads(), 0);
    pool.ask([7, 9, 8]);
    assert!(!pool.idle());
    assert_eq!(sorted(&pool.take()), (vec![(7, 7)], vec![]));
    assert_eq!(pool.waiting(), 2);
    assert_eq!(sorted(&pool.finish()), (vec![(8, 8)], vec![9]));
    assert!(pool.idle());
}

/// With more threads than turns, threads wait for a turn before they take
/// a key: when the one turn is held on key 10 and the keys wanted change
/// twice, the next key built is the newest list's nearest, and nothing of
/// the lists before it is built.
#[test]
fn threads_waiting_for_a_turn_take_the_newest_list_not_an_older_one() {
    let (started_tx, started) = channel();
    let (go, go_rx) = channel::<()>();
    let (started_tx, go_rx) = (Mutex::new(started_tx), Mutex::new(go_rx));
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&log);
    let pool = Pool::new("crowded", 4, Budget::of(1), move |k: &u32| {
        if *k == 10 {
            started_tx.lock().unwrap().send(*k).unwrap();
            go_rx.lock().unwrap().recv().unwrap();
        }
        seen.lock().unwrap().push(*k);
        *k
    });
    pool.ask([10]);
    assert_eq!(started.recv().unwrap(), 10);
    pool.ask([11, 12, 13]);
    // Give the three idle threads every chance to take a key (a bounded
    // count of yields, no clock): they must not, holding no turn.
    for _ in 0..100_000 {
        if pool.waiting() < 3 {
            break;
        }
        std::thread::yield_now();
    }
    let waiting = pool.waiting();
    pool.ask([21, 20]);
    go.send(()).unwrap();
    pool.finish();
    assert_eq!(waiting, 3, "a thread took a key with no turn to build it");
    assert_eq!(*log.lock().unwrap(), [10, 21, 20]);
}

/// A thread name with a NUL in it, which the system cannot take, still
/// gives a pool that builds.
#[test]
fn a_name_with_a_nul_still_gives_a_pool() {
    let pool = Pool::new("chunks\0of land", 2, Budget::of(2), |k: &u32| k + 1);
    assert_eq!(pool.threads(), 2);
    pool.ask([1]);
    assert_eq!(pool.finish(), [Done::Built(1, 2)]);
}
