use super::{Frame, hypotenuse, pi_of, pure};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::clipped;
use crate::math::functions::polynomial;
use crate::math::number::{at_x, clipped_on, formed, size_of, square_root, squared};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

const FOCUS_TO_DIRECTRIX: Slider<Pure> =
    Slider::new(0, Range::new("focus to directrix", 0.5, 2.5, 1.5).sym("p"));
const ECCENTRICITY: Slider<Pure> =
    Slider::new(1, Range::new("eccentricity", 0.2, 1.6, 0.6).sym("e"));

pub(crate) const CONIC_PARAMS: &[Param] = &[FOCUS_TO_DIRECTRIX.param, ECCENTRICITY.param];

const P: Letter<Pure> = Letter::new("p");
const E: Letter<Pure> = Letter::new("e");
const AREA: Letter<Pure> = Letter::new("πab");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const PF: Letter<Pure> = Letter::new("PF");
const PD: Letter<Pure> = Letter::new("PD");
const E_PD: Letter<Pure> = Letter::new("e·PD");
const Y2: Letter<Pure> = Letter::new("y²");
const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const PI_A: Letter<Pure> = Letter::new("π");

/// A conic as the points whose distance to a focus (at the origin) is e times their
/// distance PD = p − x to a line (the directrix, x = p): the height is
/// y = √((e·(p − x))² − x²), and the distance to the focus, by Pythagoras, PF = √(x² + y²).
/// Its half axes a = e·p/|1 − e²| and b = e·p/√|1 − e²|; an ellipse's area is the circle's π
/// times a·b, π as the circle lens finds it on the long axis.
pub fn conic_form() -> Form {
    let b = Build::<Pure>::new();
    let p = b.slider(FOCUS_TO_DIRECTRIX, P);
    let e = b.slider(ECCENTRICITY, E);
    let x = b.named(b.axis::<Pure>(0), X);
    let pd = b.named(p - x, PD);
    b.named(e * pd, E_PD);
    // The height's square (e·PD)² − x², multiplied out a polynomial in x, the polynomial
    // function's own law: e²p² − 2e²p·x + (e² − 1)·x²; the height its root, and the distance
    // to the focus by Pythagoras's own law.
    let e2 = squared(&b, e);
    let one = b.number(1.);
    let coeffs = [e2 * p * p, b.number(-2.) * e2 * p, e2 - one];
    let y2 = b.named(polynomial(&b, x, &coeffs), Y2);
    let y = b.named(square_root(&b, y2), Y);
    b.named(hypotenuse(&b, x, y), PF);
    let ep = e * p;
    let gap = b.name::<Pure>(size_of(&b, one - e2), "|1 − e²|");
    b.hush(gap);
    let a = b.named(ep / gap, A);
    let root_gap = square_root(&b, gap);
    b.join(root_gap, y);
    let bb = b.named(ep / root_gap, B);
    // π as the circle lens finds it: the polygon in the circle on the long axis.
    let pi = b.named(pi_of(&b, a), PI_A);
    b.named(b.mul3(pi, a, bb), AREA);
    b.root(y);
    b.finish()
}

/// How far round from the axis the point P can go: all the way but a little on a closed
/// curve, short of where the curve runs off to infinity on an open one; and no further than
/// the picture shows.
fn reach(p: f64, e: f64) -> f64 {
    let most = if e < 0.98 {
        0.92 * PI
    } else {
        0.85 * (-1. / e).clamp(-1., 1.).acos()
    };
    let ([x0, y0], [_, y1]) = VIEW;
    let seen = |th: f64| {
        let r = e * p / (1. + e * th.cos());
        r * th.cos() > x0 + 0.2 && r * th.sin() < y1.min(-y0) - 0.2
    };
    (1..=200)
        .map(|i| most * f64::from(i) / 200.)
        .take_while(|th| seen(*th))
        .last()
        .unwrap_or(0.)
}

