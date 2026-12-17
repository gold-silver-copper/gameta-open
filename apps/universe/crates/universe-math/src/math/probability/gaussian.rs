use super::*;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::{self, Algebra, Form, Run, Spec, ensemble};
use crate::algebra::{Build, Letter, N};
use crate::math::functions::{exp, exp_of, ln_of};
use crate::math::number::{square_root, square_root_of, squared};
use crate::math::probability::ensemble::again_at;
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::math::trigonometry::cosine;
use crate::units::count;
use crate::units::{One, Pure, Unit};
use crate::{Anchor, Axis, Model, Observable, Param, Plot, Series, Stage, Trace, ink, kit};
use std::f64::consts::TAU;

const X: Letter<Pure> = Letter::new("x");
const U: Letter<Pure> = Letter::new("U");
const J: Letter<Pure> = Letter::new("j");
const STEP: Letter<Pure> = Letter::new("step");
const N: Letter<Pure> = Letter::new("n");
const X2: Letter<Pure> = Letter::new("x²");
const WITHIN: Letter<Pure> = Letter::new("within");
const SIGMA: Letter<Pure> = Letter::new("σ");
const VARIANCE: Letter<Pure> = Letter::new("variance");
const SHARE_WITHIN_ONE_SPREAD: Letter<Pure> = Letter::new("share within one spread");

/// √(2π), the bell's area before it is divided by.
const ROOT_TAU: f64 = 2.506_628_274_631_000_5;

static LAW: crate::law::Law = crate::law::Law::new("gaussian");

/// The Gaussian's own law, as a law called: the normal density at `x` of mean `mean` and
/// spread `sd`, e^(−z²/2)/(sd·√(2π)) with z = (x − mean)/sd.
pub fn density(x: f64, mean: f64, sd: f64) -> f64 {
    let z = (x - mean) / sd;
    LAW.gives(exp(-z * z / 2.) / (sd * ROOT_TAU))
}

/// The normal density at `x` of mean 0 and spread `sigma`, for pictures (a row's value runs
/// [`density`]).
pub fn normal(x: f64, sigma: f64) -> f64 {
    (-(x * x) / (2. * sigma * sigma)).exp() / (sigma * ROOT_TAU)
}

/// Φ(x), the standard bell's share below x, by its error function (Abramowitz and Stegun
/// 7.1.26, within 1.5·10⁻⁷).
pub fn share_below(x: f64) -> f64 {
    let t = 1. / (1. + 0.327_591_1 * x.abs() / std::f64::consts::SQRT_2);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1. - poly * (-(x * x) / 2.).exp();
    if x >= 0. {
        0.5 * (1. + erf)
    } else {
        0.5 * (1. - erf)
    }
}

/// Φ⁻¹(p), the x below which the standard bell has the share `p` (by halving [−8, 8] eighty
/// times; p kept within 10⁻⁶ of 0 and 1, so the answer is never an end of that range).
pub fn z_of_share(p: f64) -> f64 {
    let p = p.clamp(1e-6, 1. - 1e-6);
    let (lo, hi) = (0..80).fold((-8., 8.), |(lo, hi), _| {
        let mid = 0.5 * (lo + hi);
        if share_below(mid) < p {
            (mid, hi)
        } else {
            (lo, mid)
        }
    });
    0.5 * (lo + hi)
}

/// The Gaussian's own law, as a part of another lens's form: the normal density at `x` of
/// mean `mean` and spread `sd`, marked there as this lens.
pub fn bell_of<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    mean: N<'b, One>,
    sd: N<'b, One>,
) -> N<'b, One> {
    b.entry("gaussian", || {
        let z2 = squared(b, (x - mean) / sd);
        let top = exp_of(b, -(z2 / b.number(2.)));
        let d = top / (sd * b.number(ROOT_TAU));
        b.mark(d, "the bell's height", 0., Some("gaussian"));
        d
    })
}

