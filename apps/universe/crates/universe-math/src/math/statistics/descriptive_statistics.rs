//! A set of data drawn afresh each round from a bell of known centre and spread, described
//! by its own centre and spread: its mean x̄, its standard deviation s with n − 1 beneath
//! (so s² is the bell's σ² on average), and its mean distance from x̄.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Stat, ensemble};
use crate::math::number::{size_of, square_root, squared};
use crate::math::probability::ensemble::columns_of;
use crate::math::probability::{bell_drawn, density, mean_of};
use crate::math::pure;
use crate::units::count::Draws;
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const SUM_X_MINUS_X_2: Letter<Pure> = Letter::new("Σ(x − x̄)²");

const DATA_POINTS: Slider<Draws> =
    Slider::new(0, Range::new("data points", 3., 60., 30.).whole().sym("n"));

pub const DESC_PARAMS: &[Param] = &[DATA_POINTS.param];
/// The time between rounds of data, s.
const DESC_TICK: f64 = 0.5;
/// The centre and spread of the bell the data are drawn from.
const MU: f64 = 10.;
const SIGMA: f64 = 2.;

const N: Letter<Draws> = Letter::new("n");
const X: Letter<Pure> = Letter::new("x");
const XBAR: Letter<Pure> = Letter::new("x̄");
const S2: Letter<Pure> = Letter::new("s²");
const S: Letter<Pure> = Letter::new("s");
const OFF: Letter<Pure> = Letter::new("mean |x − μ|");

/// s from the sum of the squared distances from the mean, `ss`, of `n` values:
/// √(ss/(n − 1)), and s² before the root.
fn spread_from<'b, T: Unit>(
    b: &'b Build<T>,
    ss: N<'b, One>,
    n: N<'b, One>,
) -> (N<'b, One>, N<'b, One>) {
    let var = ss / (n - b.number(1.));
    (square_root(b, var), var)
}

/// The sample standard deviation's own law, as a part of another lens's form: s of `n`
/// values whose squared distances from their mean add up to `ss`, √(ss/(n − 1)), marked
/// there as this lens.
pub fn sample_sd_of<'b, T: Unit>(b: &'b Build<T>, ss: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    b.entry("descriptive-statistics", || {
        let (s, _) = spread_from(b, ss, n);
        b.mark(s, "the sample's spread", 0., Some("descriptive-statistics"));
        s
    })
}

static LAW: crate::law::Law = crate::law::Law::new("descriptive-statistics");

/// The sample standard deviation's own law, as a law called: s of the values `xs`,
/// √(Σ(x − x̄)²/(n − 1)) (0 for fewer than two).
pub fn sample_sd(xs: &[f64]) -> f64 {
    let n = xs.len() as f64;
    if n < 2. {
        return LAW.gives(0.);
    }
    let mean = xs.iter().sum::<f64>() / n;
    let ss: f64 = xs.iter().map(|x| (x - mean) * (x - mean)).sum();
    LAW.gives((ss / (n - 1.)).sqrt())
}

/// [`sample_sd_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    sample_sd_of(&b, b.number(8.), b.number(5.));
    b.finish()
}

/// One data point's formulas, run as an ensemble of n points drawn afresh each round:
/// x = μ + σ·z, z a draw of the bell; over the data, their mean x̄, the sum of the squared
/// distances from it, Σ(x − x̄)² = Σx² − n·x̄², s² = Σ(x − x̄)²/(n − 1) and s, and how far x̄
/// lies from μ.
pub fn desc_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DATA_POINTS, N);
    b.many(30, crate::step!(DESC_TICK));
    let who = b.site();
    let z = bell_drawn(&b, Some(who));
    b.hush(z);
    let x = b.named(b.number(MU) + b.number(SIGMA) * z, X);
    let xbar = b.named(mean_of(&b, x, XBAR.name), XBAR);
    let x2 = squared(&b, x);
    b.hush(x2);
    let sum_x2 = b.gather(Stat::Sum, x2, "Σx²");
    b.hush(sum_x2);
    let xbar2 = squared(&b, xbar);
    b.join(xbar2, x2);
    b.hush(xbar2);
    let ss = b.named(sum_x2 - n * xbar2, SUM_X_MINUS_X_2);
    let (s, var) = spread_from(&b, ss, n);
    b.named(var, S2);
    b.named(s, S);
    let far = size_of(&b, x - b.number(MU));
    b.hush(far);
    let off = mean_of(&b, far, OFF.name);
    b.join(off, xbar);
    b.named(off, OFF);
    b.root(xbar);
    b.finish()
}

