use super::{STEPS, march};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::Frame;
use crate::math::algebra::term;
use crate::math::calculus::within_from;
use crate::math::number::{formed, less_than, size_of, whole};
use crate::math::{counted, pure};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const RATIO: Slider<Pure> = Slider::new(0, Range::new("ratio", -0.9, 0.9, 0.75).sym("r"));
const START_AWAY: Slider<Pure> = Slider::new(1, Range::new("start away", 0.5, 3., 2.).sym("c"));
const TOLERANCE: Slider<Pure> =
    Slider::new(2, Range::new("tolerance", 0.01, 0.5, 0.1).log().sym("ε"));

pub(crate) const SEQ_PARAMS: &[Param] = &[RATIO.param, START_AWAY.param, TOLERANCE.param];

const XN: Letter<Pure> = Letter::new("xₙ");
const C_RN: Letter<Pure> = Letter::new("c·rⁿ");
const XN_MINUS_L: Letter<Pure> = Letter::new("|xₙ − L|");
const XN_MINUS_L_EPS: Letter<Pure> = Letter::new("|xₙ − L| < ε");
const EPS: Letter<Pure> = Letter::new("ε");

/// Where the sequence goes.
const L: f64 = 1.;

/// A sequence closing in on L: each step keeps a share r of how far it is, so its distance
/// from L is the geometric sequence c·rⁿ and xₙ = L + c·rⁿ. A step is inside the tolerance
/// when |xₙ − L| < ε; from some N on every step is.
pub fn sequence_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.slider(RATIO, Letter::new("r"));
    let c = b.slider(START_AWAY, Letter::new("c"));
    let eps = b.slider(TOLERANCE, EPS);
    let n = b.constant::<Pure>(0., "n");
    let l = b.constant::<Pure>(L, "L");
    // How far from L after n steps, each keeping a share r: the geometric sequence's own law.
    let away = b.named(term(&b, c, r, n), C_RN);
    let x = b.named(l + away, XN);
    // How far from L, and whether within ε, by order's own law.
    let dist = b.named(size_of(&b, x - l), XN_MINUS_L);
    let inside = b.named(less_than(&b, dist, eps), XN_MINUS_L_EPS);
    b.join(inside, dist);
    b.root(x);
    b.finish()
}

fn seq_after(run: &mut Run) {
    march(run, STEPS);
}

/// The steps so far: (n, xₙ, inside), from the run's history.
fn so_far(run: &Run) -> Vec<(f64, f64, bool)> {
    steps_read(run, "|xₙ − L| < ε")
        .into_iter()
        .map(|(n, x, i)| (n, x, i > 0.5))
        .collect()
}

/// The steps so far: (n, xₙ, the node `name`), from the run's history.
fn steps_read(run: &Run, name: &str) -> Vec<(f64, f64, f64)> {
    let (Some(xi), Some(ii)) = (run.form.named("xₙ"), run.form.named(name)) else {
        return Vec::new();
    };
    let ni = run.form.named("n");
    let ns = ni.map(|i| run.history(i)).unwrap_or_default();
    let xs = run.history(xi);
    let is = run.history(ii);
    let mut out: Vec<(f64, f64, f64)> = Vec::new();
    for ((n, x), i) in ns.iter().zip(&xs).zip(&is) {
        match out.last_mut() {
            Some(last) if last.0 == n[1] => *last = (n[1], x[1], i[1]),
            _ => out.push((n[1], x[1], i[1])),
        }
    }
    out
}

/// The first step from which every step so far is inside the tolerance: the distances the
/// form read by order's own law, bounded by the limit's.
fn first_inside(run: &Run) -> f64 {
    let away: Vec<[f64; 2]> = steps_read(run, "|xₙ − L|")
        .iter()
        .map(|&(n, _, d)| [n, d])
        .collect();
    within_from(&away, 0., run.slider(TOLERANCE).value())
}

/// The same, from the closed form: c·|r|ᴺ < ε first at N = ⌊ln(ε/c)/ln|r|⌋ + 1.
fn n_law(r: f64, c: f64, eps: f64) -> f64 {
    if c < eps {
        0.
    } else if r == 0. {
        1.
    } else {
        ((eps / c).ln() / r.abs().ln()).floor() + 1.
    }
}

fn seq_rows(run: &Run) -> Vec<Observable> {
    let (r, c, eps) = (
        run.slider(RATIO).value(),
        run.slider(START_AWAY).value(),
        run.slider(TOLERANCE).value(),
    );
    let n = run.get("n");
    let mut rows = vec![
        Row::new("xₙ", run.q(XN))
            .against(pure(L + c * r.powf(n)))
            .row(),
    ];
    let law = n_law(r, c, eps);
    // Judged once the run has gone past it.
    let first = Row::new(
        "first n inside ε for good",
        counted::<Steps>(whole(first_inside(run), usize::MAX) as f64),
    );
    rows.push(if n >= law {
        first
            .against(counted::<Steps>(whole(law, usize::MAX) as f64))
            .row()
    } else {
        first.row()
    });
    // Whether xₙ is inside ε now, by order's own law, against |c·rⁿ| < ε worked apart.
    let inside = if (c * r.powf(n)).abs() < eps { 1. } else { 0. };
    rows.push(
        Row::new("inside ε now (1 yes, 0 no)", pure(run.get("|xₙ − L| < ε")))
            .against(pure(inside))
            .row(),
    );
    rows.push(Row::new("n", counted::<Steps>(whole(n, usize::MAX) as f64)).row());
    rows
}