/// A draw of the bell, mean 0 and spread 1, from two even throws U, V of member `who`:
/// √(−2·ln(1 − U))·cos 2πV (Box and Muller).
fn drawn_from_bell<'b, T: Unit>(b: &'b Build<T>, who: Option<N<'b, One>>) -> N<'b, One> {
    let u = thrown(b, who, U.name);
    b.hush(u);
    let v = thrown(b, who, "V");
    b.hush(v);
    b.join(v, u);
    let one = b.number(1.);
    let log = ln_of(b, one - u);
    b.hush(log);
    let reach = b.name::<Pure>(square_root(b, b.number(-2.) * log), "R");
    let turn = cosine(b, b.number(TAU) * v);
    b.hush(turn);
    reach * turn
}

/// The Gaussian's own law, as a part of another lens's form: a draw of the bell of mean 0
/// and spread 1, from two throws of member `who` (the member evaluated when `None`),
/// marked there as this lens.
pub fn bell_drawn<'b, T: Unit>(b: &'b Build<T>, who: Option<N<'b, One>>) -> N<'b, One> {
    b.entry("gaussian", || {
        let z = drawn_from_bell(b, who);
        b.mark(z, "a draw of the bell", 0., Some("gaussian"));
        z
    })
}

/// [`bell_of`] and [`bell_drawn`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    bell_of(&b, x, b.number(0.), b.number(1.));
    bell_drawn(&b, None);
    b.finish()
}

