//! A first-order reaction counted molecule by molecule in a small volume: a sample of
//! unstable molecules, decaying as nuclei do.

use crate::Switch;
use crate::kit;
use crate::math::functions::{exp, ln};
use crate::math::number::square_root_of;
use crate::math::statistics::regression_line;
use crate::phys::Sample;
use crate::units::*;
use crate::{
    AVOGADRO, Axis, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::LN_2;

/// Molecules a micromolar in a femtolitre.
pub const PER_MICROMOLAR: f64 = AVOGADRO * 1e-15 * 1e-6;

/// A → B, each A on its own: the first-order rate law.
#[derive(Clone)]
pub struct FirstOrder {
    pub sample: Sample,
    pub k: f64,
    /// Molecules a unit of concentration, the unit of concentration and the clock.
    pub per: f64,
    pub units: (Given, Clock),
}

/// The unit of time a holder counts the reaction in, and so the unit of its rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clock {
    Second,
    Minute,
    Hour,
}

impl Clock {
    pub const fn time(self) -> Measure {
        self.given().measure()
    }
    /// Its unit of time, typed, as a holder hands it on.
    const fn given(self) -> Given {
        match self {
            Clock::Second => Given::of::<Second>(),
            Clock::Minute => Given::of::<Minute>(),
            Clock::Hour => Given::of::<Hour>(),
        }
    }
}

const RATE: Slider<PerSecond> = Slider::new(
    0,
    Range::new("rate constant k", 0.03, 0.7, 0.12)
        .log()
        .sym("k"),
);
const START: Slider<Micromolar> =
    Slider::new(1, Range::new("[A] at the start", 0.5, 2.6, 2.).sym("A"));
pub const FIRST_PARAMS: &[Param] = &[RATE.param, START.param];

impl FirstOrder {
    pub fn new(seed: u64) -> Self {
        let (k, a0) = (RATE.start().value(), START.start().value());
        let mut f = Self {
            sample: Sample::new(seed),
            k,
            per: PER_MICROMOLAR,
            units: (Given::of::<Micromolar>(), Clock::Second),
        };
        f.sample.set(&[LN_2 / k, (a0 * PER_MICROMOLAR).round()]);
        f
    }
    /// So many molecules, each gone at `k` a unit of time; `per` of them a unit of concentration.
    pub fn of(seed: u64, count: usize, k: f64, per: f64, units: (Given, Clock)) -> Self {
        let mut sample = Sample::new(seed);
        sample.nuclei.rate = crate::Rate::or_none(k);
        sample.nuclei.unit = units.1.given();
        sample.nuclei.restart(count);
        Self {
            sample,
            k,
            per,
            units,
        }
    }
    /// The share of A left.
    pub fn share_left(&self) -> f64 {
        let d = &self.sample.nuclei;
        d.left() as f64 / d.count().max(1) as f64
    }
    pub fn conc(&self) -> f64 {
        self.sample.nuclei.left() as f64 / self.per
    }
    pub fn start(&self) -> f64 {
        self.sample.nuclei.count() as f64 / self.per
    }
    /// The slope of ln[A] against time, by least squares over the run so far.
    pub fn slope(&self) -> Option<f64> {
        self.slope_and_spread().map(|s| s.0)
    }
    /// The slope of ln[A] (each by the logarithm's own law) against time, by the regression
    /// line's own law, and its spread by chance if the law holds: each molecule is still A
    /// with the chance p = e^(−kt), so ln[A] at t wanders about the law's line with the
    /// variance (1 − p)/(N p), and two times s ≤ t share the wandering up to s: their
    /// covariance is (e^(ks) − 1)/N.
    /// The least-squares slope is Σ wᵢ ln[A]ᵢ, its variance Σᵢ Σⱼ wᵢ wⱼ cov(i, j).
    pub fn slope_and_spread(&self) -> Option<(f64, f64)> {
        let pts: Vec<(f64, f64)> = self
            .sample
            .nuclei
            .trace()
            .into_iter()
            .filter(|p| p[1] > 20.)
            .map(|p| (p[0], ln(p[1])))
            .collect();
        if pts.len() < 10 {
            return None;
        }
        let n = pts.len() as f64;
        let mx = pts.iter().map(|p| p.0).sum::<f64>() / n;
        let den = pts.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum::<f64>();
        if den <= 0. {
            return None;
        }
        let (slope, _) = regression_line(&pts);
        // The trace runs forward in time, so min(tᵢ, tⱼ) is the earlier: sum each point's
        // own term and twice its pairs with every later point.
        let n0 = self.sample.nuclei.count().max(1) as f64;
        let w: Vec<f64> = pts.iter().map(|p| (p.0 - mx) / den).collect();
        let mut later = 0.;
        let mut var = 0.;
        for (p, wi) in pts.iter().zip(&w).rev() {
            let c = (exp(self.k * p.0) - 1.) / n0;
            var += c * wi * (wi + 2. * later);
            later += wi;
        }
        Some((slope, square_root_of(var.max(0.))))
    }
}

