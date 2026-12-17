use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, Run, Spec, Vector};
use crate::math::algebra::solve_pair;
use crate::math::linear::{added, sum_of_arrows, toward};
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{Dimension, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const ROW_1_COLUMN_1: Slider<Pure> =
    Slider::new(0, Range::new("row 1, column 1", -2., 2., 1.5).sym("a"));
const ROW_1_COLUMN_2: Slider<Pure> =
    Slider::new(1, Range::new("row 1, column 2", -2., 2., 0.5).sym("b"));
const ROW_2_COLUMN_1: Slider<Pure> =
    Slider::new(2, Range::new("row 2, column 1", -2., 2., -0.4).sym("c"));
const ROW_2_COLUMN_2: Slider<Pure> =
    Slider::new(3, Range::new("row 2, column 2", -2., 2., 1.).sym("d"));

pub(crate) const MATRIX_PARAMS: &[Param] = &[
    ROW_1_COLUMN_1.param,
    ROW_1_COLUMN_2.param,
    ROW_2_COLUMN_1.param,
    ROW_2_COLUMN_2.param,
];

const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const THETA: Letter<Pure> = Letter::new("θ");
const X_A: Letter<Pure> = Letter::new("x·a");
const Y_B: Letter<Pure> = Letter::new("y·b");
const AV_1: Letter<Pure> = Letter::new("(Av)₁");
const AV_2: Letter<Pure> = Letter::new("(Av)₂");
const A_ENTRY: Letter<Pure> = Letter::new("a");
const B_ENTRY: Letter<Pure> = Letter::new("b");
const C_ENTRY: Letter<Pure> = Letter::new("c");
const D_ENTRY: Letter<Pure> = Letter::new("d");

/// Turns a second of the vector the matrix acts on.
const TURN: f64 = 0.08;

/// The scaled columns of a matrix acting, and what they add to.
type Acted<'b, D, const R: usize> = (Vec<Vector<'b, D, R>>, Vector<'b, D, R>);

/// `m` acting on `v`: each column scaled by v's component and the columns added head to tail
/// by the vector sum's own law; the scaled columns, and Av. The matrix's lens and its entry
/// both compute through it.
fn act<'b, T: Unit, D, E, const R: usize, const C: usize>(
    b: &'b Build<T>,
    m: Matrix<'b, D, R, C>,
    v: Vector<'b, E, C>,
) -> Acted<'b, <D as Times<E>>::Out, R>
where
    D: Dimension + Times<E>,
{
    let scaled: Vec<_> = m
        .transpose()
        .row_vectors()
        .into_iter()
        .zip(v.xs)
        .map(|(col, x)| col.scale(x))
        .collect();
    let sum = match scaled.split_first() {
        Some((first, rest)) => added(b, *first, rest),
        None => Vector::new(b, std::array::from_fn(|_| b.zero())),
    };
    (scaled, sum)
}

/// The matrix's own law, as a part of another lens's form: `m` acting on `v`, its columns
/// scaled by v's components and added head to tail, marked there as this lens (Av's
/// components taken away together).
pub fn acting<'b, T: Unit, D, E, const R: usize, const C: usize>(
    b: &'b Build<T>,
    m: Matrix<'b, D, R, C>,
    v: Vector<'b, E, C>,
) -> Vector<'b, <D as Times<E>>::Out, R>
where
    D: Dimension + Times<E>,
{
    b.entry("matrix", || {
        let (_, av) = act(b, m, v);
        marked_as_one(b, &av.xs, "the matrix acting", "matrix");
        av
    })
}

