use super::linear_map::act;
use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Squares, Vector};
use crate::math::algebra::quadratic_roots;
use crate::math::linear::{acting, det_of, det_of_form, eliminate_of, in_basis, toward};
use crate::math::number::{formed, square_root, square_root_of};
use crate::math::trigonometry::{angle, cos, sin};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure, Times, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const ROW_1_COLUMN_1: Slider<Pure> =
    Slider::new(0, Range::new("row 1, column 1", -2., 2., 1.5).sym("a"));
const ROW_1_COLUMN_2: Slider<Pure> =
    Slider::new(1, Range::new("row 1, column 2", 0.1, 2., 1.).sym("b"));
const ROW_2_COLUMN_1: Slider<Pure> =
    Slider::new(2, Range::new("row 2, column 1", 0.1, 2., 0.5).sym("c"));
const ROW_2_COLUMN_2: Slider<Pure> =
    Slider::new(3, Range::new("row 2, column 2", -2., 2., 0.5).sym("d"));

pub(crate) const EIGEN_PARAMS: &[Param] = &[
    ROW_1_COLUMN_1.param,
    ROW_1_COLUMN_2.param,
    ROW_2_COLUMN_1.param,
    ROW_2_COLUMN_2.param,
];

const LAMBDA_1: Letter<Pure> = Letter::new("λ₁");
const LAMBDA_2: Letter<Pure> = Letter::new("λ₂");
const E1_UP: Letter<Pure> = Letter::new("e₁ up");
const E2_UP: Letter<Pure> = Letter::new("e₂ up");
const AV_1: Letter<Pure> = Letter::new("(Av)₁");
const AV_2: Letter<Pure> = Letter::new("(Av)₂");
const DET_A: Letter<Pure> = Letter::new("det A");
const LAMBDA_1C1E1_PLUS_LAMBDA_2C2E2_ACROSS: Letter<Pure> = Letter::new("λ₁c₁e₁ + λ₂c₂e₂, across");
const M: Letter<Pure> = Letter::new("m");
const ROOT_M2_MINUS_DET_A: Letter<Pure> = Letter::new("√(m² − det A)");
const M2_MINUS_DET_A: Letter<Pure> = Letter::new("m² − det A");

/// Turns a second of the vector the matrix acts on.
const TURN: f64 = 0.05;
/// Its angle at the start, rad.
const V_START: f64 = 0.4;

/// The roots of λ² − (a + d)·λ + det A = 0 for the 2 by 2 `m`: m ± √(m² − det A) with m half
/// the trace (det A by the determinant's own law, the root by the roots' own law; real when
/// m² ≥ det A). det A, m, m² − det A, the root, and the two eigenvalues, the larger first. The
/// eigen lens and its entry both compute through it.
fn char_roots<'b, T: Unit, D>(b: &'b Build<T>, m: Matrix<'b, D, 2, 2>) -> EigenSteps<'b, D>
where
    D: Squares + Times<One, Out = D>,
{
    let det = det_of_form(b, m);
    let half = m.trace() * b.number(0.5);
    let disc = half * half - det;
    let root = square_root(b, disc);
    EigenSteps {
        det,
        half,
        disc,
        root,
        values: [half + root, half - root],
    }
}

/// The steps to a 2 by 2's eigenvalues ([`char_roots`]).
struct EigenSteps<'b, D: Squares> {
    det: N<'b, D::Sq>,
    half: N<'b, D>,
    disc: N<'b, D::Sq>,
    root: N<'b, D>,
    values: [N<'b, D>; 2],
}

/// The eigenvalues' own law, as a part of another lens's form: the two (real) eigenvalues of
/// the 2 by 2 `m`, the roots of its characteristic equation, the larger first, marked there as
/// this lens (both taken away together).
pub fn eigenvalues<'b, T: Unit, D>(b: &'b Build<T>, m: Matrix<'b, D, 2, 2>) -> [N<'b, D>; 2]
where
    D: Squares + Times<One, Out = D>,
{
    b.entry("eigen", || {
        let ls = char_roots(b, m).values;
        marked_as_one(b, &ls, "the eigenvalues", "eigen");
        ls
    })
}