impl FirstOrder {
    /// The rows, the time in `T` and the rate in `R`, the holder's clock.
    fn rows_in<T: Named, R: Named>(&self) -> Vec<Observable> {
        let (time, rate): (Q<T>, Q<R>) = (Q::new(1.), Q::new(1.));
        let t = self.sample.nuclei.time();
        if self.sample.nuclei.fed() {
            return vec![
                self.amount("[A]", self.conc(), None),
                Row::new("time", time * t).row(),
            ];
        }
        // Each molecule is still A with the chance e^(−kt), on its own: the count left
        // spreads as a binomial's.
        let p = exp(-self.k * t);
        let n = self.sample.nuclei.count() as f64;
        let spread = square_root_of(n * p * (1. - p)) / self.per;
        let mut out = vec![self.amount("[A]", self.conc(), Some((self.start() * p, spread)))];
        if let Some((s, sd)) = self.slope_and_spread() {
            out.push(
                Row::new("slope of ln [A]", rate * s)
                    .against(rate * -self.k)
                    .spread(rate * sd)
                    .row(),
            );
        }
        // The time the count first falls to half: the median of N lifetimes, which spreads
        // by 1/(2 f √N) with f = k/2 the lifetimes' density there, that is 1/(k √N).
        // Not half gone yet: past the time run (judged once the law's half-life is passed).
        // An empty sample has no half to lose.
        let halved = self.sample.nuclei.halved();
        let row = Row::new("half-life", time * halved.unwrap_or(t)).against(time * (LN_2 / self.k));
        if self.sample.nuclei.count() > 0 {
            out.push(match halved {
                Some(_) => row
                    .spread(time * (1. / (self.k * square_root_of(n.max(1.)))))
                    .row(),
                None => row.row().not_by(),
            });
        }
        out.push(Row::new("time", time * t).row());
        out
    }
    /// A row of what is left, in the unit its holder handed (its law and spread, if any): each
    /// unit a holder hands is a type here, so the row is typed with its spread.
    fn amount(&self, name: &'static str, v: f64, law: Option<(f64, f64)>) -> Observable {
        fn row<U: Named>(name: &'static str, v: f64, law: Option<(f64, f64)>) -> Observable {
            let one: Q<U> = Q::new(1.);
            match law {
                Some((l, sd)) => Row::new(name, one * v)
                    .against(one * l)
                    .spread(one * sd)
                    .row(),
                None => Row::new(name, one * v).row(),
            }
        }
        let unit = self.units.0;
        match unit.measure().symbol {
            "µM" => row::<Micromolar>(name, v, law),
            "mg/L" => row::<MilligramPerLitre>(name, v, law),
            "ng/L" => row::<NanogramPerLitre>(name, v, law),
            "g" => row::<Gram>(name, v, law),
            "cells" => row::<count::Cells>(name, v, law),
            "molecules" => row::<count::Molecules>(name, v, law),
            // A unit no holder hands yet: typed, its law without a spread.
            _ => match law {
                Some((l, _)) => Observable::given_against(name, v, l, unit),
                None => Observable::given(name, v, unit),
            },
        }
    }
}

