use super::linear_map::act;
use super::plane::Plane;
use crate::algebra::{self, Build, Complex, Form, Letter, Matrix, N, Run, Spec};
use crate::kit;
use crate::math::linear::{det_of_form, eigen_of};
use crate::math::number::{formed, square_root};
use crate::math::trigonometry::{angle_to, cosine, hypotenuse, polar_parts, sine};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, radians, val};
use crate::units::{One, Pure, Radian, Unit};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

const SIZE_OF_EACH_STEP: Slider<Pure> = Slider::new(
    0,
    Range::new("size of each step", 0.85, 1.05, 0.96).sym("r"),
);
const TURN_OF_EACH_STEP: Slider<Radian> =
    Slider::new(1, Range::new("turn of each step", 0.1, 1.2, 0.45).sym("φ"));
const SQUASH: Slider<Pure> = Slider::new(2, Range::new("squash", 0.5, 2., 1.4).sym("k"));

pub(crate) const CEIG_PARAMS: &[Param] = &[
    SIZE_OF_EACH_STEP.param,
    TURN_OF_EACH_STEP.param,
    SQUASH.param,
];

const A: Letter<Pure> = Letter::new("A");
const LAMBDA: Letter<Pure> = Letter::new("λ");
const DET_A: Letter<Pure> = Letter::new("det A");
const M: Letter<Pure> = Letter::new("m");
const ROOT_DET_A_MINUS_M2: Letter<Pure> = Letter::new("√(det A − m²)");
const LAMBDA_: Letter<Pure> = Letter::new("|λ|");
const ARG_LAMBDA: Letter<Radian> = Letter::new("arg λ");

/// Steps a second, and the most shown.
const PACE: f64 = 2.;
const STEPS: usize = 40;
/// Where the steps start.
const V0: [f64; 2] = [2.2, 0.];

/// The complex eigenvalue of the 2 by 2 `m` with the positive imaginary part, m + i·√(det A −
/// m²) with m half the trace (det A by the determinant's own law, the root by the roots' own
/// law; a number only when det A > m²): det A, m and the eigenvalue. The lens and its entry
/// both compute through it.
fn turning<'b, T: Unit>(
    b: &'b Build<T>,
    m: Matrix<'b, One, 2, 2>,
) -> (N<'b, One>, Complex<'b, One>) {
    let det = det_of_form(b, m);
    let half = m.trace() * b.number(0.5);
    let im = square_root(b, det - half * half);
    (det, Complex::new(half, im))
}

/// Complex eigenvalues' own law, as a part of another lens's form: the eigenvalue of the 2 by 2
/// `m` (one that turns: det A above the square of half its trace) with the positive imaginary
/// part, marked there as this lens (both parts taken away together).
pub fn turning_eigenvalue<'b, T: Unit>(
    b: &'b Build<T>,
    m: Matrix<'b, One, 2, 2>,
) -> Complex<'b, One> {
    let [re, im] = b.entry("complex-eigen", || {
        let (_, lam) = turning(b, m);
        let both = [lam.re, lam.im];
        marked_as_one(b, &both, "the eigenvalue that turns", "complex-eigen");
        both
    });
    Complex::new(re, im)
}

/// [`turning_eigenvalue`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let n = |x: f64| b.number(x);
    turning_eigenvalue(&b, Matrix::new(&b, [[n(0.), n(-1.)], [n(1.), n(0.)]]));
    b.finish()
}

static LAW: crate::law::Law = crate::law::Law::new("complex-eigen");

/// Complex eigenvalues' own law, as a law called: the eigenvalue of the 2 by 2 `m` with the
/// positive imaginary part, (re, im), by the eigenvalues' own law; None when both are real.
pub fn turning_of(m: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let [first, _] = eigen_of(m);
    LAW.gives((first[1] > 0.).then_some(first))
}

/// A matrix that turns, as a form: A = r·[[cos φ, −k·sin φ], [sin φ/k, cos φ]] (a typed 2 by
/// 2: a turn by φ seen squashed by k, then a stretch by r; the cosine's and the sine's own
/// laws); its eigenvalues m ± i·√(det A − m²) with m half the trace (det A by the
/// determinant's own law, the root by the roots' own law), a typed complex pair; each one's
/// size by Pythagoras and angle by the inverse tangent.
pub fn complex_eigen_form() -> Form {
    let b = Build::<Pure>::new();
    let r = b.param::<Pure>(0, "r");
    let phi = b.param::<Radian>(1, "φ");
    let k = b.param::<Pure>(2, "k");
    let (c, s) = (cosine(&b, phi), sine(&b, phi));
    let a11 = b.name::<Pure>(r * c, "a₁₁");
    let a12 = b.name::<Pure>(-(r * k * s), "a₁₂");
    let a21 = b.name::<Pure>(r * s / k, "a₂₁");
    let a22 = b.name::<Pure>(r * c, "a₂₂");
    for e in [a11, a12, a21, a22] {
        b.hush(e);
    }
    let m = Matrix::new(&b, [[a11, a12], [a21, a22]]).shown::<Pure, Pure>(&b, "A");
    let (det, lam) = turning(&b, m);
    b.named(det, DET_A);
    b.named(lam.re, M);
    b.named(lam.im, ROOT_DET_A_MINUS_M2);
    let lam = lam.shown::<Pure, Pure>(&b, "λ");
    let size = b.named(hypotenuse(&b, lam.re, lam.im), LAMBDA_);
    b.named(angle_to(&b, lam.im, lam.re), ARG_LAMBDA);
    b.root(size);
    b.finish()
}

