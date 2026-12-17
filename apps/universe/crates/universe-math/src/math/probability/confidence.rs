//! An interval round each sample's mean, as wide as the draws' known spread says: how often
//! does it hold the true mean? As often as the sum of the sample's draws lands that near its
//! middle: for draws even on 0..1, by the Irwin–Hall law of their sum.

use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::kit;
use crate::math::number::{size, size_of, square_root};
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::probability::sample_mean;
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Draws;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const M: Letter<Pure> = Letter::new("m");
const H: Letter<Pure> = Letter::new("h");
const HOLDS: Letter<Pure> = Letter::new("holds");
const HALF: Letter<Pure> = Letter::new("½");
const SHARE_THAT_HELD: Letter<Pure> = Letter::new("share that held");
const SIGMA: Letter<Pure> = Letter::new("σ");

const DRAWS_IN_A_SAMPLE: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a sample", 2., 20., 10.)
        .whole()
        .sym("n"),
);
const SPREADS_THE_INTERVAL_REACHES: Slider<Pure> = Slider::new(
    1,
    Range::new("spreads the interval reaches", 1., 3., 1.96).sym("z"),
);

pub const CONF_PARAMS: &[Param] = &[DRAWS_IN_A_SAMPLE.param, SPREADS_THE_INTERVAL_REACHES.param];
/// The samples drawn each round.
const SAMPLES: usize = 300;
/// The time between rounds, s.
const CONF_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const CONF_ROUNDS: f64 = 160.;
/// The true mean of a draw even on 0..1, and its spread, 1/√12.
const TRUE_MEAN: f64 = 0.5;

const N_DRAWS: Letter<Draws> = Letter::new("n");
const Z: Letter<Pure> = Letter::new("z");

/// 1 when `m` lies nearer `truth` than `reach`, else 0: the interval m ± reach holds it.
fn within<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, One>,
    truth: N<'b, One>,
    reach: N<'b, One>,
) -> N<'b, One> {
    let size = size_of(b, m - truth);
    b.less(size, reach)
}

/// The confidence interval's own law, as a part of another lens's form: 1 when the interval
/// `m` ± `reach` holds `truth`, else 0, marked there as this lens.
pub fn interval_holds<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, One>,
    truth: N<'b, One>,
    reach: N<'b, One>,
) -> N<'b, One> {
    b.entry("confidence", || {
        let h = within(b, m, truth, reach);
        b.mark(h, "the interval holds it", 0., Some("confidence"));
        h
    })
}

static LAW: crate::law::Law = crate::law::Law::new("confidence");

/// The confidence interval's own law, as a law called: 1 when the interval `m` ± `reach`
/// holds `truth`, else 0.
pub fn holds(m: f64, truth: f64, reach: f64) -> f64 {
    LAW.gives(if size(m - truth) < reach { 1. } else { 0. })
}

/// [`interval_holds`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let u = b.draw(None, "u");
    interval_holds(&b, u, b.number(0.5), b.number(0.25));
    b.finish()
}

/// One sample's formulas, run as an ensemble of samples each round: its mean
/// m = (1/n) Σ k=1..n U(k) of n fresh draws; its interval reaches h = z·σ/√n either side,
/// σ = 1/√12 a draw's spread; it holds the true mean ½ when |m − ½| < h. Over every sample, the
/// share of intervals that held it.
pub fn conf_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_SAMPLE, N_DRAWS);
    let z = b.slider(SPREADS_THE_INTERVAL_REACHES, Z);
    b.many(SAMPLES, crate::step!(CONF_TICK));
    let who = b.site();
    let m = b.named(sample_mean(&b, Some(who), n, "U(k)"), M);
    let sigma = b.constant::<Pure>(1. / 12f64.sqrt(), SIGMA.name);
    let h = b.named(z * (sigma / square_root(&b, n)), H);
    b.factor(h, "the reach z·σ/√n");
    let truth = b.constant::<Pure>(TRUE_MEAN, HALF.name);
    let held = b.named(within(&b, m, truth, h), HOLDS);
    let count = b.hold::<Pure>(None, "held, a sample");
    b.next(count, count + held);
    b.hush(count);
    let rounds = count_rounds(&b);
    let all = b.gather(Stat::Sum, rounds, "samples");
    let in_all = b.gather(Stat::Sum, count, "all held");
    b.hush(in_all);
    let share = b.named(in_all / all, SHARE_THAT_HELD);
    b.root(share);
    b.finish()
}

