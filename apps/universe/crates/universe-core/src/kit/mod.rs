//! The writer's kit: what most lenses need besides their own model.
//!
//! - The laws (the pack's sourced equations as functions) live with physics: `phys::law`.
//! - [`depict`]: the shared pictures (vessel of glass and liquid, light beam, membrane with
//!   channels, pipe and flow, cell, molecule and bond, spring and mass, glowing curve, field
//!   lines, shaded balls, scattered particles), all in one style: dark glass, lit edges, glow
//!   only where something carries energy or charge.
//! - [`LawPlot`]: the plot of a law's line against what the model measured, in a few calls.
//! - [`Running`]: a running mean that starts at the first measurement, not at zero.
//!
//! Every number a depiction shows is handed to it by the lens from its model; a depiction
//! draws no direction or sign it was not given.

pub mod depict;
pub mod frame;
pub mod look;

pub use depict::*;
pub use frame::*;
pub use look::*;

use crate::units::Q;
use crate::{Axis, Level, Param, Plot, Rgb, Series, Trace, ink};

/// The lens's parameters from the list a model was set with, each clamped to its range (its
/// start where the list is short): `let [mass, k] = kit::read(values, PARAMS);`. Untyped:
/// [`crate::Slider::read`] is the typed way.
#[deprecated(
    note = "untyped: only for chemistry and above until they are rebuilt (forbidden in mathematics and physics); use a Slider<U> made from a Range, a Row<U> or a Count"
)]
#[allow(deprecated)]
pub fn read<const N: usize>(values: &[f64], params: &[Param]) -> [f64; N] {
    std::array::from_fn(|i| crate::value(values, params, i))
}

/// The point `p` kept in a sweep of points by their x (a setting tried and what it gave), in
/// place of any already there within `near` of its x; none at a setting or a nearness that is
/// not finite, nor at a nearness below none (it would let every point go, or none).
pub fn keep(sweep: &mut Vec<[f64; 2]>, p: [f64; 2], near: f64) {
    if !p[0].is_finite() || !(0. ..f64::INFINITY).contains(&near) {
        return;
    }
    sweep.retain(|q| (q[0] - p[0]).abs() > near);
    sweep.push(p);
}

/// The point `p` (a time and a value) kept at the end of `points`; at the time of the last
/// kept, in its place: a frame of no time keeps nothing more, nor a point at no finite time.
pub fn timed(points: &mut Vec<[f64; 2]>, p: [f64; 2]) {
    if !p[0].is_finite() {
        return;
    }
    match points.last_mut() {
        Some(q) if q[0] == p[0] => *q = p,
        _ => points.push(p),
    }
}

/// The bits of all `m` shows as numbers (its rows' values, its plot's points, where its
/// spots stand) and of its parts: two runs of one model alike in these did the same work, as
/// far as anyone can see.
pub fn shown_bits(m: &dyn crate::Model) -> Vec<u64> {
    let rows = m.observables().into_iter().map(|o| o.value().to_bits());
    let plot = m.plot();
    let points = plot
        .series
        .iter()
        .flat_map(|s| s.points.iter().flatten().copied());
    let spots = m.spots().into_iter().flatten().flatten().map(f64::from);
    let parts = m.parts().into_iter().flat_map(|(_, p)| shown_bits(p));
    rows.chain(points.chain(spots).map(|v| v.to_bits()))
        .chain(parts)
        .collect()
}

/// Where between `lo` and `hi` the test `below` turns from true (below it) to false, by halving
/// the bracket `steps` times, or till it halves no further: its middle.
pub fn bisect(lo: f64, hi: f64, steps: usize, below: impl Fn(f64) -> bool) -> f64 {
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..steps {
        let m = lo.midpoint(hi);
        if m == lo || m == hi || m.is_nan() {
            break;
        }
        (lo, hi) = if below(m) { (m, hi) } else { (lo, m) };
    }
    lo.midpoint(hi)
}

