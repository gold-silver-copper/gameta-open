//! Samples of draws even on 0..1, taken two ways: fairly, every draw kept; and leaning, each
//! draw kept by a coin whose chance grows with the draw. The fair samples' means centre on
//! ½; the leaning ones' on ½ + λ/6, however many are taken.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Stat};
use crate::math::algebra::summed;
use crate::math::probability::{mean_of, sample_mean, thrown};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::{Draws, Samples};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const M_FAIR: Letter<Pure> = Letter::new("m, fair");
const KEPT: Letter<Pure> = Letter::new("kept");
const THE_LEANS_PULL: Letter<Pure> = Letter::new("the lean's pull");
const DRAWS_KEPT: Letter<Pure> = Letter::new("draws kept");

const DRAWS_IN_A_SAMPLE: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a sample", 2., 40., 10.)
        .whole()
        .sym("n"),
);
const LEAN: Slider<Pure> = Slider::new(
    1,
    Range::new("how much the keeping leans", 0., 1., 0.6).sym("λ"),
);
const SAMPLES: Slider<Samples> = Slider::new(2, Range::new("samples", 50., 800., 400.).whole());

pub const BIAS_PARAMS: &[Param] = &[DRAWS_IN_A_SAMPLE.param, LEAN.param, SAMPLES.param];
/// The time between rounds of samples, s.
const BIAS_TICK: f64 = 0.5;

const N: Letter<Draws> = Letter::new("n");
const L: Letter<Pure> = Letter::new("λ");
const FAIR: Letter<Pure> = Letter::new("x̄, fair");
const LEANING: Letter<Pure> = Letter::new("x̄, leaning");

/// One sample's formulas, run as an ensemble of samples drawn afresh each round: a fair
/// sample's mean of n draws; and a leaning sample, the same number of draws U(k), each kept
/// when a second throw V(k) falls under ½ + λ·(U(k) − ½). Over all samples, the mean of the
/// fair means, and the mean of every draw the leaning samples kept.
pub fn bias_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_SAMPLE, N);
    let lean = b.slider(LEAN, L);
    b.many(400, crate::step!(BIAS_TICK));
    let who = b.site();
    let m = b.named(sample_mean(&b, Some(who), n, "U fair"), M_FAIR);
    let fair = b.named(mean_of(&b, m, FAIR.name), FAIR);
    let u = thrown(&b, Some(who), "U(k)");
    let v = thrown(&b, Some(who), "V(k)");
    b.join(v, u);
    let half = b.number(0.5);
    let keeps = b.named(b.less(v, half + lean * (u - half)), KEPT);
    let kept = summed(&b, n, keeps);
    b.hush(kept);
    let kept_sum = summed(&b, n, keeps * u);
    b.join(kept_sum, kept);
    b.hush(kept_sum);
    let all_kept = b.gather(Stat::Sum, kept, DRAWS_KEPT.name);
    let all_sum = b.gather(Stat::Sum, kept_sum, "Σ kept draws");
    b.hush(all_sum);
    let leaning = b.named(all_sum / all_kept, LEANING);
    b.named(leaning - fair, THE_LEANS_PULL);
    b.root(leaning);
    b.finish()
}

fn bias_after(run: &mut Run) {
    run.resize(run.get_param(2).round().max(2.) as usize);
}

/// A draw kept with chance ½ + λ(u − ½) is u with density 2(½ + λ(u − ½)): its mean
/// ½ + λ/6 and its mean square ⅓ + λ/6; half the draws are kept on average.
fn bias_rows(run: &Run) -> Vec<Observable> {
    let (n, lean) = (run.get_param(0).max(1.), run.get_param(1));
    let count = run.members().max(1) as f64;
    let mean = 0.5 + lean / 6.;
    let var = 1. / 3. + lean / 6. - mean * mean;
    let kept = run.get(DRAWS_KEPT.name).max(1.);
    vec![
        Row::new("mean of the fair samples", run.q(FAIR))
            .against(pure(0.5))
            .spread(pure(1. / (12. * n * count).sqrt()))
            .row(),
        Row::new("mean of the leaning samples' draws", run.q(LEANING))
            .against(pure(mean))
            .spread(pure((var / kept).sqrt()))
            .row(),
        Row::new(
            "share of the leaning draws kept",
            pure(kept / (n * count).max(1.)),
        )
        .against(pure(0.5))
        .spread(pure((0.25 / (n * count)).sqrt()))
        .row(),
        Count::new("draws kept", kept.round() as u64, "draws").row(),
        Count::new("samples", count as u64, "samples").row(),
    ]
}

