use super::{STEPS, geometric_sum, limit_of_terms, march};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::summed;
use crate::math::calculus::to_infinity;
use crate::math::number::{formed, to_the_real, whole};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POWER: Slider<Pure> = Slider::new(0, Range::new("power", 0.5, 3., 1.5).sym("p"));

pub(crate) const CONV_PARAMS: &[Param] = &[POWER.param];

const ONE_OVER_K_P: Letter<Pure> = Letter::new("1/k^p");
const S_N: Letter<Pure> = Letter::new("S(n)");
const N_OVER_N_PLUS_1_P: Letter<Pure> = Letter::new("(n/(n + 1))^p");
const P: Letter<Pure> = Letter::new("p");

/// The terms 1/k^p added, S(n) = 1 + 1/2ᵖ + … + 1/nᵖ, set against the area under the curve
/// 1/x^p: the bars of width one stand on the curve, so the sums and the area grow together.
/// What is left past n lies between the areas from n + 1 on and from n on (the integral test),
/// and is about the area from n + ½ on, (n + ½)^(1−p)/(p − 1), when p > 1 (for every p > 1 the
/// sums settle); each term over the one before, (n/(n + 1))^p, comes to 1.
pub fn conv_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(POWER, P);
    let n = b.constant::<Pure>(1., "n");
    // Each term the power's, added by the sums' own law.
    let term = b.named(to_the_real(&b, b.index(), -p), ONE_OVER_K_P);
    let s = b.named(summed(&b, n, term), S_N);
    let share = n / (n + b.number(1.));
    let ratio = b.named(to_the_real(&b, share, p), N_OVER_N_PLUS_1_P);
    b.join(ratio, term);
    b.root(s);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("convergence");

/// The ratio test, as a law called: the radius of convergence of the power series with the
/// coefficients `coeffs`, what |cₖ/cₖ₊₁| comes to (by the sequence limit's own law).
pub fn radius_by_ratios(coeffs: &[f64]) -> f64 {
    let ratios: Vec<f64> = coeffs
        .windows(2)
        .map(|w| match w {
            [a, b] => (a / b).abs(),
            _ => 0.,
        })
        .collect();
    LAW.gives(limit_of_terms(&ratios))
}

fn conv_after(run: &mut Run) {
    march(run, STEPS);
    // The first term is there from the start.
    if run.get("n") < 1. {
        run.set_const("n", 1.);
    }
}

/// Σ 1/k^p over all k, by Euler and Maclaurin: the first nine terms, then the area from ten
/// on with its corrections.
fn zeta(p: f64) -> f64 {
    let m = 10f64;
    let head: f64 = (1..10).map(|k| f64::from(k).powf(-p)).sum();
    head + m.powf(1. - p) / (p - 1.) + 0.5 * m.powf(-p) + p * m.powf(-p - 1.) / 12.
        - p * (p + 1.) * (p + 2.) * m.powf(-p - 3.) / 720.
}