/// [`eigenvalues`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    eigenvalues(&b, Matrix::new(&b, [[n(2.), n(1.)], [n(1.), n(3.)]]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("eigen");

/// The eigenvalues' own law, as a law called: the two eigenvalues of the 2 by 2 `m`, each as
/// (re, im), m ± √(m² − det) with m half the trace (det by the determinant's own law, the
/// root by the roots' own law); a pair m ± i·√(det − m²) when m² < det. The larger real part
/// (or the positive imaginary part) first.
pub fn eigen_of(m: [[f64; 2]; 2]) -> [[f64; 2]; 2] {
    let [[a, _], [_, d]] = m;
    let half = (a + d) / 2.;
    let disc = half * half - det_of(m);
    LAW.gives(if disc >= 0. {
        let r = square_root_of(disc);
        [[half + r, 0.], [half - r, 0.]]
    } else {
        let r = square_root_of(-disc);
        [[half, r], [half, -r]]
    })
}

/// The eigenvalues' own law for a chance matrix, as a law called: the eigenvector of
/// eigenvalue 1 of `m` (its rows each adding to 1), the row π with π·m = π, scaled to add to
/// 1: (mᵀ − I)·π = 0 with its last equation put as Σπ = 1, solved by Gaussian elimination's
/// own law; all zeros when there is no one answer.
pub fn fixed_vector<const K: usize>(m: [[f64; K]; K]) -> [f64; K] {
    let at = |i: usize, j: usize| m.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.);
    let a: [[f64; K]; K] = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            if i + 1 == K {
                1.
            } else {
                at(j, i) - if i == j { 1. } else { 0. }
            }
        })
    });
    let r: [f64; K] = std::array::from_fn(|i| if i + 1 == K { 1. } else { 0. });
    LAW.gives(eliminate_of(a, r).unwrap_or([0.; K]))
}

/// The eigenvalues' own law for a symmetric 3 by 3, as a law called: its eigenvalues and
/// eigenvectors (rows, one long, square to each other), by turning away its largest
/// off-diagonal entry again and again (Jacobi's way, each turn by the inverse tangent's, the
/// cosine's and the sine's own laws), the eigenvalues largest first.
pub fn symmetric_eigen_of(m: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut a = m;
    let mut v = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let at = |a: &[[f64; 3]; 3], i: usize, j: usize| {
        a.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.)
    };
    for _ in 0..60 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)]
            .into_iter()
            .max_by(|x, y| at(&a, x.0, x.1).abs().total_cmp(&at(&a, y.0, y.1).abs()))
            .unwrap_or((0, 1));
        if at(&a, p, q).abs() < 1e-14 {
            break;
        }
        let psi = angle(2. * at(&a, p, q), at(&a, p, p) - at(&a, q, q)) / 2.;
        let (c, s) = (cos(psi), sin(psi));
        let turn = |x: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
            std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    let g = |k: usize, l: usize| match (k == p, k == q, l == p, l == q) {
                        _ if k == l && k != p && k != q => 1.,
                        (true, _, true, _) | (_, true, _, true) => c,
                        (true, _, _, true) => -s,
                        (_, true, true, _) => s,
                        _ => 0.,
                    };
                    (0..3).map(|k| at(&x, i, k) * g(k, j)).sum()
                })
            })
        };
        let t = |x: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
            std::array::from_fn(|i| std::array::from_fn(|j| at(&x, j, i)))
        };
        a = t(turn(t(turn(a))));
        v = turn(v);
    }
    let mut order = [0, 1, 2];
    order.sort_by(|&i, &j| at(&a, j, j).total_cmp(&at(&a, i, i)));
    let values = order.map(|i| at(&a, i, i));
    let vectors = order.map(|i| [at(&v, 0, i), at(&v, 1, i), at(&v, 2, i)]);
    LAW.gives((values, vectors))
}

