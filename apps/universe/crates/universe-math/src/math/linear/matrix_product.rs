use super::linear_map::act;
use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec};
use crate::math::functions::composed;
use crate::math::linear::{act_on, acting, toward};
use crate::math::number::formed;
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{Dimension, One, Pure, Radian, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const TURN_OF_A: Slider<Radian> = Slider::new(0, Range::new("turn of A", -3., 3., 0.8).sym("φ"));
const STRETCH_OF_B: Slider<Pure> =
    Slider::new(1, Range::new("stretch of B", 0.5, 2., 1.5).sym("s"));
const SHEAR_OF_B: Slider<Pure> = Slider::new(2, Range::new("shear of B", -1., 1., 0.5).sym("h"));

pub(crate) const MP_PARAMS: &[Param] = &[TURN_OF_A.param, STRETCH_OF_B.param, SHEAR_OF_B.param];

const AB_11: Letter<Pure> = Letter::new("(AB)₁₁");
const AB_22: Letter<Pure> = Letter::new("(AB)₂₂");
const AB_12: Letter<Pure> = Letter::new("(AB)₁₂");
const AB_21: Letter<Pure> = Letter::new("(AB)₂₁");
const A12_B22: Letter<Pure> = Letter::new("a₁₂·b₂₂");
const BV_1: Letter<Pure> = Letter::new("(Bv)₁");
const AB_V1: Letter<Pure> = Letter::new("(AB)v₁");
const AB_V2: Letter<Pure> = Letter::new("(AB)v₂");
const A_BV_2: Letter<Pure> = Letter::new("A(Bv)₂");
const THETA: Letter<Pure> = Letter::new("θ");

/// Turns a second of the vector both act on.
const TURN: f64 = 0.08;

/// `a` times `m`, row by column (first `m`, then `a`): the matrix product's lens and its entry
/// both compute through it.
fn times<'b, D, E, const R: usize, const C: usize, const K: usize>(
    a: Matrix<'b, D, R, C>,
    m: Matrix<'b, E, C, K>,
) -> Matrix<'b, <D as Times<E>>::Out, R, K>
where
    D: Dimension + Times<E>,
    E: Dimension,
{
    a * m
}

/// The matrix product's own law, as a part of another lens's form: `a` times `m`, row by
/// column, one map after another, marked there as this lens (its entries taken away
/// together).
pub fn product_in<'b, T: Unit, D, E, const R: usize, const C: usize, const K: usize>(
    b: &'b Build<T>,
    a: Matrix<'b, D, R, C>,
    m: Matrix<'b, E, C, K>,
) -> Matrix<'b, <D as Times<E>>::Out, R, K>
where
    D: Dimension + Times<E>,
    E: Dimension,
{
    let rows = b.entry("matrix-product", || {
        let p = times(a, m);
        marked_as_one(
            b,
            p.rows.as_flattened(),
            "one map after another",
            "matrix-product",
        );
        p.rows
    });
    Matrix::new(b, rows)
}