/// The chance the sum of n draws even on 0..1 is below x: the Irwin–Hall law,
/// (1/n!) Σ k=0..⌊x⌋ (−1)ᵏ C(n, k)(x − k)ⁿ.
pub fn irwin_hall(n: usize, x: f64) -> f64 {
    if x <= 0. {
        return 0.;
    }
    if x >= n as f64 {
        return 1.;
    }
    let mut total = 0.;
    let mut ways = 1.;
    for k in 0..=(x.floor() as usize).min(n) {
        if k > 0 {
            ways *= (n - k + 1) as f64 / k as f64;
        }
        let sign = if k % 2 == 0 { 1. } else { -1. };
        total += sign * ways * (x - k as f64).powi(n as i32);
    }
    let fact: f64 = (1..=n).map(|i| i as f64).product();
    (total / fact).clamp(0., 1.)
}

/// The law: the chance |m − ½| < z·σ/√n, from the sum's law.
pub fn coverage(n: f64, z: f64) -> f64 {
    let n = n.round().max(1.);
    let reach = z * (n / 12.).sqrt();
    let k = n as usize;
    irwin_hall(k, n / 2. + reach) - irwin_hall(k, n / 2. - reach)
}

fn conf_after(run: &mut Run) {
    again_at(run, "rounds", CONF_ROUNDS);
}

fn conf_rows(run: &Run) -> Vec<Observable> {
    let (n, z) = (run.get_param(0), run.get_param(1));
    let law = coverage(n, z);
    let samples = run.get("samples").max(1.);
    vec![
        // A share of a few intervals is not yet spread as the bell its spread describes:
        // scored once n·p(1 − p) ≥ 5, the binomial's usual rule for that.
        Row::new("share of intervals that held", run.q(SHARE_THAT_HELD))
            .against(pure(law))
            .spread(pure((law * (1. - law) / samples).sqrt()))
            .row()
            .waiting_if(samples * law * (1. - law) < 5.),
        Row::new("an interval reaches, each way", run.q(H))
            .against(pure(z / (12. * n.max(1.)).sqrt()))
            .row(),
        Count::new(
            "samples",
            (run.get("samples")).round().max(0.) as u64,
            "samples",
        )
        .row(),
    ]
}

/// The axis of means across, the intervals stacked down.
const LEFT: f32 = 0.2;
const RIGHT: f32 = 1.4;
const TOP: f32 = 0.16;
const SHOWN: usize = 36;

fn on_axis(v: f64) -> f32 {
    LEFT + (RIGHT - LEFT) * v.clamp(0., 1.) as f32
}

