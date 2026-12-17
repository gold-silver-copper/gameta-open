use super::plane::{Space, along};
use crate::algebra::{self, Build, Form, Letter, Run, Spec, Vector};
use crate::math::functions::along as along_line;
use crate::math::linear::dot;
use crate::math::number::formed;
use crate::math::trigonometry::{cosine, sine};
use crate::math::{pure, val};
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const PLANE_S_LEVEL: Slider<Pure> =
    Slider::new(0, Range::new("plane's level", -1., 1., 0.3).sym("d"));
const PLANE_S_TILT: Slider<Radian> =
    Slider::new(1, Range::new("plane's tilt", 0., 0.8, 0.4).sym("τ"));
const LINE_S_LEAN: Slider<Radian> =
    Slider::new(2, Range::new("line's lean", 0.2, 1.2, 0.6).sym("λ"));

pub(crate) const LP_PARAMS: &[Param] =
    &[PLANE_S_LEVEL.param, PLANE_S_TILT.param, LINE_S_LEAN.param];

const N_P: Letter<Pure> = Letter::new("n·p");
const N_U: Letter<Pure> = Letter::new("n·u");
const S_STAR: Letter<Pure> = Letter::new("s*");
const X_STAR3: Letter<Pure> = Letter::new("x*₃");
const S: Letter<Pure> = Letter::new("s");
const HEIGHT: Letter<Pure> = Letter::new("height");
const GROWN: Letter<Pure> = Letter::new("τ");

/// Where the line starts, and the turn of its lean about the upright.
const START: [f64; 3] = [1.6, -1.2, 1.6];
const TURN: f64 = 0.6;
/// Seconds the moving point takes to go along the line and back.
const SWEEP: f64 = 8.;

/// A line meeting a plane, as a form: the plane n·x = d with n = (sin τ, 0, cos τ), the line
/// p + s·u with u = (−sin λ·cos 0.6, sin λ·sin 0.6, −cos λ) (typed vectors of three, by the
/// cosine's and the sine's own laws); they meet at s* = (d − n·p)/(n·u) (by the dot product's
/// own law), the point p + s*·u (each coordinate by the line's own law); a point moving along the line,
/// s = 2.5 − 2.5·cos(2π·t/8), is n·x − d above the plane.
pub fn lines_planes_form() -> Form {
    let b = Build::<Pure>::new();
    let d = b.param::<Pure>(0, "d");
    let tau = b.param::<Radian>(1, "τ");
    let lean = b.param::<Radian>(2, "λ");
    let turn = b.constant::<Pure>(TURN, "ψ");
    let st = sine(&b, tau);
    let sl = sine(&b, lean);
    let sp = sine(&b, turn);
    let ct = cosine(&b, tau);
    let cp = cosine(&b, turn);
    let cl = cosine(&b, lean);
    // Each law used three times is one part.
    for (m, first) in [(sl, st), (sp, st), (cp, ct), (cl, ct)] {
        b.join(m, first);
        b.hush(m);
    }
    let n = Vector::new(&b, [st, b.zero(), ct]);
    let p = Vector::new(&b, START.map(|v| b.number(v)));
    let u = Vector::new(&b, [-(sl * cp), sl * sp, -cl]);
    let np = b.named(dot(&b, n, p), N_P);
    let nu = b.named(dot(&b, n, u), N_U);
    b.join(nu, np);
    let s_meet = b.named((d - np) / nu, S_STAR);
    // The meeting point, each coordinate along the line from p by s*.
    let [x1, x2, x3] = [0, 1, 2].map(|i| {
        let (Some(&pi), Some(&ui)) = (p.xs.get(i), u.xs.get(i)) else {
            return b.zero();
        };
        along_line(&b, pi, ui, s_meet)
    });
    b.join(x2, x1);
    b.join(x3, x1);
    b.name::<Pure>(x1, "x*₁");
    b.name::<Pure>(x2, "x*₂");
    b.named(x3, X_STAR3);
    let t = b.t();
    let half = b.number(2.5);
    let w = b.constant::<Pure>(TAU / SWEEP, "2π/8");
    let cs = cosine(&b, w * t);
    b.join(cs, ct);
    b.hush(cs);
    let s = b.named(half - half * cs, S);
    let height = b.named(np + s * nu - d, HEIGHT);
    b.root(height);
    b.finish()
}

/// The plane's normal, the line's start and its direction, as set (apart from the form).
fn geometry(run: &Run) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (tau, lean) = (run.get_param(1), run.get_param(2));
    let n = [tau.sin(), 0., tau.cos()];
    let u = [
        -lean.sin() * TURN.cos(),
        lean.sin() * TURN.sin(),
        -lean.cos(),
    ];
    (n, START, u)
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn lp_rows(run: &Run) -> Vec<Observable> {
    let (n, p, u) = geometry(run);
    let d = run.get_param(0);
    let meet = [val(run, "x*₁"), val(run, "x*₂"), val(run, "x*₃")];
    // How far along the moving point is from where the line meets the plane, times how
    // fast the line climbs through it (where it is along, apart from the form).
    let s = 2.5 - 2.5 * (TAU / SWEEP * run.t()).cos();
    let s_law = (d - dot3(n, p)) / dot3(n, u);
    let mut out = vec![
        Row::new("n·x at the meeting point", pure(dot3(n, meet)))
            .against(pure(d))
            .row(),
        Row::new("height of the moving point", run.q(HEIGHT))
            .against(pure((s - s_law) * dot3(n, u)))
            .row(),
        Row::new("s where they meet", run.q(S_STAR))
            .against(pure(s_law))
            .row(),
    ];
    // The meeting point along the line, p + s*·u.
    for (i, name) in [(1, "x*₂"), (2, "x*₃")] {
        let at = p.get(i).copied().unwrap_or(0.) + s_law * u.get(i).copied().unwrap_or(0.);
        out.push(Row::new(name, pure(val(run, name))).against(pure(at)).row());
    }
    out
}

