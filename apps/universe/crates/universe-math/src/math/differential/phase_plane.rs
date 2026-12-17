use crate::algebra::{self, Build, Form, Letter, Matrix, Run, Spec};
use crate::math::calculus::tangent_line;
use crate::math::differential::linear_flow;
use crate::math::linear::{det_of_form, eigenvalues, turning_eigenvalue};
use crate::math::number::formed;
use crate::math::trigonometry::{cosine, sine};
use crate::math::{pure, val};
use crate::units::{One, Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Method, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};
use std::f64::consts::PI;

const DAMPING: Slider<Pure> = Slider::new(0, Range::new("damping", 0.05, 1., 0.25).sym("γ"));
const START_ANGLE: Slider<Radian> =
    Slider::new(1, Range::new("start angle", 0.3, 3.1, 2.8).sym("θ₀"));

pub(crate) const PP_PARAMS: &[Param] = &[DAMPING.param, START_ANGLE.param];

const THETA: Letter<Pure> = Letter::new("θ");
const OMEGA: Letter<Pure> = Letter::new("ω");
const OMEGA_PRIME: Letter<Pure> = Letter::new("ω′");
const MINUS_SIN_THETA: Letter<Pure> = Letter::new("−sin θ");
const MINUS_GAMMA_OMEGA: Letter<Pure> = Letter::new("−γ·ω");
const J0: Letter<Pure> = Letter::new("J₀");
const J1: Letter<Pure> = Letter::new("J₁");
const RE_LAMBDA_0: Letter<Pure> = Letter::new("Re λ₀");
const LAMBDA: Letter<Pure> = Letter::new("λ₊");
const COS_0: Letter<Pure> = Letter::new("cos 0");
const INT_GAMMA_OMEGA_2_DT: Letter<Pure> = Letter::new("∫γω² dt");

/// The phase plane as a form: a swinging arm pulled back by sin θ and damped, θ′ = ω,
/// ω′ = −sin θ − γ·ω, from θ₀ at rest, by small steps; the energy it loses, ∫γω² dt; and the
/// system made linear at its two resting points, the bottom (θ = 0) and the top (θ = π):
/// J = [[0, 1], [−cos θ*, −γ]] (a typed 2 by 2; J₀ at the bottom, J₁ at the top) and its
/// eigenvalues.
pub fn phase_plane_form() -> Form {
    let b = Build::<Pure>::new();
    let g = b.param::<Pure>(0, "γ");
    let th0 = b.param::<Radian>(1, "θ₀");
    let th = b.named(b.integral::<Pure>(Some(th0)), THETA);
    let w = b.named(b.integral::<Pure>(None), OMEGA);
    // Without its pull the arm, let go at rest, never moves: no part to take away.
    let pull = b.named(-sine(&b, th), MINUS_SIN_THETA);
    let drag = b.named(-(g * w), MINUS_GAMMA_OMEGA);
    b.mark(drag, "the damping", 0., None);
    let acc = b.named(pull + drag, OMEGA_PRIME);
    b.feed(w, acc);
    b.feed(th, w);
    let lost = b.named(b.integral::<Pure>(None), INT_GAMMA_OMEGA_2_DT);
    b.feed(lost, g * w * w);
    // Made linear at each resting point: the pull's slope there, −cos θ* (the cosine's own
    // law); J = [[0, 1], [−cos θ*, −γ]].
    let x = b.axis::<Pure>(0);
    let one = b.number(1.);
    let mut slopes = Vec::new();
    for (rest, k) in [(0., "cos 0"), (PI, "cos π")] {
        let at = x + b.constant::<Pure>(rest, if rest == 0. { "0" } else { "π" });
        let c = cosine(&b, at);
        slopes.push(c);
        b.hush(b.name::<Pure>(c, k));
        let jm = Matrix::new(&b, [[b.zero::<One>(), one], [-c, -g]]);
        if rest == 0. {
            let j = jm.shown::<Pure, Pure>(&b, "J₀");
            b.name::<Pure>(det_of_form(&b, j), "det J₀");
            // Turning: m ± i·√(det J − m²), by complex eigenvalues' own law.
            let lam = turning_eigenvalue(&b, j);
            b.named(lam.re, RE_LAMBDA_0);
            b.name::<Pure>(lam.im, "Im λ₀");
        } else {
            let j = jm.shown::<Pure, Pure>(&b, "J₁");
            // Apart: m ± √(m² − det J), by the eigenvalues' own law.
            let [lp, lm] = eigenvalues(&b, j);
            b.named(lp, LAMBDA);
            b.name::<Pure>(lm, "λ₋");
        }
    }
    if let [first, second] = slopes.as_slice() {
        b.join(*second, *first);
    }
    b.root(th);
    b.finish()
}

fn pp_after(run: &mut Run) {
    run.steps.method = Method::Rk4;
    run.steps.h = crate::step!(0.01);
    run.steps.what = ("θ", crate::units::Measure::PURE);
}

