//! Many studies, each n draws of a bell whose spread the study does not know, testing the
//! claim that its centre is 0, which is true: t = x̄/(s/√n), its spread s read from its own
//! draws. Its p-value from Student's density of n − 1 degrees of freedom falls at or below α
//! a share α of the time; read off the bell instead, small samples are rejected too often.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Stat};
use crate::math::algebra::summed;
use crate::math::calculus::area_under;
use crate::math::number::{size_of, squared, to_the_real};
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds};
use crate::math::probability::{bell_drawn, density, mean_of, sample_mean_of};
use crate::math::pure;
use crate::math::statistics::{p_value_of, sample_sd_of, standard_error_of};
use crate::units::Pure;
use crate::units::count::{Draws, Samples};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};
use std::f64::consts::PI;

const S_OVER_N: Letter<Pure> = Letter::new("s/√n");
const NU: Letter<Pure> = Letter::new("ν");
const STUDENTS_DENSITY: Letter<Pure> = Letter::new("Student's density");
const P_ALPHA: Letter<Pure> = Letter::new("p ≤ α");
const T_PAST_1_96: Letter<Pure> = Letter::new("|t| past 1.96");
const SHARE_WITH_P_ALPHA: Letter<Pure> = Letter::new("share with p ≤ α");
const SHARE_PAST_THE_BELLS_1_96: Letter<Pure> = Letter::new("share past the bell's 1.96");
const ALPHA: Letter<Pure> = Letter::new("α");

const DRAWS_IN_A_STUDY: Slider<Draws> = Slider::new(
    0,
    Range::new("draws in a study", 5., 40., 6.).whole().sym("n"),
);
const ALPHA_SLIDER: Slider<Pure> = Slider::new(
    1,
    Range::new("α, the share let through", 0.01, 0.2, 0.05).sym("α"),
);
const STUDIES: Slider<Samples> =
    Slider::new(2, Range::new("studies at once", 100., 800., 400.).whole());

pub const T_PARAMS: &[Param] = &[DRAWS_IN_A_STUDY.param, ALPHA_SLIDER.param, STUDIES.param];
/// The time between rounds of studies, s.
const T_TICK: f64 = 0.5;
/// The rounds before all start again.
const T_ROUNDS: f64 = 120.;
/// How far out Student's density is added up (beyond it, for 4 degrees of freedom and more,
/// less than 10⁻⁶ of it lies).
const FAR: f64 = 40.;
/// The bell's own two-tailed point for α = 0.05, the z a study would use by mistake.
const Z_BELL: f64 = 1.959_963_985;

const N: Letter<Draws> = Letter::new("n");
const XBAR: Letter<Pure> = Letter::new("x̄");
const S: Letter<Pure> = Letter::new("s");
const T: Letter<Pure> = Letter::new("t");
const P: Letter<Pure> = Letter::new("p");