/// Eigenvalues as a form: A = [[a, b], [c, d]] (a typed 2 by 2; b and c above zero, so its
/// eigenvalues are real), the roots of λ² − (a + d)·λ + det A = 0: m ± √(m² − det A) with m
/// half the trace; each one's eigenvector (b, λ − a) made one long, and A on it (by the
/// matrix's own law); v turning (by the vector's own law), its coordinates in the eigenvectors'
/// basis (by the basis's own law), and Av again as λ₁c₁e₁ + λ₂c₂e₂.
pub fn eigen_form() -> Form {
    let b = Build::<Pure>::new();
    let p = |i: usize, name: &'static str| b.param::<Pure>(i, name);
    let (pa, pb, pc, pd) = (p(0, "a"), p(1, "b"), p(2, "c"), p(3, "d"));
    let m = Matrix::new(&b, [[pa, pb], [pc, pd]]);
    let steps = char_roots(&b, m);
    b.named(steps.det, DET_A);
    b.named(steps.half, M);
    b.named(steps.disc, M2_MINUS_DET_A);
    b.named(steps.root, ROOT_M2_MINUS_DET_A);
    let [l1, l2] = steps.values;
    b.named(l1, LAMBDA_1);
    b.named(l2, LAMBDA_2);
    // Each eigenvector, and A on it.
    let mut es = Vec::new();
    let mut first_act = None;
    for (l, names) in [
        (l1, ["e₁ across", "e₁ up", "(Ae₁)₁", "(Ae₁)₂"]),
        (l2, ["e₂ across", "e₂ up", "(Ae₂)₁", "(Ae₂)₂"]),
    ] {
        // (b, λ − a), made one long.
        let raw = Vector::new(&b, [pb, l - pa]);
        let e = raw.scale(b.number(1.) / raw.norm(&b));
        let [e1, e2] = e.xs;
        b.name::<Pure>(e1, names[0]);
        b.name::<Pure>(e2, names[1]);
        let [ae1, ae2] = acting(&b, m, e).xs;
        match first_act {
            None => first_act = Some(ae1),
            Some(f) => b.join(ae1, f),
        }
        b.hush(b.name::<Pure>(ae1, names[2]));
        b.hush(b.name::<Pure>(ae2, names[3]));
        es.push(e);
    }
    let t = b.t();
    let rate = b.constant::<Pure>(TAU * TURN, "2π·0.05");
    let th = b.name::<Pure>(rate * t + b.constant::<Pure>(V_START, "θ₀"), "θ");
    b.hush(th);
    let v = toward(&b, b.number(1.), th);
    let av = acting(&b, m, v);
    if let Some(f) = first_act {
        b.join(av.xs[0], f);
    }
    let [av1, av2] = av.xs;
    b.named(av1, AV_1);
    b.named(av2, AV_2);
    if let [e1, e2] = es.as_slice() {
        let [c1, c2] = in_basis(&b, *e1, *e2, v);
        // Read as rows: no card of their own.
        b.hush(b.name::<Pure>(c1, "c₁"));
        b.hush(b.name::<Pure>(c2, "c₂"));
        let again = e1.scale(l1 * c1) + e2.scale(l2 * c2);
        // A check, read as a row: no card of its own.
        b.hush(b.named(again.xs[0], LAMBDA_1C1E1_PLUS_LAMBDA_2C2E2_ACROSS));
    }
    b.root(l1);
    b.finish()
}

fn entries(run: &Run) -> [[f64; 2]; 2] {
    let p = |i: usize| run.get_param(i);
    [[p(0), p(1)], [p(2), p(3)]]
}

/// How long `v` is.
fn len(v: [f64; 2]) -> f64 {
    v[0].hypot(v[1])
}

/// v now, apart from the form.
fn v_now(run: &Run) -> [f64; 2] {
    let th = TAU * TURN * run.t() + V_START;
    [th.cos(), th.sin()]
}

