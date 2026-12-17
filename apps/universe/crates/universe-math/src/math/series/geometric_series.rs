use super::{STEPS, limit_of_terms, march};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::algebra::summed;
use crate::math::number::{formed, to_the_real, whole};
use crate::math::{NumberLine, counted, pure};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const RATIO: Slider<Pure> = Slider::new(0, Range::new("ratio", -0.9, 0.9, 0.6).sym("r"));
const FIRST_TERM: Slider<Pure> = Slider::new(1, Range::new("first term", 0.5, 3., 1.).sym("a₁"));

pub(crate) const GS_PARAMS: &[Param] = &[RATIO.param, FIRST_TERM.param];

const S_N: Letter<Pure> = Letter::new("S(n)");
const A1: Letter<Pure> = Letter::new("a₁");
const A1_R_K_MINUS_1: Letter<Pure> = Letter::new("a₁·r^(k−1)");
const R_K_MINUS_1: Letter<Pure> = Letter::new("r^(k−1)");
const R: Letter<Pure> = Letter::new("r");

/// A geometric series: its first n terms a·r^(k−1) added, S(n) = a + a·r + … + a·r^(n−1);
/// each term r times the last, so for |r| < 1 the terms shrink to nothing and the sums settle.
pub fn gs_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RATIO, R);
    let a = b.slider(FIRST_TERM, A1);
    let n = b.constant::<Pure>(0., "n");
    let k = b.index();
    let rk = b.named(to_the_real(&b, r, k - b.number(1.)), R_K_MINUS_1);
    let term = b.named(a * rk, A1_R_K_MINUS_1);
    let s = b.named(summed(&b, n, term), S_N);
    b.root(s);
    b.finish()
}

fn gs_after(run: &mut Run) {
    march(run, STEPS);
}

/// The finite sum's closed form, a(1 − rⁿ)/(1 − r).
fn closed(r: f64, a: f64, n: f64) -> f64 {
    a * (1. - r.powf(n)) / (1. - r)
}