/// One study's formulas, run as an ensemble of studies done afresh each round: n draws x(k)
/// of a bell about 0 of spread 1; their mean x̄; their spread s, by Σx² − n·x̄²; the standard
/// error s/√n; t = (x̄ − 0)/(s/√n); its p-value, twice Student's area beyond |t| (density
/// (1 + x²/ν)^(−(ν + 1)/2), ν = n − 1) over its whole area. Over the studies so far, the share
/// with p ≤ α, and the share with |t| past the bell's 1.96.
pub fn t_form() -> Form {
    let b = Build::<Pure>::new();
    let n = b.slider(DRAWS_IN_A_STUDY, N);
    let alpha = b.slider(ALPHA_SLIDER, ALPHA);
    b.many(400, crate::step!(T_TICK));
    let who = b.site();
    let one = b.number(1.);
    let x = bell_drawn(&b, Some(who));
    b.hush(x);
    let xbar = b.named(sample_mean_of(&b, x, n), XBAR);
    let x2 = squared(&b, x);
    b.hush(x2);
    let sum_x2 = summed(&b, n, x2);
    b.hush(sum_x2);
    let xbar2 = squared(&b, xbar);
    b.join(xbar2, x2);
    b.hush(xbar2);
    let ss = sum_x2 - n * xbar2;
    let s = b.named(sample_sd_of(&b, ss, n), S);
    // The draws' own spread, s² over the studies, read as a row: no card of its own.
    let s2 = squared(&b, s);
    b.join(s2, x2);
    b.hush(s2);
    let mean_s2 = mean_of(&b, s2, "s², on average");
    b.hush(mean_s2);
    let se = b.named(standard_error_of(&b, s, n), S_OVER_N);
    let mu = b.constant::<Pure>(0., "μ");
    let t = b.named((xbar - mu) / se, T);
    let size = size_of(&b, t);
    b.hush(size);
    // Student's density along the axis, unscaled, and its whole area.
    let nu = b.named(n - one, NU);
    let at = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let at2 = squared(&b, at);
    b.hush(at2);
    let base = one + at2 / nu;
    let f = b.name::<Pure>(
        to_the_real(&b, base, -(nu + one) / b.number(2.)),
        STUDENTS_DENSITY.name,
    );
    let half = area_under(&b, f, at, b.number(0.), b.number(FAR));
    b.hush(b.name::<Pure>(half, "half the curve's area"));
    let tail = p_value_of(&b, f, at, size, size + b.number(FAR));
    b.hush(tail);
    let p = b.named(tail / half, P);
    let small = b.named(b.less(p, alpha), P_ALPHA);
    let past = b.named(b.less(b.number(Z_BELL), size), T_PAST_1_96);
    let rounds = count_rounds(&b);
    let held_small = b.hold::<Pure>(None, "p ≤ α, a study");
    b.next(held_small, held_small + small);
    b.hush(held_small);
    let held_past = b.hold::<Pure>(None, "past 1.96, a study");
    b.next(held_past, held_past + past);
    b.hush(held_past);
    let share = mean_of(&b, held_small / rounds, SHARE_WITH_P_ALPHA.name);
    let by_bell = mean_of(&b, held_past / rounds, SHARE_PAST_THE_BELLS_1_96.name);
    b.join(by_bell, share);
    b.join(mean_s2, share);
    b.gather(Stat::Sum, rounds, "studies");
    b.root(share);
    b.finish()
}

fn t_after(run: &mut Run) {
    run.resize(run.get_param(2).round().max(2.) as usize);
    again_at(run, "rounds", T_ROUNDS);
}

/// The chance Student's t of ν (a whole number) degrees of freedom lies beyond `c` either
/// side, whole: with θ = atan(c/√ν), 1 − (2/π)(θ + sin θ cos θ·Σ) for odd ν (no Σ at 1) and
/// 1 − sin θ·Σ for even, Σ = 1 + cos²θ·r₁ + cos⁴θ·r₁r₂ + … to (ν − 3)/2 or (ν − 2)/2
/// terms past the first, rⱼ = 2j/(2j + 1) odd and (2j − 1)/(2j) even (Abramowitz and Stegun
/// 26.7.3, 26.7.4).
fn student_beyond(nu: f64, c: f64) -> f64 {
    let nu = nu.round().max(1.);
    let th = (c / nu.sqrt()).atan();
    let (sin, cos) = th.sin_cos();
    let odd = nu % 2. == 1.;
    let ratio = |j: f64| {
        if odd {
            2. * j / (2. * j + 1.)
        } else {
            (2. * j - 1.) / (2. * j)
        }
    };
    let sum: f64 = (1..)
        .map(f64::from)
        .take_while(|j| *j <= ((nu - 2.) / 2.).floor())
        .scan(1., |a, j| {
            *a *= ratio(j) * cos * cos;
            Some(*a)
        })
        .sum::<f64>()
        + 1.;
    let within = match (odd, nu > 1.) {
        (true, true) => 2. / PI * (th + sin * cos * sum),
        (true, false) => 2. / PI * th,
        (false, _) => sin * sum,
    };
    1. - within
}

/// Student's density of ν (a whole number) degrees of freedom at t,
/// Γ((ν + 1)/2)/(√(νπ)·Γ(ν/2))·(1 + t²/ν)^(−(ν + 1)/2), its ratio of Γs from ν = 1 (1/√π) or
/// 2 (√π/2) up by Γ(x + 1) = x·Γ(x), two degrees at a time.
fn student_density(nu: f64, t: f64) -> f64 {
    let nu = nu.round().max(1.);
    let (from, ratio) = if nu % 2. == 1. {
        (1., 1. / PI.sqrt())
    } else {
        (2., PI.sqrt() / 2.)
    };
    let ratio = (0..)
        .map(|i| from + 2. * f64::from(i))
        .take_while(|k| *k < nu)
        .fold(ratio, |r, k| r * (k + 1.) / k);
    ratio / (nu * PI).sqrt() * (1. + t * t / nu).powf(-(nu + 1.) / 2.)
}

