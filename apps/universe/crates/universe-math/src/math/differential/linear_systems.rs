use crate::algebra::{self, Build, Form, Letter, Matrix, Run, Spec, Vector};
use crate::math::differential::solved_first_order;
use crate::math::linear::{acting, eigen_of, eigenvalues};
use crate::math::number::formed;
use crate::math::{pure, val};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const ROW_1_COLUMN_1: Slider<Pure> =
    Slider::new(0, Range::new("row 1, column 1", -2., 0.5, -1.).sym("a"));
const ROW_1_COLUMN_2: Slider<Pure> =
    Slider::new(1, Range::new("row 1, column 2", 0.1, 1.5, 0.5).sym("b"));
const ROW_2_COLUMN_1: Slider<Pure> =
    Slider::new(2, Range::new("row 2, column 1", 0.1, 1.5, 0.8).sym("c"));
const ROW_2_COLUMN_2: Slider<Pure> =
    Slider::new(3, Range::new("row 2, column 2", -2., 0.5, -1.5).sym("d"));

pub(crate) const LS_PARAMS: &[Param] = &[
    ROW_1_COLUMN_1.param,
    ROW_1_COLUMN_2.param,
    ROW_2_COLUMN_1.param,
    ROW_2_COLUMN_2.param,
];

const X1: Letter<Pure> = Letter::new("x₁");
const X2: Letter<Pure> = Letter::new("x₂");
const X1_PRIME: Letter<Pure> = Letter::new("x₁′");
const X2_PRIME: Letter<Pure> = Letter::new("x₂′");
const A: Letter<Pure> = Letter::new("A");
const LAMBDA_1: Letter<Pure> = Letter::new("λ₁");
const LAMBDA_2: Letter<Pure> = Letter::new("λ₂");

/// Where the motion starts.
const X0: [f64; 2] = [1.8, -1.2];

/// A system of linear equations as a form: x′ = A·x for x = (x₁, x₂) (typed: a 2 by 2 acting on
/// a vector of two integrals, by the matrix's own law), from x₀; and A's eigenvalues, the roots
/// of its quadratic, m ± √(m² − det A) with m half the trace (real: b and c above zero), by the
/// eigenvalues' own law.
pub fn linear_systems_form() -> Form {
    let b = Build::<Pure>::new();
    let p = |i: usize, name: &'static str| b.param::<Pure>(i, name);
    let (pa, pb, pc, pd) = (p(0, "a"), p(1, "b"), p(2, "c"), p(3, "d"));
    let m = Matrix::new(&b, [[pa, pb], [pc, pd]]).shown::<Pure, Pure>(&b, "A");
    let x1 = b.named(b.integral::<Pure>(Some(b.number(X0[0]))), X1);
    let x2 = b.named(b.integral::<Pure>(Some(b.number(X0[1]))), X2);
    let x = Vector::new(&b, [x1, x2]);
    let [r1, r2] = acting(&b, m, x).xs;
    b.named(r1, X1_PRIME);
    b.named(r2, X2_PRIME);
    b.feed(x1, r1);
    b.feed(x2, r2);
    let [l1, l2] = eigenvalues(&b, m);
    b.named(l1, LAMBDA_1);
    b.named(l2, LAMBDA_2);
    b.root(x1);
    b.finish()
}

/// x₁ now as x₀'s two parts along A's eigenvectors (b, λ − a), each a first-order linear
/// equation c′ = λ·c (its own law), the eigenvalues by their own law.
fn by_directions(run: &Run) -> f64 {
    let p = |i: usize| run.get_param(i);
    let (a, b, c, d) = (p(0), p(1), p(2), p(3));
    let [[l1, _], [l2, _]] = eigen_of([[a, b], [c, d]]);
    let (e1, e2) = ([b, l1 - a], [b, l2 - a]);
    let det = e1[0] * e2[1] - e2[0] * e1[1];
    let c1 = (X0[0] * e2[1] - e2[0] * X0[1]) / det;
    let c2 = (e1[0] * X0[1] - X0[0] * e1[1]) / det;
    let t = run.steps.t;
    solved_first_order(-l1, 0., c1, t) * e1[0] + solved_first_order(-l2, 0., c2, t) * e2[0]
}

static LAW: crate::law::Law = crate::law::Law::new("linear-ode-systems");

/// The linear system's own law, as a law called: x at `t` of x′ = A·x from `x0`, e^(At)·x₀ with
/// e^(At) = e^(mt)·(c(t)·I + s(t)·(A − m·I)), m half the trace and A's eigenvalues m ± d (by the
/// eigenvalues' own law): c = cosh dt, s = sinh(dt)/d for real d; cos, sin(qt)/q for d = i·q;
/// 1 and t when the two are one.
pub fn linear_flow(a: [[f64; 2]; 2], x0: [f64; 2], t: f64) -> [f64; 2] {
    use crate::math::functions::exp;
    use crate::math::trigonometry::{cos, sin};
    let [[a11, a12], [a21, a22]] = a;
    let m = (a11 + a22) / 2.;
    let [[re, q], _] = eigen_of(a);
    let d = re - m;
    let (c, s) = if q > 0. {
        (cos(q * t), sin(q * t) / q)
    } else if d > 1e-12 {
        (
            (exp(d * t) + exp(-d * t)) / 2.,
            (exp(d * t) - exp(-d * t)) / (2. * d),
        )
    } else {
        (1., t)
    };
    let [x, y] = x0;
    let e = exp(m * t);
    LAW.gives([
        e * (c * x + s * ((a11 - m) * x + a12 * y)),
        e * (c * y + s * (a21 * x + (a22 - m) * y)),
    ])
}