fn desc_after(run: &mut Run) {
    run.resize(run.get_param(0).round().max(3.) as usize);
}

/// c₄(n): the mean of s over σ for n points of a bell, √(2/(n − 1))·Γ(n/2)/Γ((n − 1)/2).
fn c4(n: f64) -> f64 {
    let n = n.round().max(2.) as u32;
    // Γ(k/2) from Γ(1/2) = √π and Γ(1) = 1, by Γ(x + 1) = x·Γ(x).
    let half_gamma = |k: u32| {
        let (mut x, mut g) = if k.is_multiple_of(2) {
            (1., 1.)
        } else {
            (0.5, std::f64::consts::PI.sqrt())
        };
        while x + 1e-9 < f64::from(k) / 2. {
            g *= x;
            x += 1.;
        }
        g
    };
    (2. / f64::from(n - 1)).sqrt() * half_gamma(n) / half_gamma(n - 1)
}

/// The laws for n points of a bell of spread σ: x̄ spreads σ/√n about μ; s² is σ² on
/// average, spread σ²·√(2/(n − 1)); s is c₄·σ on average, spread σ·√(1 − c₄²); a point lies
/// on average σ·√(2/π) from μ.
fn desc_rows(run: &Run) -> Vec<Observable> {
    let n = run.members().max(2) as f64;
    let pi = std::f64::consts::PI;
    let c = c4(n);
    vec![
        Row::new("x̄, the data's mean", run.q(XBAR))
            .against(pure(MU))
            .spread(pure(SIGMA / n.sqrt()))
            .row(),
        Row::new("s², the data's variance", run.q(S2))
            .against(pure(SIGMA * SIGMA))
            .spread(pure(SIGMA * SIGMA * (2. / (n - 1.)).sqrt()))
            .row(),
        Row::new("s, the data's spread", run.q(S))
            .against(pure(c * SIGMA))
            .spread(pure(SIGMA * (1. - c * c).sqrt()))
            .row(),
        Row::new("mean distance from μ", run.q(OFF))
            .against(pure(SIGMA * (2. / pi).sqrt()))
            .spread(pure(SIGMA * ((1. - 2. / pi) / n).sqrt()))
            .row(),
        Count::new("data points", n as u64, "draws").row(),
    ]
}

/// The line the data stand on: μ − 4σ to μ + 4σ across.
const LINE: (f32, f32, f32) = (0.15, 1.45, 0.6);

fn on_line(x: f64) -> f32 {
    let f = ((x - (MU - 4. * SIGMA)) / (8. * SIGMA)).clamp(0., 1.);
    LINE.0 + (LINE.1 - LINE.0) * f as f32
}

fn desc_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, y) = LINE;
    stage.line([x0, y], [x1, y], 0.002, ink::WALL, 1., 0.);
    let [xs] = columns_of(run, [X.name]);
    for (i, v) in xs.iter().enumerate() {
        let lift = 0.012 * (i % 6) as f32;
        stage.disc([on_line(*v), y - 0.02 - lift], 0.008, ink::VIOLET, 0.9, 0.4);
    }
    let (xbar, s) = (run.get(XBAR.name), run.get(S.name));
    let m = on_line(xbar);
    stage.line([m, y - 0.18], [m, y + 0.04], 0.003, ink::GOLD, 1., 0.6);
    stage.rect(
        [on_line(xbar - s), y + 0.06],
        [on_line(xbar + s), y + 0.09],
        0.,
        ink::GOLD,
        0.35,
        0.,
    );
    let mu = on_line(MU);
    stage.line([mu, y - 0.22], [mu, y + 0.12], 0.0015, ink::INK, 0.6, 0.);
    stage.tag([mu, y + 0.16], "μ", ink::MUTED, Anchor::Middle);
    stage.tag(
        [x0, 0.08],
        format!("{} data points: x̄ in gold, x̄ ± s under them", xs.len()),
        ink::MUTED,
        Anchor::Start,
    );
}