/// The whole trials a clock running `rate` a second reaches in `dt` seconds (a step counted
/// as at most a tenth of a second; at most 100,000 trials, as [`crate::ticks`] takes, the rest
/// let go); what is left over stays in `clock`:
/// `for _ in 0..kit::trials(&mut self.clock, dt, rate!(4.)) { self.trial(); }`. The clock is a
/// part of one trial, never a bare number (A6):
///
/// ```compile_fail
/// let mut clock = f64::NAN;
/// universe_core::kit::trials(&mut clock, universe_core::dt!(0.1), universe_core::rate!(1.));
/// ```
pub fn trials(clock: &mut crate::Carry, dt: crate::Dt, rate: crate::Rate) -> usize {
    let owed = clock.part() + dt.at_most(0.1).s() * rate.per();
    let whole = owed.floor();
    *clock = crate::Carry::of(owed - whole);
    whole.min(100_000.) as usize
}

/// A running mean over about `tau` seconds of the model's time that holds only what was
/// measured: it starts at the first measurement, not at zero, so a row read in the first
/// seconds is not pulled toward nothing. `mean.add(x, dt, tau)`, then `mean.value`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Running {
    pub value: f64,
    /// How much of the mean is measurement (0 before any, toward 1 after a few `tau`).
    held: f64,
}

impl Running {
    pub fn add(&mut self, x: f64, dt: crate::Dt, tau: crate::Step) {
        let k = (-dt.s() / tau.s()).exp();
        let held = self.held * k + (1. - k);
        if held > 0. {
            self.value = (self.value * self.held * k + x * (1. - k)) / held;
            self.held = held;
        }
    }
}

/// A plot of a law's line against what the model measured, built in a few calls:
/// `LawPlot::new(x, y).law(|x| ...).now([x, y], ink::COOL).done()`.
#[derive(Clone, Debug)]
pub struct LawPlot(Plot);

impl LawPlot {
    pub fn new(x: Axis, y: Axis) -> Self {
        Self(Plot {
            x,
            y,
            series: Vec::new(),
        })
    }
    /// The law's line across the whole x axis, as "the law".
    pub fn law(self, f: impl Fn(f64) -> f64) -> Self {
        self.law_named("the law", f)
    }
    /// A law's line across the whole x axis, under its own name.
    pub fn law_named(mut self, name: &'static str, f: impl Fn(f64) -> f64) -> Self {
        let (a, b) = (self.0.x.min, self.0.x.max);
        self.0.series.push(Series::law(name, a, b, 120, f));
        self
    }
    /// A law's level: a horizontal rule at `y`.
    pub fn level(mut self, name: &'static str, y: f64) -> Self {
        self.0
            .series
            .push(Series::theory(name, Trace::Level, vec![[self.0.x.min, y]]));
        self
    }
    /// A law's line given as points (for laws the lens computes another way).
    pub fn law_points(mut self, name: &'static str, points: Vec<[f64; 2]>) -> Self {
        self.0
            .series
            .push(Series::theory(name, Trace::Line, points));
        self
    }
    /// A law's values at the points a lens works it apart for (one for each of a list), as dots.
    pub fn law_dots(mut self, name: &'static str, points: Vec<[f64; 2]>) -> Self {
        self.0
            .series
            .push(Series::theory(name, Trace::Dots, points));
        self
    }
    /// What the model measured, as a trace of its own.
    pub fn measured(
        mut self,
        name: &'static str,
        trace: Trace,
        points: Vec<[f64; 2]>,
        color: Rgb,
    ) -> Self {
        self.0
            .series
            .push(Series::measured(name, trace, points, color));
        self
    }
    /// The model's one point now, as "now".
    pub fn now(self, at: [f64; 2], color: Rgb) -> Self {
        self.measured("now", Trace::Dots, vec![at], color)
    }
    pub fn done(self) -> Plot {
        self.0
    }
}

/// A law plot whose axes are quantities: x read in `X`, y in `Y` (each axis's unit printed
/// from its type), the law a function from a quantity of `X` to one of `Y`, every point a pair
/// of them. A law that gives another unit, or points in another, do not compile:
///
/// ```compile_fail
/// use universe_core::kit::Graph;
/// use universe_core::units::{Pure, Q, Si, One};
/// use universe_core::Axis;
/// // A law whose value is unnamed (a product not yet named) where the axis is a pure number.
/// let _ = Graph::<Pure, Pure>::new(Axis::new("x", 0., 1.), Axis::new("y", 0., 1.))
///     .law(|x: Q<Pure>| x * x);
/// ```
pub struct Graph<X, Y>(LawPlot, std::marker::PhantomData<(X, Y)>);