/// λ₁ as the larger root of λ² − (a + d)·λ + (ad − bc) = 0 (the quadratic's own law).
fn by_quadratic(run: &Run) -> f64 {
    let [[a, b], [c, d]] = entries(run);
    quadratic_roots(1., -(a + d), a * d - b * c)[0][0]
}

fn eigen_rows(run: &Run) -> Vec<Observable> {
    let [[a, b], [c, d]] = entries(run);
    let (l1, l2) = (val(run, "λ₁"), val(run, "λ₂"));
    let e1 = [val(run, "e₁ across"), val(run, "e₁ up")];
    let ae1 = [val(run, "(Ae₁)₁"), val(run, "(Ae₁)₂")];
    // A stretches its eigenvector by λ: along it (the dot product with it), A e₁ is λ₁ e₁.
    let along = (ae1[0] * e1[0] + ae1[1] * e1[1]) / (len(e1) * len(e1)).max(1e-12);
    let mut out = vec![
        Row::new("λ₁, the quadratic's root", pure(by_quadratic(run)))
            .against(pure(val(run, "λ₁")))
            .row(),
        Row::new("λ₁ + λ₂", pure(l1 + l2)).row(),
        Row::new("λ₁·λ₂", pure(l1 * l2))
            .against(pure(a * d - b * c))
            .row(),
        Row::new("A e₁ along e₁", pure(along))
            .against(pure(l1))
            .row(),
        Row::new(
            "λ₁c₁e₁ + λ₂c₂e₂, across",
            pure(val(run, "λ₁c₁e₁ + λ₂c₂e₂, across")),
        )
        .against(pure(act([[a, b], [c, d]], v_now(run))[0]))
        .row(),
    ];
    // A on each eigenvector only stretches it, by its eigenvalue: each the law's, with the
    // eigenvector (b, λ − a) made one long, apart from the form.
    let [[k1, _], [k2, _]] = eigen_of([[a, b], [c, d]]);
    let unit = |k: f64| {
        let e = [b, k - a];
        let l = len(e).max(1e-12);
        [e[0] / l, e[1] / l]
    };
    let (u1, u2) = (unit(k1), unit(k2));
    let (s1, s2) = (u1.map(|x| k1 * x), u2.map(|x| k2 * x));
    let v = v_now(run);
    let av = act([[a, b], [c, d]], v);
    // v's coordinates in the eigenvectors' basis, c₁e₁ + c₂e₂ = v, by Cramer's rule.
    let flat = u1[0] * u2[1] - u2[0] * u1[1];
    let coords = [
        (v[0] * u2[1] - u2[0] * v[1]) / flat,
        (u1[0] * v[1] - v[0] * u1[1]) / flat,
    ];
    for (name, law) in [
        ("(Ae₁)₂", s1[1]),
        ("(Ae₂)₁", s2[0]),
        ("(Ae₂)₂", s2[1]),
        ("(Av)₁", av[0]),
        ("(Av)₂", av[1]),
        ("c₁", coords[0]),
        ("c₂", coords[1]),
    ] {
        out.push(
            Row::new(name, pure(val(run, name)))
                .against(pure(law))
                .row(),
        );
    }
    out.extend([
        Row::new("λ₁", pure(l1)).row(),
        Row::new("λ₂", pure(l2)).row(),
    ]);
    out
}

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 3.);

