use super::linear_map::act;
use super::plane::{Plane, unit_circle};
use crate::algebra::{self, Build, Form, Letter, Matrix, N, Run, Spec, Vector};
use crate::math::linear::{components, power_by_eigen, projected, toward};
use crate::math::number::formed;
use crate::math::trigonometry::{angle, angle_to, hypotenuse, long_side};
use crate::math::vector_calculus::marked_as_one;
use crate::math::{pure, val};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const ROW_1_COLUMN_1: Slider<Pure> =
    Slider::new(0, Range::new("row 1, column 1", -1.5, 2., 1.4).sym("a"));
const BOTH_OFF_THE_DIAGONAL: Slider<Pure> = Slider::new(
    1,
    Range::new("both off the diagonal", -1.2, 1.2, 0.7).sym("b"),
);
const ROW_2_COLUMN_2: Slider<Pure> =
    Slider::new(2, Range::new("row 2, column 2", -1.5, 2., 0.4).sym("d"));

pub(crate) const SPEC_PARAMS: &[Param] = &[
    ROW_1_COLUMN_1.param,
    BOTH_OFF_THE_DIAGONAL.param,
    ROW_2_COLUMN_2.param,
];

const LAMBDA_1: Letter<Pure> = Letter::new("λ₁");
const LAMBDA_2: Letter<Pure> = Letter::new("λ₂");
const PSI: Letter<Pure> = Letter::new("ψ");
const SV: Letter<Pure> = Letter::new("Sv");
const Q1: Letter<Pure> = Letter::new("q₁");
const Q2: Letter<Pure> = Letter::new("q₂");
const SV_1: Letter<Pure> = Letter::new("(Sv)₁");
const SV_2: Letter<Pure> = Letter::new("(Sv)₂");
const SV_1_BY_DIAGONALIZING: Letter<Pure> = Letter::new("(Sv)₁ by diagonalizing");
const ROOT_H2_PLUS_B2: Letter<Pure> = Letter::new("√(h² + b²)");
const M: Letter<Pure> = Letter::new("m");
const H: Letter<Pure> = Letter::new("h");

/// Turns a second of the vector S acts on.
const TURN: f64 = 0.05;

/// The eigenvalues and eigenvectors of S = [[a, b], [b, d]]: m ± √(h² + b²) with m = (a + d)/2
/// and h = (a − d)/2 (the root by Pythagoras), the first eigenvector at ψ = ½·angle(a − d, 2b)
/// (the inverse tangent; the arrow by the vector's own law), the second a quarter turn on. m,
/// h, the root, ψ, the eigenvalues and the eigenvectors. The lens and its entry both compute
/// through it.
fn spectrum<'b>(
    b: &'b Build<Pure>,
    pa: N<'b, One>,
    pb: N<'b, One>,
    pd: N<'b, One>,
) -> Spectrum<'b> {
    let half = b.number(0.5);
    let m = (pa + pd) * half;
    let h = (pa - pd) * half;
    let rad = hypotenuse(b, h, pb);
    let psi = angle_to(b, pb + pb, pa - pd) * half;
    let q1 = toward(b, b.number(1.), psi);
    let [q11, q12] = q1.xs;
    let q2 = Vector::new(b, [-q12, q11]);
    Spectrum {
        m,
        h,
        rad,
        psi,
        values: [m + rad, m - rad],
        vectors: [q1, q2],
    }
}

/// The steps of [`spectrum`].
struct Spectrum<'b> {
    m: N<'b, One>,
    h: N<'b, One>,
    rad: N<'b, One>,
    psi: N<'b, One>,
    values: [N<'b, One>; 2],
    vectors: [Vector<'b, One, 2>; 2],
}

/// The spectral theorem's own law, as a part of another lens's form: the eigenvalues of the
/// symmetric S = [[a, b], [b, d]], the larger first, and the angle ψ of the first of its
/// eigenvectors (square to each other), marked there as this lens (taken away together).
pub fn symmetric_eigen<'b>(
    b: &'b Build<Pure>,
    a: N<'b, One>,
    off: N<'b, One>,
    d: N<'b, One>,
) -> ([N<'b, One>; 2], N<'b, One>) {
    let [l1, l2, psi] = b.entry("spectral", || {
        let sp = spectrum(b, a, off, d);
        let [l1, l2] = sp.values;
        let all = [l1, l2, sp.psi];
        marked_as_one(b, &all, "the symmetric matrix's eigenvalues", "spectral");
        all
    });
    ([l1, l2], psi)
}

/// [`symmetric_eigen`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    symmetric_eigen(&b, b.number(2.), b.number(1.), b.number(1.));
    b.finish()
}

