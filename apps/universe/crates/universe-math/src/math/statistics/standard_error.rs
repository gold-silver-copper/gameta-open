//! Many samples of n draws, each with its mean: how widely the means spread is the standard
//! error, the spread of one draw over the root of n.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec, Stat};
use crate::math::number::{square_root, squared};
use crate::math::probability::ensemble::columns_of;
use crate::math::probability::{mean_of, sample_mean};
use crate::math::pure;
use crate::math::statistics::sample_sd_of;
use crate::units::count::{Draws, Samples};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const M: Letter<Pure> = Letter::new("m");
const MEAN_OF_THE_MEANS: Letter<Pure> = Letter::new("mean of the means");
const SUM_M_MINUS_M_2: Letter<Pure> = Letter::new("Σ(m − m̄)²");

const DRAWS_IN_A_SAMPLE: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a sample", 1., 64., 16.)
        .whole()
        .sym("n"),
);
const SAMPLES: Slider<Samples> = Slider::new(1, Range::new("samples", 50., 1000., 400.).whole());

pub const SE_PARAMS: &[Param] = &[DRAWS_IN_A_SAMPLE.param, SAMPLES.param];
/// The time between rounds of samples, s.
const SE_TICK: f64 = 0.5;
/// One draw's spread: even on 0..1, 1/√12.
const ONE_DRAW: f64 = 0.288_675_134_594_812_9;

const N: Letter<Draws> = Letter::new("n");
const SIGMA: Letter<Pure> = Letter::new("σ_X");
const SE: Letter<Pure> = Letter::new("σ_x");
const S: Letter<Pure> = Letter::new("s of the means");
const RATIO: Letter<Pure> = Letter::new("s over σ_x");

/// The standard error of a mean of `n` draws of spread `sd`: sd/√n.
fn error_of<'b, T: Unit>(b: &'b Build<T>, sd: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    let root = square_root(b, n);
    b.hush(root);
    sd / root
}

/// The standard error's own law, as a part of another lens's form: how widely the means of
/// samples of `n` draws of spread `sd` spread, sd/√n, marked there as this lens.
pub fn standard_error_of<'b, T: Unit>(
    b: &'b Build<T>,
    sd: N<'b, One>,
    n: N<'b, One>,
) -> N<'b, One> {
    b.entry("standard-error", || {
        let e = error_of(b, sd, n);
        b.mark(e, "the standard error", 0., Some("standard-error"));
        e
    })
}

static LAW: crate::law::Law = crate::law::Law::new("standard-error");

/// The standard error's own law, as a law called: sd/√n.
pub fn standard_error(sd: f64, n: f64) -> f64 {
    LAW.gives(sd / n.sqrt())
}

/// [`standard_error_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    standard_error_of(&b, b.number(2.), b.number(16.));
    b.finish()
}

/// One sample's formulas, run as an ensemble of samples drawn afresh each round: its mean m
/// of n draws even on 0..1; over the samples, their mean and their spread s, by the sample
/// standard deviation's own law; the standard error σ_x = σ_X/√n of the draws' spread σ_X;
/// and s over it.
pub fn se_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_SAMPLE, N);
    b.many(400, crate::step!(SE_TICK));
    let who = b.site();
    let m = b.named(sample_mean(&b, Some(who), n, "U"), M);
    let count = b.gather(Stat::Sum, b.number(1.), "samples");
    b.hush(count);
    let mbar = b.named(mean_of(&b, m, MEAN_OF_THE_MEANS.name), MEAN_OF_THE_MEANS);
    let m2 = squared(&b, m);
    b.hush(m2);
    let sum_m2 = b.gather(Stat::Sum, m2, "Σm²");
    b.hush(sum_m2);
    let mbar2 = squared(&b, mbar);
    b.join(mbar2, m2);
    b.hush(mbar2);
    let ss = b.named(sum_m2 - count * mbar2, SUM_M_MINUS_M_2);
    let s = b.named(sample_sd_of(&b, ss, count), S);
    b.hush(count);
    let sigma = b.constant_as(ONE_DRAW, SIGMA);
    let se = b.named(error_of(&b, sigma, n), SE);
    b.hush(sigma);
    b.named(s / se, RATIO);
    b.root(s);
    b.finish()
}

fn se_after(run: &mut Run) {
    run.resize(run.get_param(1).round().max(2.) as usize);
}

