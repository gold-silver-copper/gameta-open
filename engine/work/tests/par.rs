//! What par_map promises.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use work::{Budget, Panicked, Pool, par_map};

/// Every item mapped, in the items' order, on any budget.
#[test]
fn every_item_is_mapped_in_order() {
    let items: Vec<u64> = (0..1000).collect();
    for turns in [1, 2, 3, 16] {
        let mapped = par_map(&items, &Budget::of(turns), |x| x * 3 + 1);
        // 1, 4, 7, ... : three times the item and one, worked out here.
        let expected: Vec<Result<u64, Panicked>> = (0..1000u64).map(|x| Ok(x * 3 + 1)).collect();
        assert_eq!(mapped, expected, "{turns} turns");
    }
    let none: Vec<u8> = Vec::new();
    assert!(par_map(&none, &Budget::of(4), |x| *x).is_empty());
}

/// The one panic rule: an item whose function panics is Err(Panicked), and
/// every other item is still mapped.
#[test]
fn an_item_that_panics_is_its_own_and_the_others_are_mapped() {
    let items: Vec<i32> = (0..50).collect();
    let mapped = par_map(&items, &Budget::of(4), |x| {
        if x % 7 == 3 {
            panic!("{x} cannot be mapped");
        }
        x * 2
    });
    for (x, out) in items.iter().zip(&mapped) {
        if x % 7 == 3 {
            assert_eq!(*out, Err(Panicked), "{x}");
        } else {
            assert_eq!(*out, Ok(x * 2), "{x}");
        }
    }
}

/// Inside a pool's build that holds the budget's only turn, par_map does
/// the work on its own thread rather than wait for a turn that cannot come.
#[test]
fn inside_work_that_holds_every_turn_par_map_maps_alone() {
    let budget = Budget::of(1);
    let inner = budget.clone();
    let pool = Pool::new("nested", 1, budget, move |n: &u64| {
        let items: Vec<u64> = (1..=*n).collect();
        par_map(&items, &inner, |x| *x)
            .into_iter()
            .map(|r| r.unwrap_or(0))
            .sum::<u64>()
    });
    pool.ask([100]);
    let done = pool.finish();
    // 1 + 2 + ... + 100 = 100 * 101 / 2.
    assert_eq!(done, [work::Done::Built(100, 5050)]);
}