fn conf_draw(run: &Run, stage: &mut Stage) {
    let x = on_axis(TRUE_MEAN);
    stage.line(
        [x, TOP - 0.03],
        [x, TOP + 0.02 * SHOWN as f32 + 0.02],
        kit::pen::FINE,
        ink::INK,
        0.9,
        0.3,
    );
    let [ms, hs] = columns_of(run, [M.name, H.name]);
    for (i, (m, h)) in ms.iter().zip(&hs).take(SHOWN).enumerate() {
        let y = TOP + 0.02 * i as f32;
        let holds = (m - TRUE_MEAN).abs() < *h;
        let c = if holds { ink::VIOLET } else { ink::HOT };
        stage.line(
            [on_axis(m - h), y],
            [on_axis(m + h), y],
            0.003,
            c,
            0.9,
            if holds { 0.1 } else { 0.6 },
        );
        stage.disc([on_axis(*m), y], 0.005, c, 1., 0.4);
    }
    let base = TOP + 0.02 * SHOWN as f32 + 0.04;
    stage.line(
        [LEFT, base],
        [RIGHT, base],
        kit::pen::HAIR,
        ink::MUTED,
        0.9,
        0.,
    );
    for (v, t) in [(0., "0"), (0.5, "½"), (1., "1")] {
        stage.tag([on_axis(v), base + 0.04], t, ink::MUTED, Anchor::Middle);
    }
    stage.tag(
        [RIGHT, TOP - 0.03],
        format!("held {}", short(run.get(SHARE_THAT_HELD.name))),
        ink::VIOLET,
        Anchor::End,
    );
}

fn conf_plot(run: &Run) -> Plot {
    let z = run.get_param(1);
    let n = run.get_param(0);
    Plot {
        x: Axis::new("draws in a sample", 1.5, 20.5),
        y: Axis::new("share of intervals that held", 0.5, 1.),
        series: vec![
            Series::measured(
                "counted",
                Trace::Dots,
                vec![[n, run.get(SHARE_THAT_HELD.name)]],
                ink::VIOLET,
            ),
            Series::theory(
                "the sum's law",
                Trace::Line,
                (2..=20)
                    .map(|k| [f64::from(k), coverage(f64::from(k), z)])
                    .collect(),
            ),
        ],
    }
}

fn conf_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let m = run.get(M.name);
    let h = run.get(H.name);
    let y = TOP + 0.02 * (SHOWN as f32 / 2.);
    algebra::places(
        run,
        &[
            M.at([on_axis(m), TOP]),
            H.at([on_axis(m + h), TOP]),
            HOLDS.at([on_axis(m - h), TOP]),
            HALF.at([on_axis(TRUE_MEAN), y]),
            SHARE_THAT_HELD.at([RIGHT - 0.05, TOP - 0.03]),
            Z.at([on_axis(m + h) + 0.04, TOP + 0.04]),
            N_DRAWS.at([on_axis(m) + 0.04, TOP + 0.08]),
            SIGMA.at([on_axis(m + h) + 0.04, TOP + 0.1]),
        ],
    )
}

pub static CONF_SPEC: Spec = Spec {
    after: Some(conf_after),
    ..Spec::new(conf_form, conf_rows, conf_draw, conf_plot, conf_places)
};

pub const CONFIDENCE: Lens = Lens {
    params: CONF_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("confidence", |seed| {
        Box::new(Algebra::seeded(&CONF_SPEC, CONF_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&CONF_SPEC, CONF_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * CONF_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_share_that_held_comes_to_the_sum_s_law() {
        // The sum's law against a fine sum over the cube for two draws: |U + V − 1| < r.
        let r = 1.96 * (2f64 / 12.).sqrt();
        let g = 1000;
        let by_grid = (0..g * g)
            .filter(|i| {
                let (u, v) = (
                    (f64::from(i % g) + 0.5) / f64::from(g),
                    (f64::from(i / g) + 0.5) / f64::from(g),
                );
                (u + v - 1.).abs() < r
            })
            .count() as f64
            / f64::from(g * g);
        assert!((coverage(2., 1.96) - by_grid).abs() < 1e-3);
        for (k, &(n, z)) in [(10., 1.96), (2., 1.), (20., 3.)].iter().enumerate() {
            let m = ran(&[n, z], 100., 5 + k as u64);
            let samples = 100. * SAMPLES as f64;
            assert_eq!(m.run.get("samples"), samples);
            let law = coverage(n, z);
            let got = m.run.get("share that held");
            let sd = (law * (1. - law) / samples).sqrt().max(1e-4);
            assert!((got - law).abs() < 4. * sd, "{n} {z}: {got} vs {law}");
        }
    }
}