/// The means of N samples of n draws spread σ/√n, and their measured spread s spreads in
/// turn about σ/√n by (σ/√n)/√(2(N − 1)).
fn se_rows(run: &Run) -> Vec<Observable> {
    let n = run.get_param(0).max(1.);
    let count = run.members().max(2) as f64;
    let law = ONE_DRAW / n.sqrt();
    let spread = 1. / (2. * (count - 1.)).sqrt();
    vec![
        Row::new("spread of the sample means, s", run.q(S))
            .against(pure(law))
            .spread(pure(law * spread))
            .row(),
        Row::new("s over σ/√n", run.q(RATIO))
            .against(pure(1.))
            .spread(pure(spread))
            .row(),
        Row::new("the standard error, σ/√n", run.q(SE)).row(),
        Count::new("samples", count as u64, "samples").row(),
    ]
}

/// The means on a line from 0 to 1, stacked where they fell; ½ ± σ/√n beneath.
const LINE: (f32, f32, f32) = (0.15, 1.45, 0.82);

fn on_line(x: f64) -> f32 {
    LINE.0 + (LINE.1 - LINE.0) * x.clamp(0., 1.) as f32
}

fn means(run: &Run) -> Vec<f64> {
    let [ms] = columns_of(run, [M.name]);
    ms
}

fn se_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, y) = LINE;
    stage.line([x0, y], [x1, y], 0.002, ink::WALL, 1., 0.);
    let mut piles = [0u16; 100];
    for m in means(run) {
        let bin = ((m * 100.) as usize).min(99);
        if let Some(h) = piles.get_mut(bin) {
            *h += 1;
            let top = y - 0.005 * f32::from(*h);
            if top > 0.12 {
                stage.disc(
                    [on_line((bin as f64 + 0.5) / 100.), top],
                    0.004,
                    ink::VIOLET,
                    0.8,
                    0.2,
                );
            }
        }
    }
    let se = run.get(SE.name);
    stage.rect(
        [on_line(0.5 - se), y + 0.03],
        [on_line(0.5 + se), y + 0.06],
        0.,
        ink::GOLD,
        0.5,
        0.,
    );
    let s = run.get(S.name);
    let mbar = run.get(MEAN_OF_THE_MEANS.name);
    stage.line(
        [on_line(mbar - s), y + 0.1],
        [on_line(mbar + s), y + 0.1],
        0.004,
        ink::VIOLET,
        0.9,
        0.3,
    );
    stage.tag(
        [x0, 0.07],
        format!(
            "{} sample means; gold: ½ ± σ/√n, violet: ± s",
            run.members()
        ),
        ink::MUTED,
        Anchor::Start,
    );
}

fn se_plot(run: &Run) -> Plot {
    let n = run.get_param(0).max(1.);
    Plot {
        x: Axis::new("draws in a sample", 1., 64.),
        y: Axis::new("spread of the sample means, s", 0., 0.3),
        series: vec![
            Series::measured("s", Trace::Dots, vec![[n, run.get(S.name)]], ink::VIOLET),
            Series::law("σ/√n", 1., 64., 80, |k| ONE_DRAW / k.sqrt()),
        ],
    }
}

fn se_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let y = LINE.2;
    let se = run.get(SE.name);
    algebra::places(
        run,
        &[
            M.at([on_line(0.3), y - 0.3]),
            MEAN_OF_THE_MEANS.at([on_line(0.5), y + 0.16]),
            S.at([on_line(0.5 + se) + 0.05, y + 0.1]),
            SE.at([on_line(0.5 + se) + 0.05, y + 0.04]),
            SIGMA.at([on_line(0.85), y + 0.04]),
            RATIO.at([on_line(0.85), y + 0.12]),
            N.at([on_line(0.15), y + 0.1]),
            SUM_M_MINUS_M_2.at([on_line(0.15), y + 0.16]),
        ],
    )
}

pub static SE_SPEC: Spec = Spec {
    after: Some(se_after),
    ..Spec::new(se_form, se_rows, se_draw, se_plot, se_places)
};

pub const STANDARD_ERROR: Lens = Lens {
    formula: Some("standard-error"),
    params: SE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("New samples"),
    ..crate::math::spine::lens_of("standard-error", |seed| {
        Box::new(Algebra::seeded(&SE_SPEC, SE_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_means_spread_as_one_draw_over_the_root_of_n() {
        for (k, n) in [1., 4., 16., 64.].into_iter().enumerate() {
            let mut m = Algebra::seeded(&SE_SPEC, SE_PARAMS, 7 + k as u64);
            m.set(&[n, 400.]);
            m.run.step(crate::dt!(2. * SE_TICK + 1e-9));
            for o in se_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{n} {}: {}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        assert!((standard_error(2., 16.) - 0.5).abs() < 1e-12);
    }
}
