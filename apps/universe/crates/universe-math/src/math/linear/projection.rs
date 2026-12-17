use super::plane::Plane;
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::linear::{acting, dot, dot_of, in_basis, toward};
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{Dimension, One, Pure, Radian, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const ANGLE_OF_THE_LINE: Slider<Radian> =
    Slider::new(0, Range::new("angle of the line", -3., 3., 0.5).sym("θ"));
const LENGTH_OF_P: Slider<Pure> =
    Slider::new(1, Range::new("length of p", 0.5, 2.5, 2.).sym("|p|"));
const TURNS_A_SECOND_OF_P: Slider<Pure> = Slider::new(
    2,
    Range::new("turns a second of p", 0.02, 0.2, 0.05).sym("f"),
);

pub(crate) const PROJ_PARAMS: &[Param] = &[
    ANGLE_OF_THE_LINE.param,
    LENGTH_OF_P.param,
    TURNS_A_SECOND_OF_P.param,
];

const SHADOW_UP: Letter<Pure> = Letter::new("shadow, up");
const SHADOW_ACROSS: Letter<Pure> = Letter::new("shadow, across");
const LEFT_UP: Letter<Pure> = Letter::new("left, up");
const P_U: Letter<Pure> = Letter::new("p·u");
const P2: Letter<Pure> = Letter::new("p₂");
const PP_1: Letter<Pure> = Letter::new("(Pp)₁");
const PPP_1: Letter<Pure> = Letter::new("(PPp)₁");
const P_ALONG_THE_LINE_IN_THE_BASIS: Letter<Pure> = Letter::new("p along the line, in the basis");

/// Where p starts.
const P_START: f64 = 1.3;

/// `p`'s shadow on the line along the unit vector `u`: (p·u)·u, p·u by the dot product's own
/// law. p·u and the shadow. The projection's lens and its entry both compute through it.
fn shadow<'b, T: Unit, D: Dimension + Times<One, Out = D>, const K: usize>(
    b: &'b Build<T>,
    p: Vector<'b, D, K>,
    u: Vector<'b, One, K>,
) -> (N<'b, D>, Vector<'b, D, K>) {
    let pu = dot(b, p, u);
    let s = Vector::new(b, u.xs.map(|x| pu * x));
    (pu, s)
}

/// The projection's own law, as a part of another lens's form: `p`'s shadow on the line along
/// the unit vector `u`, (p·u)·u, marked there as this lens (its components taken away
/// together).
pub fn projected<'b, T: Unit, D: Dimension + Times<One, Out = D>, const K: usize>(
    b: &'b Build<T>,
    p: Vector<'b, D, K>,
    u: Vector<'b, One, K>,
) -> Vector<'b, D, K> {
    let xs = b.entry("projection", || {
        let (_, s) = shadow(b, p, u);
        marked_as_one(b, &s.xs, "the shadow on the line", "projection");
        s.xs
    });
    Vector::new(b, xs)
}

/// [`projected`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let v = |x: f64, y: f64| Vector::new(&b, [b.number(x), b.number(y)]);
    projected(&b, v(2., 1.), v(0.6, 0.8));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("projection");

/// The projection's own law, as a law called: `p`'s shadow on the line along `u` (any
/// length but 0), (p·u/u·u)·u, by the dot product's own law.
pub fn projection_of<const K: usize>(p: [f64; K], u: [f64; K]) -> [f64; K] {
    let k = dot_of(p, u) / dot_of(u, u);
    LAW.gives(u.map(|x| k * x))
}

/// Projection as a form: the line along u = (cos θ, sin θ), p turning, p = |p|·(cos(2πft +
/// 1.3), sin(2πft + 1.3)) (arrows by the vector's own law); p's shadow on the line (p·u)·u
/// (p·u by the dot product's own law), what is left square to it, p − (p·u)·u; p's
/// coordinates in the basis of u and the line square to it (by the basis's own law); and the
/// projection as a matrix P = u·uᵀ, on p and twice (by the matrix's own law).
pub fn projection_form() -> Form {
    let b = Build::<Pure>::new();
    let th = b.param::<Radian>(0, "θ");
    let len = b.param::<Pure>(1, "|p|");
    let f = b.param::<Pure>(2, "f");
    let u = toward(&b, b.number(1.), th);
    let [u1, u2] = u.xs;
    b.hush(b.name::<Pure>(u1, "u₁"));
    b.hush(b.name::<Pure>(u2, "u₂"));
    let t = b.t();
    let tau = b.constant::<Pure>(TAU, "2π");
    let phase = b.mul3(tau, f, t) + b.constant::<Pure>(P_START, "φ₀");
    let p = toward(&b, len, phase);
    b.join(p.xs[0], u1);
    let [p1, p2] = p.xs;
    b.name::<Pure>(p1, "p₁");
    b.named(p2, P2);
    let (pu, proj) = shadow(&b, p, u);
    b.named(pu, P_U);
    let [s1, s2] = proj.xs;
    b.named(s1, SHADOW_ACROSS);
    b.named(s2, SHADOW_UP);
    let [r1, r2] = (p - proj).xs;
    b.name::<Pure>(r1, "left, across");
    b.named(r2, LEFT_UP);
    let square = Vector::new(&b, [-u2, u1]);
    let [c1, _] = in_basis(&b, u, square, p);
    // A check, read as a row: no card of its own.
    b.hush(b.named(c1, P_ALONG_THE_LINE_IN_THE_BASIS));
    let pm = Matrix::new(&b, [[u1 * u1, u1 * u2], [u2 * u1, u2 * u2]]);
    let pp = acting(&b, pm, p);
    let [pp1, _] = pp.xs;
    b.named(pp1, PP_1);
    let [ppp1, ppp2] = acting(&b, pm, pp).xs;
    b.join(ppp1, pp1);
    b.named(ppp1, PPP_1);
    // Read as a row: no card of its own.
    b.hush(b.name::<Pure>(ppp2, "(PPp)₂"));
    b.root(s1);
    b.finish()
}

