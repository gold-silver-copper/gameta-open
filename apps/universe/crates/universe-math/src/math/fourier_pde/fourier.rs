//! Turning vectors at odd multiples of one rate, each a third, a fifth... as long: added tip to
//! tail, their height draws a square wave (Fourier), overshooting at each jump (Gibbs). The
//! form is one term, the k-th vector, and a sum whose count is the slider.

use super::against_where_seen;
use crate::algebra::{self, Algebra, At, Build, Form, Letter, N, Run, Spec};
use crate::kit;
use crate::math::algebra::summed;
use crate::math::calculus::{of_sin, slope_of_sin};
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine, superposed};
use crate::units::count::Terms;
use crate::units::{One, Pure};
use crate::{Axis, Count, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

const TURNING_VECTORS: Slider<Terms> =
    Slider::new(0, Range::new("turning vectors", 1., 40., 7.).whole());
const TURNS_A_SECOND: Slider<Pure> = Slider::new(1, Range::new("turns a second", 0.05, 0.5, 0.12));

pub const FOURIER_PARAMS: &[Param] = &[TURNING_VECTORS.param, TURNS_A_SECOND.param];

const THETA_K: Letter<Pure> = Letter::new("θ(k)");
const A_K: Letter<Pure> = Letter::new("a(k)");
const Y_K: Letter<Pure> = Letter::new("y(k)");
const X_K: Letter<Pure> = Letter::new("x(k)");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");

/// The k-th turning vector at the `phase` (the first vector's angle): m = 2k − 1, its angle
/// θ(k) = m·phase, its length a(k) = 4/(π·m), its tip (a(k)·cos θ(k), a(k)·sin θ(k)) (the
/// cosine's and the sine's own laws). θ(k), a(k), the across and the height: the Fourier lens and
/// its entry both compute through it.
fn turning<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    k: N<'b, One>,
    phase: N<'b, One>,
) -> [N<'b, One>; 4] {
    let m = b.number(2.) * k - b.number(1.);
    let th = m * phase;
    let pi = b.constant::<Pure>(PI, "π");
    let a = b.number(4.) / (pi * m);
    let yk = a * sine(b, th);
    let xk = a * cosine(b, th);
    [th, a, xk, yk]
}

/// Fourier's own law, as a part of another lens's form: the square wave's first `n` turning
/// vectors' heights added (the sum's own law) at the `phase`, Σ 4/(π·m)·sin(m·phase) over the
/// odd m, marked there as this lens.
pub fn square_wave<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    n: N<'b, One>,
    phase: N<'b, One>,
) -> N<'b, One> {
    b.part("fourier", "the square wave's turning vectors", 0., || {
        let [.., yk] = turning(b, b.index(), phase);
        summed(b, n, yk)
    })
}

/// [`square_wave`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    square_wave(&b, b.number(5.), b.number(0.7));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("fourier");

/// Fourier's own law for any shape on 0..1 held at its ends, as a law called: its part along
/// sin(m·π·x), 2·∫₀¹ f(x)·sin(mπx) dx (the integral's and the sine's own laws).
pub fn sine_coefficient(f: impl Fn(f64) -> f64, m: u32) -> f64 {
    let k = f64::from(m) * PI;
    LAW.gives(
        2. * crate::math::calculus::area_of(
            |x| f(x) * crate::math::trigonometry::sin(k * x),
            0.,
            1.,
            2000,
        ),
    )
}

/// Fourier's own law for one term, as a law called: the square wave's part along sin(m·x),
/// 4/(π·m) for odd m, 0 for even.
pub fn square_coefficient(m: u32) -> f64 {
    LAW.gives(if m % 2 == 1 {
        4. / (PI * f64::from(m))
    } else {
        0.
    })
}

