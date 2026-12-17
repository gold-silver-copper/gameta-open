use super::linear_map::act;
use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec};
use crate::math::linear::{acting, det_of_form, eliminate_of, eliminated2, product_in, toward};
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const ROW_1_COLUMN_1: Slider<Pure> =
    Slider::new(0, Range::new("row 1, column 1", 1., 2., 1.5).sym("a"));
const ROW_1_COLUMN_2: Slider<Pure> =
    Slider::new(1, Range::new("row 1, column 2", -0.8, 0.8, 0.6).sym("b"));
const ROW_2_COLUMN_1: Slider<Pure> =
    Slider::new(2, Range::new("row 2, column 1", -0.8, 0.8, -0.5).sym("c"));
const ROW_2_COLUMN_2: Slider<Pure> =
    Slider::new(3, Range::new("row 2, column 2", 1., 2., 1.2).sym("d"));

pub(crate) const INV_PARAMS: &[Param] = &[
    ROW_1_COLUMN_1.param,
    ROW_1_COLUMN_2.param,
    ROW_2_COLUMN_1.param,
    ROW_2_COLUMN_2.param,
];

const X1: Letter<Pure> = Letter::new("x₁");
const X2: Letter<Pure> = Letter::new("x₂");
const AX_2: Letter<Pure> = Letter::new("(Ax)₂");
const AX_1: Letter<Pure> = Letter::new("(Ax)₁");
const ONE_OVER_DET_A: Letter<Pure> = Letter::new("1/det A");
const DET_A: Letter<Pure> = Letter::new("det A");
const MINUS_B: Letter<Pure> = Letter::new("−b");
const INVERSE_11: Letter<Pure> = Letter::new("(A⁻¹)₁₁");
const UNIT_11: Letter<Pure> = Letter::new("(AA⁻¹)₁₁");
const X1_BY_ELIMINATION: Letter<Pure> = Letter::new("x₁ by elimination");

/// The right side p: how far out, its turns a second and where it starts.
const P_REACH: f64 = 1.6;
const P_TURN: f64 = 0.05;
const P_START: f64 = 0.4;

