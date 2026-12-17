use super::{caption, clock, formed, given, size_of, steps, to_places, whole};
use crate::algebra::{self, Build, Form, Letter, Limit, Op, Run, Spec, Toward};
use crate::units::Pure;
use crate::units::count::Steps;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

/// The sliders: the number added over x, and how many steps.
const ADDED: Slider<Pure> = Slider::new(0, Range::new("added over", 1., 6., 1.).whole().sym("c"));
const STEPS: Slider<Steps> = Slider::new(1, Range::new("steps", 2., 14., 10.).whole().sym("N"));

pub(crate) const REAL_PARAMS: &[Param] = &[ADDED.param, STEPS.param];

/// The letters of the form.
const C: Letter<Pure> = Letter::new("c");
const N: Letter<Steps> = Letter::new("n");
const XN: Letter<Pure> = Letter::new("x(n)");
const OVER: Letter<Pure> = Letter::new("c/x(n)");
const NEXT: Letter<Pure> = Letter::new("x(n+1)");
const X: Letter<Pure> = Letter::new("x");
const GAP: Letter<Pure> = Letter::new("|x(n+1) − x(n)|");

/// A real number as the end of a sequence of fractions: x(n+1) = 1 + c/x(n) from 1, each step
/// a fraction, each two neighbours closing in on the number from either side; the gap between
/// the last two, |x(n+1) − x(n)|, the width of the interval it must be in.
pub fn real_numbers_form() -> Form {
    let f = Build::<Pure>::new();
    let c = f.slider(ADDED, C);
    let n = f.constant_as(0., N);
    let start = f.number(1.);
    let xn = f.prev(XN);
    let over = f.named(c / xn, OVER);
    let one = f.number(1.);
    f.term(one, "the one added");
    let next = f.named(one + over, NEXT);
    let x = f.named(f.iterate(n, next, start), X);
    f.named(size_of(&f, x - xn), GAP);
    f.root(x);
    f.finish()
}

/// The sequence at step `k`, from the form: its count set to `k`, everything else as it runs.
fn x_at(run: &Run, k: f64) -> f64 {
    let mut f = run.form.clone();
    if let Some(node) = f.named("n").and_then(|i| f.nodes.get_mut(i)) {
        node.op = Op::Const(k);
    }
    let at = run.at_here(&[], [0.; 3]);
    f.eval(&at).get(f.root).copied().unwrap_or(f64::NAN)
}

/// Where the sequence goes as the steps grow, measured from the form.
fn limit(run: &Run) -> Limit {
    Limit::of(|k| x_at(run, k.round()), Toward::Infinity, 1., 10)
}

/// The brackets the form's steps make, each two neighbours one either side: the lower and
/// the upper ends, from step 0 to step `last`.
fn brackets(run: &Run, last: usize) -> (Vec<f64>, Vec<f64>) {
    let xs: Vec<f64> = (0..=last).map(|k| x_at(run, k as f64)).collect();
    xs.windows(2)
        .map(|w| match w {
            [a, b] => (a.min(*b), a.max(*b)),
            _ => (f64::NAN, f64::NAN),
        })
        .unzip()
}

static THEOREM: crate::law::Law = crate::law::Law::theorem("real-numbers");

/// The real numbers' own law (the line has no gaps: brackets that nest and narrow close on
/// one number), as a theorem's code another lens runs as a check: the number the brackets
/// [`lower`, `upper`] close on, each inside the one before; none when they do not nest, or
/// the last is not narrower than a billionth of its size.
pub fn closes_in(lower: &[f64], upper: &[f64]) -> Option<f64> {
    let slack = |v: f64| 1e-12 * v.abs().max(1.);
    let pairs: Vec<(f64, f64)> = lower.iter().copied().zip(upper.iter().copied()).collect();
    let nest = pairs.iter().all(|(lo, hi)| lo <= &(hi + slack(*hi)))
        && pairs.windows(2).all(|w| match w {
            [(l0, h0), (l1, h1)] => *l1 >= l0 - slack(*l0) && *h1 <= h0 + slack(*h0),
            _ => true,
        });
    let found = pairs
        .last()
        .filter(|(lo, hi)| nest && hi - lo <= 1e-9 * hi.abs().max(1.))
        .map(|(lo, hi)| (lo + hi) / 2.);
    THEOREM.gives(found)
}