/// Γ(k/2) for a whole k ≥ 1: Γ(½) = √π, Γ(1) = 1, and Γ(x + 1) = x·Γ(x).
fn gamma_of_half(k: u32) -> f64 {
    let (mut x, mut g) = if k.is_multiple_of(2) {
        (1., 1.)
    } else {
        (0.5, std::f64::consts::PI.sqrt())
    };
    while 2. * x < f64::from(k) {
        g *= x;
        x += 1.;
    }
    g
}

/// Half the area under Student's curve of `nu` degrees, (1 + x²/ν)^(−(ν + 1)/2) from 0 on.
fn half_area(nu: f64) -> f64 {
    let k = nu.round().max(1.) as u32;
    nu.sqrt() * gamma_of_half(1) * gamma_of_half(k) / (2. * gamma_of_half(k + 1))
}

fn t_rows(run: &Run) -> Vec<Observable> {
    let (n, alpha) = (run.get_param(0).round().max(2.), run.get_param(1));
    let done = (run.get("rounds") * run.members() as f64).max(1.);
    let sd = |q: f64| (q * (1. - q) / done).sqrt();
    let by_bell = student_beyond(n - 1., Z_BELL);
    vec![
        Row::new("share with p ≤ α", run.q(SHARE_WITH_P_ALPHA))
            .against(pure(alpha))
            .spread(pure(sd(alpha)))
            .row(),
        Row::new(
            "share with |t| past the bell's 1.96",
            run.q(SHARE_PAST_THE_BELLS_1_96),
        )
        .against(pure(by_bell))
        .spread(pure(sd(by_bell)))
        .row(),
        // Each study's s² is σ² = 1 on average, the bell's draws' own spread; Student's
        // curve, (1 + x²/ν)^(−(ν + 1)/2), has half the area √ν·Γ(½)·Γ(ν/2)/(2·Γ((ν + 1)/2)).
        Row::new(
            "s², on average over the studies",
            run.q(Letter::<Pure>::new("s², on average")),
        )
        .against(pure(1.))
        .spread(pure((2. / (n - 1.) / run.members().max(1) as f64).sqrt()))
        .row(),
        Row::new(
            "half of Student's curve's area",
            run.q(Letter::<Pure>::new("half the curve's area")),
        )
        .against(pure(half_area(n - 1.)))
        .row(),
        Count::new("studies", done.round() as u64, "studies").row(),
    ]
}

/// The axis of t across: Student's density and the bell, the studies' t under them.
const AXIS: ([f32; 2], f32, f32) = ([0.15, 0.6], 1.3, 0.42);

fn on_t(t: f64) -> f32 {
    let ([x0, _], w, _) = AXIS;
    x0 + w * ((t + 5.) / 10.).clamp(0., 1.) as f32
}

fn t_draw(run: &Run, stage: &mut Stage) {
    let ([x0, base], w, tall) = AXIS;
    let nu = run.get_param(0).round().max(2.) - 1.;
    let bell_top = 1. / (2. * std::f64::consts::PI).sqrt();
    let curve = |f: &dyn Fn(f64) -> f64| -> Vec<[f32; 2]> {
        (0..=100)
            .map(|k| {
                let t = -5. + 10. * f64::from(k) / 100.;
                [on_t(t), base - tall * (f(t) / bell_top) as f32]
            })
            .collect()
    };
    let bell = |t: f64| density(t, 0., 1.);
    stage.path(&curve(&bell), 0.002, ink::DIM, 0.8, 0.);
    // Student's density, on the bell's scale.
    let student = |t: f64| student_density(nu, t);
    stage.path(&curve(&student), 0.003, ink::GOLD, 0.9, 0.2);
    stage.line([x0, base], [x0 + w, base], 0.002, ink::WALL, 1., 0.);
    let [ts, ps] = columns_of(run, ["t", "p"]);
    let alpha = run.get_param(1);
    for (i, (t, p)) in ts.iter().zip(&ps).take(200).enumerate() {
        let y = base + 0.03 + 0.25 * (i % 50) as f32 / 50.;
        let col = if *p <= alpha { ink::GOLD } else { ink::VIOLET };
        stage.disc([on_t(*t), y], 0.004, col, 0.8, 0.2);
    }
    stage.tag(
        [x0, 0.08],
        "gold: Student's density and p ≤ α; grey: the bell",
        ink::MUTED,
        Anchor::Start,
    );
}