/// The inverse of the 2 by 2 `m`: (1/det A)·[[d, −b], [−c, a]] (det A by the determinant's own
/// law); det A, its reciprocal, −b, −c and the inverse. The inverse's lens and its entry both
/// compute through it.
fn invert<'b, T: Unit>(
    b: &'b Build<T>,
    m: Matrix<'b, One, 2, 2>,
) -> ([N<'b, One>; 4], Matrix<'b, One, 2, 2>) {
    let [[pa, pb], [pc, pd]] = m.rows;
    let det = det_of_form(b, m);
    let k = b.number(1.) / det;
    let (nb, nc) = (-pb, -pc);
    let inv = Matrix::new(b, [[pd, nb], [nc, pa]]).scale(k);
    ([det, k, nb, nc], inv)
}

/// The inverse's own law, as a part of another lens's form: the inverse of the 2 by 2 `m`,
/// (1/det A)·[[d, −b], [−c, a]], marked there as this lens (its entries taken away together).
pub fn inverse<'b, T: Unit>(b: &'b Build<T>, m: Matrix<'b, One, 2, 2>) -> Matrix<'b, One, 2, 2> {
    let rows = b.entry("inverse-matrix", || {
        let (_, inv) = invert(b, m);
        marked_as_one(b, inv.rows.as_flattened(), "the inverse", "inverse-matrix");
        inv.rows
    });
    Matrix::new(b, rows)
}

/// [`inverse`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    inverse(&b, Matrix::new(&b, [[n(2.), n(1.)], [n(1.), n(3.)]]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("inverse-matrix");

/// The inverse's own law, as a law called: the inverse of the square `m`, each column the x
/// with m·x = that column of the identity, by Gaussian elimination's own law; None when m is
/// flat (no one answer).
pub fn inverse_of<const K: usize>(m: [[f64; K]; K]) -> Option<[[f64; K]; K]> {
    let mut inv = [[0.; K]; K];
    for j in 0..K {
        let e: [f64; K] = std::array::from_fn(|i| if i == j { 1. } else { 0. });
        let Some(col) = eliminate_of(m, e) else {
            return LAW.gives(None);
        };
        for (row, x) in inv.iter_mut().zip(col) {
            if let Some(cell) = row.get_mut(j) {
                *cell = x;
            }
        }
    }
    LAW.gives(Some(inv))
}

/// The inverse as a form: A = [[a, b], [c, d]] (a typed 2 by 2, never near flat), its
/// inverse A⁻¹ = (1/det A)·[[d, −b], [−c, a]] (det A by the determinant's own law), and x =
/// A⁻¹p solving Ax = p for p turning, p = 1.6·(cos(ωt + 0.4), sin(ωt + 0.4)) (by the vector's
/// own law); then A on x (each acting by the matrix's own law), x again by Gaussian
/// elimination's own law, and A times A⁻¹ (by the matrix product's own law).
pub fn inverse_form() -> Form {
    let b = Build::<Pure>::new();
    let p = |i: usize, name: &'static str| b.param::<Pure>(i, name);
    let (pa, pb, pc, pd) = (p(0, "a"), p(1, "b"), p(2, "c"), p(3, "d"));
    let m = Matrix::new(&b, [[pa, pb], [pc, pd]]);
    let ([det, k, nb, nc], inv) = invert(&b, m);
    b.named(det, DET_A);
    b.named(k, ONE_OVER_DET_A);
    b.named(nb, MINUS_B);
    b.mark(nb, "b moved and its sign turned", 0., None);
    b.name::<Pure>(nc, "−c");
    let names = [["(A⁻¹)₁₁", "(A⁻¹)₁₂"], ["(A⁻¹)₂₁", "(A⁻¹)₂₂"]];
    for (row, nr) in inv.rows.iter().zip(names) {
        for (e, n) in row.iter().zip(nr) {
            b.name::<Pure>(*e, n);
        }
    }
    // The second row's cards stand with the first's.
    let [_, [i21, i22]] = inv.rows;
    b.hush(i21);
    b.hush(i22);
    b.hush(nc);
    let t = b.t();
    let w = b.constant::<Pure>(TAU * P_TURN, "ω");
    let th = w * t + b.constant::<Pure>(P_START, "θ₀");
    let pv = toward(&b, b.number(P_REACH), th);
    b.name::<Pure>(pv.xs[0], "p₁");
    b.name::<Pure>(pv.xs[1], "p₂");
    let x = acting(&b, inv, pv);
    let [x1, x2] = x.xs;
    b.named(x1, X1);
    b.named(x2, X2);
    let ax = acting(&b, m, x);
    b.join(ax.xs[0], x1);
    let [ax1, ax2] = ax.xs;
    b.named(ax1, AX_1);
    b.named(ax2, AX_2);
    let by_rows = eliminated2(&b, m, pv);
    // A check, read as a row: no card of its own.
    b.hush(b.named(by_rows.xs[0], X1_BY_ELIMINATION));
    // A times A⁻¹ where it is 1: each row of A by the same column of A⁻¹, one part (off
    // the diagonal it is 0, which no row could tell from a wrong product).
    let [[a11, a12], [a21, a22]] = m.rows;
    let [[j11, j12], [j21, j22]] = inv.rows;
    let [[i11]] = product_in(
        &b,
        Matrix::new(&b, [[a11, a12]]),
        Matrix::new(&b, [[j11], [j21]]),
    )
    .rows;
    let [[i22]] = product_in(
        &b,
        Matrix::new(&b, [[a21, a22]]),
        Matrix::new(&b, [[j12], [j22]]),
    )
    .rows;
    b.join(i22, i11);
    b.named(i11, UNIT_11);
    b.hush(b.name::<Pure>(i22, "(AA⁻¹)₂₂"));
    b.root(x1);
    b.finish()
}

fn entries(run: &Run) -> [[f64; 2]; 2] {
    let p = |i: usize| run.get_param(i);
    [[p(0), p(1)], [p(2), p(3)]]
}

fn p_now(run: &Run) -> [f64; 2] {
    let th = TAU * P_TURN * run.t() + P_START;
    [P_REACH * th.cos(), P_REACH * th.sin()]
}

fn inv_rows(run: &Run) -> Vec<Observable> {
    let [[a, b], [c, d]] = entries(run);
    let p = p_now(run);
    let det = a * d - b * c;
    // Cramer's rule for x, apart from the inverse.
    let x1 = (p[0] * d - b * p[1]) / det;
    vec![
        Row::new("(Ax)₁", run.q(AX_1)).against(pure(p[0])).row(),
        Row::new("(Ax)₂", run.q(AX_2)).against(pure(p[1])).row(),
        Row::new("x₁", run.q(X1)).against(pure(x1)).row(),
        Row::new("x₁ by elimination", run.q(X1_BY_ELIMINATION))
            .against(pure(x1))
            .row(),
        Row::new("(AA⁻¹)₁₁", run.q(UNIT_11)).against(pure(1.)).row(),
        Row::new("(AA⁻¹)₂₂", run.q(Letter::<Pure>::new("(AA⁻¹)₂₂")))
            .against(pure(1.))
            .row(),
    ]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 2.6);

fn inv_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let m = entries(run);
    let inv = [["(A⁻¹)₁₁", "(A⁻¹)₁₂"], ["(A⁻¹)₂₁", "(A⁻¹)₂₂"]].map(|r| r.map(|n| val(run, n)));
    // Where p goes round, and where x goes round: that circle under A⁻¹.
    let back: Vec<[f64; 2]> = unit_circle()
        .map(|q| act(inv, q.map(|c| P_REACH * c)))
        .collect();
    pl.circle(stage, P_REACH, ink::GOLD, 0.0014);
    pl.path(stage, &back, ink::COOL, 0.0014);
    let p = [val(run, "p₁"), val(run, "p₂")];
    let x = [val(run, "x₁"), val(run, "x₂")];
    // A on x, by its columns: x₁ of the first, then x₂ of the second, ends at p.
    let [[a, b], [c, d]] = m;
    let first = [x[0] * a, x[0] * c];
    pl.arrow(stage, [0., 0.], x, ink::COOL, 0.0045);
    pl.arrow(stage, [0., 0.], first, ink::VIOLET, 0.003);
    pl.arrow(
        stage,
        first,
        [first[0] + x[1] * b, first[1] + x[1] * d],
        ink::VIOLET,
        0.003,
    );
    stage.disc(pl.to(p), 0.013, ink::GOLD, 1., 0.8);
    stage.tag(pl.to(p.map(|v| v * 1.15)), "p", ink::GOLD, Anchor::Middle);
    stage.tag(
        pl.to(x.map(|v| v * 1.2)),
        "x = A⁻¹p",
        ink::COOL,
        Anchor::Middle,
    );
}