impl Model for FirstOrder {
    fn set(&mut self, values: &[f64]) {
        let (k, a0) = (RATE.read(values).value(), START.read(values).value());
        self.k = k;
        self.sample.set(&[LN_2 / k, (a0 * PER_MICROMOLAR).round()]);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.sample.nuclei.memoryless {
            self.sample.switch(0, on);
        }
        // Each molecule's own chance of turning (the sample's coin): taken away, none turns.
        if index == 1 && on != self.sample.coin {
            self.sample.coin = on;
            self.sample.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Two half-lives in about six seconds of the viewer's.
        let pace = (LN_2 / self.k) / 3.;
        self.sample.advance(dt.at_most(0.1) * pace);
        if self.sample.nuclei.time() > 5. / self.k {
            self.sample.poke();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        match self.units.1 {
            Clock::Second => self.rows_in::<Second, PerSecond>(),
            Clock::Minute => self.rows_in::<Minute, PerMinute>(),
            Clock::Hour => self.rows_in::<Hour, PerHour>(),
        }
    }
    /// A cuvette of a coloured compound A turning into colourless B, molecule by molecule:
    /// each of the model's molecules at its own place, A while it lasts, B after, a flash as
    /// it turns; the solution as coloured as the share of A left; the clock and the
    /// half-life beside it.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench, stand};
        bench(stage, 0.04, 0.9, 0.92);
        let mut f = Flask::new(Shape::Beaker, [0.45, 0.92], 0.5, 0.78);
        f.level = 0.9;
        f.tint = ink::GREEN;
        f.strength = self.share_left() as f32;
        stand(stage, 0.1, 0.92, 0.08, [0.2, 0.2]);
        f.draw_liquid(stage);
        let d = &self.sample.nuclei;
        let flash = 0.15 / d.rate.per().max(1e-9);
        for (i, unit) in d.units().iter().enumerate().take(2000) {
            let at = f.place(crate::kit::spread(i), 0.012);
            if unit.is_some() {
                Glyph::Ball(ink::GREEN).draw(stage, at, 0.0065, 0.);
            } else {
                let since = d.ended().get(i).copied().unwrap_or(f64::MAX);
                if since < flash {
                    let k = (1. - since / flash) as f32;
                    stage.disc(at, 0.008 * k + 0.004, ink::GOLD, 0.6 * k, 1.2 * k);
                }
                Glyph::Ball(ink::GOLD).draw(stage, at, 0.0045, 0.);
            }
        }
        f.draw_glass(stage);
        let left = d.left();
        kit::legend(
            stage,
            [0.98, 0.14],
            &[
                (
                    format!("A {left}, {} {}", crate::short(self.conc()), self.units.0),
                    ink::GREEN,
                ),
                (format!("B {}", d.count() - left), ink::GOLD),
                (
                    format!("time {} {}", crate::short(d.time()), self.units.1.time()),
                    ink::INK,
                ),
                (
                    format!(
                        "half-life {} {}",
                        crate::short(std::f64::consts::LN_2 / self.k),
                        self.units.1.time()
                    ),
                    ink::MUTED,
                ),
            ],
        );
    }
    fn plot(&self) -> Plot {
        let end = 5. / self.k;
        let pts: Vec<[f64; 2]> = self
            .sample
            .nuclei
            .trace()
            .into_iter()
            .filter(|p| p[1] > 0.)
            .map(|p| [p[0], ln(p[1] / self.per)])
            .collect();
        let (a0, k) = (self.start(), self.k);
        let mut series = vec![Series::measured("ln [A]", Trace::Line, pts, ink::GREEN)];
        // Fed by a holder along the way, the straight line from the start is not its law.
        if !self.sample.nuclei.fed() {
            series.push(Series::law("the law", 0., end, 2, |t| ln(a0) - k * t));
        }
        let top = if self.sample.nuclei.fed() {
            ln(self.conc().max(1e-9) * 2.)
        } else {
            ln(a0) + 0.3
        };
        Plot {
            x: Axis::new("time", 0., end).unit(self.units.1.time()),
            y: Axis::new("ln [A]", top - 5.8, top),
            series,
        }
    }
    fn poke(&mut self) {
        self.sample.poke();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.55])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("radioactive-decay", &self.sample)]
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.sample as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Set)
    }
    fn switch_held(&mut self, index: usize, on: bool) {
        if index == 1 {
            self.sample.coin = on;
        } else {
            self.sample.switch_held(index, on);
        }
    }
}