/// The arm's energy, from where it is and how fast.
fn energy(th: f64, w: f64) -> f64 {
    w * w / 2. + (1. - th.cos())
}

/// θ now from where the arm was half a second ago, by the linear system x′ = J₀·x made at the
/// bottom (its own law): near the bottom the swing is that system. θ and ω now, and θ then.
fn linear_now(run: &Run) -> ([f64; 2], f64) {
    let back = 0.5;
    let then = |l: Letter<Pure>| {
        let h = run.history_of(l);
        h.iter()
            .rev()
            .find(|p| p[0] <= run.steps.t - back)
            .or_else(|| h.first())
            .map(|p| (p[0], p[1]))
    };
    let ((t0, th), w) = match (then(THETA), then(OMEGA)) {
        (Some(a), Some((_, w))) => (a, w),
        _ => ((run.steps.t, val(run, "θ")), val(run, "ω")),
    };
    let j = [[0., 1.], [-1., -run.get_param(0)]];
    (linear_flow(j, [th, w], run.steps.t - t0), th)
}

/// The pull now, near the bottom, along its tangent line there (the linearization's own law):
/// −sin θ by 0 − 1·(θ − 0).
fn linear_pull(run: &Run) -> f64 {
    tangent_line(0., -1., 0., val(run, "θ"))
}

/// How near the bottom the swing is the linear system's, in radians.
const NEAR: f64 = 0.3;

fn pp_rows(run: &Run) -> Vec<Observable> {
    let e0 = energy(run.get_param(1), 0.);
    let e = energy(val(run, "θ"), val(run, "ω"));
    // Near the bottom the swing is the linear system: judged there (within 0.3 of it the
    // tangent line's pull misses −sin θ by under θ²/6, 1.5 %), shown waiting farther out. The
    // damping takes the energy down as e^(−γt): from where it was let go to the energy of a
    // swing 0.3 out in ln(E₀/E)/γ; not near by a fifth past then, none found.
    let gamma = run.get_param(0);
    let by = 1.2 * (e0 / energy(NEAR, 0.)).ln().max(0.) / gamma.max(1e-12);
    let far = |o: Observable| o.none_by(run.steps.t, by);
    let near = |o: Observable| {
        if val(run, "θ").abs() < NEAR {
            o
        } else {
            far(o)
        }
    };
    let mut out = vec![
        near(
            Row::new(
                "the pull, along its tangent line at the bottom",
                pure(linear_pull(run)),
            )
            .against(pure(val(run, "−sin θ")))
            .row(),
        ),
        Row::new("the pull, −sin θ", pure(val(run, "−sin θ")))
            .against(pure(-val(run, "θ").sin()))
            .row(),
        Row::new("∫γω² dt", run.q(INT_GAMMA_OMEGA_2_DT))
            .against(pure(e0 - e))
            .row(),
        Row::new("Re λ at the bottom", run.q(RE_LAMBDA_0))
            .against(pure(-run.get_param(0) / 2.))
            .row(),
        // At the top J = [[0, 1], [1, −γ]]: λ₊ = (−γ + √(γ² + 4))/2, worked apart.
        Row::new("λ₁ at the top", run.q(LAMBDA))
            .against(pure({
                let g = run.get_param(0);
                (-g + (g * g + 4.).sqrt()) / 2.
            }))
            .row(),
        // At the bottom J = [[0, 1], [−1, −γ]] turns: Im λ = √(1 − γ²/4), worked apart.
        Row::new("Im λ at the bottom", run.q(Letter::<Pure>::new("Im λ₀")))
            .against(pure({
                let g = run.get_param(0);
                (1. - g * g / 4.).sqrt()
            }))
            .row(),
        // At the top: λ₋ = (−γ − √(γ² + 4))/2, worked apart.
        Row::new("λ₂ at the top", run.q(Letter::<Pure>::new("λ₋")))
            .against(pure({
                let g = run.get_param(0);
                (-g - (g * g + 4.).sqrt()) / 2.
            }))
            .row(),
        Row::new("det J at the bottom", run.q(Letter::<Pure>::new("det J₀")))
            .against(pure(1.))
            .row(),
    ];
    // θ and ω now by the linear system from half a second ago, judged when the whole half
    // second it carries the swing over was near the bottom; each sized by the swing's amplitude
    // now, √(2E) near the bottom (each passes 0 where the other is at its most).
    let ([th, w], from) = linear_now(run);
    for (name, by, now) in [
        (
            "θ now, by the linear system from half a second ago",
            th,
            val(run, "θ"),
        ),
        (
            "ω now, by the linear system from half a second ago",
            w,
            val(run, "ω"),
        ),
    ] {
        let row = Row::new(name, pure(by))
            .against(pure(now))
            .sized(pure((2. * e).sqrt()))
            .row();
        out.push(if from.abs() < NEAR {
            near(row)
        } else {
            far(row)
        });
    }
    out.push(Row::new("energy", pure(e)).row());
    out
}