fn eigen_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let m = entries(run);
    let image: Vec<[f64; 2]> = unit_circle().map(|v| act(m, v)).collect();
    p.circle(stage, 1., ink::DIM, 0.0016);
    p.path(stage, &image, ink::MUTED, 0.0016);
    // The eigenvectors' lines: on them A only stretches, by λ.
    for (k, color) in [("₁", ink::GOLD), ("₂", ink::GREEN)] {
        let e = [
            val(run, &format!("e{k} across")),
            val(run, &format!("e{k} up")),
        ];
        let l = len(e).max(1e-12);
        let u = [e[0] / l, e[1] / l];
        p.line(
            stage,
            [-3. * u[0], -3. * u[1]],
            [3. * u[0], 3. * u[1]],
            color,
            0.55,
        );
        let lam = val(run, &format!("λ{k}"));
        p.arrow(stage, [0., 0.], [lam * u[0], lam * u[1]], color, 0.005);
        stage.tag(
            p.to([u[0] * 2.6, u[1] * 2.6]),
            format!("λ{k} = {}", crate::short(lam)),
            color,
            Anchor::Middle,
        );
    }
    let v = v_now(run);
    let av = [val(run, "(Av)₁"), val(run, "(Av)₂")];
    p.arrow(stage, [0., 0.], v, ink::INK, 0.003);
    p.arrow(stage, [0., 0.], av, ink::VIOLET, 0.004);
    stage.tag(p.to(v.map(|x| x * 1.2)), "v", ink::INK, Anchor::Middle);
    stage.tag(
        p.to(av.map(|x| x * 1.12)),
        "Av",
        ink::VIOLET,
        Anchor::Middle,
    );
}

fn eigen_plot(run: &Run) -> Plot {
    // How far Av turns from v as v goes round: nothing on an eigenvector's line.
    let (h1, h2) = (run.history_of(AV_1), run.history_of(AV_2));
    let turned: Vec<[f64; 2]> = h1
        .iter()
        .zip(&h2)
        .map(|(x, y)| {
            let th = TAU * TURN * x[0] + V_START;
            let off = (y[1].atan2(x[1]) - th + std::f64::consts::PI).rem_euclid(TAU)
                - std::f64::consts::PI;
            [x[0], off]
        })
        .collect();
    let t1 = turned.last().map_or(1., |q| q[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("turn from v to Av", -3.2, 3.2).word("rad"),
        series: vec![
            Series::measured("Av from v", Trace::Line, turned, ink::VIOLET),
            Series::theory("no turn", Trace::Level, vec![[0., 0.]]),
        ],
    }
}

fn eigen_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let unit = |k: &str| {
        let e = [
            val(run, &format!("e{k} across")),
            val(run, &format!("e{k} up")),
        ];
        let l = len(e).max(1e-12);
        [e[0] / l, e[1] / l]
    };
    let (u1, u2) = (unit("₁"), unit("₂"));
    let av = [val(run, "(Av)₁"), val(run, "(Av)₂")];
    algebra::places(
        run,
        &[
            LAMBDA_1.at(p.to(u1.map(|x| x * val(run, "λ₁")))),
            LAMBDA_2.at(p.to(u2.map(|x| x * val(run, "λ₂")))),
            E1_UP.at(p.to(u1.map(|x| x * 2.2))),
            E2_UP.at(p.to(u2.map(|x| x * 2.2))),
            AV_2.at(p.to(av)),
            DET_A.at(p.to([0., -2.5])),
            LAMBDA_1C1E1_PLUS_LAMBDA_2C2E2_ACROSS.at([1.3, 0.9]),
            M.at(p.to([-2.5, 0.])),
            ROOT_M2_MINUS_DET_A.at(p.to(u1.map(|x| x * 1.5))),
            M2_MINUS_DET_A.at(p.to(u2.map(|x| x * 1.5))),
        ],
    )
}

pub static EIGEN_SPEC: Spec =
    Spec::new(eigen_form, eigen_rows, eigen_draw, eigen_plot, eigen_places);

pub const EIGEN: Lens = Lens {
    params: EIGEN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("eigen", |_| formed(&EIGEN_SPEC, EIGEN_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The turn is an angle, and its axis says so as every other angle axis of mathematics
    /// does: in rad.
    #[test]
    fn the_turn_is_in_rad_as_every_angle() {
        let m = algebra::Algebra::seeded(&EIGEN_SPEC, EIGEN_PARAMS, 1);
        assert_eq!(
            eigen_plot(&m.run).y.unit,
            Axis::new("", 0., 1.).word("rad").unit
        );
    }
}