pub const FIRST_ORDER: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("first-order-rate"),
    params: FIRST_PARAMS,
    switches: &[
        Switch::part(
            "no memory",
            "radioactive-decay",
            &["slope of ln [A]", "half-life"],
        )
        .after(40.),
        Switch::term("each molecule's own chance", &["[A]", "half-life"]).after(40.),
    ],
    binds: &[
        // The decay's half-life is ln 2 over the rate constant; its nuclei, [A] counted.
        crate::Bind::via(
            "radioactive-decay",
            0,
            0,
            |v| LN_2 / v.first().copied().unwrap_or(LN_2),
            |t, _| LN_2 / t,
        ),
        crate::Bind::via(
            "radioactive-decay",
            1,
            1,
            |v| (v.get(1).copied().unwrap_or(0.) * PER_MICROMOLAR).round(),
            |n, _| n / PER_MICROMOLAR,
        ),
    ],
    poke: Some("Fill again"),
    ..super::spine::lens_of("first-order", "5E", |seed| Box::new(FirstOrder::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty sample has no half to lose: past the law's half-life it shows no half-life,
    /// neither its own nor its sample's.
    #[test]
    fn an_empty_sample_shows_no_half_life() {
        let mut f = FirstOrder::of(1, 0, 0.5, 1., (Given::of::<Micromolar>(), Clock::Minute));
        f.sample.advance(crate::dt!(2.));
        let names: Vec<_> = f.observables().iter().map(|r| r.name()).collect();
        assert!(!names.contains(&"half-life"), "{names:?}");
    }

    #[test]
    fn a_first_order_reaction_is_the_decay_beneath_it() {
        let mut f = FirstOrder::new(1);
        f.sample.advance(crate::dt!(LN_2 / 0.12));
        // Half gone in one half-life, whatever the start.
        assert!((f.conc() / f.start() - 0.5).abs() < 0.05);
        f.sample.advance(crate::dt!(LN_2 / 0.12));
        let s = f.slope().unwrap_or(0.);
        assert!((s + 0.12).abs() < 0.012, "{s}");
    }

    #[test]
    fn the_slope_is_counted_in_one_over_the_holders_time() {
        for clock in [Clock::Second, Clock::Minute, Clock::Hour] {
            let time = clock.time();
            let mut f = FirstOrder::of(5, 4000, 0.3, 1000., (Given::of::<Micromolar>(), clock));
            f.sample.advance(crate::dt!(4.));
            let o = f.observables();
            let slope = o.iter().find(|r| r.name() == "slope of ln [A]");
            let unit = slope.map(|r| r.measure());
            assert!(
                unit.is_some_and(|u| u.same(Measure::PURE.per(time)) && !u.symbol.is_empty()),
                "{time}: {unit:?}"
            );
        }
    }

    #[test]
    fn the_slopes_and_half_lifes_spreads_are_how_far_they_wander_by_chance() {
        // Over many samples, each row's miss in its own spreads has a root mean square near one.
        let (mut slope, mut half, n) = (0., 0., 60);
        for seed in 0..n {
            let mut f = FirstOrder::new(200 + seed);
            f.sample.advance(crate::dt!(14.));
            let o = f.observables();
            let z = |name: &str| {
                o.iter()
                    .find(|r| r.name() == name)
                    .and_then(|r| Some((r.value() - r.predicted()?) / r.sd()?))
                    .unwrap_or(f64::INFINITY)
            };
            slope += z("slope of ln [A]").powi(2);
            half += z("half-life").powi(2);
        }
        let (slope, half) = ((slope / n as f64).sqrt(), (half / n as f64).sqrt());
        assert!((0.65..1.5).contains(&slope), "slope {slope}");
        assert!((0.65..1.5).contains(&half), "half-life {half}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_cuvette_fades_with_the_share_left_and_writes_the_count() {
        let mut f = FirstOrder::new(3);
        for _ in 0..50 {
            f.step(crate::dt!(0.1));
        }
        let d = &f.sample.nuclei;
        assert!((f.share_left() - d.left() as f64 / d.count() as f64).abs() < 1e-12);
        assert!(f.share_left() < 1.);
        let mut stage = Stage::default();
        f.draw(&mut stage);
        let a = format!("A {}, {} µM", d.left(), crate::short(f.conc()));
        assert!(stage.tags.iter().any(|t| t.text == a), "{a}");
    }
}