static THEOREM: crate::law::Law = crate::law::Law::theorem("spectral");

/// The spectral theorem's own code, as a check another lens runs: for the 2 by 2 `m`, if it is
/// the same across its diagonal, the eigenvalues it promises are real (the larger first) and
/// their eigenvectors (rows) one long and square to each other; none when m is not symmetric.
pub fn spectral_of(m: [[f64; 2]; 2]) -> Option<([f64; 2], [[f64; 2]; 2])> {
    let [[a, b], [c, d]] = m;
    if (b - c).abs() > 1e-12 * (1. + b.abs()) {
        return THEOREM.gives(None);
    }
    let (mid, h) = ((a + d) / 2., (a - d) / 2.);
    let rad = long_side(h, b);
    let psi = angle(2. * b, a - d) / 2.;
    let q1 = components(1., psi);
    THEOREM.gives(Some(([mid + rad, mid - rad], [q1, [-q1[1], q1[0]]])))
}

/// The spectral theorem as a form: S = [[a, b], [b, d]], the same across its diagonal; its
/// eigenvalues m ± √(h² + b²) with m = (a + d)/2 and h = (a − d)/2; its eigenvectors square to
/// each other, q₁ at the angle ψ = ½·angle(a − d, 2b) and q₂ a quarter turn on; and S on v
/// turning as the sum of its eigenvalues times v's shadows on them (by the projection's own
/// law): Sv = λ₁(q₁·v)q₁ + λ₂(q₂·v)q₂; and Sv again by diagonalizing's own law.
pub fn spectral_form() -> Form {
    let b = Build::<Pure>::new();
    let pa = b.param::<Pure>(0, "a");
    let pb = b.param::<Pure>(1, "b");
    let pd = b.param::<Pure>(2, "d");
    let sp = spectrum(&b, pa, pb, pd);
    b.named(sp.m, M);
    b.named(sp.h, H);
    b.named(sp.rad, ROOT_H2_PLUS_B2);
    b.named(sp.psi, PSI);
    let [l1, l2] = sp.values;
    b.named(l1, LAMBDA_1);
    b.named(l2, LAMBDA_2);
    let [q1, q2] = sp.vectors;
    let q2 = q2.shown::<Pure, Pure>(&b, "q₂");
    q1.shown::<Pure, Pure>(&b, "q₁");
    let t = b.t();
    let w = b.constant::<Pure>(TAU * TURN, "ω");
    let wt = b.name::<Pure>(w * t, "ωt");
    b.hush(wt);
    let v = toward(&b, b.number(1.), wt);
    b.join(v.xs[0], q1.xs[0]);
    let s1v = projected(&b, v, q1);
    let s2v = projected(&b, v, q2);
    b.join(s2v.xs[0], s1v.xs[0]);
    // Sv's card stands for the two shadows, each read as rows.
    for (n, name) in s1v.xs.into_iter().chain(s2v.xs).zip(SHADOWS) {
        b.hush(b.name::<Pure>(n, name));
    }
    let sv = s1v.scale(l1) + s2v.scale(l2);
    let [s1, s2] = sv.xs;
    b.hush(b.named(s1, SV_1));
    b.hush(b.named(s2, SV_2));
    sv.shown::<Pure, Pure>(&b, "Sv");
    let [q11, q12] = q1.xs;
    let [q21, q22] = q2.xs;
    let pm = Matrix::new(&b, [[q11, q21], [q12, q22]]);
    let again = power_by_eigen(&b, pm, [l1, l2], b.number(1.), v);
    // Checks, read as rows: no card of their own.
    b.hush(b.named(again.xs[0], SV_1_BY_DIAGONALIZING));
    b.hush(b.name::<Pure>(again.xs[1], "(Sv)₂ by diagonalizing"));
    b.root(s1);
    b.finish()
}

