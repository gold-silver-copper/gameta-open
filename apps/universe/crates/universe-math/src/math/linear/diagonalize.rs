use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::linear::{acting, eigen_of, inverse, product_in, toward};
use crate::math::number::{formed, to_the};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const FIRST_EIGENVALUE: Slider<Pure> =
    Slider::new(0, Range::new("first eigenvalue", 0.5, 1.3, 1.15).sym("λ₁"));
const SECOND_EIGENVALUE: Slider<Pure> =
    Slider::new(1, Range::new("second eigenvalue", 0.3, 1.2, 0.6).sym("λ₂"));
const ANGLE_OF_E: Slider<Radian> =
    Slider::new(2, Range::new("angle of e₁", -1.5, 1.5, 0.3).sym("θ"));
const ANGLE_FROM_E_TO_E: Slider<Radian> =
    Slider::new(3, Range::new("angle from e₁ to e₂", 0.4, 2.7, 1.).sym("γ"));
const POWER: Slider<Pure> = Slider::new(4, Range::new("power", 0., 12., 4.).whole().sym("n"));

pub(crate) const DIAG_PARAMS: &[Param] = &[
    FIRST_EIGENVALUE.param,
    SECOND_EIGENVALUE.param,
    ANGLE_OF_E.param,
    ANGLE_FROM_E_TO_E.param,
    POWER.param,
];

const LAMBDA_1N: Letter<Pure> = Letter::new("λ₁ⁿ");
const LAMBDA_2N: Letter<Pure> = Letter::new("λ₂ⁿ");
const C1: Letter<Pure> = Letter::new("c₁");
const C2: Letter<Pure> = Letter::new("c₂");
const ANV: Letter<Pure> = Letter::new("Aⁿv");
const A: Letter<Pure> = Letter::new("A");
const P: Letter<Pure> = Letter::new("P");

/// Turns a second of the vector the powers act on.
const TURN: f64 = 0.05;

/// Aⁿ on `v` for A = P·D·P⁻¹, P's columns the eigenvectors and D = diag(λ₁, λ₂): v's numbers
/// in the eigenvectors, c = P⁻¹v (P⁻¹ by the inverse's own law, acting by the matrix's), each
/// multiplied by its λⁿ (the power's own law), and the eigenvectors taken that much: Aⁿv =
/// c₁λ₁ⁿe₁ + c₂λ₂ⁿe₂. P⁻¹, c, the two powers and Aⁿv. The lens and its entry both compute
/// through it.
fn by_eigen<'b>(
    b: &'b Build<Pure>,
    pm: Matrix<'b, One, 2, 2>,
    lambda: [N<'b, One>; 2],
    n: N<'b, One>,
    v: Vector<'b, One, 2>,
) -> Diagonal<'b> {
    let pinv = inverse(b, pm);
    let c = acting(b, pinv, v);
    let [l1, l2] = lambda;
    let l1n = to_the(b, l1, n);
    let l2n = to_the(b, l2, n);
    b.join(l2n, l1n);
    let [e1, e2] = pm.transpose().row_vectors();
    let [c1, c2] = c.xs;
    let anv = e1.scale(c1 * l1n) + e2.scale(c2 * l2n);
    Diagonal {
        pinv,
        c: c.xs,
        powers: [l1n, l2n],
        anv,
    }
}

/// The steps of [`by_eigen`].
struct Diagonal<'b> {
    pinv: Matrix<'b, One, 2, 2>,
    c: [N<'b, One>; 2],
    powers: [N<'b, One>; 2],
    anv: Vector<'b, One, 2>,
}

/// Diagonalizing's own law, as a part of another lens's form: Aⁿv for A with the eigenvectors
/// the columns of `pm` and the eigenvalues `lambda`, by v's numbers in the eigenvectors each
/// multiplied by its λⁿ, marked there as this lens (its components taken away together).
pub fn power_by_eigen<'b>(
    b: &'b Build<Pure>,
    pm: Matrix<'b, One, 2, 2>,
    lambda: [N<'b, One>; 2],
    n: N<'b, One>,
    v: Vector<'b, One, 2>,
) -> Vector<'b, One, 2> {
    let xs = b.entry("diagonalize", || {
        let xs = by_eigen(b, pm, lambda, n, v).anv.xs;
        marked_as_one(b, &xs, "Aⁿv by the eigenvalues", "diagonalize");
        xs
    });
    Vector::new(b, xs)
}

