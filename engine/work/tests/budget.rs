//! The budget holds across pools and par_map. Builds are held at a gate
//! until the test lets them go, so contention is forced, not hoped for:
//! nothing here sleeps, spins on work or reads a clock.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use work::{Budget, Pool, par_map};

/// Where held builds wait: each says it is in, counts itself, and waits to
/// be let go.
struct Gate {
    inside: AtomicUsize,
    most: AtomicUsize,
    entered: Mutex<Sender<()>>,
    go: Mutex<Receiver<()>>,
}

impl Gate {
    /// The gate, what says each build is in, and what lets one go.
    fn new() -> (Arc<Gate>, Receiver<()>, Sender<()>) {
        let (entered, ins) = channel();
        let (go_tx, go) = channel();
        let gate = Gate {
            inside: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
            entered: Mutex::new(entered),
            go: Mutex::new(go),
        };
        (Arc::new(gate), ins, go_tx)
    }

    fn hold(&self) {
        let now = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        self.entered.lock().unwrap().send(()).unwrap();
        self.go.lock().unwrap().recv().unwrap();
        self.inside.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Two pools of eight threads on a budget of three: three builds go in and
/// hold every turn, and the others wait for one; let go one by one, all
/// twenty are built, never more than three at once.
#[test]
fn pools_sharing_a_budget_never_build_more_at_once_than_it_has_turns() {
    let budget = Budget::of(3);
    let (gate, ins, go) = Gate::new();
    let (a, b) = (Arc::clone(&gate), Arc::clone(&gate));
    let first = Pool::new("first", 8, budget.clone(), move |k: &u32| {
        a.hold();
        *k
    });
    let second = Pool::new("second", 8, budget.clone(), move |k: &u32| {
        b.hold();
        *k
    });
    first.ask(0..10);
    second.ask(10..20);
    for _ in 0..3 {
        ins.recv().unwrap();
    }
    // (Read, then let everything go before judging: a failed check must not
    // leave builds held and the pools' drops waiting on them.)
    let (taken, inside) = (budget.taken(), gate.inside.load(Ordering::SeqCst));
    for _ in 0..20 {
        go.send(()).unwrap();
    }
    let built = first.finish().len() + second.finish().len();
    // Dropped, the pools' threads are gone and hold no turn.
    drop((first, second));
    assert_eq!(taken, 3, "the three builds in hold the three turns");
    assert_eq!(inside, 3);
    assert_eq!(built, 20);
    assert_eq!(gate.most.load(Ordering::SeqCst), 3);
    assert_eq!(budget.taken(), 0, "every turn given back");
}

/// par_map's helpers take turns too: with a pool's two builds holding two
/// of three turns, par_map maps on its caller and on one helper, the one
/// turn left; nothing more.
#[test]
fn par_map_beside_a_pool_takes_only_the_turns_left() {
    let budget = Budget::of(3);
    let (gate, ins, go) = Gate::new();
    let held = Arc::clone(&gate);
    let pool = Pool::new("beside", 2, budget.clone(), move |k: &u32| {
        held.hold();
        *k
    });
    pool.ask([1, 2]);
    ins.recv().unwrap();
    ins.recv().unwrap();
    let taken_by_the_pool = budget.taken();
    let mapping = {
        let (gate, budget) = (Arc::clone(&gate), budget.clone());
        std::thread::spawn(move || {
            let items: Vec<u32> = (0..4).collect();
            par_map(&items, &budget, |x| {
                gate.hold();
                x * 10
            })
        })
    };
    // The caller (no turn) and one helper (the last turn) go in.
    ins.recv().unwrap();
    ins.recv().unwrap();
    let (taken, inside) = (budget.taken(), gate.inside.load(Ordering::SeqCst));
    for _ in 0..6 {
        go.send(()).unwrap();
    }
    let mapped = mapping.join().unwrap();
    let built = pool.finish().len();
    drop(pool);
    assert_eq!(taken_by_the_pool, 2);
    assert_eq!(taken, 3, "the helper holds the last turn");
    assert_eq!(inside, 4, "two builds, two items");
    assert_eq!(mapped, [Ok(0), Ok(10), Ok(20), Ok(30)]);
    assert_eq!(built, 2);
    assert_eq!(gate.most.load(Ordering::SeqCst), 4);
    assert_eq!(budget.taken(), 0);
}

/// The process's budget is a turn a core of its share but one, and one at
/// least: its share is all the cores, or, run by a test runner that says how
/// many tests it runs at once (as the gate's does), the cores divided among
/// them.
#[test]
fn the_process_budget_leaves_a_core_to_the_drawing_thread() {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let said = |name: &str| {
        std::env::var(name)
            .ok()?
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|&n| n > 0)
    };
    let at_once = said("NEXTEST_TEST_THREADS").or_else(|| said("RUST_TEST_THREADS"));
    let mine = cores / at_once.unwrap_or(1);
    let expected = if mine > 1 { mine - 1 } else { 1 };
    assert_eq!(Budget::process().turns(), expected);
    assert_eq!(Budget::of(0).turns(), 1, "never none");
}