fn entries(run: &Run) -> [[f64; 2]; 2] {
    let p = |i: usize| run.get_param(i);
    [[p(0), p(1)], [p(1), p(2)]]
}

fn v_now(run: &Run) -> [f64; 2] {
    let th = TAU * TURN * run.t();
    [th.cos(), th.sin()]
}

fn spec_rows(run: &Run) -> Vec<Observable> {
    let m = entries(run);
    let [[a, b], [_, d]] = m;
    let want = act(m, v_now(run));
    let (l1, l2) = (val(run, "λ₁"), val(run, "λ₂"));
    let mut out = vec![
        Row::new("(Sv)₁", run.q(SV_1)).against(pure(want[0])).row(),
        Row::new("(Sv)₂", run.q(SV_2)).against(pure(want[1])).row(),
        Row::new("(Sv)₁ by diagonalizing", run.q(SV_1_BY_DIAGONALIZING))
            .against(pure(want[0]))
            .row(),
        Row::new(
            "(Sv)₂ by diagonalizing",
            pure(val(run, "(Sv)₂ by diagonalizing")),
        )
        .against(pure(want[1]))
        .row(),
        Row::new("λ₁ + λ₂", pure(l1 + l2)).row(),
        Row::new("λ₁·λ₂", pure(l1 * l2))
            .against(pure(a * d - b * b))
            .row(),
    ];
    // v's shadows on q₁ and q₂, (q·v)q, with the q the theorem's.
    if let Some((_, qs)) = spectral_of(m) {
        let v = v_now(run);
        let shadows = qs.iter().flat_map(|q| {
            let along = q[0] * v[0] + q[1] * v[1];
            q.map(|x| along * x)
        });
        for (name, law) in SHADOWS.into_iter().zip(shadows) {
            out.push(
                Row::new(name, pure(val(run, name)))
                    .against(pure(law))
                    .row(),
            );
        }
    }
    out
}

/// v's shadows on q₁ and q₂, their components' names.
const SHADOWS: [&str; 4] = [
    "v's shadow on q₁, across",
    "v's shadow on q₁, up",
    "v's shadow on q₂, across",
    "v's shadow on q₂, up",
];

const PLANE: Plane = Plane::new([0.8, 0.5], 0.45, 3.);

fn spec_draw(run: &Run, stage: &mut Stage) {
    let pl = PLANE;
    pl.grid(stage);
    let m = entries(run);
    let image: Vec<[f64; 2]> = unit_circle().map(|q| act(m, q)).collect();
    pl.circle(stage, 1., ink::DIM, 0.0014);
    pl.path(stage, &image, ink::VIOLET, 0.0018);
    let psi = val(run, "ψ");
    let q1 = [psi.cos(), psi.sin()];
    let q2 = [-q1[1], q1[0]];
    let (l1, l2) = (val(run, "λ₁"), val(run, "λ₂"));
    for (q, l, color, name) in [(q1, l1, ink::GOLD, "λ₁q₁"), (q2, l2, ink::GREEN, "λ₂q₂")]
    {
        pl.line(
            stage,
            [-3. * q[0], -3. * q[1]],
            [3. * q[0], 3. * q[1]],
            color,
            0.4,
        );
        pl.arrow(stage, [0., 0.], [l * q[0], l * q[1]], color, 0.005);
        stage.tag(
            pl.to([l * q[0] * 1.2, l * q[1] * 1.2]),
            name,
            color,
            Anchor::Middle,
        );
    }
    // The square corner between the eigenvectors.
    let s = 0.22;
    let c = [s * (q1[0] + q2[0]), s * (q1[1] + q2[1])];
    pl.line(stage, [s * q1[0], s * q1[1]], c, ink::MUTED, 0.8);
    pl.line(stage, [s * q2[0], s * q2[1]], c, ink::MUTED, 0.8);
    let v = v_now(run);
    // v's shadow on q₁, q₁·v.
    let c1 = q1[0] * v[0] + q1[1] * v[1];
    let first = [l1 * c1 * q1[0], l1 * c1 * q1[1]];
    let sv = [val(run, "(Sv)₁"), val(run, "(Sv)₂")];
    pl.arrow(stage, [0., 0.], v, ink::INK, 0.003);
    pl.arrow(stage, [0., 0.], first, ink::GOLD, 0.003);
    pl.arrow(stage, first, sv, ink::GREEN, 0.003);
    stage.disc(pl.to(sv), 0.012, ink::VIOLET, 1., 0.8);
    stage.tag(
        pl.to(sv.map(|x| x * 1.12)),
        "Sv",
        ink::VIOLET,
        Anchor::Middle,
    );
}

