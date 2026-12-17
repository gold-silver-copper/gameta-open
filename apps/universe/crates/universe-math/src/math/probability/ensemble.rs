//! What the ensemble lenses of probability and statistics share: a member's count of rounds,
//! a run started again at its end, a log that grows with a count, and the members' values by
//! name.

use crate::algebra::{Build, N, Run};
use crate::units::{One, Pure, Unit};

/// The rounds each member has run, held as "rounds" (r ← r + 1 every tick) and hushed. Its
/// nodes are made where it is called.
#[track_caller]
pub fn count_rounds<'b, T: Unit>(b: &'b Build<T>) -> N<'b, One> {
    let rounds = b.hold::<Pure>(None, "rounds");
    b.next(rounds, rounds + b.number(1.));
    b.hush(rounds);
    rounds
}

/// 1 when `x` is the state (or bin) `j`, else 0. Its nodes are made where it is called.
#[track_caller]
pub fn is_state<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>, j: f64) -> N<'b, One> {
    b.less(b.number(j - 0.5), x) * b.less(x, b.number(j + 0.5))
}

/// Start the run again once the value named `name` has come to `end`.
pub fn again_at(run: &mut Run, name: &str, end: f64) {
    if run.get(name) >= end {
        run.again();
    }
}

/// The run's log of the value named `name` against `x`, a count that grows from zero:
/// emptied while `x` is under a half, a point added each time `x` has grown.
pub fn log_rising(run: &mut Run, x: f64, name: &str) {
    if x < 0.5 {
        run.log.clear();
    } else if run.log.last().is_none_or(|q| q[0] < x) {
        run.log.push([x, run.get(name)]);
    }
}

/// Every member's value now of each of the nodes named `names`, in one pass.
pub fn columns_of<const K: usize>(run: &Run, names: [&str; K]) -> [Vec<f64>; K] {
    let nodes = names.map(|n| run.form.named(n).unwrap_or(usize::MAX));
    let mut cols = run.columns(&nodes).into_iter();
    std::array::from_fn(|_| cols.next().unwrap_or_default())
}