fn desc_plot(run: &Run) -> Plot {
    let [xs] = columns_of(run, [X.name]);
    let (lo, hi) = (MU - 4. * SIGMA, MU + 4. * SIGMA);
    let bars = ensemble::density_bars(&xs, lo, hi, 16);
    let bell = |x: f64| density(x, MU, SIGMA);
    Plot {
        x: Axis::new("x", lo, hi),
        y: Axis::new("share a unit", 0., 0.5),
        series: vec![
            Series::measured("the data", Trace::Bars, bars, ink::VIOLET),
            Series::law("the bell drawn from", lo, hi, 80, bell),
        ],
    }
}

fn desc_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = LINE.2;
    let (xbar, s) = (run.get(XBAR.name), run.get(S.name));
    algebra::places(
        run,
        &[
            X.at([on_line(MU + 2.5 * SIGMA), y - 0.1]),
            XBAR.at([on_line(xbar), y - 0.22]),
            S2.at([on_line(xbar + s), y + 0.2]),
            S.at([on_line(xbar + s), y + 0.1]),
            OFF.at([on_line(MU), y + 0.22]),
            N.at([LINE.1, y - 0.3]),
            SUM_X_MINUS_X_2.at([on_line(xbar - s), y + 0.3]),
        ],
    )
}

pub static DESC_SPEC: Spec = Spec {
    after: Some(desc_after),
    ..Spec::new(desc_form, desc_rows, desc_draw, desc_plot, desc_places)
};

pub const DESCRIPTIVE_STATISTICS: Lens = Lens {
    formula: Some("sample-standard-deviation"),
    params: DESC_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("New data"),
    ..crate::math::spine::lens_of("descriptive-statistics", |seed| {
        Box::new(Algebra::seeded(&DESC_SPEC, DESC_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The bell the data are drawn from, on the plot, is the Gaussian's own law: asked wrong,
    /// it moves.
    #[test]
    fn the_bell_plotted_is_the_gaussians_law() {
        let m = Algebra::seeded(&DESC_SPEC, DESC_PARAMS, 5);
        let bell = |p: Plot| {
            p.series
                .into_iter()
                .find(|s| s.name == "the bell drawn from")
                .map(|s| s.points)
        };
        let (right, wrong) = (
            bell(desc_plot(&m.run)),
            bell(crate::law::wrong("gaussian", || desc_plot(&m.run))),
        );
        assert!(right.is_some() && right != wrong, "{right:?}");
    }

    #[test]
    fn the_data_s_variance_with_n_less_one_is_the_bell_s_on_average() {
        for (k, n) in [3., 12., 60.].into_iter().enumerate() {
            let mut m = Algebra::seeded(&DESC_SPEC, DESC_PARAMS, 5 + k as u64);
            m.set(&[n]);
            let (mut var, mut mean, rounds) = (0., 0., 400);
            for _ in 0..rounds {
                m.run.step(crate::dt!(DESC_TICK + 1e-9));
                var += m.run.get(S2.name) / f64::from(rounds);
                mean += m.run.get(XBAR.name) / f64::from(rounds);
            }
            assert_eq!(m.run.members(), n as usize);
            let sd = SIGMA * SIGMA * (2. / (n - 1.) / f64::from(rounds)).sqrt();
            assert!((var - SIGMA * SIGMA).abs() < 4. * sd, "{n}: {var}");
            assert!((mean - MU).abs() < 4. * SIGMA / (n * f64::from(rounds)).sqrt());
        }
        assert!((sample_sd(&[2., 4., 4., 4., 5., 5., 7., 9.]) - (32f64 / 7.).sqrt()).abs() < 1e-12);
        // c₄: 0.7979 for two points, 0.9727 for ten.
        assert!((c4(2.) - 0.797_884_6).abs() < 1e-6 && (c4(10.) - 0.972_659_6).abs() < 1e-6);
    }
}