fn entries(run: &Run) -> [[f64; 2]; 2] {
    [["a₁₁", "a₁₂"], ["a₂₁", "a₂₂"]].map(|r| r.map(|n| val(run, n)))
}

/// The steps v, Av, A²v, … taken so far, from the form's entries.
fn steps(run: &Run) -> Vec<[f64; 2]> {
    let m = entries(run);
    let n = ((run.t() * PACE).floor().max(0.) as usize).min(STEPS);
    let mut out = vec![V0];
    for _ in 0..n {
        let last = out.last().copied().unwrap_or(V0);
        out.push(act(m, last));
    }
    out
}

/// |λ| by λ's polar form (its own law).
fn size_by_polar(run: &Run) -> f64 {
    polar_parts([val(run, "m"), val(run, "√(det A − m²)")])[0]
}

fn ceig_rows(run: &Run) -> Vec<Observable> {
    let (r, phi) = (run.get_param(0), run.get_param(1));
    vec![
        Row::new("|λ| by its polar form", pure(size_by_polar(run)))
            .against(pure(run.get_param(0)))
            .row(),
        Row::new("|λ|", run.q(LAMBDA_)).against(pure(r)).row(),
        Row::new("arg λ", run.q(ARG_LAMBDA))
            .against(radians(phi))
            .row(),
        Row::new("Re λ", run.q(M))
            .against(pure(r * phi.cos()))
            .row(),
        Row::new(
            "Im λ, by the eigenvalues' law",
            pure(eigen_of(entries(run))[0][1]),
        )
        .against(pure(r * phi.sin()))
        .row(),
        Count::new(
            "steps taken",
            steps(run).len().saturating_sub(1) as u64,
            "steps",
        )
        .row(),
    ]
}

const PLANE: Plane = Plane::new([0.62, 0.5], 0.45, 2.6);

fn ceig_draw(run: &Run, stage: &mut Stage) {
    let p = PLANE;
    p.grid(stage);
    let pts = steps(run);
    p.path(stage, &pts, ink::VIOLET, 0.002);
    let n = pts.len().max(1);
    for (i, q) in pts.iter().enumerate() {
        let c = ink::mix(ink::DIM, ink::GOLD, i as f32 / n as f32);
        stage.disc(p.to(*q), 0.008, c, 0.95, 0.4);
    }
    if let Some(last) = pts.last() {
        p.arrow(stage, [0., 0.], *last, ink::GOLD, 0.004);
    }
    // λ and its partner in the complex plane, on the circle of their size.
    let (mid, rad) = ([1.32f32, 0.5f32], 0.17f32);
    let size = val(run, "|λ|");
    let (re, im) = (val(run, "m"), val(run, "√(det A − m²)"));
    kit::crosshair(stage, mid, 0.22);
    stage.ring(mid, rad, 0.0012, ink::WALL, 1., 0.);
    stage.ring(mid, rad * size as f32, 0.0015, ink::MUTED, 0.9, 0.);
    let k = rad;
    for (s, color) in [(1f32, ink::GOLD), (-1., ink::COOL)] {
        let at = [mid[0] + re as f32 * k, mid[1] - s * im as f32 * k];
        stage.line(mid, at, 0.0018, color, 0.8, 0.2);
        stage.disc(at, 0.01, color, 1., 0.8);
    }
    stage.tag([mid[0], mid[1] + 0.27], "λ, λ̄", ink::MUTED, Anchor::Middle);
}

fn ceig_plot(run: &Run) -> Plot {
    // The steps' sizes, against r to the power of the step.
    let pts = steps(run);
    let r = run.get_param(0);
    let k = run.get_param(2);
    // Unsquashed (the first across over k), A is r times a turn.
    let size = |q: &[f64; 2]| (q[0] / k).hypot(q[1]);
    let first = size(&V0);
    let measured: Vec<[f64; 2]> = pts
        .iter()
        .enumerate()
        .map(|(i, q)| [i as f64, size(q)])
        .collect();
    let law: Vec<[f64; 2]> = (0..pts.len())
        .map(|i| [i as f64, first * r.powi(i as i32)])
        .collect();
    Plot {
        x: Axis::new("step", 0., STEPS as f64),
        y: Axis::fit("size, unsquashed", measured.iter().map(|q| q[1])),
        series: vec![
            Series::measured("Aⁿv", Trace::Dots, measured, ink::GOLD),
            Series::theory("|λ|ⁿ", Trace::Line, law),
        ],
    }
}

fn ceig_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let p = PLANE;
    let pts = steps(run);
    let last = pts.last().copied().unwrap_or(V0);
    let one = pts.get(1).copied().unwrap_or(V0);
    algebra::places(
        run,
        &[
            A.at(p.to(one)),
            LAMBDA.at([1.32, 0.62]),
            DET_A.at(p.to(last)),
            M.at([1.32, 0.5]),
            ROOT_DET_A_MINUS_M2.at([1.32, 0.38]),
            LAMBDA_.at([1.45, 0.5]),
            ARG_LAMBDA.at([1.4, 0.42]),
        ],
    )
}

pub static COMPLEX_EIGEN_SPEC: Spec = Spec::new(
    complex_eigen_form,
    ceig_rows,
    ceig_draw,
    ceig_plot,
    ceig_places,
);

pub const COMPLEX_EIGEN: Lens = Lens {
    params: CEIG_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Step again"),
    ..crate::math::spine::lens_of("complex-eigen", |_| {
        formed(&COMPLEX_EIGEN_SPEC, CEIG_PARAMS)
    })
};