/// Two lines from 0 to 1: the fair samples' means above, the leaning below, ½ marked.
const LINES: (f32, f32, [f32; 2]) = (0.15, 1.45, [0.35, 0.7]);

fn on_line(x: f64) -> f32 {
    LINES.0 + (LINES.1 - LINES.0) * x.clamp(0., 1.) as f32
}

fn bias_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, ys) = LINES;
    for (y, name, value, c) in [
        (ys[0], "fair", run.get(FAIR.name), ink::VIOLET),
        (ys[1], "leaning", run.get(LEANING.name), ink::HOT),
    ] {
        stage.line([x0, y], [x1, y], 0.002, ink::WALL, 1., 0.);
        stage.disc([on_line(value), y], 0.012, c, 1., 0.6);
        stage.tag([x0, y - 0.05], name, ink::MUTED, Anchor::Start);
    }
    let h = on_line(0.5);
    stage.line(
        [h, ys[0] - 0.1],
        [h, ys[1] + 0.1],
        0.0015,
        ink::INK,
        0.6,
        0.,
    );
    stage.tag([h, ys[1] + 0.15], "½", ink::MUTED, Anchor::Middle);
    let lean = run.get_param(1);
    let l = on_line(0.5 + lean / 6.);
    stage.line(
        [l, ys[1] - 0.05],
        [l, ys[1] + 0.05],
        0.002,
        ink::GOLD,
        0.8,
        0.,
    );
}

fn bias_plot(run: &Run) -> Plot {
    Plot {
        x: Axis::new("how much the keeping leans", 0., 1.),
        y: Axis::new("mean of the leaning samples' draws", 0.4, 0.7),
        series: vec![
            Series::measured(
                "kept draws",
                Trace::Dots,
                vec![[run.get_param(1), run.get(LEANING.name)]],
                ink::HOT,
            ),
            Series::law("½ + λ/6", 0., 1., 2, |l| 0.5 + l / 6.),
            Series::theory("fair", Trace::Level, vec![[0., 0.5]]),
        ],
    }
}

fn bias_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ys = LINES.2;
    algebra::places(
        run,
        &[
            M_FAIR.at([on_line(0.25), ys[0] - 0.12]),
            FAIR.at([on_line(run.get(FAIR.name)), ys[0] + 0.06]),
            KEPT.at([on_line(0.25), ys[1] - 0.12]),
            LEANING.at([on_line(run.get(LEANING.name)), ys[1] + 0.06]),
            THE_LEANS_PULL.at([on_line(0.85), (ys[0] + ys[1]) / 2.]),
            L.at([on_line(0.85), ys[1] - 0.12]),
            N.at([on_line(0.85), ys[0] - 0.12]),
            DRAWS_KEPT.at([on_line(0.1), ys[1] + 0.15]),
        ],
    )
}

pub static BIAS_SPEC: Spec = Spec {
    after: Some(bias_after),
    ..Spec::new(bias_form, bias_rows, bias_draw, bias_plot, bias_places)
};

pub const SELECTION_BIAS: Lens = Lens {
    params: BIAS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("New samples"),
    ..crate::math::spine::lens_of("selection-bias", |seed| {
        Box::new(Algebra::seeded(&BIAS_SPEC, BIAS_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn fair_samples_centre_on_the_truth_and_leaning_ones_do_not() {
        for (k, lean) in [0., 0.6, 1.].into_iter().enumerate() {
            let mut m = Algebra::seeded(&BIAS_SPEC, BIAS_PARAMS, 21 + k as u64);
            m.set(&[10., lean, 400.]);
            m.run.step(crate::dt!(2. * BIAS_TICK + 1e-9));
            for o in bias_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{lean} {}: {}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
    }
}