fn to(p: [f64; 2]) -> [f32; 2] {
    [(0.8 + 0.17 * p[0]) as f32, (0.5 - 0.17 * p[1]) as f32]
}

fn pp_draw(run: &Run, stage: &mut Stage) {
    let g = run.get_param(0);
    stage.line(to([-4., 0.]), to([4., 0.]), 0.0015, ink::DIM, 1., 0.);
    stage.line(to([0., -2.6]), to([0., 2.6]), 0.0015, ink::DIM, 1., 0.);
    // Where the arm's state goes: (ω, −sin θ − γω) at points of the plane.
    for i in -8..=8 {
        for j in -5..=5 {
            let q = [f64::from(i) * 0.5, f64::from(j) * 0.5];
            let r = [q[1], -q[0].sin() - g * q[1]];
            let l = r[0].hypot(r[1]).max(1e-9);
            let e = [q[0] + 0.2 * r[0] / l, q[1] + 0.2 * r[1] / l];
            stage.line(to(q), to(e), 0.0012, ink::MUTED, 0.4, 0.);
        }
    }
    // The resting points: a spiral in at the bottom, a saddle at the top with its two lines.
    stage.ring(to([0., 0.]), 0.016, 0.003, ink::GOLD, 1., 0.5);
    let (l1, l2) = (val(run, "λ₊"), val(run, "λ₋"));
    for top in [-PI, PI] {
        stage.ring(to([top, 0.]), 0.016, 0.003, ink::HOT, 1., 0.5);
        for (l, c) in [(l1, ink::HOT), (l2, ink::COOL)] {
            // Along (1, λ) the linear motion grows or shrinks as e^(λt).
            let n = (1. + l * l).sqrt();
            let u = [0.9 / n, 0.9 * l / n];
            stage.line(
                to([top - u[0], -u[1]]),
                to([top + u[0], u[1]]),
                0.002,
                c,
                0.7,
                0.,
            );
        }
    }
    let path: Vec<[f32; 2]> = run
        .paired_history(THETA, OMEGA)
        .into_iter()
        .map(to)
        .collect();
    stage.path(&path, 0.0035, ink::VIOLET, 0.95, 0.4);
    stage.disc(
        to([val(run, "θ"), val(run, "ω")]),
        0.013,
        ink::VIOLET,
        1.,
        0.8,
    );
    stage.tag(to([3.9, -0.25]), "θ", ink::MUTED, Anchor::End);
    stage.tag(to([0.15, 2.5]), "ω", ink::MUTED, Anchor::Start);
}

fn pp_plot(run: &Run) -> Plot {
    let (a, b) = (run.history_of(THETA), run.history_of(OMEGA));
    let e0 = energy(run.get_param(1), 0.);
    let lost = run.history_of(INT_GAMMA_OMEGA_2_DT);
    let e: Vec<[f64; 2]> = a
        .iter()
        .zip(&b)
        .map(|(p, q)| [p[0], energy(p[1], q[1])])
        .collect();
    let left: Vec<[f64; 2]> = lost.iter().map(|p| [p[0], e0 - p[1]]).collect();
    let t1 = e.last().map_or(1., |p| p[0].max(1.));
    Plot {
        x: Axis::new("t", (t1 - 20.).max(0.), t1),
        y: Axis::new("energy", 0., e0 * 1.15 + 0.01),
        series: vec![
            Series::measured("ω²/2 + 1 − cos θ", Trace::Line, e, ink::VIOLET),
            Series::theory("start less ∫γω² dt", Trace::Line, left),
        ],
    }
}

fn pp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = [val(run, "θ"), val(run, "ω")];
    algebra::places(
        run,
        &[
            THETA.at(to([x[0], 0.])),
            OMEGA.at(to(x)),
            OMEGA_PRIME.at(to([x[0], x[1] + 0.3])),
            MINUS_SIN_THETA.at(to([x[0], -0.3])),
            MINUS_GAMMA_OMEGA.at(to([x[0] + 0.3, x[1]])),
            J0.at(to([0., 0.])),
            J1.at(to([PI, 0.])),
            RE_LAMBDA_0.at(to([0., -0.6])),
            LAMBDA.at(to([PI, 0.6])),
            COS_0.at(to([0., 0.6])),
            INT_GAMMA_OMEGA_2_DT.at(to([-3.5, 2.2])),
        ],
    )
}

pub static PHASE_PLANE_SPEC: Spec = Spec {
    after: Some(pp_after),
    ..Spec::new(phase_plane_form, pp_rows, pp_draw, pp_plot, pp_places)
};

pub const PHASE_PLANE: Lens = Lens {
    params: PP_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Let go again"),
    ..crate::math::spine::lens_of("phase-plane", |_| formed(&PHASE_PLANE_SPEC, PP_PARAMS))
};