/// The heights it shows.
const YS: (f64, f64) = (L - 3.2, L + 3.2);
/// The diagram: the steps across, the heights up.
const BOX: Frame = Frame::in_box([0.25, 0.1], [1.35, 0.9], (0., STEPS as f64), YS);

fn seq_draw(run: &Run, stage: &mut Stage) {
    let eps = run.slider(TOLERANCE).value();
    let (min, max) = (BOX.min, BOX.max);
    // The tolerance band about L, and L itself.
    BOX.level_band(stage, L - eps, L + eps, ink::GREEN, 0.12);
    stage.line(
        BOX.at([0., L]),
        BOX.at([BOX.x.1, L]),
        0.0018,
        ink::GREEN,
        0.8,
        0.,
    );
    stage.tag(
        [max[0] + 0.01, BOX.at([0., L])[1]],
        "L",
        ink::GREEN,
        Anchor::Start,
    );
    stage.line(
        [min[0], min[1]],
        [min[0], max[1]],
        0.0015,
        ink::DIM,
        0.9,
        0.,
    );
    // Each step a dot, inside the band green; the first for good marked.
    let steps = so_far(run);
    let pts: Vec<[f32; 2]> = steps
        .iter()
        .map(|(n, x, _)| BOX.at([*n, x.clamp(YS.0, YS.1)]))
        .collect();
    stage.path(&pts, 0.0012, ink::MUTED, 0.5, 0.);
    for ((_, _, inside), p) in steps.iter().zip(&pts) {
        let ink = if *inside { ink::GREEN } else { ink::GOLD };
        stage.disc(*p, 0.008, ink, 1., 0.5);
    }
    let from = first_inside(run);
    if from <= run.get("n") {
        let a = BOX.at([from, YS.0]);
        let b = BOX.at([from, YS.1]);
        stage.line(a, b, 0.002, ink::INK, 0.6, 0.);
        stage.tag(
            [a[0] + 0.01, b[1] + 0.03],
            format!("N = {}", crate::short(from)),
            ink::INK,
            Anchor::Start,
        );
    }
}

fn seq_plot(run: &Run) -> Plot {
    let (r, c) = (run.slider(RATIO).value(), run.slider(START_AWAY).value());
    let most = BOX.x.1;
    let law = crate::curve(0., most, 120, |n| c * r.abs().powf(n));
    let measured: Vec<[f64; 2]> = so_far(run)
        .iter()
        .map(|(n, x, _)| [*n, (x - L).abs()])
        .collect();
    Plot {
        x: Axis::new("step n", 0., most),
        y: Axis::fit("|xₙ − L|", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("c·|r|ⁿ", Trace::Line, law),
            Series::measured("|xₙ − L|", Trace::Dots, measured, ink::GOLD),
            Series::theory("ε", Trace::Level, vec![[0., run.slider(TOLERANCE).value()]]),
        ],
    }
}

fn seq_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let n = run.get("n");
    let x = run.get("xₙ").clamp(YS.0, YS.1);
    let eps = run.slider(TOLERANCE).value();
    algebra::places(
        run,
        &[
            XN.at(BOX.at([n, x])),
            C_RN.at(BOX.at([n, (x + L) / 2.])),
            XN_MINUS_L.at(BOX.at([n + 1., (x + L) / 2.])),
            XN_MINUS_L_EPS.at(BOX.at([BOX.x.1 * 0.8, L + eps])),
            EPS.at(BOX.at([BOX.x.1 * 0.95, L + eps])),
        ],
    )
}

pub static SEQUENCE_LIMIT_SPEC: Spec = Spec {
    after: Some(seq_after),
    ..Spec::new(sequence_form, seq_rows, seq_draw, seq_plot, seq_places)
};

pub const SEQUENCE_LIMIT: Lens = Lens {
    params: SEQ_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Step again"),
    ..crate::math::spine::lens_of("sequence-limit", |_| {
        formed(&SEQUENCE_LIMIT_SPEC, SEQ_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("sequence-limit");

/// What the terms `terms` come to, by Aitken's Δ² from the last three: x − (Δx)²/Δ²x, which a
/// geometric tail makes exact; the last term when they no longer move (or there are not
/// three), 0 when there are none.
fn closes_on(terms: &[f64]) -> f64 {
    let [.., x0, x1, x2] = terms else {
        return terms.last().copied().unwrap_or(0.);
    };
    let (d1, d2) = (x2 - x1, (x2 - x1) - (x1 - x0));
    if d2.abs() > 1e-300 && (d1 * d1 / d2).is_finite() {
        x2 - d1 * d1 / d2
    } else {
        *x2
    }
}

/// The limit of a sequence, as a law called: the value its terms come to, read from its
/// tail (Aitken's Δ² from the last three).
pub fn limit_of_terms(terms: &[f64]) -> f64 {
    LAW.gives(closes_on(terms))
}

/// Where a sequence settles, as a law called: the first n of `values` (n, term) from which
/// every term stays within `eps` of `l` (the limit's own bound, read for a sequence).
pub fn settles_from(values: &[[f64; 2]], l: f64, eps: f64) -> f64 {
    LAW.gives(within_from(values, l, eps))
}