/// x(t) worked apart from the steps and every law: x₀ in A's eigenvectors, each part times
/// its e^(λt).
fn exact(run: &Run, t: f64) -> [f64; 2] {
    let p = |i: usize| run.get_param(i);
    let (a, b, c, d) = (p(0), p(1), p(2), p(3));
    let m = (a + d) / 2.;
    let r = (m * m - (a * d - b * c)).max(0.).sqrt();
    let (l1, l2) = (m + r, m - r);
    // Eigenvectors (b, λ − a); x₀ = c₁e₁ + c₂e₂.
    let (e1, e2) = ([b, l1 - a], [b, l2 - a]);
    let det = e1[0] * e2[1] - e2[0] * e1[1];
    let c1 = (X0[0] * e2[1] - e2[0] * X0[1]) / det;
    let c2 = (e1[0] * X0[1] - X0[0] * e1[1]) / det;
    let (g1, g2) = ((l1 * t).exp() * c1, (l2 * t).exp() * c2);
    [g1 * e1[0] + g2 * e2[0], g1 * e1[1] + g2 * e2[1]]
}

fn ls_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.01);
    run.steps.what = ("x₁", crate::units::Measure::PURE);
}

/// A's eigenvalues, m ± √(m² − det A), the larger first, worked out apart.
fn eigenvalues_apart(run: &Run) -> [f64; 2] {
    let p = |i: usize| run.get_param(i);
    let m = (p(0) + p(3)) / 2.;
    let r = (m * m - (p(0) * p(3) - p(1) * p(2))).max(0.).sqrt();
    [m + r, m - r]
}

fn ls_rows(run: &Run) -> Vec<Observable> {
    let [w1, w2] = exact(run, run.steps.t);
    vec![
        Row::new("x₁", run.q(X1)).against(pure(w1)).row(),
        Row::new("x₁ along the eigenvectors", pure(by_directions(run)))
            .against(pure(w1))
            .row(),
        Row::new("x₂", run.q(X2)).against(pure(w2)).row(),
        Row::new("λ₁", run.q(LAMBDA_1))
            .against(pure(eigenvalues_apart(run)[0]))
            .row(),
        Row::new("λ₂", run.q(LAMBDA_2))
            .against(pure(eigenvalues_apart(run)[1]))
            .row(),
    ]
}

fn to(p: [f64; 2]) -> [f32; 2] {
    [(0.8 + 0.18 * p[0]) as f32, (0.5 - 0.18 * p[1]) as f32]
}

fn ls_draw(run: &Run, stage: &mut Stage) {
    let pp = |i: usize| run.get_param(i);
    let (a, b, c, d) = (pp(0), pp(1), pp(2), pp(3));
    stage.line(to([-2.4, 0.]), to([2.4, 0.]), 0.0015, ink::DIM, 1., 0.);
    stage.line(to([0., -2.4]), to([0., 2.4]), 0.0015, ink::DIM, 1., 0.);
    // The field of A: an arrow of x′ at points of the plane.
    for i in -4..=4 {
        for j in -4..=4 {
            let q = [f64::from(i) * 0.55, f64::from(j) * 0.55];
            let r = [a * q[0] + b * q[1], c * q[0] + d * q[1]];
            let l = r[0].hypot(r[1]).max(1e-9);
            let e = [q[0] + 0.22 * r[0] / l, q[1] + 0.22 * r[1] / l];
            stage.line(to(q), to(e), 0.0012, ink::MUTED, 0.45, 0.);
        }
    }
    // The eigenvectors' lines: on them the motion keeps its line.
    for (k, color) in [("λ₁", ink::GOLD), ("λ₂", ink::GREEN)] {
        let l = val(run, k);
        let e = [b, l - a];
        let n = e[0].hypot(e[1]).max(1e-9);
        let u = [2.4 * e[0] / n, 2.4 * e[1] / n];
        stage.line(to([-u[0], -u[1]]), to(u), 0.0018, color, 0.6, 0.);
        stage.tag(to([u[0] * 1.05, u[1] * 1.05]), k, color, Anchor::Middle);
    }
    let path: Vec<[f32; 2]> = run.paired_history(X1, X2).into_iter().map(to).collect();
    stage.path(&path, 0.0035, ink::VIOLET, 0.95, 0.4);
    stage.disc(to(X0), 0.01, ink::MUTED, 0.9, 0.3);
    stage.disc(
        to([val(run, "x₁"), val(run, "x₂")]),
        0.013,
        ink::VIOLET,
        1.,
        0.8,
    );
}

fn ls_plot(run: &Run) -> Plot {
    let mut p = run.steps.plot_first();
    p.y = Axis::new("x₁", -2., 2.);
    let law = run.steps.trace().into_iter();
    let law = law.map(|[t, _]| [t, exact(run, t)[0]]).collect();
    p.series.push(Series::theory("law", Trace::Line, law));
    p
}

fn ls_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = [val(run, "x₁"), val(run, "x₂")];
    algebra::places(
        run,
        &[
            X1.at(to([x[0], 0.])),
            X2.at(to(x)),
            X1_PRIME.at(to([x[0] + 0.3, x[1]])),
            X2_PRIME.at(to([x[0], x[1] + 0.3])),
            A.at(to([-2.2, 2.2])),
            LAMBDA_1.at(to([2.2, 2.2])),
            LAMBDA_2.at(to([2.2, -2.2])),
        ],
    )
}

pub static LINEAR_SYSTEMS_SPEC: Spec = Spec {
    after: Some(ls_after),
    ..Spec::new(linear_systems_form, ls_rows, ls_draw, ls_plot, ls_places)
};

pub const LINEAR_SYSTEMS: Lens = Lens {
    params: LS_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("linear-ode-systems", |_| {
        formed(&LINEAR_SYSTEMS_SPEC, LS_PARAMS)
    })
};