/// [`acting`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    let m = Matrix::new(&b, [[n(1.), n(2.)], [n(3.), n(4.)]]);
    acting(&b, m, Vector::new(&b, [n(1.), n(1.)]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("matrix");

/// The matrix's own law, as a law called: `m` acting on `v`, its columns scaled by v's
/// components and added head to tail by the vector sum's own law.
pub fn act_on<const R: usize, const C: usize>(m: [[f64; C]; R], v: [f64; C]) -> [f64; R] {
    let cols: Vec<[f64; R]> = (0..C)
        .map(|j| {
            let x = v.get(j).copied().unwrap_or(0.);
            m.map(|row| row.get(j).copied().unwrap_or(0.) * x)
        })
        .collect();
    LAW.gives(sum_of_arrows(&cols))
}

/// A matrix acting on a vector, as a form: A = [[a, b], [c, d]] (a typed 2 by 2), v = (x, y)
/// = (cos θ, sin θ) turning round the circle (by the vector's own law), θ = 2π·0.08·t; Av =
/// x·(first column) + y·(second column), the columns scaled and added head to tail by the
/// vector sum's own law.
pub fn matrix_form() -> Form {
    let b = Build::<Pure>::new();
    let p = |i: usize, name: &'static str| b.param::<Pure>(i, name);
    let m = Matrix::new(&b, [[p(0, "a"), p(1, "b")], [p(2, "c"), p(3, "d")]]);
    let t = b.t();
    let tau = b.constant::<Pure>(TAU, "2π");
    let turn = b.constant::<Pure>(TURN, "turns a second");
    let th = b.named(b.mul3(tau, turn, t), THETA);
    let v = toward(&b, b.number(1.), th);
    let [x, y] = v.xs;
    b.named(x, X);
    b.named(y, Y);
    let (scaled, av) = act(&b, m, v);
    for (col, names) in scaled.iter().zip([["x·a", "x·c"], ["y·b", "y·d"]]) {
        for (n, name) in col.xs.iter().zip(names) {
            b.name::<Pure>(*n, name);
        }
    }
    let [r1, r2] = av.xs;
    b.named(r1, AV_1);
    b.named(r2, AV_2);
    b.root(r2);
    b.finish()
}

/// The entries as set.
fn entries(run: &Run) -> [f64; 4] {
    [0, 1, 2, 3].map(|i| run.get_param(i))
}

/// Av by rows, apart from the form: each row's dot product with v at time `t`.
fn law(run: &Run, t: f64) -> [f64; 2] {
    let [a, b, c, d] = entries(run);
    let th = TAU * TURN * t;
    let (x, y) = (th.cos(), th.sin());
    [a * x + b * y, c * x + d * y]
}

/// v again from Av, as the two unknowns of the two equations A·v = Av (the linear system's own
/// law), its across.
fn v_back(run: &Run) -> f64 {
    let av = [val(run, "(Av)₁"), val(run, "(Av)₂")];
    let [a, b, c, d] = entries(run);
    solve_pair([[a, b], [c, d]], av).map_or(0., |v| v[0])
}

fn mat_rows(run: &Run) -> Vec<Observable> {
    let [l1, l2] = law(run, run.t());
    vec![
        Row::new("x back from Av, two equations", pure(v_back(run)))
            .against(pure(val(run, "x")))
            .row(),
        Row::new("(Av)₁", run.q(AV_1)).against(pure(l1)).row(),
        Row::new("(Av)₂", run.q(AV_2)).against(pure(l2)).row(),
        Row::new("x", run.q(X)).row(),
        Row::new("y", run.q(Y)).row(),
    ]
}

/// The plane, fitted to the circle's image.
fn plane(run: &Run) -> Plane {
    let reach = ellipse(run)
        .iter()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(1., f64::max);
    Plane::new([0.8, 0.6], 0.36, reach * 1.1)
}

/// The circle's image under the matrix, from its entries.
fn ellipse(run: &Run) -> Vec<[f64; 2]> {
    let [a, b, c, d] = entries(run);
    unit_circle()
        .map(|[x, y]| [a * x + b * y, c * x + d * y])
        .collect()
}

fn mat_draw(run: &Run, stage: &mut Stage) {
    let p = plane(run);
    p.grid(stage);
    let [a, b, c, d] = entries(run);
    let (x, y) = (val(run, "x"), val(run, "y"));
    let s1 = [val(run, "x·a"), val(run, "x·c")];
    let av = [val(run, "(Av)₁"), val(run, "(Av)₂")];
    p.circle(stage, 1., ink::DIM, 0.0016);
    p.path(stage, &ellipse(run), ink::GOLD, 0.0014);
    // The columns, faint; v; then x of the first and y of the second, head to tail.
    p.line(stage, [0., 0.], [a, c], ink::VIOLET, 0.45);
    p.line(stage, [0., 0.], [b, d], ink::COOL, 0.45);
    stage.tag(p.to([a, c]), "column 1", ink::VIOLET, Anchor::Middle);
    stage.tag(p.to([b, d]), "column 2", ink::COOL, Anchor::Middle);
    p.arrow(stage, [0., 0.], [x, y], ink::INK, 0.003);
    stage.tag(p.to([x * 1.25, y * 1.25]), "v", ink::INK, Anchor::Middle);
    p.arrow(stage, [0., 0.], s1, ink::VIOLET, 0.0035);
    p.arrow(stage, s1, av, ink::COOL, 0.0035);
    p.arrow(stage, [0., 0.], av, ink::GOLD, 0.0048);
    stage.tag(
        p.to([av[0] * 1.12, av[1] * 1.12]),
        "Av",
        ink::GOLD,
        Anchor::Middle,
    );
    // The table, times v, makes Av, along the top.
    let col = |j: usize| 0.4 + j as f32 * 0.15;
    let row = |i: usize| 0.07 + i as f32 * 0.08;
    let bracket = |stage: &mut Stage, x0: f32, x1: f32| {
        for (x, s) in [(x0, 1f32), (x1, -1.)] {
            stage.line([x, 0.02], [x, 0.17], 0.0018, ink::MUTED, 0.9, 0.);
            stage.line(
                [x, 0.02],
                [x + s * 0.015, 0.02],
                0.0018,
                ink::MUTED,
                0.9,
                0.,
            );
            stage.line(
                [x, 0.17],
                [x + s * 0.015, 0.17],
                0.0018,
                ink::MUTED,
                0.9,
                0.,
            );
        }
    };
    bracket(stage, col(0) - 0.07, col(1) + 0.07);
    for (i, r) in [[a, b], [c, d]].iter().enumerate() {
        for (j, v) in r.iter().enumerate() {
            let color = if j == 0 { ink::VIOLET } else { ink::COOL };
            stage.tag([col(j), row(i)], crate::short(*v), color, Anchor::Middle);
        }
    }
    bracket(stage, col(2) - 0.06, col(2) + 0.06);
    for (i, v) in [x, y].iter().enumerate() {
        stage.tag([col(2), row(i)], crate::short(*v), ink::INK, Anchor::Middle);
    }
    stage.tag([col(3), 0.11], "=", ink::MUTED, Anchor::Middle);
    bracket(stage, col(4) - 0.06, col(4) + 0.06);
    for (i, v) in av.iter().enumerate() {
        stage.tag(
            [col(4), row(i)],
            crate::short(*v),
            ink::GOLD,
            Anchor::Middle,
        );
    }
}

fn mat_plot(run: &Run) -> Plot {
    let traced = run.paired_history(AV_1, AV_2);
    let reach = ellipse(run)
        .iter()
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(1., f64::max)
        * 1.15;
    Plot {
        x: Axis::new("(Av)₁", -reach, reach),
        y: Axis::new("(Av)₂", -reach, reach),
        series: vec![
            Series::measured("Av, as it turns", Trace::Line, traced, ink::GOLD),
            Series::theory("rows times v", Trace::Line, ellipse(run)),
        ],
    }
}

fn mat_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = plane(run);
    let (x, y) = (val(run, "x"), val(run, "y"));
    let s1 = [val(run, "x·a"), val(run, "x·c")];
    let av = [val(run, "(Av)₁"), val(run, "(Av)₂")];
    let mid = |a: [f64; 2], b: [f64; 2]| p.to([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]);
    algebra::places(
        run,
        &[
            X.at(p.to([x, 0.])),
            Y.at(p.to([0., y])),
            THETA.at(p.to([x * 0.5, y * 0.5])),
            X_A.at(mid([0., 0.], s1)),
            Y_B.at(mid(s1, av)),
            AV_1.at(p.to([av[0], 0.])),
            AV_2.at(p.to(av)),
            A_ENTRY.at([0.4, 0.07]),
            B_ENTRY.at([0.55, 0.07]),
            C_ENTRY.at([0.4, 0.15]),
            D_ENTRY.at([0.55, 0.15]),
        ],
    )
}

pub static MATRIX_SPEC: Spec = Spec::new(matrix_form, mat_rows, mat_draw, mat_plot, mat_places);

pub const MATRIX: Lens = Lens {
    formula: Some("matrix-product"),
    params: MATRIX_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("matrix", |_| formed(&MATRIX_SPEC, MATRIX_PARAMS))
};
