use super::linear_map::act;
use super::plane::Plane;
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::linear::{eliminated2, map_of, toward};
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const LENGTH_OF_B: Slider<Pure> =
    Slider::new(0, Range::new("length of b₂", 0.5, 2., 1.2).sym("|b₂|"));
const ANGLE_FROM_B_TO_B: Slider<Radian> = Slider::new(
    1,
    Range::new("angle from b₁ to b₂", 0.25, 2.9, 1.8).sym("γ"),
);
const REACH_OF_P: Slider<Pure> = Slider::new(2, Range::new("reach of p", 0.5, 2.5, 1.8).sym("|p|"));

pub(crate) const BASIS_PARAMS: &[Param] =
    &[LENGTH_OF_B.param, ANGLE_FROM_B_TO_B.param, REACH_OF_P.param];

const C1: Letter<Pure> = Letter::new("c₁");
const C2: Letter<Pure> = Letter::new("c₂");
const B2_UP: Letter<Pure> = Letter::new("b₂ up");
const P_UP: Letter<Pure> = Letter::new("p up");

/// b₁'s length and angle, and the turns a second of the point p and where it starts.
const B1: (f64, f64) = (1.2, 0.25);
const P_TURN: f64 = 0.05;
const P_START: f64 = 0.7;

/// The numbers c₁, c₂ with c₁·`b1` + c₂·`b2` = `p`, by Gaussian elimination's own law on the
/// two equations, one a coordinate: the basis's lens and its entry both compute through it.
fn coordinates<'b>(
    b: &'b Build<Pure>,
    b1: Vector<'b, One, 2>,
    b2: Vector<'b, One, 2>,
    p: Vector<'b, One, 2>,
) -> [N<'b, One>; 2] {
    let [b11, b12] = b1.xs;
    let [b21, b22] = b2.xs;
    eliminated2(b, Matrix::new(b, [[b11, b21], [b12, b22]]), p).xs
}

/// The basis's own law, as a part of another lens's form: `p`'s coordinates in the basis
/// `b1`, `b2` (the c₁, c₂ with c₁·b₁ + c₂·b₂ = p), marked there as this lens (both taken away
/// together).
pub fn in_basis<'b>(
    b: &'b Build<Pure>,
    b1: Vector<'b, One, 2>,
    b2: Vector<'b, One, 2>,
    p: Vector<'b, One, 2>,
) -> [N<'b, One>; 2] {
    b.entry("basis", || {
        let c = coordinates(b, b1, b2, p);
        marked_as_one(b, &c, "the coordinates in the basis", "basis");
        c
    })
}

/// [`in_basis`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64| Vector::new(&b, [b.number(x), b.number(y)]);
    in_basis(&b, v(1., 0.), v(1., 1.), v(2., 3.));
    b.finish()
}

/// A basis as a form: b₁ fixed, b₂ at the angle γ from it, and p turning, p = |p|·(cos(ωt +
/// θ₀), sin(ωt + θ₀)) (arrows by the vector's own law); the numbers c₁, c₂ with c₁·b₁ + c₂·b₂
/// = p found by Gaussian elimination's own law.
pub fn basis_form() -> Form {
    let b = Build::<Pure>::new();
    let l2 = b.param::<Pure>(0, "|b₂|");
    let gamma = b.param::<Radian>(1, "γ");
    let reach = b.param::<Pure>(2, "|p|");
    let (l1, a1) = (b.number(B1.0), b.constant::<Pure>(B1.1, "α₁"));
    let t = b.t();
    let w = b.constant::<Pure>(TAU * P_TURN, "ω");
    let th = w * t + b.constant::<Pure>(P_START, "θ₀");
    let p = toward(&b, reach, th);
    let b1 = toward(&b, l1, a1);
    let b2 = toward(&b, l2, a1 + gamma);
    // The arrows are one part.
    b.join(b1.xs[0], p.xs[0]);
    b.join(b2.xs[0], p.xs[0]);
    // Read as a row: no card of its own.
    b.hush(b.name::<Pure>(b1.xs[1], "b₁ up"));
    let [b21, b22] = b2.xs;
    b.name::<Pure>(b21, "b₂ across");
    b.named(b22, B2_UP);
    let [px, py] = p.xs;
    b.name::<Pure>(px, "p across");
    b.named(py, P_UP);
    let [c1, c2] = coordinates(&b, b1, b2, p);
    b.named(c1, C1);
    b.named(c2, C2);
    b.root(c1);
    b.finish()
}

/// b₁, b₂ and p now, apart from the form.
fn vectors(run: &Run) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (l2, g, r) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let b1 = [B1.0 * B1.1.cos(), B1.0 * B1.1.sin()];
    let b2 = [l2 * (B1.1 + g).cos(), l2 * (B1.1 + g).sin()];
    let th = TAU * P_TURN * run.t() + P_START;
    (b1, b2, [r * th.cos(), r * th.sin()])
}

