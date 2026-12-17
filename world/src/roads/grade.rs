//! A level along a way that never climbs or falls faster than its grade.
//!
//! A way is its points' levels and the `spans` between them (`spans[i]`
//! from point `i` to point `i + 1`, so one fewer than the points). Every
//! function here keeps a level within its grade if it was within it, so
//! they may be used one after another: the ground cut and filled to the
//! grade ([`limit`]), smoothed, an end held to what it meets ([`pin`]),
//! held under a bank ([`lower`]).

use seed::num::Real;

fn min<T: Real>(a: T, b: T) -> T {
    if b < a { b } else { a }
}

fn max<T: Real>(a: T, b: T) -> T {
    if b > a { b } else { a }
}

/// The span before each point, walking forward (0 before the first).
fn before<T: Real>(spans: &[T]) -> impl DoubleEndedIterator<Item = T> + '_ {
    std::iter::once(T::ZERO).chain(spans.iter().copied())
}

/// `level` brought down wherever it climbs or falls faster than `grade`:
/// the highest level at or under it that keeps to the grade (the ground cut
/// down to the grade).
pub fn lower<T: Real>(level: &[T], spans: &[T], grade: T) -> Vec<T> {
    envelope(level, spans, grade, false)
}

/// `level` brought up likewise: the lowest level at or over it that keeps
/// to the grade (the ground filled up to the grade).
pub fn upper<T: Real>(level: &[T], spans: &[T], grade: T) -> Vec<T> {
    envelope(level, spans, grade, true)
}

/// `level` kept within `grade` of the point before it, forward and then
/// back: raised to it (`up`) or brought down to it.
fn envelope<T: Real>(level: &[T], spans: &[T], grade: T, up: bool) -> Vec<T> {
    let keep = |v: T, last: Option<T>, d: T| match last {
        None => v,
        Some(r) if up => max(v, r - grade * d),
        Some(r) => min(v, r + grade * d),
    };
    let mut out = level.to_vec();
    let mut last = None;
    for (v, d) in out.iter_mut().zip(before(spans)) {
        *v = keep(*v, last, d);
        last = Some(*v);
    }
    let mut last = None;
    let back = std::iter::once(T::ZERO).chain(spans.iter().rev().copied());
    for (v, d) in out.iter_mut().rev().zip(back) {
        *v = keep(*v, last, d);
        last = Some(*v);
    }
    out
}

/// A level within `grade` that follows `level`: half way between it cut
/// down and it filled up to the grade (as much cut as fill).
pub fn limit<T: Real>(level: &[T], spans: &[T], grade: T) -> Vec<T> {
    let (cut, fill) = (lower(level, spans, grade), upper(level, spans, grade));
    let half = T::ONE / T::TWO;
    cut.iter()
        .zip(&fill)
        .map(|(a, b)| (*a + *b) * half)
        .collect()
}

/// Which end of a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    First,
    Last,
}

/// Holds `level` at `end` to `value` for its first `flat` metres (where
/// ways meet, they meet at one level), and beyond that within `grade` of
/// it, the further the more.
pub fn pin<T: Real>(level: &mut [T], spans: &[T], end: End, value: T, grade: T, flat: T) {
    let mut run = T::ZERO;
    let mut hold = |v: &mut T, d: T| {
        run = run + d;
        let may = grade * max(run - flat, T::ZERO);
        *v = min(max(*v, value - may), value + may);
    };
    match end {
        End::First => level
            .iter_mut()
            .zip(before(spans))
            .for_each(|(v, d)| hold(v, d)),
        End::Last => {
            let back = std::iter::once(T::ZERO).chain(spans.iter().rev().copied());
            level
                .iter_mut()
                .rev()
                .zip(back)
                .for_each(|(v, d)| hold(v, d));
        }
    }
}

/// The steepest a level climbs or falls over any span (rise over run; a
/// span of no length is passed over): what a test holds under the grade.
pub fn steepest<T: Real>(level: &[T], spans: &[T]) -> T {
    level
        .iter()
        .zip(level.iter().skip(1))
        .zip(spans)
        .filter(|(_, d)| **d > T::ZERO)
        .map(|((a, b), d)| max(*b - *a, *a - *b) / *d)
        .fold(T::ZERO, max)
}

/// The distance from each point of `pts` to the next.
pub fn spans(pts: &[glam::Vec2]) -> Vec<f32> {
    pts.iter()
        .zip(pts.iter().skip(1))
        .map(|(a, b)| a.distance(*b))
        .collect()
}