/// The point P: its angle from the axis now (swinging to and fro), and its x.
fn point(run: &Run) -> (f64, f64) {
    let (p, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let th = reach(p, e) * (2. * PI * run.t() / 10.).sin();
    // Where P is along the axis: the polar curve's x, read through the form after.
    let r = e * p / (1. + e * th.cos());
    (th, r * th.cos())
}

/// Whether the curve closes: an ellipse.
fn closed(e: f64) -> bool {
    e < 0.985
}

/// The area inside the curve, by thin strips across it, each twice the form's height at its
/// middle, between the two vertices: the strips' edges evenly round a circle on the long axis,
/// so they are narrow where the curve turns.
pub(crate) fn strips(run: &Run) -> f64 {
    let (p, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let (lo, hi) = (-e * p / (1. - e), e * p / (1. + e));
    let (c, half) = ((lo + hi) / 2., (hi - lo) / 2.);
    let edge = |i: u32| c - half * (PI * f64::from(i) / 64.).cos();
    (0..64)
        .map(|i| {
            let (x0, x1) = (edge(i), edge(i + 1));
            let y = at_x(run, Y.name, (x0 + x1) / 2.);
            if y.is_finite() {
                2. * y * (x1 - x0)
            } else {
                0.
            }
        })
        .sum()
}

/// P's distance to the focus, by Pythagoras, against the polar law e·p/(1 + e·cos θ); its ratio
/// to the distance to the directrix (the curve's definition, so not scored); the area πab, π
/// the circle's, against the strips across the curve.
fn conic_rows(run: &Run) -> Vec<Observable> {
    let p = run.slider(FOCUS_TO_DIRECTRIX).value();
    let e = run.slider(ECCENTRICITY);
    let (th, x) = point(run);
    let pf = pure(at_x(run, PF.name, x));
    let mut rows = vec![
        Row::new("distance to the focus PF", pf)
            .against(e * p / (1. + e.value() * th.cos()))
            .row(),
        Row::new("PF ÷ distance to the directrix", pf / (p - x)).row(),
        Row::new("height above the focus", pure(at_x(run, Y.name, 0.)))
            .against(e * p)
            .row(),
    ];
    if closed(e.value()) {
        rows.push(
            Row::new("area πab", run.q(AREA))
                .against(pure(strips(run)))
                .row(),
        );
    }
    rows.push(Row::new("x of P", pure(x)).row());
    rows
}

/// The ellipse's middle, between its two vertices.
fn middle(p: f64, e: f64) -> f64 {
    -e * e * p / (1. - e * e)
}

const BOX: ([f32; 2], [f32; 2]) = ([0.25, 0.08], [1.35, 0.92]);
/// What the picture shows of the plane, y up.
const VIEW: ([f64; 2], [f64; 2]) = ([-3.2, -2.1], [2.7, 2.1]);

fn frame() -> Frame {
    Frame::fit(&[VIEW.0, VIEW.1], BOX)
}

/// P on the stage's plane: its x, and the form's height with the sign of its side.
fn p_at(run: &Run) -> [f64; 2] {
    let (th, x) = point(run);
    let y = at_x(run, Y.name, x);
    [x, if th < 0. { -y } else { y }]
}

fn kind(e: f64) -> &'static str {
    if e < 0.985 {
        "an ellipse"
    } else if e <= 1.015 {
        "a parabola"
    } else {
        "a hyperbola"
    }
}

fn conic_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let (dx, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let ([x0, y0], [x1, y1]) = VIEW;
    // The axis, the focus, the directrix.
    stage.line(fr.at([x0, 0.]), fr.at([x1, 0.]), 0.0015, ink::DIM, 0.9, 0.);
    {
        stage.line(fr.at([dx, y0]), fr.at([dx, y1]), 0.0025, ink::COOL, 0.8, 0.);
        stage.tag(fr.at([dx, y1 - 0.2]), "directrix", ink::COOL, Anchor::Start);
    }
    let f0 = fr.at([0., 0.]);
    stage.disc(f0, 0.009, ink::HOT, 1., 0.8);
    stage.tag([f0[0], f0[1] + 0.035], "focus", ink::HOT, Anchor::Middle);
    // The curve, both halves, where the form has a height.
    let n = 600;
    // The vertices, where the height is zero, among the samples.
    let mut xs: Vec<f64> = (0..=n)
        .map(|i| x0 + (x1 - x0) * f64::from(i) / f64::from(n))
        .collect();
    xs.push(e * dx / (1. + e));
    if (e - 1.).abs() > 1e-9 {
        xs.push(e * dx / (e - 1.));
    }
    xs.retain(|x| (x0..=x1).contains(x));
    xs.sort_by(f64::total_cmp);
    let mut up: Vec<[f64; 2]> = Vec::new();
    for x in xs {
        let y2 = at_x(run, Y2.name, x);
        let y = if y2 >= 0. {
            at_x(run, Y.name, x)
        } else if y2 > -1e-9 {
            0.
        } else {
            f64::NAN
        };
        up.push([x, y]);
    }
    let down: Vec<[f64; 2]> = up.iter().map(|p| [p[0], -p[1]]).collect();
    // An ellipse's circle on its long axis, radius a: the ellipse is it squeezed to b/a.
    if closed(e) {
        let (c, a) = (middle(dx, e), run.get("a"));
        let ring: Vec<[f64; 2]> = (0..=240)
            .map(|i| {
                let t = 2. * PI * f64::from(i) / 240.;
                [c + a * t.cos(), a * t.sin()]
            })
            .collect();
        for piece in clipped(&ring, y0, y1) {
            let line: Vec<[f32; 2]> = piece
                .iter()
                .filter(|q| (x0..=x1).contains(&q[0]))
                .map(|q| fr.at(*q))
                .collect();
            stage.path(&line, 0.0018, ink::MUTED, 0.6, 0.);
        }
        let m = fr.at([c, 0.]);
        stage.disc(m, 0.006, ink::MUTED, 0.9, 0.);
        stage.line(m, fr.at([c, run.get("b")]), 0.0018, ink::MUTED, 0.8, 0.);
    }
    for half in [up, down] {
        for line in clipped_on(&half, y0, y1, |p| fr.at(p)) {
            stage.path(&line, 0.0035, ink::VIOLET, 0.95, 0.4);
        }
    }
    // P, its distance to the focus and its distance to the directrix.
    let p = p_at(run);
    if p[1].is_finite() {
        let pp = fr.at(p);
        stage.line(pp, f0, 0.003, ink::GOLD, 0.95, 0.4);
        stage.line(pp, fr.at([dx, p[1]]), 0.003, ink::COOL, 0.9, 0.2);
        stage.disc(pp, 0.012, ink::INK, 1., 0.7);
        stage.tag([pp[0], pp[1] - 0.03], "P", ink::INK, Anchor::Middle);
    }
    stage.tag(
        fr.at([x0 + 0.1, y1 - 0.2]),
        format!("e = {}: {}", crate::short(e), kind(e)),
        ink::INK,
        Anchor::Start,
    );
}

fn conic_plot(run: &Run) -> Plot {
    let (p, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let m = reach(p, e);
    let law = crate::curve(-m, m, 120, |th| e * p / (1. + e * th.cos()));
    let (th, x) = point(run);
    Plot {
        x: Axis::new("angle of P from the axis", -m, m).word("rad"),
        y: Axis::fit("PF", law.iter().map(|p| p[1])),
        series: vec![
            Series::theory("e·p/(1 + e·cos θ)", Trace::Line, law),
            Series::measured(
                "PF",
                Trace::Dots,
                vec![[th, at_x(run, PF.name, x)]],
                ink::GOLD,
            ),
        ],
    }
}

fn conic_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (dx, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let p = p_at(run);
    let p = if p[1].is_finite() { p } else { [0., e * dx] };
    let [a, b, pi, area] = ellipse_places(run, &fr);
    algebra::places(
        run,
        &[
            X.at(fr.at([p[0], 0.])),
            Y.at(fr.at([p[0], p[1] / 2.])),
            PF.at(fr.at([p[0] / 2., p[1] / 2.])),
            PD.at(fr.at([(p[0] + dx) / 2., p[1]])),
            E_PD.at(fr.at([(p[0] + dx) / 2., p[1] * 0.85])),
            Y2.at(fr.at([p[0], p[1] * 0.8])),
            a,
            b,
            pi,
            area,
        ],
    )
}

/// The half axes and the area, about the ellipse's middle (or the focus, when it is open).
fn ellipse_places(run: &Run, fr: &Frame) -> [algebra::Spot; 4] {
    let (dx, e) = (
        run.slider(FOCUS_TO_DIRECTRIX).value(),
        run.slider(ECCENTRICITY).value(),
    );
    let (c, a, b) = if closed(e) {
        (middle(dx, e), run.get("a").min(2.5), run.get("b").min(2.))
    } else {
        (-1.5, 1., 1.)
    };
    [
        A.at(fr.at([c - a / 2., 0.])),
        B.at(fr.at([c, -b / 2.])),
        PI_A.at(fr.at([c - a / 2., -b * 0.8])),
        AREA.at(fr.at([c, -b * 0.95])),
    ]
}

pub static CONICS_SPEC: Spec =
    Spec::new(conic_form, conic_rows, conic_draw, conic_plot, conic_places);

pub const CONICS: Lens = Lens {
    params: CONIC_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("conics", |_| formed(&CONICS_SPEC, CONIC_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("conics");

/// A conic about its focus, as a law called: r = p/(1 + e·cos θ), the distance at the angle
/// `theta` from the nearest point, for the semi-latus rectum `p` and the eccentricity `e`.
pub fn conic_r(p: f64, e: f64, theta: f64) -> f64 {
    LAW.gives(p / (1. + e * crate::math::trigonometry::cos(theta)))
}