/// The matrix product's own law for a row, as a part of another lens's form: the row of
/// numbers `row` times the matrix `m` (row by column: each share carried along m's rows),
/// marked there as this lens (its entries taken away together).
pub fn row_times<'b, T: Unit, const K: usize>(
    b: &'b Build<T>,
    row: [N<'b, One>; K],
    m: [[N<'b, One>; K]; K],
) -> [N<'b, One>; K] {
    b.entry("matrix-product", || {
        let p = times(Matrix::new(b, [row]), Matrix::new(b, m));
        let [out] = p.rows;
        marked_as_one(b, &out, "a row carried by the matrix", "matrix-product");
        out
    })
}

/// [`product_in`] and [`row_times`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    let m = Matrix::new(&b, [[n(1.), n(2.)], [n(3.), n(4.)]]);
    product_in(&b, m, m);
    row_times(&b, [n(0.5), n(0.5)], [[n(0.9), n(0.1)], [n(0.2), n(0.8)]]);
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("matrix-product");

/// The matrix product's own law, as a law called: `a` times `m`, row by column.
pub fn product_of<const R: usize, const C: usize, const K: usize>(
    a: [[f64; C]; R],
    m: [[f64; K]; C],
) -> [[f64; K]; R] {
    LAW.gives(a.map(|row| {
        std::array::from_fn(|j| {
            row.iter()
                .zip(&m)
                .map(|(x, mrow)| x * mrow.get(j).copied().unwrap_or(0.))
                .sum()
        })
    }))
}

/// One map after another, as a form: B = [[s, h], [0, 1]] stretches and shears, A turns by
/// φ (typed 2 by 2s); their product AB, row by column, acts on v = (cos θ, sin θ) turning
/// (by the vector's own law), θ = 2π·0.08·t; and B acts on v first, then A on what B gave
/// (each acting by the matrix's own law).
pub fn matrix_product_form() -> Form {
    let b = Build::<Pure>::new();
    let phi = b.param::<Radian>(0, "φ");
    let s = b.param::<Pure>(1, "s");
    let h = b.param::<Pure>(2, "h");
    let a = Matrix::rotation(&b, phi);
    let bm = Matrix::new(&b, [[s, h], [b.zero(), b.number(1.)]]);
    let ab = times(a, bm);
    let names = [["(AB)₁₁", "(AB)₁₂"], ["(AB)₂₁", "(AB)₂₂"]];
    for (row, nr) in ab.rows.iter().zip(names) {
        for (e, n) in row.iter().zip(nr) {
            b.name::<Pure>(*e, n);
        }
    }
    // Row 1 of A by column 2 of B: its second product, a part.
    let [[_, e12], _] = ab.rows;
    b.with(|form| {
        let args = form.nodes.get(e12.id).map(|n| n.args.clone());
        if let Some([_, p2]) = args.as_deref() {
            form.name(*p2, "a₁₂·b₂₂");
            form.mark(*p2, "row 1 of A by row 2 of B", 0., None);
        }
    });
    let t = b.t();
    let tau = b.constant::<Pure>(TAU, "2π");
    let turn = b.constant::<Pure>(TURN, "turns a second");
    let th = b.named(b.mul3(tau, turn, t), THETA);
    let v = toward(&b, b.number(1.), th);
    let abv = acting(&b, ab, v);
    let [abv1, abv2] = abv.xs;
    b.named(abv1, AB_V1);
    b.named(abv2, AB_V2);
    let bv = acting(&b, bm, v);
    let [bv1, bv2] = bv.xs;
    b.named(bv1, BV_1);
    b.name::<Pure>(bv2, "(Bv)₂");
    let abv_again = acting(&b, a, bv);
    let [w1, w2] = abv_again.xs;
    // The matrix acting, three times, is one part.
    b.join(bv1, abv1);
    b.join(w1, abv1);
    b.name::<Pure>(w1, "A(Bv)₁");
    b.named(w2, A_BV_2);
    b.root(abv2);
    b.finish()
}

/// A and B as set, apart from the form.
fn maps(run: &Run) -> ([[f64; 2]; 2], [[f64; 2]; 2]) {
    let (phi, s, h) = (run.get_param(0), run.get_param(1), run.get_param(2));
    let (c, si) = (phi.cos(), phi.sin());
    ([[c, -si], [si, c]], [[s, h], [0., 1.]])
}

/// v now, then B on it, then A: the law both ways must meet.
fn law(run: &Run) -> [f64; 2] {
    let th = TAU * TURN * run.t();
    let (a, b) = maps(run);
    act(a, act(b, [th.cos(), th.sin()]))
}

/// (AB)v by A after B (the inverse function's own law: composing), each acting by the matrix's
/// own law, its across.
fn a_after_b(run: &Run) -> f64 {
    let (a, b) = maps(run);
    let th = TAU * TURN * run.t();
    composed(|w| act_on(a, w), |v| act_on(b, v), [th.cos(), th.sin()])[0]
}

fn mp_rows(run: &Run) -> Vec<Observable> {
    let [l1, l2] = law(run);
    vec![
        Row::new("(AB)v₁, A after B", pure(a_after_b(run)))
            .against(pure(val(run, "(AB)v₁")))
            .row(),
        Row::new("(AB)v₁", run.q(AB_V1)).against(pure(l1)).row(),
        Row::new("(AB)v₂", run.q(AB_V2)).against(pure(l2)).row(),
        Row::new("A(Bv)₁", run.q(Letter::<Pure>::new("A(Bv)₁")))
            .against(pure(l1))
            .row(),
        Row::new("A(Bv)₂", run.q(A_BV_2)).against(pure(l2)).row(),
    ]
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 2.4);

/// The unit square and a flag in it, to see which way round a map leaves it.
const SHAPE: [[[f64; 2]; 2]; 7] = [
    [[0., 0.], [1., 0.]],
    [[1., 0.], [1., 1.]],
    [[1., 1.], [0., 1.]],
    [[0., 1.], [0., 0.]],
    [[0.25, 0.2], [0.25, 0.8]],
    [[0.25, 0.8], [0.65, 0.8]],
    [[0.25, 0.5], [0.55, 0.5]],
];

fn mp_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let (_, b) = maps(run);
    let ab = [["(AB)₁₁", "(AB)₁₂"], ["(AB)₂₁", "(AB)₂₂"]].map(|r| r.map(|n| val(run, n)));
    // The square, then B on it, then AB on it.
    for seg in SHAPE {
        p.line(stage, seg[0], seg[1], ink::MUTED, 0.6);
        p.line(stage, act(b, seg[0]), act(b, seg[1]), ink::COOL, 0.75);
        stage.line(
            p.to(act(ab, seg[0])),
            p.to(act(ab, seg[1])),
            0.0035,
            ink::GOLD,
            0.95,
            0.4,
        );
    }
    let v = {
        let th = TAU * TURN * run.t();
        [th.cos(), th.sin()]
    };
    let bv = [val(run, "(Bv)₁"), val(run, "(Bv)₂")];
    let abv = [val(run, "(AB)v₁"), val(run, "(AB)v₂")];
    p.arrow(stage, [0., 0.], v, ink::INK, 0.003);
    p.arrow(stage, [0., 0.], bv, ink::COOL, 0.0035);
    p.arrow(stage, [0., 0.], abv, ink::GOLD, 0.0045);
    stage.tag(p.to(v.map(|x| x * 1.2)), "v", ink::INK, Anchor::Middle);
    stage.tag(p.to(bv.map(|x| x * 1.15)), "Bv", ink::COOL, Anchor::Middle);
    stage.tag(
        p.to(abv.map(|x| x * 1.12)),
        "ABv",
        ink::GOLD,
        Anchor::Middle,
    );
}

fn mp_plot(run: &Run) -> Plot {
    let traced = run.paired_history(AB_V1, AB_V2);
    let (a, b) = maps(run);
    let law: Vec<[f64; 2]> = unit_circle().map(|v| act(a, act(b, v))).collect();
    Plot {
        x: Axis::new("(ABv)₁", -3., 3.),
        y: Axis::new("(ABv)₂", -3., 3.),
        series: vec![
            Series::measured("(AB)v", Trace::Line, traced, ink::GOLD),
            Series::theory("A(Bv)", Trace::Line, law),
        ],
    }
}

fn mp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let ab = [["(AB)₁₁", "(AB)₁₂"], ["(AB)₂₁", "(AB)₂₂"]].map(|r| r.map(|n| val(run, n)));
    let bv = [val(run, "(Bv)₁"), val(run, "(Bv)₂")];
    let abv = [val(run, "(AB)v₁"), val(run, "(AB)v₂")];
    algebra::places(
        run,
        &[
            AB_11.at(p.to(act(ab, [1., 0.]))),
            AB_22.at(p.to(act(ab, [0., 1.]))),
            AB_12.at(p.to(act(ab, [1., 1.]))),
            AB_21.at(p.to(act(ab, [0.5, 0.]))),
            A12_B22.at(p.to(act(ab, [0., 0.5]))),
            BV_1.at(p.to(bv.map(|x| x * 0.6))),
            AB_V1.at(p.to(abv.map(|x| x * 0.6))),
            A_BV_2.at(p.to(abv)),
            THETA.at(p.to([0.3, 0.1])),
        ],
    )
}

pub static MATRIX_PRODUCT_SPEC: Spec =
    Spec::new(matrix_product_form, mp_rows, mp_draw, mp_plot, mp_places);

pub const MATRIX_PRODUCT: Lens = Lens {
    formula: Some("matrix-product"),
    params: MP_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("matrix-product", |_| {
        formed(&MATRIX_PRODUCT_SPEC, MP_PARAMS)
    })
};