/// A histogram of values against the normal law of a given spread.
#[derive(Clone)]
pub struct Gaussian {
    pub values: crate::Tape<f64>,
    /// The law's spread now.
    pub sigma: f64,
    /// The name and unit of what is counted.
    pub what: (&'static str, crate::units::Given),
}

const WALKERS: Slider<count::Walkers> =
    Slider::new(0, Range::new("walkers", 200., 4000., 2400.).whole());
const STEPS_A_SECOND: Slider<Pure> = Slider::new(1, Range::new("steps a second", 5., 60., 20.));

pub const GAUSS_PARAMS: &[Param] = &[WALKERS.param, STEPS_A_SECOND.param];
pub const GAUSS_STEPS: u64 = 300;

impl Gaussian {
    /// Values given to it by the model that holds it: the last 4000 pushed one by one, or
    /// every one it is shown.
    pub fn fed(what: (&'static str, crate::units::Given)) -> Self {
        Self {
            values: crate::Tape::new(4000),
            sigma: 1.,
            what,
        }
    }
    /// The values to show now, and the law's spread for them.
    pub fn show(&mut self, values: Vec<f64>, sigma: f64) {
        self.values = crate::Tape::new(values.len());
        values.into_iter().for_each(|v| self.values.push(v));
        self.sigma = sigma;
    }
    /// The variance of the values.
    pub fn variance(&self) -> f64 {
        let n = self.values.len().max(1) as f64;
        let mean = self.values.iter().sum::<f64>() / n;
        self.values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n
    }
    /// The share within one law's spread of zero.
    /// The share within one spread of the start; walkers on a lattice that land exactly on
    /// its edge count half (they stand for the spread of the smooth curve across that site).
    pub fn within(&self) -> f64 {
        let n = self.values.len().max(1) as f64;
        let edge = 1e-9 * self.sigma.abs().max(1e-12);
        let inside: f64 = self
            .values
            .iter()
            .map(|v| {
                let d = v.abs() - self.sigma;
                if d.abs() <= edge {
                    0.5
                } else if d < 0. {
                    1.
                } else {
                    0.
                }
            })
            .sum();
        inside / n
    }
    pub fn histogram(&self) -> Plot {
        let s = self.sigma.max(1e-12);
        let (lo, hi) = (-4. * s, 4. * s);
        let bars = ensemble::density_bars(&self.values.to_vec(), lo, hi, 32);
        Plot {
            x: Axis::new(self.what.0, lo, hi).unit(self.what.1.measure()),
            y: Axis::new("share a unit", 0., normal(0., s) * 1.6),
            series: vec![
                Series::measured("counted", Trace::Bars, bars, ink::VIOLET),
                Series::law("normal", lo, hi, 90, |x| normal(x, s)),
            ],
        }
    }
}

/// Held by another lens, which feeds it its values ([`Gaussian::show`]).
impl Model for Gaussian {
    fn set(&mut self, _: &[f64]) {}
    fn step(&mut self, _: crate::Dt) {}
    /// The values' spread (the root of their variance, in the unit its holder counts them in,
    /// which a variance is not) against the law's σ.
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::given_against("spread", self.variance().sqrt(), self.sigma, self.what.1),
            Row::new("share within one spread", pure(self.within()))
                .against(pure(0.682_689_492))
                .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let s = self.sigma.max(1e-12);
        let k = 0.7 / (4. * s);
        // Each value a dot dropped in its column; the column grows upward.
        let mut heights = vec![0usize; 160];
        for v in self.values.iter() {
            let x = 0.8 + v * k;
            let col = ((x - 0.1) / 1.4 * 160.).floor();
            if col < 0. {
                continue;
            }
            if let Some(h) = heights.get_mut(col as usize) {
                let y = 0.9 - *h as f64 * 0.0085;
                *h += 1;
                if y > 0.08 {
                    stage.disc([x as f32, y as f32], 0.0035, ink::VIOLET, 0.9, 0.4);
                }
            }
        }
        stage.line([0.1, 0.905], [1.5, 0.905], 0.002, ink::DIM, 0.9, 0.);
        for side in [-1., 1.] {
            let x = (0.8 + side * s * k) as f32;
            stage.line([x, 0.1], [x, 0.9], 0.0015, ink::INK, 0.35, 0.);
        }
    }
    fn plot(&self) -> Plot {
        self.histogram()
    }
}

pub const GAUSSIAN: crate::Lens = crate::Lens {
    formula: Some("normal-distribution"),
    params: GAUSS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("All back"),
    ..crate::math::spine::lens_of("gaussian", |seed| {
        Box::new(Algebra::seeded(&BELL_SPEC, GAUSS_PARAMS, seed))
    })
};

/// The form's own time between steps, s (the slider sets how fast it runs).
const BELL_TICK: f64 = 0.05;

/// One walker's formulas, run as an ensemble: a step of +1 or −1 by a fair coin from its
/// own dice, x ← x + (±1); over all walkers the spread of x (its square the variance) and
/// the share within one spread of the start, x² ≤ n. Beside each walker a draw z of the bell
/// itself, and the share of those within one spread, |z| < 1.
pub fn bell_form() -> Form {
    let b = Build::<Pure>::new();
    b.many(2400, crate::step!(BELL_TICK));
    let who = b.site();
    b.factor(who, "independent walkers");
    let u = thrown(&b, Some(who), U.name);
    let half = b.number(0.5);
    let one = b.number(1.);
    let step = b.named(step_of(&b, u, half, one), STEP);
    let x = b.hold::<Pure>(None, X.name);
    b.next(x, x + step);
    let n = b.hold::<Pure>(None, N.name);
    b.next(n, n + one);
    let x2 = b.named(squared(&b, x), X2);
    let spread = spread_of(&b, x, SIGMA.name);
    let var = b.named(squared(&b, spread), VARIANCE);
    b.join(var, x2);
    let inside = b.named(b.less(x2, n + half), WITHIN);
    let share = mean_of(&b, inside, SHARE_WITHIN_ONE_SPREAD.name);
    b.join(share, spread);
    let z = b.name::<Pure>(drawn_from_bell(&b, Some(who)), "z");
    let z2 = squared(&b, z);
    b.join(z2, x2);
    b.hush(z2);
    let near = b.name::<Pure>(b.less(z2, one), "|z| < 1");
    let within = mean_of(&b, near, "bell draws within one spread");
    b.join(within, share);
    b.root(share);
    b.finish()
}

/// The bell's own chance within one spread of its middle, ∫ from −σ to σ of its density:
/// erf(1/√2).
const WITHIN_ONE: f64 = 0.682_689_492_137_085_9;

/// The chance a walk of n fair steps ends within √n of its start: the binomial's.
fn bell_within(n: u64) -> f64 {
    (0..=n)
        .filter(|&k| {
            let x = 2. * k as f64 - n as f64;
            x * x <= n as f64 + 0.5
        })
        .map(|k| binomial(n, k, 0.5))
        .sum()
}

fn bell_pace(run: &Run) -> f64 {
    run.get_param(1) * BELL_TICK
}

fn bell_after(run: &mut Run) {
    run.resize(run.get_param(0).round() as usize);
    again_at(run, N.name, GAUSS_STEPS as f64);
    run.spots = bell_places_of(run);
}

/// Where the walkers stand: x across, each walker on a row of its own above the bars.
fn bell_reach() -> f64 {
    square_root_of(GAUSS_STEPS as f64) * 3.2
}

fn bell_x(x: f64) -> f32 {
    0.62 + (x / bell_reach()) as f32 * 0.56
}

fn bell_places_of(run: &Run) -> Vec<[f32; 2]> {
    let [xs] = columns_of(run, [X.name]);
    let rows = 60;
    xs.iter()
        .enumerate()
        .map(|(m, x)| [bell_x(*x), 0.12 + 0.3 * (m % rows) as f32 / rows as f32])
        .collect()
}

fn bell_rows(run: &Run) -> Vec<Observable> {
    let n = run.get(N.name);
    let m = run.members() as f64;
    let q = bell_within(n as u64);
    // The bell of the walkers' spread, its area within one spread added up by the density.
    let sd = run.get(SIGMA.name).max(1.);
    let area = chance_in(|x| density(x, 0., sd), -sd, sd);
    let p = WITHIN_ONE;
    vec![
        Row::new("the bell's area within one spread", pure(area))
            .against(pure(p))
            .row(),
        Row::new(
            "bell draws within one spread",
            run.q(Letter::<Pure>::new("bell draws within one spread")),
        )
        .against(pure(p))
        .spread(pure((p * (1. - p) / m).sqrt()))
        .row(),
        Row::new("variance", run.q(VARIANCE))
            .against(pure(n))
            .spread(pure(((2. * n * n - 2. * n).max(0.) / m).sqrt()))
            .row(),
        Row::new("share within one spread", run.q(SHARE_WITHIN_ONE_SPREAD))
            .against(pure(q))
            .spread(pure((q * (1. - q) / m).sqrt()))
            .row(),
        Count::new("steps", n.round().max(0.) as u64, "steps").row(),
    ]
}

/// The bars of where the walkers are (two places to a bar: after n steps x has n's
/// evenness) under the walkers themselves, the normal law of spread √n drawn over them.
fn bell_draw(run: &Run, stage: &mut Stage) {
    let n = run.get(N.name);
    let reach = bell_reach();
    let (a, b) = ([bell_x(-reach), 0.5], [bell_x(reach), 0.93]);
    let [xs] = columns_of(run, [X.name]);
    let bins = (2. * reach / 2.).round() as usize;
    let lo = -reach - if n as u64 % 2 == 1 { 0. } else { 1. };
    let counts = ensemble::count(&xs, lo, lo + 2. * bins as f64, bins);
    let m = xs.len() as f64;
    let law: Vec<f64> = (0..bins)
        .map(|k| {
            let mid = lo + 2. * k as f64 + 1.;
            if n < 1. {
                0.
            } else {
                2. * m * normal(mid, n.sqrt())
            }
        })
        .collect();
    let top = counts.iter().chain(&law).copied().fold(1e-9, f64::max);
    ensemble::bars(stage, a, b, &counts, &[], ink::VIOLET);
    if n >= 1. {
        ensemble::law_curve(stage, a, b, (lo, lo + 2. * bins as f64), top, |x| {
            2. * m * normal(x, n.sqrt())
        });
    }
    for side in [-1., 1.] {
        let x = bell_x(side * n.sqrt());
        stage.line([x, 0.1], [x, 0.93], 0.0012, ink::INK, 0.35, 0.);
    }
    let watched = run.watched();
    for (i, p) in run.spots.iter().enumerate() {
        if i == watched {
            continue;
        }
        stage.disc(*p, 0.0035, ink::VIOLET, 0.75, 0.3);
    }
    if let Some(p) = run.spots.get(watched) {
        kit::ball(stage, *p, 0.009, ink::GOLD, 0.6);
    }
    stage.tag(
        [0.06, 0.06],
        format!("{} walkers, {n} steps", run.members()),
        ink::MUTED,
        Anchor::Start,
    );
}

fn bell_plot(run: &Run) -> Plot {
    let n = run.get(N.name).max(1.);
    let [xs] = columns_of(run, [X.name]);
    let reach = bell_reach();
    let bins = reach.round() as usize;
    let lo = -reach - if n as u64 % 2 == 1 { 0. } else { 1. };
    let bars = ensemble::density_bars(&xs, lo, lo + 2. * bins as f64, bins);
    Plot {
        x: Axis::new("place", -reach, reach),
        y: Axis::new("share a unit", 0., 1.6 * normal(0., n.sqrt())),
        series: vec![
            Series::measured("walkers", Trace::Bars, bars, ink::VIOLET),
            Series::law("normal law", -reach, reach, 120, |x| normal(x, n.sqrt())),
        ],
    }
}

fn bell_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.62, 0.3]);
    let bars = [0.62, 0.8];
    algebra::places(
        run,
        &[
            X.at(me),
            U.at(me),
            J.at(me),
            STEP.at(me),
            N.at(me),
            X2.at(me),
            WITHIN.at(me),
            SIGMA.at(bars),
            VARIANCE.at(bars),
            SHARE_WITHIN_ONE_SPREAD.at(bars),
        ],
    )
}