fn space(run: &Run) -> Space {
    Space {
        mid: [0.8, 0.58],
        k: 0.19,
        yaw: -0.6 + 0.2 * (TAU * 0.02 * run.t()).sin(),
        tilt: 0.32,
    }
}

fn lp_draw(run: &Run, stage: &mut Stage) {
    let sp = space(run);
    sp.axes(stage, 2.2);
    let (n, p, u) = geometry(run);
    let d = run.get_param(0);
    let tau = run.get_param(1);
    // The plane, as a patch of its grid about the point d·n.
    let c = n.map(|v| v * d);
    let e1 = [tau.cos(), 0., -tau.sin()];
    let e2 = [0., 1., 0.];
    let at_plane = |a: f64, b: f64| along(along(c, e1, a), e2, b);
    for i in -4..=4 {
        let v = f64::from(i) * 0.5;
        sp.line(stage, at_plane(v, -2.), at_plane(v, 2.), ink::VIOLET, 0.35);
        sp.line(stage, at_plane(-2., v), at_plane(2., v), ink::VIOLET, 0.35);
    }
    sp.arrow(stage, c, along(c, n, 0.8), ink::VIOLET, 0.0035);
    stage.tag(sp.to(along(c, n, 0.95)), "n", ink::VIOLET, Anchor::Middle);
    // The line, the point moving on it and its height over the plane, and where they meet.
    sp.line(stage, along(p, u, -0.5), along(p, u, 5.3), ink::COOL, 0.9);
    let s = val(run, "s");
    let h = val(run, "height");
    let x = along(p, u, s);
    let foot = along(x, n, -h);
    let color = if h >= 0. { ink::GREEN } else { ink::HOT };
    stage.line(sp.to(x), sp.to(foot), 0.003, color, 0.9, 0.4);
    stage.disc(sp.to(x), 0.012, ink::COOL, 1., 0.7);
    let meet = [val(run, "x*₁"), val(run, "x*₂"), val(run, "x*₃")];
    stage.ring(sp.to(meet), 0.016, 0.003, ink::GOLD, 1., 0.8);
    stage.tag(
        [sp.to(x)[0] + 0.02, sp.to(x)[1] - 0.03],
        format!("height {}", crate::short(h)),
        color,
        Anchor::Start,
    );
    stage.tag(
        [sp.to(meet)[0] - 0.03, sp.to(meet)[1] + 0.05],
        format!("s* = {}", crate::short(val(run, "s*"))),
        ink::GOLD,
        Anchor::End,
    );
}

fn lp_plot(run: &Run) -> Plot {
    let curve = run.paired_history(S, HEIGHT);
    let (n, p, u) = geometry(run);
    let d = run.get_param(0);
    let s_law = (d - dot3(n, p)) / dot3(n, u);
    let law: Vec<[f64; 2]> = [0., 5.]
        .iter()
        .map(|s| [*s, (s - s_law) * dot3(n, u)])
        .collect();
    Plot {
        x: Axis::new("s along the line", 0., 5.),
        y: Axis::new("height", -4., 4.),
        series: vec![
            Series::measured("n·x − d", Trace::Line, curve, ink::COOL),
            Series::theory("(s − s*)·(n·u)", Trace::Line, law),
            Series::measured("s*", Trace::Rule, vec![[val(run, "s*"), 0.]], ink::GOLD),
        ],
    }
}

fn lp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let sp = space(run);
    let (n, p, u) = geometry(run);
    let c = n.map(|v| v * run.get_param(0));
    let meet = [val(run, "x*₁"), val(run, "x*₂"), val(run, "x*₃")];
    let x = along(p, u, val(run, "s"));
    algebra::places(
        run,
        &[
            N_P.at(sp.to(p)),
            N_U.at(sp.to(along(p, u, 0.6))),
            S_STAR.at(sp.to(meet)),
            X_STAR3.at(sp.to(along(meet, n, 0.3))),
            S.at(sp.to(x)),
            HEIGHT.at(sp.to(along(x, n, -val(run, "height") / 2.))),
            GROWN.at(sp.to(along(c, n, 0.5))),
        ],
    )
}

pub static LINES_PLANES_SPEC: Spec =
    Spec::new(lines_planes_form, lp_rows, lp_draw, lp_plot, lp_places);

pub const LINES_PLANES: Lens = Lens {
    formula: Some("plane-equation"),
    params: LP_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::math::spine::lens_of("lines-planes", |_| formed(&LINES_PLANES_SPEC, LP_PARAMS))
};
