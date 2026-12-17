use super::thrown;
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::math::algebra::summed;
use crate::math::number::squared;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds, log_rising};
use crate::math::pure;
use crate::units::Pure;
use crate::units::count::Sides;
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, kit, short};

const FACE: Letter<Pure> = Letter::new("face");
const FACES_PAST_THE_FIRST: Letter<Pure> = Letter::new("faces past the first");
const N: Letter<Sides> = Letter::new("n");
const C: Letter<Pure> = Letter::new("c");
const B: Letter<Pure> = Letter::new("b");
const X: Letter<Pure> = Letter::new("X");
const X2: Letter<Pure> = Letter::new("X²");
const E_X: Letter<Pure> = Letter::new("E[X]");
const VARIANCE: Letter<Pure> = Letter::new("variance");
const THROWS: Letter<Pure> = Letter::new("throws");

const FACES: Slider<Sides> = Slider::new(0, Range::new("faces", 2., 12., 6.).whole().sym("n"));
const TIMES_EACH_FACE: Slider<Pure> =
    Slider::new(1, Range::new("times each face", 0.5, 3., 1.).sym("c"));
const ADDED_TO_EACH_FACE: Slider<Pure> =
    Slider::new(2, Range::new("added to each face", -5., 5., 0.).sym("b"));

pub const MEAN_PARAMS: &[Param] = &[FACES.param, TIMES_EACH_FACE.param, ADDED_TO_EACH_FACE.param];
/// The dice thrown each round.
const MEAN_DICE: usize = 600;
/// The time between rounds, s.
const MEAN_TICK: f64 = 0.5;
/// The rounds before all start again.
pub const MEAN_ROUNDS: f64 = 80.;

/// One die's formulas, run as an ensemble of dice thrown each round: its face is 1 and one
/// more for every k/n below its draw U (held for the round), Σ k=1..n−1 [k/n < U]; its value X = c·face + b; each
/// die adds up its X and X²; over every throw, the mean of X and of X², and the variance
/// E[X²] − E[X]².
pub fn mean_form() -> Form {
    let f = Build::<Pure>::new();
    let n = f.slider(FACES, N);
    let c = f.slider(TIMES_EACH_FACE, C);
    let b = f.slider(ADDED_TO_EACH_FACE, B);
    f.many(MEAN_DICE, crate::step!(MEAN_TICK));
    let who = f.site();
    // The draw is held for the round, so every term of the face's sum reads the same one.
    let draw = thrown(&f, Some(who), "a draw");
    f.hush(draw);
    let u = f.hold::<Pure>(Some(draw), "U");
    f.next(u, draw);
    let one = f.number(1.);
    let k = f.index();
    let step = f.name::<Pure>(k / n, "k/n");
    let up = f.name::<Pure>(f.less(step, u), "[k/n < U]");
    let more = f.named(summed(&f, n - one, up), FACES_PAST_THE_FIRST);
    let face = f.named(one + more, FACE);
    let x = f.named(c * face + b, X);
    let xx = f.named(squared(&f, x), X2);
    let sx = f.hold::<Pure>(None, "ΣX, a die");
    f.next(sx, sx + x);
    f.hush(sx);
    let sxx = f.hold::<Pure>(None, "ΣX², a die");
    f.next(sxx, sxx + xx);
    f.hush(sxx);
    let rounds = count_rounds(&f);
    let all = f.gather(Stat::Sum, rounds, THROWS.name);
    f.hush(all);
    let mean = f.named(f.gather(Stat::Mean, sx / rounds, E_X.name), E_X);
    let mean_sq = f.name::<Pure>(f.gather(Stat::Mean, sxx / rounds, "E[X²]"), "E[X²]");
    let sq = squared(&f, mean);
    f.join(sq, xx);
    f.named(mean_sq - sq, VARIANCE);
    f.root(mean);
    f.finish()
}