fn gs_rows(run: &Run) -> Vec<Observable> {
    let (r, a, n) = (
        run.slider(RATIO).value(),
        run.slider(FIRST_TERM).value(),
        run.get("n"),
    );
    let mut rows = vec![
        Row::new("S(n)", run.q(S_N))
            .against(pure(closed(r, a, n)))
            .row(),
    ];
    // What the sums settle to, by the sequence's own limit read from the last three (S(n)
    // itself stops short by the tail a·rⁿ/(1 − r)); judged once the run has added all its
    // terms.
    let lim = limit_of_terms(&sums(run).iter().map(|p| p[1]).collect::<Vec<_>>());
    let settle = Row::new("what the sums settle to", pure(lim));
    rows.push(if n >= STEPS as f64 {
        settle.against(pure(a / (1. - r))).row()
    } else {
        settle.row()
    });
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

/// The bar's ends on the stage.
const BAR: ([f32; 2], [f32; 2]) = ([0.2, 0.3], [1.4, 0.36]);

/// The largest sum the bar shows: past the first term and past where the sums settle.
fn most(run: &Run) -> f64 {
    let (r, a) = (run.slider(RATIO).value(), run.slider(FIRST_TERM).value());
    (a / (1. - r)).max(a) * 1.2
}

/// Where the sum `v` is along the bar, which shows sums up to `most`.
fn along(v: f64, most: f64) -> f32 {
    let (min, max) = BAR;
    min[0] + (max[0] - min[0]) * (v / most).clamp(0., 1.) as f32
}

/// Each partial sum so far: (n, S(n)).
fn sums(run: &Run) -> Vec<[f64; 2]> {
    super::by_n(run, "S(n)")
}

fn gs_draw(run: &Run, stage: &mut Stage) {
    let (min, max) = BAR;
    let (r, a) = (run.slider(RATIO).value(), run.slider(FIRST_TERM).value());
    let top = most(run);
    let along = |v: f64| along(v, top);
    // The number line from 0, ticks at a round step.
    let line = NumberLine {
        x: (min[0], max[0]),
        y: max[1] + 0.05,
        span: (0., top),
    };
    line.draw(stage, crate::kit::tick_step(top, 6.), 1);
    // Each term laid on from the last sum: a row of pieces, each one step lower.
    let steps = sums(run);
    let mut last = 0.;
    for (i, [_, s]) in steps.iter().enumerate() {
        let row = min[1] + 0.12 + 0.012 * i as f32;
        if row > 0.92 {
            break;
        }
        let (x0, x1) = (along(last), along(*s));
        let ink = if s >= &last { ink::GOLD } else { ink::COOL };
        stage.line([x0, row], [x1, row], 0.004, ink, 0.95, 0.3);
        stage.line([x1, row - 0.006], [x1, row + 0.006], 0.0015, ink, 0.8, 0.);
        last = *s;
    }
    // The sums so far as a bar, and where they settle.
    let s = run.get("S(n)");
    stage.rect(
        [along(0.), min[1]],
        [along(s), max[1]],
        0.004,
        ink::VIOLET,
        0.8,
        0.3,
    );
    let lim = a / (1. - r);
    let xl = along(lim);
    stage.line([xl, min[1] - 0.04], [xl, 0.95], 0.0018, ink::GREEN, 0.7, 0.);
    stage.tag([xl, min[1] - 0.06], "a/(1 − r)", ink::GREEN, Anchor::Middle);
    stage.tag(
        [along(0.), min[1] - 0.06],
        format!("S(n) = {}", crate::short(s)),
        ink::INK,
        Anchor::Start,
    );
}

fn gs_plot(run: &Run) -> Plot {
    let (r, a) = (run.slider(RATIO).value(), run.slider(FIRST_TERM).value());
    let most = STEPS as f64;
    let law: Vec<[f64; 2]> = (0..=STEPS)
        .map(|n| [n as f64, closed(r, a, n as f64)])
        .collect();
    Plot {
        x: Axis::new("terms added n", 0., most),
        y: Axis::around("S(n)", law.iter().map(|p| p[1]).chain([0.])),
        series: vec![
            Series::theory("a(1 − rⁿ)/(1 − r)", Trace::Line, law),
            Series::measured("S(n)", Trace::Dots, sums(run), ink::VIOLET),
            Series::theory("a/(1 − r)", Trace::Level, vec![[0., a / (1. - r)]]),
        ],
    }
}

fn gs_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = BAR;
    let s = run.get("S(n)");
    let a = run.slider(FIRST_TERM).value();
    let top = most(run);
    let along = |v: f64| along(v, top);
    let mid = (min[1] + max[1]) / 2.;
    algebra::places(
        run,
        &[
            S_N.at([along(s), mid]),
            A1.at([along(a / 2.), min[1] + 0.12]),
            A1_R_K_MINUS_1.at([along(s), min[1] + 0.2]),
            R_K_MINUS_1.at([along(s) + 0.05, min[1] + 0.25]),
            R.at([along(0.) + 0.05, min[1] + 0.3]),
        ],
    )
}

pub static GEOMETRIC_SERIES_SPEC: Spec = Spec {
    after: Some(gs_after),
    ..Spec::new(gs_form, gs_rows, gs_draw, gs_plot, gs_places)
};

pub const GEOMETRIC_SERIES: Lens = Lens {
    formula: Some("geometric-series-sum"),
    params: GS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Add again"),
    ..crate::math::spine::lens_of("geometric-series", |_| {
        formed(&GEOMETRIC_SERIES_SPEC, GS_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("geometric-series");

/// The geometric series, as a law called: 1 + r + r² + … = 1/(1 − r) (|r| < 1).
pub fn geometric_sum(r: f64) -> f64 {
    LAW.gives(1. / (1. - r))
}

/// The geometric series of a complex ratio, as a law called: Σ_{k<n} zᵏ, each term the last
/// times z.
pub fn geometric_sum_complex(ratio: [f64; 2], n: usize) -> [f64; 2] {
    let (mut term, mut sum) = ([1., 0.], [0., 0.]);
    for _ in 0..n {
        sum = [sum[0] + term[0], sum[1] + term[1]];
        term = [
            term[0] * ratio[0] - term[1] * ratio[1],
            term[0] * ratio[1] + term[1] * ratio[0],
        ];
    }
    LAW.gives(sum)
}