fn spec_plot(run: &Run) -> Plot {
    let traced = run.paired_history(SV_1, SV_2);
    let m = entries(run);
    let law: Vec<[f64; 2]> = unit_circle().map(|v| act(m, v)).collect();
    Plot {
        x: Axis::new("(Sv)₁", -3., 3.),
        y: Axis::new("(Sv)₂", -3., 3.),
        series: vec![
            Series::measured("by its eigenvectors", Trace::Line, traced, ink::VIOLET),
            Series::theory("S times v", Trace::Line, law),
        ],
    }
}

fn spec_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let pl = PLANE;
    let psi = val(run, "ψ");
    let q1 = [psi.cos(), psi.sin()];
    let q2 = [-q1[1], q1[0]];
    let sv = [val(run, "(Sv)₁"), val(run, "(Sv)₂")];
    let (l1, l2) = (val(run, "λ₁"), val(run, "λ₂"));
    algebra::places(
        run,
        &[
            LAMBDA_1.at(pl.to([l1 * q1[0], l1 * q1[1]])),
            LAMBDA_2.at(pl.to([l2 * q2[0], l2 * q2[1]])),
            PSI.at(pl.to([0.5 * q1[0], 0.5 * q1[1]])),
            SV.at(pl.to(sv)),
            Q1.at(pl.to([1.2 * q1[0], 1.2 * q1[1]])),
            Q2.at(pl.to([1.2 * q2[0], 1.2 * q2[1]])),
            SV_1_BY_DIAGONALIZING.at(pl.to([0., -2.6])),
            ROOT_H2_PLUS_B2.at(pl.to([0., 2.6])),
            M.at(pl.to([-2.6, 0.])),
            H.at(pl.to([2.6, 0.])),
        ],
    )
}

pub static SPECTRAL_SPEC: Spec =
    Spec::new(spectral_form, spec_rows, spec_draw, spec_plot, spec_places);

pub const SPECTRAL: Lens = Lens {
    params: SPEC_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("spectral", |_| formed(&SPECTRAL_SPEC, SPEC_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Model, Shape};

    #[test]
    fn the_first_arrow_is_lambda_one_times_v_s_shadow_on_q_one() {
        let mut m = algebra::Algebra::new(&SPECTRAL_SPEC, SPEC_PARAMS);
        m.step(crate::dt!(0.7));
        let run = &m.run;
        // Worked apart: q₁ at ψ, v turning, λ₁(q₁·v)q₁.
        let psi = run.get("ψ");
        let (q1, v) = ([psi.cos(), psi.sin()], v_now(run));
        let along = run.get("λ₁") * (q1[0] * v[0] + q1[1] * v[1]);
        let tip = PLANE.to([along * q1[0], along * q1[1]]);
        assert!(along.abs() > 0.05, "{along}");
        let mut stage = Stage::default();
        spec_draw(run, &mut stage);
        let near = |p: [f32; 2]| (p[0] - tip[0]).abs() < 1e-4 && (p[1] - tip[1]).abs() < 1e-4;
        let drawn = stage
            .sprites
            .iter()
            .any(|s| s.shape == Shape::Line && s.color == ink::GOLD && near(s.b));
        assert!(drawn, "no arrow to {tip:?}");
    }
}