/// The law, from the faces one by one: each of the n values c·k + b with chance 1/n; its
/// mean, variance, and fourth moment about the mean.
pub fn mean_law(n: f64, c: f64, b: f64) -> (f64, f64, f64) {
    let n = n.round().max(1.);
    let values: Vec<f64> = (1..=n as usize).map(|k| c * k as f64 + b).collect();
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let m4 = values.iter().map(|x| (x - mean).powi(4)).sum::<f64>() / n;
    (mean, var, m4)
}

fn law_of(run: &Run) -> (f64, f64, f64) {
    mean_law(run.get_param(0), run.get_param(1), run.get_param(2))
}

fn mean_after(run: &mut Run) {
    again_at(run, "rounds", MEAN_ROUNDS);
    let throws = run.get(THROWS.name);
    log_rising(run, throws, E_X.name);
}

fn mean_rows(run: &Run) -> Vec<Observable> {
    let (mean, var, m4) = law_of(run);
    let throws = run.get(THROWS.name).max(1.);
    vec![
        Row::new("E[X]", run.q(E_X))
            .against(pure(mean))
            .spread(pure((var / throws).sqrt()))
            .row(),
        Row::new("variance", run.q(VARIANCE))
            .against(pure(var))
            .spread(pure(((m4 - var * var).max(0.) / throws).sqrt()))
            .row(),
        Count::new(
            "throws",
            (run.get(THROWS.name)).round().max(0.) as u64,
            "throws",
        )
        .row(),
    ]
}

/// The beam the throws stand on, and the height of the tallest bar.
const BEAM: (f32, f32, f32) = (0.1, 1.5, 0.66);
const TALL: f32 = 0.48;

/// The values along the beam: from half a face below the first to half a face above the last.
fn span(run: &Run) -> (f64, f64) {
    let (n, c, b) = (
        run.get_param(0).round().max(1.),
        run.get_param(1),
        run.get_param(2),
    );
    (b + c * 0.5, b + c * (n + 0.5))
}

/// Where value `x` sits along the beam.
fn along(run: &Run, x: f64) -> f32 {
    let (lo, hi) = span(run);
    let f = if hi > lo { (x - lo) / (hi - lo) } else { 0.5 };
    BEAM.0 + (BEAM.1 - BEAM.0) * f as f32
}

/// This round's dice counted by face: (value, count).
fn faces_now(run: &Run) -> Vec<(f64, usize)> {
    let n = run.get_param(0).round().max(1.) as usize;
    let (c, b) = (run.get_param(1), run.get_param(2));
    let [xs] = columns_of(run, [FACE.name]);
    (1..=n)
        .map(|k| {
            let count = xs.iter().filter(|x| (**x - k as f64).abs() < 0.5).count();
            (c * k as f64 + b, count)
        })
        .collect()
}