impl<X: crate::units::Named, Y: crate::units::Named> Graph<X, Y> {
    /// Its axes, each ranged in its own unit; their units are `X` and `Y`.
    pub fn new(x: Axis, y: Axis) -> Self {
        Self(
            LawPlot::new(x.of::<X>(), y.of::<Y>()),
            std::marker::PhantomData,
        )
    }
    fn on(p: LawPlot) -> Self {
        Self(p, std::marker::PhantomData)
    }
    /// The law's line across the whole x axis, as "the law".
    pub fn law(self, f: impl Fn(Q<X>) -> Q<Y>) -> Self {
        Self::on(self.0.law(|x| f(Q::new(x)).value()))
    }
    /// A law's line across the whole x axis, under its own name.
    pub fn law_named(self, name: &'static str, f: impl Fn(Q<X>) -> Q<Y>) -> Self {
        Self::on(self.0.law_named(name, |x| f(Q::new(x)).value()))
    }
    /// A law's level: a horizontal rule at `y`.
    pub fn level(self, name: &'static str, y: Q<Y>) -> Self {
        Self::on(self.0.level(name, y.value()))
    }
    /// A law's values at the points a lens works it apart for, as dots.
    pub fn law_dots(
        self,
        name: &'static str,
        points: impl IntoIterator<Item = (Q<X>, Q<Y>)>,
    ) -> Self {
        let pts = points
            .into_iter()
            .map(|(x, y)| [x.value(), y.value()])
            .collect();
        Self::on(self.0.law_dots(name, pts))
    }
    /// What the model measured, as a trace of its own.
    pub fn measured(
        self,
        name: &'static str,
        trace: Trace,
        points: impl IntoIterator<Item = (Q<X>, Q<Y>)>,
        color: Rgb,
    ) -> Self {
        let pts = points
            .into_iter()
            .map(|(x, y)| [x.value(), y.value()])
            .collect();
        Self::on(self.0.measured(name, trace, pts, color))
    }
    /// The model's one point now, as "now".
    pub fn now(self, at: (Q<X>, Q<Y>), color: Rgb) -> Self {
        Self::on(self.0.now([at.0.value(), at.1.value()], color))
    }
    pub fn done(self) -> Plot {
        self.0.done()
    }
}