pub static BELL_SPEC: Spec = Spec {
    pace: bell_pace,
    after: Some(bell_after),
    ..Spec::new(bell_form, bell_rows, bell_draw, bell_plot, bell_places)
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Values its holder counts in a unit (here steps) have a spread in that unit and a
    /// variance in its square: values −2 and 2 have variance 4 steps² and spread 2 steps,
    /// so the row in steps reads 2 against σ = 2, not the variance 4.
    #[test]
    fn a_holder_s_values_show_their_spread_in_their_own_unit() {
        let unit = crate::units::Given::of::<crate::units::count::Steps>();
        let mut g = Gaussian::fed(("place", unit));
        g.show(vec![-2., 2.], 2.);
        let rows = g.observables();
        let row = rows
            .iter()
            .find(|o| o.measure() == unit.measure() && o.typed());
        assert_eq!(
            row.map(|o| (o.value(), o.predicted())),
            Some((2., Some(2.)))
        );
    }
    /// The quantile undoes the share below, and both agree with the tables at 97.5 %.
    #[test]
    fn the_quantile_undoes_the_share_below() {
        assert!((share_below(1.959_964) - 0.975).abs() < 1e-6);
        assert!((z_of_share(0.975) - 1.959_964).abs() < 1e-5);
        for p in [1e-6, 0.01, 0.3, 0.5, 0.9, 1. - 1e-6] {
            assert!((share_below(z_of_share(p)) - p).abs() < 1e-9, "{p}");
        }
        assert!(z_of_share(0.).abs() < 8. && z_of_share(1.).abs() < 8.);
    }
    #[test]
    fn summed_coin_steps_make_the_normal_law_within_their_chance_spread() {
        let mut m = Algebra::seeded(&BELL_SPEC, GAUSS_PARAMS, 3);
        m.run.resize(4000);
        m.run.step(crate::dt!(100. * BELL_TICK + 1e-9));
        assert_eq!(m.run.get("n"), 100.);
        for o in bell_rows(&m.run) {
            if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                assert!(
                    (o.value() - p).abs() < 3. * sd,
                    "{}: {} vs {p} ± {sd}",
                    o.name(),
                    o.value()
                );
            }
        }
        // The bars of where 4000 walkers are hold the law of 100 coin steps, each bar
        // judged by its own chance spread; and that law is the normal density of spread √n
        // (the central limit) to within a hundredth of its peak.
        let xs = m.run.columns(&[m.run.form.named("x").unwrap()]).remove(0);
        let counts = ensemble::count(&xs, -41., 41., 41);
        for (k, c) in counts.iter().enumerate() {
            let mid = -40. + 2. * k as f64;
            let q = binomial(100, ((mid + 100.) / 2.) as u64, 0.5);
            let sd = (4000. * q * (1. - q)).sqrt().max(0.5);
            assert!(
                (c - 4000. * q).abs() < 4. * sd,
                "{mid}: {c} vs {}",
                4000. * q
            );
            assert!((q - 2. * normal(mid, 10.)).abs() < 0.01 * 2. * normal(0., 10.));
        }
        // One shared dice: every walker in one place, no spread at all.
        m.switch(0, false);
        m.run.resize(4000);
        m.run.step(crate::dt!(100. * BELL_TICK + 1e-9));
        assert_eq!(m.run.get("variance"), 0.);
    }
}
