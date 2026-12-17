//! The numbers a mathematics kernel keeps, read as quantities: a form's clock and the values
//! it kept, a stepper's state and time. Each is given its unit here, once, by name; the
//! lenses of mechanics read them through these and make every other quantity from
//! quantities.

use crate::algebra::{Letter, Run};
use crate::math::Stepper;
use crate::units::{Pure, Q, QV, Radian, Second, Unit};

/// The form's time, in the unit `T` its form is built in (`Build::<T>`).
pub fn time<T: Unit>(run: &Run) -> Q<T> {
    Q::new(run.t())
}

/// The values the node of letter `l` kept, each with the form's time (in `T`) it was kept at,
/// in `l`'s unit (converted from the unit its node holds when the two differ in size): none
/// when no node is `l`, or its node holds another dimension.
pub fn kept<T: Unit, U: Unit>(run: &Run, l: Letter<U>) -> Vec<(Q<T>, Q<U>)> {
    run.form
        .named(l.name)
        .filter(|&i| {
            let node = run.form.nodes.get(i);
            node.is_some_and(|n| n.unit.dim == U::MEASURE.dim)
        })
        .map_or(Vec::new(), |i| kept_at(run, i))
}

/// The values of the nodes of letters `a` and `b` kept at the same steps, side by side, each
/// in its letter's unit (as [`kept`] reads them): a path through (a, b) as it was run.
pub fn paired<A: Unit, B: Unit>(run: &Run, a: Letter<A>, b: Letter<B>) -> Vec<(Q<A>, Q<B>)> {
    let (a, b) = (kept::<Second, A>(run, a), kept::<Second, B>(run, b));
    a.into_iter()
        .zip(b)
        .map(|((_, a), (_, b))| (a, b))
        .collect()
}

/// A mark every `every` of time from 0: the first of the kept values (each led by its time)
/// at or after each.
pub fn marks<const N: usize>(
    kept: impl IntoIterator<Item = [f64; N]>,
    every: f64,
) -> impl Iterator<Item = [f64; N]> {
    let mut next = 0.;
    kept.into_iter().filter(move |p| {
        let due = p.first().is_some_and(|t| t + 1e-9 >= next);
        if due {
            next += every;
        }
        due
    })
}

/// What node `i` kept, each value with the form's time it was kept at, in `U` (from the unit
/// its node holds).
fn kept_at<T: Unit, U: Unit>(run: &Run, i: usize) -> Vec<(Q<T>, Q<U>)> {
    let scale = run.form.nodes.get(i).map_or(1., |n| n.unit.scale) / U::SCALE;
    run.history(i)
        .into_iter()
        .map(|[t, v]| (Q::new(t), Q::new(v * scale)))
        .collect()
}

/// The last whole swing's period of the node of letter `l`, in the form's time `T` (none
/// before it has swung through its middle twice upward).
pub fn swing_period<T: Unit, U: Unit>(run: &Run, l: Letter<U>) -> Option<Q<T>> {
    let i = run.form.named(l.name)?;
    run.swing(i).map(|s| Q::new(s.period))
}

/// What the run logged as it went, each entry a pair of quantities in `A` and `B` (the lens
/// logs their values in those units).
pub fn logged<A: Unit, B: Unit>(run: &Run) -> Vec<(Q<A>, Q<B>)> {
    pairs(&run.log)
}

/// Pairs kept as numbers in `A` and `B` (a part of a run's log), as quantities.
pub fn pairs<A: Unit, B: Unit>(kept: &[[f64; 2]]) -> Vec<(Q<A>, Q<B>)> {
    kept.iter().map(|[a, b]| (Q::new(*a), Q::new(*b))).collect()
}

/// The stepper's `k`th number, which it holds in SI units.
pub fn state<U: Unit>(s: &Stepper, k: usize) -> Q<U> {
    Q::from_si(s.y.get(k).copied().unwrap_or(0.))
}

/// The stepper's time, which it holds in seconds.
pub fn clock(s: &Stepper) -> Q<Second> {
    Q::new(s.t)
}

/// A step of the viewer's time, which a model is handed in seconds.
pub fn seconds(dt: f64) -> Q<Second> {
    Q::new(dt)
}

/// What a tape of (seconds, SI value) pairs kept, as quantities.
pub fn taped<U: Unit>(points: &[[f64; 2]]) -> Vec<(Q<Second>, Q<U>)> {
    points
        .iter()
        .map(|[t, v]| (Q::new(*t), Q::from_si(*v)))
        .collect()
}

/// The natural logarithm of a pure number, a pure number.
pub fn ln(x: Q<Pure>) -> Q<Pure> {
    Q::new(x.value().ln())
}

/// A vector the vector sum holds, in the unit it was given (`math::arrows`).
pub fn arrow<U: Unit>(v: [f64; 2]) -> QV<U, 2> {
    QV::new(v)
}