/// [`power_by_eigen`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let k = |x: f64| b.number(x);
    let pm = Matrix::new(&b, [[k(1.), k(1.)], [k(0.), k(1.)]]);
    power_by_eigen(
        &b,
        pm,
        [k(2.), k(0.5)],
        k(3.),
        Vector::new(&b, [k(1.), k(1.)]),
    );
    b.finish()
}

/// Diagonalizing as a form: the eigenvectors e₁ at θ and e₂ at θ + γ (by the vector's own
/// law), the columns of P (a typed 2 by 2), D = diag(λ₁, λ₂) and A = P·D·P⁻¹ (P⁻¹ by the
/// inverse's own law, the products by the matrix product's); then Aⁿ on v turning: v's
/// numbers in the eigenvectors, c = P⁻¹v, each multiplied by its λⁿ, and the eigenvectors
/// taken that much: Aⁿv = c₁λ₁ⁿe₁ + c₂λ₂ⁿe₂.
pub fn diagonalize_form() -> Form {
    let b = Build::<Pure>::new();
    let l1 = b.param::<Pure>(0, "λ₁");
    let l2 = b.param::<Pure>(1, "λ₂");
    let th = b.param::<Radian>(2, "θ");
    let gamma = b.param::<Radian>(3, "γ");
    let n = b.param::<Pure>(4, "n");
    let th2 = th + gamma;
    let one = b.number(1.);
    let e1 = toward(&b, one, th);
    let e2 = toward(&b, one, th2);
    let t = b.t();
    let w = b.constant::<Pure>(TAU * TURN, "ω");
    let wt = b.name::<Pure>(w * t + b.constant::<Pure>(V_START, "θ₀"), "ωt");
    b.hush(wt);
    let v = toward(&b, one, wt);
    b.join(e1.xs[0], v.xs[0]);
    b.join(e2.xs[0], v.xs[0]);
    let [p11, p21] = e1.xs;
    let [p12, p22] = e2.xs;
    let pm = Matrix::new(&b, [[p11, p12], [p21, p22]]).shown::<Pure, Pure>(&b, "P");
    let steps = by_eigen(&b, pm, [l1, l2], n, v);
    let zero = || b.zero::<crate::units::One>();
    let d = Matrix::new(&b, [[l1, zero()], [zero(), l2]]);
    let pd = product_in(&b, pm, d);
    let a = product_in(&b, pd, steps.pinv);
    b.join(a.rows[0][0], pd.rows[0][0]);
    let names = [["a₁₁", "a₁₂"], ["a₂₁", "a₂₂"]];
    for (row, nr) in a.rows.iter().zip(names) {
        for (e, nm) in row.iter().zip(nr) {
            b.hush(b.name::<Pure>(*e, nm));
        }
    }
    a.shown::<Pure, Pure>(&b, "A");
    let [c1, c2] = steps.c;
    b.named(c1, C1);
    b.named(c2, C2);
    let [l1n, l2n] = steps.powers;
    b.named(l1n, LAMBDA_1N);
    b.named(l2n, LAMBDA_2N);
    let anv = steps.anv;
    let [r1, r2] = anv.xs;
    b.hush(b.name::<Pure>(r1, "(Aⁿv)₁"));
    b.hush(b.name::<Pure>(r2, "(Aⁿv)₂"));
    anv.shown::<Pure, Pure>(&b, "Aⁿv");
    b.root(r1);
    b.finish()
}

/// v's start, rad.
const V_START: f64 = 0.4;

/// v now, apart from the form.
fn v_now(run: &Run) -> [f64; 2] {
    let th = TAU * TURN * run.t() + V_START;
    [th.cos(), th.sin()]
}