/// The k-th turning vector: θ(k) = 2π·(2k − 1)·f·t, its length a(k) = 4/(π·(2k − 1)), its tip
/// (a(k)·cos θ(k), a(k)·sin θ(k)) (the cosine's and the sine's own laws); the sums of n tips
/// (the sum's own law) are the root's height y and its reach x.
pub fn fourier_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(TURNING_VECTORS, Letter::new("n"));
    let fr = b.slider(TURNS_A_SECOND, Letter::new("f"));
    let tau = b.constant::<Pure>(TAU, "2π");
    let phase = tau * fr * b.t();
    let [th, a, xk, yk] = turning(&b, b.index(), phase);
    b.named(th, THETA_K);
    b.named(a, A_K);
    b.named(yk, Y_K);
    b.named(xk, X_K);
    let x = b.named(summed(&b, n, xk), X);
    let y = b.named(summed(&b, n, yk), Y);
    b.join(x, y);
    b.root(y);
    b.finish()
}

/// The height now as the vectors' sine waves superposed (superposition's own law), each of
/// length 4/(π·m) at the rate 2π·m·f.
fn superposed_height(run: &Run) -> f64 {
    let (n, f) = (run.get_param(0).round().max(0.) as usize, run.get_param(1));
    let terms: Vec<(f64, f64, f64)> = (0..n)
        .map(|j| {
            let m = (2 * j + 1) as f64;
            (4. / (PI * m), TAU * m * f, 0.)
        })
        .collect();
    superposed(&terms, run.t())
}

/// The last vector's length as the square wave's part along its sine, (2/π)·∫₀^π sin(m·x) dx,
/// by the antiderivative of the sine (its own law).
fn last_length(run: &Run) -> f64 {
    let m = 2. * run.get_param(0).round().max(1.) - 1.;
    2. / PI * (of_sin(m, PI) - of_sin(m, 0.))
}

/// The height's slope now as the sum of its sines' slopes (the trigonometric derivatives' own
/// law).
fn slope_by_sines(run: &Run) -> f64 {
    let (n, f) = (run.get_param(0).round().max(0.) as usize, run.get_param(1));
    (0..n)
        .map(|j| {
            let m = (2 * j + 1) as f64;
            4. / (PI * m) * slope_of_sin(TAU * m * f, run.t())
        })
        .sum()
}

/// Where the first vector turns, and the scale.
const AT: ([f32; 2], f32) = ([0.33, 0.5], 0.27);
/// Where the height is traced against time.
const X0: f32 = 0.72;

fn at_time(run: &Run, t: f64) -> f64 {
    let at = run.at_here(&[], [0.; 3]);
    run.form
        .eval(&At { t, ..at })
        .get(run.form.root)
        .copied()
        .unwrap_or(0.)
}

/// The last tip's reach worked apart: Σ 4/(π·m)·cos(2π·m·f·t) over the odd m = 2k − 1, k ≤ n.
fn reach_apart(run: &Run) -> f64 {
    let n = run.get_param(0).round().max(1.) as u32;
    let ft = run.get_param(1) * run.t();
    (1..=n)
        .map(|k| {
            let m = f64::from(2 * k - 1);
            4. / (PI * m) * (TAU * m * ft).cos()
        })
        .sum()
}

/// The highest n terms rise, worked apart: the sum's first peak past the jump is at the
/// phase π/(2n), where it is (4/π)·Σₖ sin((2k−1)π/(2n))/(2k−1): 4/π for one term, toward
/// Gibbs's 1.179 as the terms grow.
fn peak_apart(n: f64) -> f64 {
    let n = n.round().max(1.) as u32;
    let at = PI / (2. * f64::from(n));
    (1..=n)
        .map(|k| {
            let m = f64::from(2 * k - 1);
            4. / (PI * m) * (m * at).sin()
        })
        .sum()
}

/// The square wave the sum tends to: +1 the first half of each turn, −1 the second.
fn square(f: f64, t: f64) -> f64 {
    if (t * f).rem_euclid(1.) < 0.5 {
        1.
    } else {
        -1.
    }
}

