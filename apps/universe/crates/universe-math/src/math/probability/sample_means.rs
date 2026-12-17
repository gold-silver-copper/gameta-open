use super::{bell_of, mean_of, mean_so_far, normal, spread_of, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, ensemble};
use crate::math::algebra::summed;
use crate::math::number::square_root;
use crate::math::probability::ensemble::columns_of;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Draws;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, curve, ink, kit};

const J: Letter<Pure> = Letter::new("j");
const M: Letter<Pure> = Letter::new("m");
const SPREAD_OF_THE_MEANS: Letter<Pure> = Letter::new("spread of the means");
const MEAN_OF_THE_MEANS: Letter<Pure> = Letter::new("mean of the means");

const DRAWS_IN_A_SAMPLE: Slider<Draws> =
    Slider::new(0, Range::new("draws in a sample", 1., 64., 16.).whole());

pub const MEANS_PARAMS: &[Param] = &[DRAWS_IN_A_SAMPLE.param];
/// The spread of one draw: uniform between 0 and 1.
pub const ONE_DRAW: f64 = 0.288_675_134_594_812_9;

pub const SAMPLE_MEANS: Lens = Lens {
    params: MEANS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("sample-means", |seed| {
        Box::new(Algebra::seeded(&MEANS_SPEC, MEANS_PARAMS, seed))
    })
};

/// The samples drawn at once, afresh every tick.
pub const SAMPLES: usize = 1000;
const MEANS_TICK: f64 = 0.5;

/// A sample of member `who`: `n` fresh draws (each named `draw`) added up, and their sum over
/// n, the sample's mean.
fn averaged<'b, T: Unit>(
    b: &'b Build<T>,
    who: Option<N<'b, One>>,
    n: N<'b, One>,
    draw: &'static str,
) -> N<'b, One> {
    terms_averaged(b, thrown(b, who, draw), n)
}

/// The mean of the `n` values `x` gives as a series reads it (k = 1..n): Σx/n.
fn terms_averaged<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    summed(b, n, x) / n
}

/// The sample mean's own law for any values, as a part of another lens's form: the mean of
/// the `n` values `x` gives as a series reads it (its draws made of the series' index k),
/// Σx/n, marked there as this lens.
pub fn sample_mean_of<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>, n: N<'b, One>) -> N<'b, One> {
    b.entry("sample-means", || {
        let m = terms_averaged(b, x, n);
        b.mark(m, "the sample's mean", 0., Some("sample-means"));
        m
    })
}

/// The sample mean's own law, as a part of another lens's form (an ensemble of samples): the
/// mean of `n` fresh draws (each named `draw`) of member `who`, marked there as this lens.
pub fn sample_mean<'b, T: Unit>(
    b: &'b Build<T>,
    who: Option<N<'b, One>>,
    n: N<'b, One>,
    draw: &'static str,
) -> N<'b, One> {
    b.entry("sample-means", || {
        let m = averaged(b, who, n, draw);
        b.mark(m, "the sample's mean", 0., Some("sample-means"));
        m
    })
}

/// [`sample_mean`] and [`sample_mean_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    b.many(4, crate::step!(1.));
    let who = b.site();
    sample_mean(&b, Some(who), b.number(3.), "U(k)");
    let u = b.draw(Some(who), "V(k)");
    sample_mean_of(&b, u, b.number(3.));
    b.finish()
}

const N_DRAWS: Letter<Draws> = Letter::new("n");

/// One sample's formulas, run as an ensemble of samples: n draws U(j) uniform in 0..1 from
/// its own dice, their mean m = (Σ k=1..n U(j))/n, drawn afresh every tick; over all samples
/// the spread of m and the mean of each sample's means so far; and the bell of spread σ/√n
/// about ½ at each mean, its height averaged.
pub fn means_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_SAMPLE, N_DRAWS);
    b.many(SAMPLES, crate::step!(MEANS_TICK));
    let who = b.site();
    b.factor(who, "independent samples");
    let m = b.named(averaged(&b, Some(who), n, ""), M);
    let spread = spread_of(&b, m, SPREAD_OF_THE_MEANS.name);
    let so_far = b.name::<Pure>(mean_so_far(&b, m, "Σm"), "m so far");
    mean_of(&b, so_far, MEAN_OF_THE_MEANS.name);
    let sd = b.name::<Pure>(b.number(ONE_DRAW) / square_root(&b, n), "σ/√n");
    let height = b.name::<Pure>(bell_of(&b, m, b.number(0.5), sd), "the bell at m");
    mean_of(&b, height, "the bell's height at the means");
    let spread_h = spread_of(&b, height, "spread of the heights");
    b.hush(spread_h);
    // The spread's own law, one part however often it is used: taken away with the means'.
    b.join(spread_h, spread);
    b.root(spread);
    b.finish()
}