/// P⁻¹, the eigenvectors' matrix undone, apart from the form.
fn p_inverse(run: &Run) -> [[f64; 2]; 2] {
    let (th, g) = (run.get_param(2), run.get_param(3));
    let (e1, e2) = ([th.cos(), th.sin()], [(th + g).cos(), (th + g).sin()]);
    let det = e1[0] * e2[1] - e2[0] * e1[1];
    [[e2[1] / det, -e2[0] / det], [-e1[1] / det, e1[0] / det]]
}

/// A from its eigenvalues and eigenvectors, apart from the form.
fn a_of(run: &Run) -> [[f64; 2]; 2] {
    let p = |i: usize| run.get_param(i);
    let (l1, l2, th, g) = (p(0), p(1), p(2), p(3));
    let (e1, e2) = ([th.cos(), th.sin()], [(th + g).cos(), (th + g).sin()]);
    let inv = p_inverse(run);
    let pd = [[e1[0] * l1, e2[0] * l2], [e1[1] * l1, e2[1] * l2]];
    let mut out = [[0.; 2]; 2];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, e) in row.iter_mut().enumerate() {
            *e = (0..2)
                .map(|k| {
                    pd.get(i).and_then(|r| r.get(k)).copied().unwrap_or(0.)
                        * inv.get(k).and_then(|r| r.get(j)).copied().unwrap_or(0.)
                })
                .sum();
        }
    }
    out
}

/// Aⁿv by n steps of A, one after another: no eigenvalues used.
fn stepped(run: &Run) -> [f64; 2] {
    let [[a11, a12], [a21, a22]] = a_of(run);
    let mut v = v_now(run);
    for _ in 0..run.get_param(4).round().max(0.) as usize {
        let [x, y] = v;
        v = [a11 * x + a12 * y, a21 * x + a22 * y];
    }
    v
}

fn diag_rows(run: &Run) -> Vec<Observable> {
    let want = stepped(run);
    let mut out = vec![
        Row::new("(Aⁿv)₁", run.q(Letter::<Pure>::new("(Aⁿv)₁")))
            .against(pure(want[0]))
            .row(),
        Row::new("(Aⁿv)₂", run.q(Letter::<Pure>::new("(Aⁿv)₂")))
            .against(pure(want[1]))
            .row(),
        Row::new("A's larger eigenvalue, by its law", pure(larger(run)))
            .against(pure(run.get_param(0).max(run.get_param(1))))
            .row(),
    ];
    // v's numbers in the eigenvectors, c = P⁻¹v, each eigenvalue's n-th power, and A, all
    // apart from the form.
    let [[i11, i12], [i21, i22]] = p_inverse(run);
    let v = v_now(run);
    let n = run.get_param(4).round().max(0.) as usize;
    let power = |l: f64| (0..n).fold(1., |p, _| p * l);
    let [[a11, a12], [a21, a22]] = a_of(run);
    out.extend([
        Row::new("c₁", run.q(C1))
            .against(pure(i11 * v[0] + i12 * v[1]))
            .row(),
        Row::new("c₂", run.q(C2))
            .against(pure(i21 * v[0] + i22 * v[1]))
            .row(),
        Row::new("λ₁ⁿ", run.q(LAMBDA_1N))
            .against(pure(power(run.get_param(0))))
            .row(),
        Row::new("λ₂ⁿ", run.q(LAMBDA_2N))
            .against(pure(power(run.get_param(1))))
            .row(),
    ]);
    for (name, law) in [("a₁₁", a11), ("a₁₂", a12), ("a₂₁", a21), ("a₂₂", a22)] {
        out.push(
            Row::new(name, pure(val(run, name)))
                .against(pure(law))
                .row(),
        );
    }
    out
}

/// The larger eigenvalue of the form's A, by the eigenvalues' own law.
fn larger(run: &Run) -> f64 {
    let a = [["a₁₁", "a₁₂"], ["a₂₁", "a₂₂"]].map(|r| r.map(|n| val(run, n)));
    let [first, _] = eigen_of(a);
    first[0]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 3.);

