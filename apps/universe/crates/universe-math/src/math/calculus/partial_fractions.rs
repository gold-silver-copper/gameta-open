use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::calculus::{approach, area_under, of_reciprocal};
use crate::math::functions::rational;
use crate::math::number::{at_x, formed};
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const FIRST_ROOT: Slider<Pure> = Slider::new(0, Range::new("first root", -1.5, 0., -0.5).sym("p"));
const SECOND_ROOT: Slider<Pure> = Slider::new(1, Range::new("second root", -4., -2., -3.).sym("q"));
const UPPER_END: Slider<Pure> = Slider::new(2, Range::new("upper end", 1.5, 4., 3.).sym("b"));

pub(crate) const PF_PARAMS: &[Param] = &[FIRST_ROOT.param, SECOND_ROOT.param, UPPER_END.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const A_OVER_X_MINUS_P: Letter<Pure> = Letter::new("A/(x − p)");
const B_OVER_X_MINUS_Q: Letter<Pure> = Letter::new("B/(x − q)");
const A: Letter<Pure> = Letter::new("A");
const B: Letter<Pure> = Letter::new("B");
const AREA_FROM_1_TO_B: Letter<Pure> = Letter::new("area from 1 to b");
const X_MINUS_P: Letter<Pure> = Letter::new("x − p");
const X_MINUS_Q: Letter<Pure> = Letter::new("x − q");

/// Partial fractions as a form: f(x) = 1/((x − p)(x − q)) is A/(x − p) + B/(x − q), A and B read
/// off as the limits of (x − p)·f and (x − q)·f at each root; each simple piece's area is a
/// logarithm, so ∫₁ᵇ f dx = A·ln((b − p)/(1 − p)) + B·ln((b − q)/(1 − q)).
pub fn partial_fractions_form() -> Form {
    let f = Build::<Pure>::new();
    let p = f.slider(FIRST_ROOT, Letter::new("p"));
    let q = f.slider(SECOND_ROOT, Letter::new("q"));
    let b = f.slider(UPPER_END, Letter::new("b"));
    let x = f.name::<Pure>(f.axis::<Pure>(0), "x");
    let one = f.number(1.);
    // f = 1/(x² − (p + q)·x + p·q), the rational function's own law.
    let bottom = [p * q, -(p + q), one];
    let rf = f.named(rational(&f, x, &[one], &bottom), F_X);
    let xp = f.named(x - p, X_MINUS_P);
    f.hush(xp);
    let xq = f.named(x - q, X_MINUS_Q);
    f.hush(xq);
    // Each root's share, by covering it up: (x − p)·f at x → p, and (x − q)·f at x → q, the
    // limit's own law (one part).
    let cover_p = f.name::<Pure>(xp * rf, "(x − p)·f");
    f.hush(cover_p);
    let cover_q = f.name::<Pure>(xq * rf, "(x − q)·f");
    f.hush(cover_q);
    let a = f.named(approach(&f, cover_p, x, p, f.number(0.25)), A);
    let bb = f.named(approach(&f, cover_q, x, q, f.number(0.25)), B);
    f.join(bb, a);
    // The two simple pieces, each a rational function, and their sum.
    let pa = f.named(rational(&f, x, &[a], &[-p, one]), A_OVER_X_MINUS_P);
    let pb = f.named(rational(&f, x, &[bb], &[-q, one]), B_OVER_X_MINUS_Q);
    f.join(pa, rf);
    f.join(pb, rf);
    f.name::<Pure>(pa + pb, "A/(x − p) + B/(x − q)");
    // The area from 1 to b, by the integral's own law.
    let t = f.axis::<Pure>(1);
    let ft = rational(&f, t, &[one], &bottom);
    f.join(ft, rf);
    f.named(area_under(&f, ft, t, one, b), AREA_FROM_1_TO_B);
    f.root(rf);
    f.finish()
}

/// Worked out apart: A = 1/(p − q), B = −A, and the area from 1 to b.
pub(crate) fn pf_law(p: f64, q: f64, b: f64) -> (f64, f64, f64) {
    let a = 1. / (p - q);
    let area = a * ((b - p) / (1. - p)).ln() - a * ((b - q) / (1. - q)).ln();
    (a, -a, area)
}

fn pf_rows(run: &Run) -> Vec<Observable> {
    let (p, q, b) = (
        run.slider(FIRST_ROOT).value(),
        run.slider(SECOND_ROOT).value(),
        run.slider(UPPER_END).value(),
    );
    let (a, bb, area) = pf_law(p, q, b);
    vec![
        Row::new("A, (x − p)·f at p", pure(val(run, "A")))
            .against(pure(a))
            .row(),
        Row::new("B, (x − q)·f at q", pure(val(run, "B")))
            .against(pure(bb))
            .row(),
        Row::new("area from 1 to b", run.q(AREA_FROM_1_TO_B))
            .against(pure(area))
            .row(),
        Row::new(
            "the pieces added, at b",
            pure(at_x(run, "A/(x − p) + B/(x − q)", b)),
        )
        .against(pure(1. / ((b - p) * (b - q))))
        .row(),
        Row::new(
            "pieces' area",
            // Each piece's area by the antiderivatives' own law: ln|x − r| for 1/(x − r).
            pure(
                val(run, "A") * (of_reciprocal(b - p) - of_reciprocal(1. - p))
                    + val(run, "B") * (of_reciprocal(b - q) - of_reciprocal(1. - q)),
            ),
        )
        .against(pure(area))
        .row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let (q, b) = (
        run.slider(SECOND_ROOT).value(),
        run.slider(UPPER_END).value(),
    );
    Frame::in_box([0.25, 0.1], [1.35, 0.88], (q - 1., b + 0.3), (-3., 3.))
}

/// A curve drawn in pieces between the roots (where it runs off to infinity).
fn pieces(run: &Run, name: &str, fr: &Frame) -> Vec<Vec<[f64; 2]>> {
    let (p, q) = (
        run.slider(FIRST_ROOT).value(),
        run.slider(SECOND_ROOT).value(),
    );
    let gap = 0.01;
    [(fr.x.0, q - gap), (q + gap, p - gap), (p + gap, fr.x.1)]
        .iter()
        .map(|&(lo, hi)| sample(lo, hi, 120, |x| at_x(run, name, x)))
        .collect()
}

fn pf_draw(run: &Run, stage: &mut Stage) {
    let (p, q, b) = (
        run.slider(FIRST_ROOT).value(),
        run.slider(SECOND_ROOT).value(),
        run.slider(UPPER_END).value(),
    );
    let fr = frame(run);
    // The area from 1 to b under f.
    for j in 0..60 {
        let x = 1. + (b - 1.) * (f64::from(j) + 0.5) / 60.;
        stage.line(
            fr.at([x, 0.]),
            fr.at([x, at_x(run, "f(x)", x)]),
            0.003,
            ink::GREEN,
            0.45,
            0.,
        );
    }
    fr.axes(stage);
    for root in [p, q] {
        stage.line(
            fr.at([root, fr.y.0]),
            fr.at([root, fr.y.1]),
            0.0015,
            ink::DIM,
            0.8,
            0.,
        );
    }
    for piece in pieces(run, "A/(x − p)", &fr) {
        fr.curve(stage, &piece, 0.002, ink::WARM, 0.6);
    }
    for piece in pieces(run, "B/(x − q)", &fr) {
        fr.curve(stage, &piece, 0.002, ink::COOL, 0.6);
    }
    for piece in pieces(run, "f(x)", &fr) {
        fr.curve(stage, &piece, 0.0035, ink::VIOLET, 0.95);
    }
    let top = fr.at([p, fr.y.1]);
    stage.tag([top[0], top[1] - 0.02], "p", ink::WARM, Anchor::Middle);
    let top = fr.at([q, fr.y.1]);
    stage.tag([top[0], top[1] - 0.02], "q", ink::COOL, Anchor::Middle);
}

/// The sum of the pieces against f itself, across the window.
fn pf_plot(run: &Run) -> Plot {
    let (p, b) = (
        run.slider(FIRST_ROOT).value(),
        run.slider(UPPER_END).value(),
    );
    let lo = p + 0.2;
    let measured = sample(lo, b, 30, |x| at_x(run, "A/(x − p) + B/(x − q)", x));
    let f = sample(lo, b, 80, |x| at_x(run, "f(x)", x));
    Plot {
        x: Axis::new("x", lo, b),
        y: Axis::around("f(x)", f.iter().map(|q| q[1])),
        series: vec![
            Series::measured("A/(x − p) + B/(x − q)", Trace::Dots, measured, ink::GOLD),
            Series::theory("1/((x − p)(x − q))", Trace::Line, f),
        ],
    }
}

fn pf_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (p, q, b) = (
        run.slider(FIRST_ROOT).value(),
        run.slider(SECOND_ROOT).value(),
        run.slider(UPPER_END).value(),
    );
    let fr = frame(run);
    let on = |name: &str, x: f64| fr.at([x, at_x(run, name, x).clamp(fr.y.0, fr.y.1)]);
    algebra::places(
        run,
        &[
            F_X.at(on("f(x)", p + 0.4)),
            A_OVER_X_MINUS_P.at(on("A/(x − p)", b * 0.7)),
            B_OVER_X_MINUS_Q.at(on("B/(x − q)", (p + q) / 2.)),
            A.at(fr.at([p, 0.])),
            B.at(fr.at([q, 0.])),
            AREA_FROM_1_TO_B.at(fr.at([(1. + b) / 2., 0.05])),
            X_MINUS_P.at(fr.at([p + 0.2, -0.5])),
            X_MINUS_Q.at(fr.at([q + 0.2, -0.5])),
        ],
    )
}

/// The cards read f and its pieces at the upper end.
fn pf_after(run: &mut Run) {
    run.here = [run.slider(UPPER_END).value(), 0., 0.];
}

pub static PARTIAL_FRACTIONS_SPEC: Spec = Spec {
    after: Some(pf_after),
    ..Spec::new(partial_fractions_form, pf_rows, pf_draw, pf_plot, pf_places)
};

pub const PARTIAL_FRACTIONS: Lens = Lens {
    formula: Some("partial-fractions"),
    params: PF_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("partial-fractions", |_| {
        formed(&PARTIAL_FRACTIONS_SPEC, PF_PARAMS)
    })
};
