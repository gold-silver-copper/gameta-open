//! A slice mapped on several threads.

use crate::Budget;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// An item whose function panicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panicked;

/// `f` of every item, in the items' order, on the calling thread and as
/// many more as `budget` has turns free when they start (each helper holds
/// a turn; none waits for one).
///
/// The one panic rule: an item whose `f` panics is `Err(Panicked)` and
/// every other item is still mapped. The calling thread takes no turn, so
/// `par_map` inside work that holds one never waits for itself; with no
/// turn free, or no thread to be had, the caller maps everything alone.
pub fn par_map<T, U, F>(items: &[T], budget: &Budget, f: F) -> Vec<Result<U, Panicked>>
where
    T: Sync,
    U: Send,
    F: Fn(&T) -> U + Sync,
{
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<Result<U, Panicked>>>> =
        Mutex::new(items.iter().map(|_| None).collect());
    let one = || {
        while let Some((i, item)) = {
            let i = next.fetch_add(1, Ordering::Relaxed);
            items.get(i).map(|item| (i, item))
        } {
            let made = catch_unwind(AssertUnwindSafe(|| f(item))).map_err(|_| Panicked);
            if let Some(slot) = crate::lock(&out).get_mut(i) {
                *slot = Some(made);
            }
        }
    };
    let helpers = budget.turns().min(items.len().saturating_sub(1));
    std::thread::scope(|scope| {
        for _ in 0..helpers {
            // A helper only with a turn free now: one waiting for a turn
            // could wait on work that holds every turn and waits on it.
            let help = || {
                if let Some(_turn) = budget.try_take() {
                    one();
                }
            };
            // (A helper the system refuses is work the others do.)
            let _ = std::thread::Builder::new().spawn_scoped(scope, help);
        }
        one();
    });
    let out = out
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    out.into_iter()
        .map(|made| made.unwrap_or(Err(Panicked)))
        .collect()
}