/// c₁ and c₂ by Cramer's rule, apart from elimination.
fn cramer(run: &Run) -> [f64; 2] {
    let (b1, b2, p) = vectors(run);
    let d = b1[0] * b2[1] - b2[0] * b1[1];
    [
        (p[0] * b2[1] - b2[0] * p[1]) / d,
        (b1[0] * p[1] - p[0] * b1[1]) / d,
    ]
}

/// c₁b₁ + c₂b₂ from the form's c₁ and c₂: the basis is the standard one turned by α₁,
/// stretched by |b₁| across and |b₂|·sin γ up and sheared by |b₂|·cos γ/|b₁| (the linear
/// map's own law), acting on (c₁, c₂).
fn rebuilt(run: &Run) -> [f64; 2] {
    let (l2, g) = (run.get_param(0), run.get_param(1));
    let m = map_of(B1.1, B1.0, l2 * g.sin(), l2 * g.cos() / B1.0);
    act(m, [val(run, "c₁"), val(run, "c₂")])
}

fn basis_rows(run: &Run) -> Vec<Observable> {
    let (_, _, p) = vectors(run);
    let [c1, c2] = cramer(run);
    let [q1, q2] = rebuilt(run);
    vec![
        Row::new("c₁b₁ + c₂b₂, across", pure(q1))
            .against(pure(p[0]))
            .row(),
        Row::new("c₁b₁ + c₂b₂, up", pure(q2))
            .against(pure(p[1]))
            .row(),
        Row::new("c₁", run.q(C1)).against(pure(c1)).row(),
        Row::new("c₂", run.q(C2)).against(pure(c2)).row(),
        Row::new("b₁ up", pure(val(run, "b₁ up")))
            .against(pure(B1.0 * B1.1.sin()))
            .row(),
    ]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 3.);

fn basis_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let (b1, b2, _) = vectors(run);
    let at = |c1: f64, c2: f64| [c1 * b1[0] + c2 * b2[0], c1 * b1[1] + c2 * b2[1]];
    // The basis's own grid: the points with a whole c₁, and with a whole c₂.
    for k in -3..=3 {
        let k = f64::from(k);
        let alpha = if k == 0. { 0.8 } else { 0.35 };
        pl.line(stage, at(k, -3.), at(k, 3.), ink::COOL, alpha);
        pl.line(stage, at(-3., k), at(3., k), ink::VIOLET, alpha);
    }
    let (c1, c2) = (val(run, "c₁"), val(run, "c₂"));
    let p = [val(run, "p across"), val(run, "p up")];
    let first = at(c1, 0.);
    pl.arrow(stage, [0., 0.], first, ink::VIOLET, 0.0035);
    pl.arrow(stage, first, at(c1, c2), ink::COOL, 0.0035);
    pl.arrow(stage, [0., 0.], b1, ink::VIOLET, 0.006);
    pl.arrow(stage, [0., 0.], b2, ink::COOL, 0.006);
    stage.tag(
        pl.to(b1.map(|x| x * 1.25)),
        "b₁",
        ink::VIOLET,
        Anchor::Middle,
    );
    stage.tag(pl.to(b2.map(|x| x * 1.25)), "b₂", ink::COOL, Anchor::Middle);
    stage.disc(pl.to(p), 0.012, ink::GOLD, 1., 0.8);
    stage.tag(
        [pl.to(p)[0] + 0.02, pl.to(p)[1] - 0.03],
        format!("p = {}·b₁ + {}·b₂", crate::short(c1), crate::short(c2)),
        ink::GOLD,
        Anchor::Start,
    );
}

fn basis_plot(run: &Run) -> Plot {
    let traced = run.paired_history(C1, C2);
    let reach = traced
        .iter()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(1., f64::max)
        * 1.15;
    Plot {
        x: Axis::new("c₁", -reach, reach),
        y: Axis::new("c₂", -reach, reach),
        series: vec![
            Series::measured("p in the basis", Trace::Line, traced, ink::GOLD),
            Series::theory("Cramer's rule now", Trace::Dots, vec![cramer(run)]),
        ],
    }
}

fn basis_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let (b1, b2, _) = vectors(run);
    let (c1, c2) = (val(run, "c₁"), val(run, "c₂"));
    let first = [c1 * b1[0], c1 * b1[1]];
    let p = [val(run, "p across"), val(run, "p up")];
    algebra::places(
        run,
        &[
            C1.at(pl.to(first.map(|x| x / 2.))),
            C2.at(pl.to([first[0] + c2 * b2[0] / 2., first[1] + c2 * b2[1] / 2.])),
            B2_UP.at(pl.to(b2)),
            P_UP.at(pl.to([p[0], 0.])),
        ],
    )
}

pub static BASIS_SPEC: Spec =
    Spec::new(basis_form, basis_rows, basis_draw, basis_plot, basis_places);

pub const BASIS: Lens = Lens {
    params: BASIS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("basis", |_| formed(&BASIS_SPEC, BASIS_PARAMS))
};