/// p's angle now, apart from the form.
fn p_angle(run: &Run) -> f64 {
    TAU * run.get_param(2) * run.t() + P_START
}

fn proj_rows(run: &Run) -> Vec<Observable> {
    let (th, len) = (run.get_param(0), run.get_param(1));
    // The shadow is |p|·cos of the angle between, along the line.
    let along = len * (p_angle(run) - th).cos();
    let (s, l) = (
        [val(run, "shadow, across"), val(run, "shadow, up")],
        [val(run, "left, across"), val(run, "left, up")],
    );
    vec![
        Row::new("shadow, across", pure(s[0]))
            .against(pure(along * th.cos()))
            .row(),
        Row::new("shadow, up", pure(s[1]))
            .against(pure(along * th.sin()))
            .row(),
        Row::new(
            "|shadow|² + |left|²",
            pure(s[0] * s[0] + s[1] * s[1] + l[0] * l[0] + l[1] * l[1]),
        )
        .against(pure(len * len))
        .row(),
        Row::new(
            "p along the line, in the basis",
            run.q(P_ALONG_THE_LINE_IN_THE_BASIS),
        )
        .against(pure(along))
        .row(),
        Row::new("(PPp)₁", run.q(PPP_1))
            .against(pure(along * th.cos()))
            .row(),
        Row::new("(PPp)₂", pure(val(run, "(PPp)₂")))
            .against(pure(along * th.sin()))
            .row(),
    ]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 2.7);

fn proj_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let th = run.get_param(0);
    let u = [th.cos(), th.sin()];
    pl.line(
        stage,
        [-2.7 * u[0], -2.7 * u[1]],
        [2.7 * u[0], 2.7 * u[1]],
        ink::VIOLET,
        0.8,
    );
    let p = [val(run, "p₁"), val(run, "p₂")];
    let s = [val(run, "shadow, across"), val(run, "shadow, up")];
    let len = run.get_param(1);
    pl.circle(stage, len, ink::DIM, 0.0012);
    pl.arrow(stage, [0., 0.], s, ink::VIOLET, 0.0055);
    pl.arrow(stage, s, p, ink::COOL, 0.0035);
    pl.arrow(stage, [0., 0.], p, ink::GOLD, 0.0045);
    // The square corner where what is left meets the line.
    let lv = [p[0] - s[0], p[1] - s[1]];
    let ll = lv[0].hypot(lv[1]);
    if ll > 0.25 && s[0].hypot(s[1]) > 0.25 {
        let n = [lv[0] / ll * 0.18, lv[1] / ll * 0.18];
        // A step back along the line, toward the origin.
        let b2 = if s[0] * u[0] + s[1] * u[1] >= 0. {
            [-u[0] * 0.18, -u[1] * 0.18]
        } else {
            [u[0] * 0.18, u[1] * 0.18]
        };
        let c1 = [s[0] + b2[0], s[1] + b2[1]];
        let c2 = [c1[0] + n[0], c1[1] + n[1]];
        let c3 = [s[0] + n[0], s[1] + n[1]];
        pl.line(stage, c1, c2, ink::MUTED, 0.8);
        pl.line(stage, c2, c3, ink::MUTED, 0.8);
    }
    stage.tag(pl.to(p.map(|v| v * 1.12)), "p", ink::GOLD, Anchor::Middle);
    stage.tag(
        pl.to([2.5 * u[0], 2.5 * u[1]]),
        format!("p·u = {}", crate::short(val(run, "p·u"))),
        ink::VIOLET,
        Anchor::Middle,
    );
}

fn proj_plot(run: &Run) -> Plot {
    let pu = run.history_of(P_U);
    let (th, len, f) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let law: Vec<[f64; 2]> = pu
        .iter()
        .map(|q| [q[0], len * (TAU * f * q[0] + P_START - th).cos()])
        .collect();
    let t1 = pu.last().map_or(1., |q| q[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("p·u", -2.8, 2.8),
        series: vec![
            Series::measured("p₁u₁ + p₂u₂", Trace::Line, pu, ink::VIOLET),
            Series::theory("|p|·cos", Trace::Line, law),
        ],
    }
}

fn proj_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let p = [val(run, "p₁"), val(run, "p₂")];
    let s = [val(run, "shadow, across"), val(run, "shadow, up")];
    let th = run.get_param(0);
    algebra::places(
        run,
        &[
            SHADOW_UP.at(pl.to(s)),
            SHADOW_ACROSS.at(pl.to(s.map(|v| v * 0.5))),
            LEFT_UP.at(pl.to([(p[0] + s[0]) / 2., (p[1] + s[1]) / 2.])),
            P_U.at(pl.to([2.2 * th.cos(), 2.2 * th.sin()])),
            P2.at(pl.to(p)),
            PP_1.at(pl.to([s[0], 0.])),
            PPP_1.at(pl.to([0., s[1]])),
            P_ALONG_THE_LINE_IN_THE_BASIS.at([1.3, 0.9]),
        ],
    )
}

pub static PROJECTION_SPEC: Spec = Spec::new(
    projection_form,
    proj_rows,
    proj_draw,
    proj_plot,
    proj_places,
);

pub const PROJECTION: Lens = Lens {
    params: PROJ_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("projection", |_| formed(&PROJECTION_SPEC, PROJ_PARAMS))
};