fn t_plot(run: &Run) -> Plot {
    let alpha = run.get_param(1);
    Plot {
        x: Axis::new("draws in a study", 5., 40.),
        y: Axis::new("share rejected", 0., 0.15),
        series: vec![
            Series::measured(
                "past the bell's 1.96",
                Trace::Dots,
                vec![[run.get_param(0), run.get(SHARE_PAST_THE_BELLS_1_96.name)]],
                ink::VIOLET,
            ),
            Series::law("Student's, past 1.96", 5., 40., 8, |n| {
                student_beyond(n - 1., Z_BELL)
            }),
            Series::theory("α", Trace::Level, vec![[5., alpha]]),
        ],
    }
}

fn t_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let ([_, base], _, tall) = AXIS;
    algebra::places(
        run,
        &[
            XBAR.at([on_t(-4.2), base - tall]),
            S.at([on_t(-4.2), base - tall + 0.08]),
            S_OVER_N.at([on_t(-4.2), base - tall + 0.16]),
            T.at([on_t(-2.5), base + 0.12]),
            P.at([on_t(3.), base + 0.12]),
            NU.at([on_t(3.8), base - tall]),
            STUDENTS_DENSITY.at([on_t(0.), base - tall - 0.04]),
            P_ALPHA.at([on_t(3.5), base + 0.2]),
            T_PAST_1_96.at([on_t(-3.5), base + 0.2]),
            SHARE_WITH_P_ALPHA.at([on_t(1.), 0.12]),
            SHARE_PAST_THE_BELLS_1_96.at([on_t(-1.), 0.12]),
            N.at([on_t(4.2), base - tall + 0.08]),
            ALPHA.at([on_t(4.2), base - tall + 0.16]),
        ],
    )
}

pub static T_SPEC: Spec = Spec {
    after: Some(t_after),
    ..Spec::new(t_form, t_rows, t_draw, t_plot, t_places)
};

pub const T_TEST: Lens = Lens {
    formula: Some("t-statistic"),
    params: T_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("t-test", |seed| {
        Box::new(Algebra::seeded(&T_SPEC, T_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The bell drawn beside Student's is the Gaussian's own law: asked wrong, it moves.
    #[test]
    fn the_bell_drawn_is_the_gaussians_law() {
        let m = Algebra::seeded(&T_SPEC, T_PARAMS, 5);
        let drawn = || {
            let mut s = Stage::default();
            t_draw(&m.run, &mut s);
            s
        };
        assert_ne!(drawn(), crate::law::wrong("gaussian", drawn));
    }

    #[test]
    fn student_s_p_values_reject_a_true_claim_a_share_alpha_of_the_time_and_the_bell_s_more() {
        for (k, v) in [[6., 0.05], [20., 0.1]].into_iter().enumerate() {
            let mut m = Algebra::seeded(&T_SPEC, T_PARAMS, 41 + k as u64);
            m.set(&[v[0], v[1], 400.]);
            m.run.step(crate::dt!(30. * T_TICK + 1e-9));
            for o in t_rows(&m.run) {
                if let (Some(p), Some(sd)) = (o.predicted(), o.sd()) {
                    assert!(
                        (o.value() - p).abs() < 4. * sd,
                        "{v:?} {}: {}",
                        o.name(),
                        o.value()
                    );
                }
            }
        }
        // Five draws: |t| past 1.96 about 12% of the time, not 5%.
        assert!((student_beyond(4., Z_BELL) - 0.1215).abs() < 2e-3);
    }

    /// Student's tails are the whole of them, however far they reach: one degree of freedom
    /// is Cauchy's, half of it beyond 1; four put 1 − sin θ·(1 + cos²θ/2) beyond 2, θ = π/4.
    #[test]
    fn students_tails_are_their_closed_forms() {
        assert!(
            (student_beyond(1., 1.) - 0.5).abs() < 1e-12,
            "{}",
            student_beyond(1., 1.)
        );
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!((student_beyond(4., 2.) - (1. - s * 1.25)).abs() < 1e-12);
        // Its density is Cauchy's at one degree and 3/8·(1 + t²/4)^(−5/2) at four; and its
        // tails agree with it, the density the slope of the tail.
        assert!((student_density(1., 1.) - 0.5 / PI).abs() < 1e-12);
        assert!((student_density(4., 0.) - 0.375).abs() < 1e-12);
        for nu in [1., 2., 3., 4., 7., 39.] {
            let h = 1e-5;
            let slope = (student_beyond(nu, 1.5 - h) - student_beyond(nu, 1.5 + h)) / (4. * h);
            assert!((slope - student_density(nu, 1.5)).abs() < 1e-7, "ν {nu}");
        }
    }
}