/// The highest the sum rises over the first quarter turn, where it overshoots the jump.
pub fn overshoot(run: &Run) -> f64 {
    let f = run.get_param(1);
    let steps = 2000;
    (1..=steps)
        .map(|s| at_time(run, s as f64 / (steps as f64 * f) * 0.25))
        .fold(0., f64::max)
}

/// Each vector's tail and tip on the stage, tip to tail from the first.
fn tips(run: &Run) -> Vec<([f32; 2], [f32; 2], f64)> {
    let (c, s) = AT;
    let at = run.at_here(&[], [0.; 3]);
    let names = ["x(k)", "y(k)", "a(k)"].map(|n| run.form.named(n));
    let n = run.get("n").round().max(0.) as usize;
    let mut from = c;
    (1..=n)
        .map(|k| {
            let v = run.form.eval_term(&at, k);
            let [x, y, a] = names.map(|i| i.and_then(|i| v.get(i).copied()).unwrap_or(0.));
            let to = [from[0] + x as f32 * s, from[1] - y as f32 * s];
            let out = (from, to, a);
            from = to;
            out
        })
        .collect()
}

/// The height is shown beside the square it tends to (the plot); the law judged is the
/// overshoot where the height misses the square at each jump: for n terms, its peak worked
/// apart, which tends to Gibbs's 1.179.
fn fourier_rows(run: &Run) -> Vec<Observable> {
    let (n, t, h) = (run.get_param(0).round().max(1.), run.t(), 1e-4);
    vec![
        against_where_seen(
            "height, the waves superposed",
            superposed_height(run),
            run.get("y"),
        ),
        Row::new(
            "the last vector's length, by an antiderivative",
            pure(last_length(run)),
        )
        .against(pure(4. / (PI * (2. * n - 1.))))
        .row(),
        Row::new(
            "the height's slope, by the sines' slopes",
            pure(slope_by_sines(run)),
        )
        .against(pure((at_time(run, t + h) - at_time(run, t - h)) / (2. * h)))
        .row(),
        Row::new("height of the last tip", run.q(Y)).row(),
        Row::new("reach of the last tip", run.q(X))
            .against(pure(reach_apart(run)))
            .row(),
        Row::new("highest it rises", pure(overshoot(run)))
            .against(pure(peak_apart(n)))
            .row(),
        Count::new(
            "turning vectors",
            run.get("n").round().max(0.) as u64,
            "terms",
        )
        .row(),
    ]
}

fn fourier_draw(run: &Run, stage: &mut Stage) {
    let (c, s) = AT;
    let all = tips(run);
    let count = all.len().max(1) as f32;
    for (i, (from, to, a)) in all.iter().enumerate() {
        let col = ink::mix(ink::VIOLET, ink::COOL, i as f32 / count);
        stage.ring(*from, *a as f32 * s, 0.0012, ink::WALL, 0.6, 0.);
        stage.line(*from, *to, 0.0025, col, 0.9, 0.4);
    }
    let end = all.last().map_or(c, |p| p.1);
    stage.line(end, [X0, end[1]], 0.0012, ink::GOLD, 0.5, 0.);
    let now = run.t();
    let pts: Vec<[f32; 2]> = run
        .history(run.form.root)
        .iter()
        .rev()
        .map(|p| [X0 + ((now - p[0]) * 0.12) as f32, c[1] - p[1] as f32 * s])
        .filter(|p| p[0] < 1.55)
        .collect();
    stage.path(&pts, 0.003, ink::GOLD, 1., 0.6);
    for y in [1f32, -1.] {
        stage.line(
            [X0, c[1] - y * s],
            [1.55, c[1] - y * s],
            0.001,
            ink::DIM,
            0.8,
            0.,
        );
    }
    kit::note(stage, format!("{} turning vectors, tip to tail", all.len()));
}