fn inv_plot(run: &Run) -> Plot {
    let traced = run.paired_history(X1, X2);
    let [[a, b], [c, d]] = entries(run);
    let det = a * d - b * c;
    let law: Vec<[f64; 2]> = unit_circle()
        .map(|q| {
            let [p1, p2] = q.map(|c| P_REACH * c);
            [(p1 * d - b * p2) / det, (a * p2 - c * p1) / det]
        })
        .collect();
    Plot {
        x: Axis::new("x₁", -3., 3.),
        y: Axis::new("x₂", -3., 3.),
        series: vec![
            Series::measured("A⁻¹p", Trace::Line, traced, ink::COOL),
            Series::theory("Cramer's rule", Trace::Line, law),
        ],
    }
}

fn inv_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let p = [val(run, "p₁"), val(run, "p₂")];
    let x = [val(run, "x₁"), val(run, "x₂")];
    algebra::places(
        run,
        &[
            X1.at(pl.to([x[0], 0.])),
            X2.at(pl.to(x)),
            AX_2.at(pl.to(p)),
            AX_1.at(pl.to([p[0], 0.])),
            ONE_OVER_DET_A.at(pl.to([0., -2.2])),
            DET_A.at(pl.to([0., 2.2])),
            MINUS_B.at(pl.to([-2.2, 0.])),
            INVERSE_11.at(pl.to(x.map(|v| v * 0.5))),
            UNIT_11.at(pl.to([2.2, 0.])),
            X1_BY_ELIMINATION.at(pl.to([2.2, -2.2])),
        ],
    )
}

pub static INVERSE_MATRIX_SPEC: Spec =
    Spec::new(inverse_form, inv_rows, inv_draw, inv_plot, inv_places);

pub const INVERSE_MATRIX: Lens = Lens {
    formula: Some("matrix-inverse"),
    params: INV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("inverse-matrix", |_| {
        formed(&INVERSE_MATRIX_SPEC, INV_PARAMS)
    })
};