fn conv_rows(run: &Run) -> Vec<Observable> {
    let (p, n) = (run.slider(POWER).value(), run.get("n"));
    let added: f64 = (1..=(n.round().max(0.) as u32))
        .map(|k| f64::from(k).powf(-p))
        .sum();
    let mut rows = vec![Row::new("S(n)", run.q(S_N)).against(pure(added)).row()];
    if p > 1. && n >= 1. {
        // What is left past n lies between the area past n + 1 and the area past n (the
        // integral test); the area past n + ½ is an estimate between them.
        let s = run.get("S(n)");
        let past = |from: f64| from.powf(1. - p) / (p - 1.);
        // The area past n + ½, by the improper integral's own law.
        let left = to_infinity(|x| x.powf(-p), n + 0.5);
        rows.push(
            Row::new("the area past n + ½", pure(left))
                .against(pure(past(n + 0.5)))
                .row(),
        );
        rows.push(
            Row::new("S(n) + the area past n + ½", pure(s + left))
                .against(pure(zeta(p)))
                .row(),
        );
        rows.push(
            Row::new(
                "below the sum: S(n) + the area past n + 1",
                pure(s + past(n + 1.)),
            )
            .row(),
        );
        rows.push(Row::new("above the sum: S(n) + the area past n", pure(s + past(n))).row());
    }
    let ratio = run.get("(n/(n + 1))^p");
    rows.push(
        Row::new("each term over the last", pure(ratio))
            .against(pure((n / (n + 1.)).powf(p)))
            .row(),
    );
    // The ratio test sets the terms against a geometric series of that ratio, whose sum (the
    // geometric series' own law) grows without bound as the ratio comes to 1: no verdict.
    // Against 1/(1 − r) of the ratio worked apart, (n/(n + 1))^p. A ratio of 1 or more (the
    // terms' power taken away) has no sum: none found.
    let sum = Row::new(
        "a geometric series of that ratio sums to",
        pure(geometric_sum(ratio)),
    )
    .against(pure(1. / (1. - (n / (n + 1.)).powf(p))))
    .row();
    rows.push(if ratio.abs() < 1. {
        sum
    } else {
        sum.found_none()
    });
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

/// The picture: k from 0 to 12, heights from 0 to 1.1.
const BOX: Frame = Frame::in_box([0.25, 0.12], [1.35, 0.85], (0., KS), (0., 1.1));
const KS: f64 = 12.;

fn conv_draw(run: &Run, stage: &mut Stage) {
    let p = run.slider(POWER).value();
    let n = run.get("n").round().max(1.) as usize;
    BOX.axes_plain(stage);
    // The bars: the k-th from k − 1 to k, as high as the form's k-th term.
    if let Some(ti) = run.form.named("1/k^p") {
        let terms = run.terms_of(ti, 0, n);
        let bars: Vec<[f64; 2]> = (0..)
            .zip(terms)
            .take(KS as usize)
            .map(|(k, h)| [f64::from(k) + 0.5, h])
            .collect();
        BOX.bars(stage, &bars, 1., ink::GOLD, 0.35);
    }
    // The curve 1/x^p from x = 1 on, under the bars.
    BOX.curve(
        stage,
        &crate::curve(1., KS, 200, |x| x.powf(-p)),
        0.003,
        ink::VIOLET,
        0.95,
    );
    for k in [1, 4, 8, 12] {
        let x = BOX.at([f64::from(k), 0.]);
        stage.tag(
            [x[0], x[1] + 0.04],
            k.to_string(),
            ink::MUTED,
            Anchor::Middle,
        );
    }
    stage.tag(
        [BOX.min[0], BOX.min[1] - 0.04],
        format!("S(n) = {} after {n} terms", crate::short(run.get("S(n)"))),
        ink::INK,
        Anchor::Start,
    );
}

fn conv_plot(run: &Run) -> Plot {
    let p = run.slider(POWER).value();
    let most = STEPS as f64;
    let law: Vec<[f64; 2]> = (1..=STEPS)
        .scan(0., |s, k| {
            *s += (k as f64).powf(-p);
            Some([k as f64, *s])
        })
        .collect();
    let mut series = vec![
        Series::theory("Σ 1/k^p", Trace::Line, law.clone()),
        Series::measured(
            "S(n)",
            Trace::Dots,
            vec![[run.get("n"), run.get("S(n)")]],
            ink::GOLD,
        ),
    ];
    if p > 1.05 {
        series.push(Series::theory(
            "all of them",
            Trace::Level,
            vec![[0., zeta(p)]],
        ));
    }
    Plot {
        x: Axis::new("terms n", 0., most),
        y: Axis::fit(
            "S(n)",
            law.iter()
                .map(|q| q[1])
                .chain([if p > 1.05 { zeta(p) } else { 0. }]),
        ),
        series,
    }
}

fn conv_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = run.slider(POWER).value();
    let n = run.get("n").min(KS);
    algebra::places(
        run,
        &[
            ONE_OVER_K_P.at(BOX.at([n - 0.5, n.powf(-p)])),
            S_N.at(BOX.at([0.5, 1.])),
            N_OVER_N_PLUS_1_P.at(BOX.at([KS * 0.9, 0.3])),
            P.at(BOX.at([2., 2f64.powf(-p)])),
        ],
    )
}

pub static CONVERGENCE_SPEC: Spec = Spec {
    after: Some(conv_after),
    ..Spec::new(conv_form, conv_rows, conv_draw, conv_plot, conv_places)
};

pub const CONVERGENCE: Lens = Lens {
    params: CONV_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Add again"),
    ..crate::math::spine::lens_of("convergence", |_| formed(&CONVERGENCE_SPEC, CONV_PARAMS))
};
