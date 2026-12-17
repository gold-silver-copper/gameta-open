//! What Later promises; the maker is held and let go through channels.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use work::Later;

/// Nothing comes before the maker is done; then it is there, and stays.
#[test]
fn nothing_comes_until_the_maker_is_done_and_then_it_stays() {
    let (go, wait) = channel::<()>();
    let mut later = Later::new("maker", move || {
        wait.recv().unwrap();
        vec![3, 4]
    });
    assert_eq!(later.get(), None);
    assert!(!later.failed());
    go.send(()).unwrap();
    assert_eq!(later.wait(), Some(&mut vec![3, 4]));
    later.get().unwrap().push(5);
    assert_eq!(
        later.get(),
        Some(&mut vec![3, 4, 5]),
        "it is the game's to change"
    );
}

/// A maker that panics is reported: it will never come.
#[test]
fn a_maker_that_panics_is_reported_as_failed() {
    let mut later: Later<u8> = Later::new("broken", || panic!("cannot make it"));
    assert_eq!(later.wait(), None);
    assert!(later.failed());
    assert_eq!(later.get(), None);
}

/// The thing is handed over whole once made; a maker that panicked hands
/// over nothing.
#[test]
fn the_thing_is_handed_over_once_made() {
    let (go, wait) = channel::<()>();
    let later = Later::new("maker", move || {
        wait.recv().unwrap();
        String::from("probes")
    });
    go.send(()).unwrap();
    assert_eq!(later.into_inner().as_deref(), Some("probes"));
    let broken: Later<u8> = Later::new("broken", || panic!("cannot make it"));
    assert_eq!(broken.into_inner(), None);
}

/// Dropping it waits for the maker to finish.
#[test]
fn dropping_it_waits_for_the_maker() {
    let (go, wait) = channel::<()>();
    let finished = Arc::new(AtomicBool::new(false));
    let done = Arc::clone(&finished);
    let later = Later::new("slow", move || {
        wait.recv().unwrap();
        done.store(true, Ordering::SeqCst);
    });
    let letting_go = std::thread::spawn(move || go.send(()).unwrap());
    drop(later);
    assert!(finished.load(Ordering::SeqCst));
    letting_go.join().unwrap();
}

/// A thread name with a NUL in it still gives a Later that makes its thing.
#[test]
fn a_name_with_a_nul_still_makes_the_thing() {
    let mut later = Later::new("world\0passes", || 7u8);
    assert_eq!(later.wait(), Some(&mut 7));
    assert!(!later.failed());
}

/// The maker runs on a thread of its own, called by the name given (what a
/// debugger and a panic message show).
#[test]
fn the_maker_runs_on_a_thread_of_its_own_called_by_its_name() {
    let here = std::thread::current().id();
    let mut later = Later::new("world passes", move || {
        let thread = std::thread::current();
        (thread.name().map(str::to_owned), thread.id() != here)
    });
    assert_eq!(
        later.wait(),
        Some(&mut (Some("world passes".to_owned()), true))
    );
}

/// A game that only ever asks with `get` learns that the maker failed too,
/// once its thread has gone.
#[test]
fn asking_without_waiting_learns_that_the_maker_failed() {
    let (go, wait) = channel::<()>();
    let mut later: Later<u8> = Later::new("doomed", move || {
        let _ = wait.recv();
        panic!("the maker gives up")
    });
    assert!(later.get().is_none() && !later.failed());
    go.send(()).unwrap();
    // The panic is on its way: ask, as a game does each frame, until it shows.
    while !later.failed() {
        assert!(later.get().is_none());
        std::thread::yield_now();
    }
    assert!(later.get().is_none() && later.wait().is_none());
}