/// How far the steps are taken to find where they close: the slowest (c = 6) narrows by
/// about 2/3 a step, to a billionth of its size in under 80.
const FAR: usize = 90;

/// The steps apart from the form, in whole numbers: x(n) = a(n+1)/a(n), a(0) = a(1) = 1,
/// a(n+1) = a(n) + c·a(n−1).
fn fraction(c: f64, n: usize) -> (f64, f64) {
    let (mut lo, mut hi) = (1., 1.);
    for _ in 0..n {
        (lo, hi) = (hi, hi + c * lo);
    }
    (hi, lo)
}

/// The real number x² = x + c, x = (1 + √(1 + 4c))/2, the steps close in on.
fn end(run: &Run) -> f64 {
    let c = run.slider(ADDED).value();
    (1. + (1. + 4. * c).sqrt()) / 2.
}

/// The newest step against the real number it closes in on, nearer at every step; the width
/// of the last interval against the same two fractions worked out apart in whole numbers; and
/// where the steps settle, measured as they grow, against the number.
fn real_rows(run: &Run) -> Vec<Observable> {
    let c = run.slider(ADDED).value();
    let n = whole(run.get("n"), 14);
    let (p, q) = fraction(c, n);
    let (p0, q0) = fraction(c, n.saturating_sub(1));
    let gap = if n == 0 { 0. } else { (p / q - p0 / q0).abs() };
    let end = given::<Pure>(end(run));
    let x = run.q(X);
    let mut out = vec![
        // After n steps x is the n-th fraction p/q worked apart (the number it closes in on is
        // the last row's).
        Row::new("x after the steps", x).against(given(p / q)).row(),
        Row::new("x to three places", given(to_places(x.value(), 3)))
            .against(x)
            .row(),
        Row::new("steps taken", run.q(N)).row(),
        Row::new("interval's width", run.q(GAP))
            .against(given(gap))
            .row(),
    ];
    // Where the brackets the steps make close (the steps taken on, far past the slider's):
    // checked against the number by hand.
    let (lower, upper) = brackets(run, FAR);
    out.push(match closes_in(&lower, &upper) {
        Some(v) => Row::new("where it closes in", given(v)).against(end).row(),
        None => Row::new("the brackets close on no number", given::<Pure>(0.)).row(),
    });
    out
}

/// The line the steps are drawn on: around where they close in, wide enough for the first.
fn span(run: &Run) -> (f64, f64) {
    let c = run.get_param(0);
    (0.5, (1. + c).max(2.) + 0.5)
}

const X0: f32 = 0.12;
const X1: f32 = 1.48;

fn on(span: (f64, f64), v: f64) -> f32 {
    X0 + (X1 - X0) * ((v - span.0) / (span.1 - span.0)).clamp(-0.02, 1.02) as f32
}

/// The zoomed line: a hundredth as wide, about where the steps close in.
fn zoom(run: &Run) -> (f64, f64) {
    let (lo, hi) = span(run);
    let mid = limit(run).value().unwrap_or(run.get("x"));
    let half = (hi - lo) / 200.;
    (mid - half, mid + half)
}

const TOP: f32 = 0.2;
const ZOOM_Y: f32 = 0.55;

fn axis_line(stage: &mut Stage, s: (f64, f64), y: f32) {
    stage.line([X0, y], [X1, y], 0.003, ink::MUTED, 0.9, 0.);
    for (t, end) in [(0., Anchor::Start), (1., Anchor::End)] {
        stage.tag(
            [X0 + (X1 - X0) * t as f32, y + 0.06],
            crate::short(s.0 + (s.1 - s.0) * t),
            ink::MUTED,
            end,
        );
    }
}