/// The default ink of a measured trace at each level, so lenses of one level look alike.
pub fn level_ink(level: Level) -> Rgb {
    match level {
        Level::Mathematics => ink::VIOLET,
        _ => level.color(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle of a finite bracket is finite at any size: a bracket near the largest float
    /// finds its turn, not infinity.
    #[test]
    fn bisect_finds_a_turn_near_the_largest_float() {
        let x = bisect(1e308, 1.7e308, 80, |x| x < 1.5e308);
        assert!((x - 1.5e308).abs() < 1e295, "{x}");
    }

    /// Any number of halvings asked ends once the bracket halves no further (its ends
    /// neighbouring floats): the test is asked no more often than a finite bracket can halve.
    #[test]
    fn bisect_stops_when_its_bracket_halves_no_further() {
        let asked = std::cell::Cell::new(0_usize);
        let x = bisect(0., 1., 100_000, |x| {
            asked.set(asked.get() + 1);
            x < 0.3
        });
        assert!((x - 0.3).abs() < 1e-15, "{x}");
        assert!(asked.get() <= 2_100, "asked {} times", asked.get());
    }

    /// A trial clock counts every whole trial once, whatever the steps, and a step counts at
    /// most a tenth of a second.
    #[test]
    fn a_trial_clock_counts_whole_trials_and_keeps_the_rest() {
        let mut clock = crate::Carry::default();
        let n: usize = (0..101)
            .map(|_| trials(&mut clock, crate::dt!(0.0625), crate::rate!(4.)))
            .sum();
        assert_eq!(n, 25, "6.3 s at 4 a second");
        assert!((0. ..1.).contains(&clock.part()), "{clock:?}");
        assert_eq!(
            trials(
                &mut crate::Carry::default(),
                crate::dt!(5.),
                crate::rate!(10.)
            ),
            1,
            "a long step counts a tenth of a second"
        );
        assert_eq!(crate::Dt::new(-1.), None);
    }

    /// A step of a time that is not a number counts none and keeps the part of a trial already
    /// run, so the next step completes it (W4); a rate that is not a number is none (Y3).
    #[test]
    fn a_trial_clock_keeps_its_part_through_a_step_of_no_time() {
        let mut clock = crate::Carry::default();
        let dt = crate::dt!(0.05);
        assert_eq!(trials(&mut clock, dt, crate::rate!(10.)), 0);
        assert_eq!(
            crate::Dt::new(f64::NAN).map_or(0, |dt| trials(&mut clock, dt, crate::rate!(10.))),
            0
        );
        assert_eq!(crate::Rate::new(f64::INFINITY), None);
        assert_eq!(trials(&mut clock, dt, crate::rate!(10.)), 1);
    }

    /// X1: a step of no finite time counts no trial and leaves the part of one carried; a rate
    /// below none is none (Y3).
    #[test]
    fn a_trial_clock_keeps_its_part_through_a_step_it_cannot_hold() {
        let mut clock = crate::Carry::of(0.5);
        assert_eq!(
            crate::Dt::new(f64::INFINITY).map_or(0, |dt| trials(&mut clock, dt, crate::rate!(10.))),
            0
        );
        assert_eq!(clock.part(), 0.5);
        assert_eq!(crate::Rate::new(-10.), None);
    }

    /// Z1: a trial clock run a step at the highest rate keeps a part of one trial, so the
    /// steps after it count from it.
    #[test]
    fn a_trial_clock_at_the_highest_rate_keeps_a_part_of_one() {
        let mut clock = crate::Carry::default();
        let most = crate::tests::largest(crate::Rate::new);
        assert!(trials(&mut clock, crate::dt!(0.1), most) <= 100_000);
        assert!((0. ..1.).contains(&clock.part()), "{clock:?}");
    }

    #[test]
    fn a_running_mean_starts_at_its_first_measurement_and_follows_a_constant() {
        let mut m = Running::default();
        m.add(3., crate::dt!(0.01), crate::step!(2.));
        assert!((m.value - 3.).abs() < 1e-12);
        for _ in 0..100 {
            m.add(3., crate::dt!(0.01), crate::step!(2.));
        }
        assert!((m.value - 3.).abs() < 1e-9);
        // Long after a step it holds the new value, weighted toward the recent.
        for _ in 0..2000 {
            m.add(5., crate::dt!(0.01), crate::step!(2.));
        }
        assert!((m.value - 5.).abs() < 1e-3);
    }

    #[test]
    fn a_law_plot_samples_its_law_across_the_axis_and_keeps_the_measured_point() {
        let p = LawPlot::new(Axis::new("x", 1., 3.), Axis::new("y", 0., 9.))
            .law(|x| x * x)
            .now([2., 4.1], ink::COOL)
            .done();
        let law = p
            .series
            .first()
            .map(|s| s.points.clone())
            .unwrap_or_default();
        assert_eq!(law.first(), Some(&[1., 1.]));
        assert_eq!(law.last(), Some(&[3., 9.]));
        assert!(p.series.first().is_some_and(|s| s.theory));
        assert!(
            p.series
                .get(1)
                .is_some_and(|s| !s.theory && s.points == [[2., 4.1]])
        );
    }

    #[test]
    #[allow(deprecated)]
    fn read_clamps_each_value_and_falls_back_to_its_start() {
        const P: &[Param] = &[Param::new("a", 0., 1., 0.5), Param::new("b", 2., 3., 2.5)];
        assert_eq!(read::<2>(&[7., 2.2], P), [1., 2.2]);
        assert_eq!(read::<2>(&[f64::NAN], P), [0.5, 2.5]);
    }
}