fn mean_draw(run: &Run, stage: &mut Stage) {
    let (x0, x1, y) = BEAM;
    let faces = faces_now(run);
    let n = faces.len().max(1);
    let fair = MEAN_DICE as f32 / n as f32;
    let top = faces
        .iter()
        .map(|f| f.1 as f32)
        .fold(fair, f32::max)
        .max(1.);
    let half = (BEAM.1 - BEAM.0) / n as f32 * 0.34;
    for (x, count) in &faces {
        let at = along(run, *x);
        let h = TALL * *count as f32 / top;
        stage.rect(
            [at - half, y - h],
            [at + half, y],
            0.002,
            ink::VIOLET,
            0.8,
            0.3,
        );
        let lh = TALL * fair / top;
        stage.line(
            [at - half * 1.3, y - lh],
            [at + half * 1.3, y - lh],
            0.002,
            ink::INK,
            0.8,
            0.,
        );
    }
    stage.line([x0, y], [x1, y], 0.003, ink::MUTED, 0.9, 0.);
    let (lo, hi) = span(run);
    let step = kit::tick_step(hi - lo, 9.).max(1.);
    let ticks = ((lo / step).ceil() as i64)..=((hi / step).floor() as i64);
    for v in ticks.map(|k| k as f64 * step) {
        let at = along(run, v);
        stage.line([at, y], [at, y + 0.015], 0.0015, ink::DIM, 0.9, 0.);
        stage.tag([at, y + 0.045], format!("{v}"), ink::MUTED, Anchor::Middle);
    }
    // The balance point: every throw so far, its mean, under the beam; its spread either side.
    let mean = run.get(E_X.name);
    let sd = run.get(VARIANCE.name).max(0.).sqrt();
    let m = along(run, mean);
    stage.path(
        &[
            [m, y + 0.004],
            [m - 0.03, y + 0.07],
            [m + 0.03, y + 0.07],
            [m, y + 0.004],
        ],
        0.003,
        ink::GOLD,
        1.,
        0.6,
    );
    let (law, var, _) = law_of(run);
    let l = along(run, law);
    stage.line([l, y - TALL - 0.04], [l, y], 0.0015, ink::INK, 0.7, 0.);
    let by = y + 0.12;
    stage.line(
        [along(run, mean - sd), by],
        [along(run, mean + sd), by],
        0.003,
        ink::GOLD,
        0.8,
        0.2,
    );
    for e in [mean - sd, mean + sd] {
        stage.line(
            [along(run, e), by - 0.015],
            [along(run, e), by + 0.015],
            0.002,
            ink::GOLD,
            0.8,
            0.,
        );
    }
    stage.tag(
        [m, by + 0.05],
        format!("E[X] {}   spread {}", short(mean), short(sd)),
        ink::GOLD,
        Anchor::Middle,
    );
    stage.tag(
        [l, y - TALL - 0.03],
        format!("law {}, variance {}", short(law), short(var)),
        ink::INK,
        Anchor::Middle,
    );
}

fn mean_plot(run: &Run) -> Plot {
    let (law, var, _) = law_of(run);
    let most = MEAN_ROUNDS * MEAN_DICE as f64;
    let sd = var.sqrt();
    Plot {
        x: Axis::new("throws", 0., most),
        y: Axis::new("E[X]", law - sd, law + sd),
        series: vec![
            Series::measured("mean so far", Trace::Line, run.log.clone(), ink::GOLD),
            Series::theory("Σ x·P(x)", Trace::Level, vec![[0., law]]),
        ],
    }
}

fn mean_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, x1, y) = BEAM;
    let faces = faces_now(run);
    let first = faces.first().map_or(along(run, 0.), |f| along(run, f.0));
    let last = faces.last().map_or(along(run, 0.), |f| along(run, f.0));
    let m = along(run, run.get(E_X.name));
    algebra::places(
        run,
        &[
            FACE.at([first, y - 0.08]),
            FACES_PAST_THE_FIRST.at([(first + last) / 2., y - 0.04]),
            N.at([last, y - 0.08]),
            C.at([(first + last) / 2., y + 0.02]),
            B.at([first, y + 0.02]),
            X.at([last, y - 0.2]),
            X2.at([last, y - 0.3]),
            E_X.at([m, y + 0.06]),
            VARIANCE.at([m, y + 0.12]),
            THROWS.at([x1 - 0.05, 0.08]),
        ],
    )
}

pub static MEAN_SPEC: Spec = Spec {
    after: Some(mean_after),
    ..Spec::new(mean_form, mean_rows, mean_draw, mean_plot, mean_places)
};

pub const EXPECTATION: Lens = Lens {
    formula: Some("expected-value"),
    params: MEAN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("expectation", |seed| {
        Box::new(Algebra::seeded(&MEAN_SPEC, MEAN_PARAMS, seed))
    })
};

/// Expectation's own law, as a part of another lens's form: the mean of `of` over every
/// member of an ensemble, named, marked there as this lens.
pub fn mean_of<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    of: crate::algebra::N<'b, D>,
    name: &'static str,
) -> crate::algebra::N<'b, D> {
    b.entry("expectation", || {
        let m = b.gather(crate::algebra::Stat::Mean, of, name);
        b.mark(m, "the mean", 0., Some("expectation"));
        m
    })
}