/// The bell of spread `s` about ½ at the mean of `n` draws even on 0..1, on average:
/// (1/π)∫₀^∞ e^(−s²t²/2)·(sin(t/2n)/(t/2n))ⁿ dt, the bell's own transform against the
/// mean's (each draw's, sin(t/2)/(t/2), n times over n).
fn bell_at_means(n: f64, s: f64) -> f64 {
    let n = n.round().max(1.);
    let top = 12. / s;
    let steps = 2000;
    let h = top / f64::from(steps);
    let f = |t: f64| {
        let x = t / (2. * n);
        let sinc = if x.abs() < 1e-12 { 1. } else { x.sin() / x };
        (-s * s * t * t / 2.).exp() * sinc.powf(n)
    };
    (0..steps)
        .map(|i| f((f64::from(i) + 0.5) * h) * h)
        .sum::<f64>()
        / std::f64::consts::PI
}

/// The spread of the bell's heights at the means of `n` draws, the bell of spread `s`: its
/// square is the bell of spread s/√2 over 2√π·s, so E[φ²] comes the same way as E[φ].
fn bell_spread_at_means(n: f64, s: f64) -> f64 {
    let squared =
        bell_at_means(n, s / std::f64::consts::SQRT_2) / (2. * std::f64::consts::PI.sqrt() * s);
    (squared - bell_at_means(n, s).powi(2)).max(0.).sqrt()
}

/// Where a mean m sits across the stage.
fn means_x(m: f64) -> f32 {
    0.12 + m as f32 * 1.0
}

fn means_after(run: &mut Run) {
    let [ms] = columns_of(run, [M.name]);
    // Each sample a dot stacked on its mean's bar, as a dot plot.
    let bins = 50;
    let mut filled = vec![0usize; bins];
    run.spots = ms
        .iter()
        .map(|m| {
            let k = ((m * bins as f64).floor().max(0.) as usize).min(bins - 1);
            let h = filled.get(k).copied().unwrap_or(0);
            if let Some(f) = filled.get_mut(k) {
                *f += 1;
            }
            [
                means_x((k as f64 + 0.5) / bins as f64),
                0.9 - h as f32 * 0.0042,
            ]
        })
        .collect();
}

fn means_rows(run: &Run) -> Vec<Observable> {
    let n = run.get_param(0).max(1.);
    let m = run.members() as f64;
    let sd = ONE_DRAW / n.sqrt();
    let heights = bell_spread_at_means(n, sd);
    vec![
        Row::new("spread of the means", run.q(SPREAD_OF_THE_MEANS))
            .against(pure(sd))
            .spread(pure(sd / (2. * (m - 1.)).sqrt()))
            .row(),
        Row::new("mean of the means", run.q(MEAN_OF_THE_MEANS))
            .against(pure(0.5))
            .spread(pure(sd / (m * run.get("ticks").max(1.)).sqrt()))
            .row(),
        Row::new(
            "the bell's height at the means",
            run.q(Letter::<Pure>::new("the bell's height at the means")),
        )
        .against(pure(bell_at_means(n, sd)))
        .spread(pure(heights / m.sqrt()))
        .row(),
        Row::new(
            "spread of the bell's heights",
            run.q(Letter::<Pure>::new("spread of the heights")),
        )
        .against(pure(heights))
        .spread(pure(heights / (2. * (m - 1.)).sqrt()))
        .row(),
        Count::new("samples", m.round().max(0.) as u64, "samples").row(),
    ]
}