fn real_draw(run: &Run, stage: &mut Stage) {
    let s = span(run);
    let z = zoom(run);
    let pts = steps(run);
    axis_line(stage, s, TOP);
    axis_line(stage, z, ZOOM_Y);
    // The zoomed piece marked on the line above it.
    let (a, b) = (on(s, z.0), on(s, z.1));
    crate::kit::outline(
        stage,
        [a, TOP - 0.03],
        [b, TOP + 0.03],
        0.002,
        ink::COOL,
        0.9,
    );
    stage.line(
        [a, TOP + 0.03],
        [X0, ZOOM_Y - 0.03],
        0.0015,
        ink::DIM,
        0.8,
        0.,
    );
    stage.line(
        [b, TOP + 0.03],
        [X1, ZOOM_Y - 0.03],
        0.0015,
        ink::DIM,
        0.8,
        0.,
    );
    // Each interval between two neighbouring steps, one under the other, narrowing.
    let count = pts.len();
    for (i, w) in pts.windows(2).enumerate() {
        let [p, q] = [w.first(), w.last()].map(|v| v.map_or(f64::NAN, |v| v[1]));
        let newest = i + 2 == count;
        let color = if newest { ink::GOLD } else { ink::VIOLET };
        let alpha = if newest { 1. } else { 0.55 };
        for (sp, base, gapy) in [(s, TOP + 0.05, 0.012), (z, ZOOM_Y + 0.1, 0.012)] {
            let y = base + i as f32 * gapy;
            let (u, v) = (on(sp, p.min(q)), on(sp, p.max(q)));
            stage.line([u, y], [v, y], 0.003, color, alpha, 0.2);
        }
    }
    for (k, p) in pts.iter().enumerate() {
        let newest = k + 1 == count;
        let color = if newest { ink::GOLD } else { ink::VIOLET };
        stage.disc([on(s, p[1]), TOP], 0.012, color, 0.95, 0.4);
        stage.disc([on(z, p[1]), ZOOM_Y], 0.012, color, 0.95, 0.4);
    }
    let x = run.get("x");
    caption(
        stage,
        [X0, 0.84],
        format!(
            "x = {}    width {}",
            crate::short(x),
            crate::short(run.get("|x(n+1) − x(n)|"))
        ),
        ink::INK,
        Anchor::Start,
    );
}

fn real_plot(run: &Run) -> Plot {
    let most = run.get_param(1);
    let c = run.get_param(0);
    let series = vec![
        Series::measured("x after each step", Trace::Dots, steps(run), ink::GOLD),
        Series::theory(
            "the positive root of x² = x + c",
            Trace::Level,
            vec![[0., (1. + (1. + 4. * c).sqrt()) / 2.]],
        ),
    ];
    Plot {
        x: Axis::new("steps", 0., most + 0.5),
        y: Axis::new("x", 0., span(run).1),
        series,
    }
}

fn real_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (s, z) = (span(run), zoom(run));
    let x = run.get("x");
    let before = run.get("x(n)");
    algebra::places(
        run,
        &[
            X.at([on(z, x), ZOOM_Y]),
            XN.at([on(s, before), TOP]),
            NEXT.at([on(s, x), TOP]),
            OVER.at([on(s, run.get("c/x(n)") + 1.), TOP + 0.05]),
            GAP.at([(on(z, x) + on(z, before)) / 2., ZOOM_Y + 0.1]),
            C.at([X1 - 0.05, TOP + 0.06]),
        ],
    )
}

pub static REAL_NUMBERS_SPEC: Spec = Spec {
    after: Some(|run| clock(run, run.get_param(1))),
    ..Spec::new(
        real_numbers_form,
        real_rows,
        real_draw,
        real_plot,
        real_places,
    )
};

pub const REAL_NUMBERS: Lens = Lens {
    params: REAL_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Close in again"),
    ..crate::math::spine::lens_of("real-numbers", |_| formed(&REAL_NUMBERS_SPEC, REAL_PARAMS))
};