/// Expectation's own law for the spread, as a part of another lens's form: the standard
/// deviation of `of` over every member of an ensemble, named, marked there as this lens.
pub fn spread_of<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    of: crate::algebra::N<'b, D>,
    name: &'static str,
) -> crate::algebra::N<'b, D> {
    b.entry("expectation", || {
        let s = b.gather(crate::algebra::Stat::Spread, of, name);
        b.mark(s, "the spread", 0., Some("expectation"));
        s
    })
}

static LAW: crate::law::Law = crate::law::Law::new("expectation");

/// Expectation's own law, as a law called: the mean of `xs` (0 for none).
pub fn mean(xs: &[f64]) -> f64 {
    LAW.gives(xs.iter().sum::<f64>() / xs.len().max(1) as f64)
}

/// Expectation's own law, weighed by chance, as a law called: Σ x·p over Σ p for the values
/// `xs` and their chances `ps` (0 when the chances add to nothing).
pub fn expected(xs: &[f64], ps: &[f64]) -> f64 {
    let total: f64 = ps.iter().sum();
    let weighed: f64 = xs.iter().zip(ps).map(|(x, p)| x * p).sum();
    LAW.gives(if total == 0. { 0. } else { weighed / total })
}

/// Expectation's own law for the spread, as a law called: the variance of `xs` about their
/// mean, the mean of the squared distances (0 for none).
pub fn variance(xs: &[f64]) -> f64 {
    let n = xs.len().max(1) as f64;
    let m = xs.iter().sum::<f64>() / n;
    LAW.gives(xs.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n)
}

/// [`mean_of`] and [`spread_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.draw(None, "u");
    mean_of(&b, x, "mean");
    spread_of(&b, x, "spread");
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Weighed by chance: chances that do not add to 1 are read as shares of their sum.
    #[test]
    fn the_expected_value_weighs_each_value_by_its_chance() {
        assert!((expected(&[1., 2., 3.], &[0.2, 0.3, 0.5]) - 2.3).abs() < 1e-12);
        assert!((expected(&[1., 2., 3.], &[2., 3., 5.]) - 2.3).abs() < 1e-12);
        assert_eq!(expected(&[1., 2.], &[0., 0.]), 0.);
    }

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&MEAN_SPEC, MEAN_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * MEAN_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_mean_and_variance_of_the_throws_come_to_the_die_s() {
        for (k, &(n, c, b)) in [(6., 1., 0.), (2., 3., -5.), (12., 0.5, 4.)]
            .iter()
            .enumerate()
        {
            let m = ran(&[n, c, b], 60., 5 + k as u64);
            let throws = 60. * MEAN_DICE as f64;
            assert_eq!(m.run.get("throws"), throws);
            // A fair die of n faces: mean (n + 1)/2, variance (n² − 1)/12; scaled by c, moved by b.
            let mean = c * (n + 1.) / 2. + b;
            let var = c * c * (n * n - 1.) / 12.;
            let got = m.run.get("E[X]");
            assert!(
                (got - mean).abs() < 4. * (var / throws).sqrt(),
                "{n}: {got} vs {mean}"
            );
            let v = m.run.get("variance");
            assert!((v / var - 1.).abs() < 0.03, "{n}: {v} vs {var}");
        }
    }

    #[test]
    fn every_face_comes_up_alike() {
        let m = ran(&[6., 1., 0.], 1., 9);
        let faces = faces_now(&m.run);
        assert_eq!(faces.len(), 6);
        assert_eq!(faces.iter().map(|f| f.1).sum::<usize>(), MEAN_DICE);
        for (_, count) in faces {
            // 600 dice: 100 a face, spread √(600·(1/6)·(5/6)) ≈ 9.1.
            assert!((count as f64 - 100.).abs() < 40., "{count}");
        }
    }
}