/// The samples as dots piled on their means, the normal law of spread σ/√n over them, and
/// the watched sample's own n draws on the line above, its mean marked.
fn means_draw(run: &Run, stage: &mut Stage) {
    let n = run.get_param(0).max(1.);
    let sd = ONE_DRAW / n.sqrt();
    let m = run.members() as f64;
    let bins = 50.;
    // The law's dots in a bar of width 1/50: m·density/50, at 0.0042 a dot.
    let pts: Vec<[f32; 2]> = curve(0., 1., 200, |x| m * normal(x - 0.5, sd) / bins)
        .iter()
        .map(|p| [means_x(p[0]), 0.9 - p[1] as f32 * 0.0042])
        .collect();
    let watched = run.watched();
    for (i, p) in run.spots.iter().enumerate() {
        if i != watched {
            stage.disc(*p, 0.0028, ink::VIOLET, 0.85, 0.3);
        }
    }
    stage.path(&pts, 0.002, ink::INK, 0.9, 0.2);
    stage.line(
        [means_x(0.), 0.905],
        [means_x(1.), 0.905],
        0.0012,
        ink::DIM,
        0.9,
        0.,
    );
    for (x, t) in [(0., "0"), (0.5, "½"), (1., "1")] {
        stage.tag([means_x(x), 0.95], t, ink::MUTED, Anchor::Middle);
    }
    // The watched sample: its draws on a line of their own, and its mean.
    let y = 0.14;
    stage.line([means_x(0.), y], [means_x(1.), y], 0.001, ink::DIM, 0.8, 0.);
    let st = run
        .form
        .nodes
        .iter()
        .position(|d| d.op == algebra::Op::Draw)
        .map(|u| (u, run.form.named(M.name)));
    if let Some((u, Some(mi))) = st {
        let draws = run.terms_of(u, watched, n as usize);
        for d in draws {
            stage.line(
                [means_x(d), y - 0.012],
                [means_x(d), y + 0.012],
                0.0014,
                ink::GOLD,
                0.8,
                0.,
            );
        }
        let mean = run.value(mi);
        if let Some(p) = run.spots.get(watched) {
            stage.line(
                [means_x(mean), y + 0.02],
                *p,
                kit::pen::HAIR,
                ink::GOLD,
                0.5,
                0.,
            );
            kit::ball(stage, *p, 0.007, ink::GOLD, 0.6);
        }
        kit::ball(stage, [means_x(mean), y], 0.008, ink::GOLD, 0.6);
    }
    stage.tag(
        [0.06, 0.06],
        format!("{} samples of {n} draws", run.members()),
        ink::MUTED,
        Anchor::Start,
    );
}

fn means_plot(run: &Run) -> Plot {
    let n = run.get_param(0).max(1.);
    let sd = ONE_DRAW / n.sqrt();
    let [ms] = columns_of(run, [M.name]);
    let bars = ensemble::density_bars(&ms, 0., 1., 50);
    Plot {
        x: Axis::new("mean of a sample", 0., 1.),
        y: Axis::new("share a unit", 0., 1.5 * normal(0., sd)),
        series: vec![
            Series::measured("samples", Trace::Bars, bars, ink::VIOLET),
            Series::law("normal law", 0., 1., 160, |x| normal(x - 0.5, sd)),
        ],
    }
}

fn means_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.6, 0.8]);
    let draws = [means_x(run.get(M.name)), 0.14];
    algebra::places(
        run,
        &[
            J.at(draws),
            N_DRAWS.at(draws),
            M.at(me),
            SPREAD_OF_THE_MEANS.at([means_x(0.5), 0.75]),
            MEAN_OF_THE_MEANS.at([means_x(0.5), 0.9]),
        ],
    )
}

pub static MEANS_SPEC: Spec = Spec {
    after: Some(means_after),
    ..Spec::new(means_form, means_rows, means_draw, means_plot, means_places)
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_formed_means_spread_as_one_draw_over_the_root_of_the_sample() {
        for n in [1., 4., 16., 64.] {
            let mut m = Algebra::seeded(&MEANS_SPEC, MEANS_PARAMS, 11);
            m.set(&[n]);
            m.step(crate::dt!(MEANS_TICK + 1e-9));
            for o in means_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 3. * sd,
                        "{n} {}: {} vs {p} ± {sd}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        // One dice for every sample: every mean the same.
        let mut m = Algebra::seeded(&MEANS_SPEC, MEANS_PARAMS, 11);
        m.switch(0, false);
        m.step(crate::dt!(MEANS_TICK + 1e-9));
        assert!(m.run.get("spread of the means") < 1e-12);
    }
}