fn fourier_plot(run: &Run) -> Plot {
    let f = run.get_param(1);
    let t0 = (run.t() - 2. / f).max(0.);
    let t1 = t0 + 2. / f;
    Plot {
        x: Axis::new("time", t0, t1),
        y: Axis::new("height", -1.4, 1.4),
        series: vec![
            Series::measured("sum", Trace::Line, run.history(run.form.root), ink::GOLD),
            Series::law("square wave", t0, t1, 400, |t| square(f, t)),
        ],
    }
}

/// The k-th vector's angle and length at the first vector, its tip's height on it, the sums
/// at the last tip and where the height is traced.
fn fourier_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, s) = AT;
    let all = tips(run);
    let first = all.first().map_or(c, |p| p.1);
    let end = all.last().map_or(c, |p| p.1);
    algebra::places(
        run,
        &[
            THETA_K.at([c[0] + 0.03, c[1]]),
            A_K.at([c[0] - run.get("a(k)") as f32 * s, c[1]]),
            Y_K.at([first[0], (first[1] + c[1]) / 2.]),
            X_K.at([(first[0] + c[0]) / 2., first[1]]),
            X.at(end),
            Y.at([X0, c[1] - run.get("y") as f32 * s]),
        ],
    )
}

pub static FOURIER_SPEC: Spec = Spec::new(
    fourier_form,
    fourier_rows,
    fourier_draw,
    fourier_plot,
    fourier_places,
);

pub const FOURIER: crate::Lens = crate::Lens {
    params: FOURIER_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("fourier", |_| {
        Box::new(Algebra::new(&FOURIER_SPEC, FOURIER_PARAMS))
    })
};

#[cfg(test)]
mod fourier_tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_sum_of_n_terms_is_the_closed_form_partial_sum() {
        let run = Run::new(fourier_form(), &[5., 0.2], crate::step!(0.01));
        for t in [0.1, 0.7, 1.9, 3.3] {
            let law: f64 = (0..5)
                .map(|j| {
                    let m = (2 * j + 1) as f64;
                    4. / (m * PI) * (TAU * m * 0.2 * t).sin()
                })
                .sum();
            assert!((at_time(&run, t) - law).abs() < 1e-12);
        }
    }

    /// The peak of a few terms is theirs, not Gibbs's limit: one term rises to 4/π, two to
    /// 1.2004; the row is on its law at each.
    #[test]
    fn the_highest_a_few_terms_rise_is_their_own_peak() {
        for (n, peak) in [(1., 4. / PI), (2., 1.2004)] {
            let mut m = Algebra::new(&FOURIER_SPEC, FOURIER_PARAMS);
            m.set(&[n, 0.2]);
            m.step(crate::dt!(1.));
            let row = fourier_rows(&m.run)
                .into_iter()
                .find(|o| o.name() == "highest it rises");
            assert!(
                row.is_some_and(
                    |o| (o.value() - peak).abs() < 1e-3 && o.off().is_some_and(|d| d < 1e-3)
                ),
                "{n}: {row:?}"
            );
        }
    }

    #[test]
    fn many_turning_vectors_make_the_square_and_overshoot_by_gibbs() {
        let mut m = Algebra::new(&FOURIER_SPEC, FOURIER_PARAMS);
        m.set(&[40., 0.2]);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
            let (t, y) = (m.run.t(), m.run.get("y"));
            // Away from the jumps, the sum is near the square wave.
            let phase = (t * 0.2).rem_euclid(0.5);
            if phase > 0.05 && phase < 0.45 {
                assert!((y - square(0.2, t)).abs() < 0.05, "{y} at {t}");
            }
        }
        // Gibbs: the overshoot stays near 1.179 however many terms, and its row is on its law.
        assert!(
            fourier_rows(&m.run)
                .iter()
                .any(|o| o.name() == "highest it rises" && o.off().is_some_and(|d| d < 0.01))
        );
        let o = overshoot(&m.run);
        assert!((o - 1.179).abs() < 0.01, "{o}");
        // The heights taken away, nothing rises.
        m.switch(0, false);
        assert!(overshoot(&m.run).abs() < 1e-12);
    }
}