fn diag_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let p = |i: usize| run.get_param(i);
    let (th, g) = (p(2), p(3));
    let e1 = [th.cos(), th.sin()];
    let e2 = [(th + g).cos(), (th + g).sin()];
    for (e, color, name) in [(e1, ink::GOLD, "e₁"), (e2, ink::GREEN, "e₂")] {
        pl.line(
            stage,
            [-3. * e[0], -3. * e[1]],
            [3. * e[0], 3. * e[1]],
            color,
            0.45,
        );
        pl.arrow(stage, [0., 0.], e, color, 0.004);
        stage.tag(pl.to(e.map(|x| x * 1.25)), name, color, Anchor::Middle);
    }
    let c1 = val(run, "c₁");
    let (l1n, l2n) = (val(run, "λ₁ⁿ"), val(run, "λ₂ⁿ"));
    // The circle and its image under Aⁿ: each point's two numbers times their λⁿ.
    let det = e1[0] * e2[1] - e2[0] * e1[1];
    let image: Vec<[f64; 2]> = unit_circle()
        .map(|v| {
            let (k1, k2) = (
                (e2[1] * v[0] - e2[0] * v[1]) / det * l1n,
                (e1[0] * v[1] - e1[1] * v[0]) / det * l2n,
            );
            [k1 * e1[0] + k2 * e2[0], k1 * e1[1] + k2 * e2[1]]
        })
        .collect();
    pl.circle(stage, 1., ink::DIM, 0.0014);
    pl.path(stage, &image, ink::VIOLET, 0.0016);
    let v = v_now(run);
    pl.arrow(stage, [0., 0.], v, ink::INK, 0.003);
    let first = [c1 * l1n * e1[0], c1 * l1n * e1[1]];
    let end = [val(run, "(Aⁿv)₁"), val(run, "(Aⁿv)₂")];
    pl.arrow(stage, [0., 0.], first, ink::GOLD, 0.0035);
    pl.arrow(stage, first, end, ink::GREEN, 0.0035);
    stage.disc(pl.to(end), 0.012, ink::VIOLET, 1., 0.8);
    stage.tag(
        [pl.to(end)[0] + 0.02, pl.to(end)[1] - 0.03],
        format!("A^{}·v", p(4).round()),
        ink::VIOLET,
        Anchor::Start,
    );
}

fn diag_plot(run: &Run) -> Plot {
    let (l1, l2) = (run.get_param(0), run.get_param(1));
    let n = run.get_param(4).round();
    let law1: Vec<[f64; 2]> = (0..=12).map(|k| [f64::from(k), l1.powi(k)]).collect();
    let law2: Vec<[f64; 2]> = (0..=12).map(|k| [f64::from(k), l2.powi(k)]).collect();
    Plot {
        x: Axis::new("power n", 0., 12.),
        y: Axis::fit("λⁿ", law1.iter().chain(&law2).map(|q| q[1])),
        series: vec![
            Series::theory("λ₁ⁿ", Trace::Line, law1).tinted(ink::GOLD),
            Series::theory("λ₂ⁿ", Trace::Line, law2).tinted(ink::GREEN),
            Series::measured(
                "now",
                Trace::Dots,
                vec![[n, val(run, "λ₁ⁿ")], [n, val(run, "λ₂ⁿ")]],
                ink::VIOLET,
            ),
        ],
    }
}

fn diag_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let th = run.get_param(2);
    let g = run.get_param(3);
    let e1 = [th.cos(), th.sin()];
    let e2 = [(th + g).cos(), (th + g).sin()];
    let end = [val(run, "(Aⁿv)₁"), val(run, "(Aⁿv)₂")];
    algebra::places(
        run,
        &[
            LAMBDA_1N.at(pl.to(e1.map(|x| x * 2.4))),
            LAMBDA_2N.at(pl.to(e2.map(|x| x * 2.4))),
            C1.at(pl.to(e1.map(|x| x * 0.6))),
            C2.at(pl.to(e2.map(|x| x * 0.6))),
            ANV.at(pl.to(end)),
            A.at(pl.to([2.6, 0.])),
            P.at(pl.to([-2.6, 0.])),
        ],
    )
}

pub static DIAGONALIZE_SPEC: Spec = Spec::new(
    diagonalize_form,
    diag_rows,
    diag_draw,
    diag_plot,
    diag_places,
);

pub const DIAGONALIZE: Lens = Lens {
    params: DIAG_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("diagonalize", |_| formed(&DIAGONALIZE_SPEC, DIAG_PARAMS))
};