/// A vector's heading in the plane: the angle from the first axis round to it.
pub fn heading<U: Unit>(v: QV<U, 2>) -> Q<Radian> {
    Q::new(v.angle())
}

/// The angle whose tangent is `y / x`, in the quadrant of (x, y).
pub fn angle_of<U: Unit>(y: Q<U>, x: Q<U>) -> Q<Radian> {
    heading(QV::of([x, y]))
}

/// The share of the way from `a` to `b` that `x` lies at.
pub fn share<U: Unit>(a: Q<U>, b: Q<U>, x: Q<U>) -> f64 {
    let span = (b - a).value();
    if span == 0. {
        0.
    } else {
        (x - a).value() / span
    }
}

/// The time a kept series first crosses `level` (from below when `up`, from above when not),
/// read between the two kept values either side of it.
pub fn crossing<T: Unit, U: Unit>(kept: &[(Q<T>, Q<U>)], level: Q<U>, up: bool) -> Option<Q<T>> {
    kept.windows(2).find_map(|w| match w {
        [(t0, a), (t1, b)]
            if (up && *a < level && *b >= level) || (!up && *a >= level && *b < level) =>
        {
            Some(*t0 + (*t1 - *t0) * share(*a, *b, level))
        }
        _ => None,
    })
}

/// A kept series' value at time `t`, read between the two kept values either side of it.
pub fn when<T: Unit, U: Unit>(kept: &[(Q<T>, Q<U>)], t: Q<T>) -> Option<Q<U>> {
    kept.windows(2).find_map(|w| match w {
        [(t0, a), (t1, b)] if *t0 <= t && t <= *t1 => Some(*a + (*b - *a) * share(*t0, *t1, t)),
        _ => None,
    })
}

/// How much a kept series changed over the last `span` of its times: none until it has
/// been kept that long.
pub fn change_over<T: Unit, U: Unit>(kept: &[(Q<T>, Q<U>)], span: Q<T>) -> Option<Q<U>> {
    let (now, last) = kept.last().copied()?;
    Some(last - when(kept, now - span)?)
}

/// The mean of some quantities, if there are any.
pub fn mean<U: Unit>(xs: &[Q<U>]) -> Option<Q<U>> {
    let n = xs.len() as f64;
    xs.iter().copied().reduce(|a, b| a + b).map(|s| s / n)
}

/// The largest of some quantities, if there are any.
pub fn most<U: Unit>(xs: impl IntoIterator<Item = Q<U>>) -> Option<Q<U>> {
    xs.into_iter().reduce(Q::max)
}

/// The switch of the part that is the lens `key` in a formed lens's form: its place among
/// the form's parts (none if no part is that lens).
#[cfg(test)]
pub fn switch_of(form: &crate::algebra::Form, key: &str) -> Option<usize> {
    form.parts().iter().position(|&i| {
        form.nodes
            .get(i)
            .and_then(|n| n.part)
            .is_some_and(|p| p.lens == Some(key))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Metre;

    /// A crossing and a reading between kept values are the straight line's between them.
    #[test]
    fn readings_between_kept_values_are_on_the_line_between_them() {
        let s = |t: f64| Q::<Second>::new(t);
        let m = |x: f64| Q::<Metre>::new(x);
        let kept = [(s(0.), m(0.)), (s(1.), m(2.)), (s(2.), m(-2.))];
        // Up through 1 m halfway along the first span; down through 0 m at 1.5 s.
        assert_eq!(crossing(&kept, m(1.), true), Some(s(0.5)));
        assert_eq!(crossing(&kept, m(0.), false), Some(s(1.5)));
        assert_eq!(when(&kept, s(1.25)), Some(m(1.)));
        assert_eq!(when(&kept, s(3.)), None);
        assert_eq!(mean(&[m(1.), m(2.)]), Some(m(1.5)));
        // A mark at the first value at or after each whole second.
        let kept = [[0., 5.], [0.6, 6.], [1.2, 7.], [1.8, 8.], [2., 9.]];
        let marked: Vec<[f64; 2]> = marks(kept, 1.).collect();
        assert_eq!(marked, [[0., 5.], [1.2, 7.], [2., 9.]]);
    }

    /// A node read by a letter of another dimension keeps nothing, as [`Run::q`] reads it as
    /// no number.
    #[test]
    fn a_letter_of_another_dimension_keeps_nothing() {
        use crate::Model;
        let mut m = crate::algebra::Algebra::new(
            &crate::phys::dynamics::FALL_SPEC,
            crate::phys::dynamics::FALL_PARAMS,
        );
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        let speed = Letter::<crate::units::MetrePerSecond>::new("v");
        assert!(!kept::<Second, _>(&m.run, speed).is_empty());
        let wrong = Letter::<Metre>::new("v");
        assert!(kept::<Second, _>(&m.run, wrong).is_empty());
    }
}
