//! The equation the slope field, Euler's method and Runge–Kutta share: dy/dt = k·(2 + sin(t + 1)
//! − y), a quantity pulled back toward a level that swings, from y₀; its closed form, and its
//! picture on axes of time and y.

use super::slope_field::{slope, slope_part};
use crate::algebra::{Build, Form, Letter, Run};
use crate::math::pure;
use crate::units::Pure;
use crate::{Anchor, Method, Observable, Row, Stage, ink};

/// The level the swing is about, and where the swing starts.
pub(crate) const LEVEL: f64 = 2.;
pub(crate) const PHASE: f64 = 1.;

/// The form's quantity, its slope, the slope at any point, and the swing and pull back that
/// make the slope in the slope field's own lens.
pub(crate) const Y: Letter<Pure> = Letter::new("y");
pub(crate) const DY_DT: Letter<Pure> = Letter::new("dy/dt");
pub(crate) const FIELD: Letter<Pure> = Letter::new("f(t, y)");
pub(crate) const SWING: Letter<Pure> = Letter::new("sin(t + 1)");
pub(crate) const PULL: Letter<Pure> = Letter::new("−y");

/// The form: k and y₀ the first two sliders; y = ∫ k·(2 + sin(t + 1) − y) dt from y₀ (the
/// slope field's own law: in its own lens, `own`, its swing (the sine's) and its pull back each
/// a part; in a lens that steps along it, the slope field a part); and the same slope at any
/// point (t, y), for the field.
pub(crate) fn forced_form(own: bool) -> Form {
    let b = Build::<Pure>::new();
    let k = b.param::<Pure>(0, "k");
    let y0 = b.param::<Pure>(1, "y₀");
    let t = b.t();
    let y = b.named(b.integral::<Pure>(Some(y0)), Y);
    // The slope at any point of the picture: x the time, the second coordinate y.
    let (at_t, at_y) = (b.axis::<Pure>(0), b.axis::<Pure>(1));
    let rate = if own {
        let [swing, pull, rate] = slope(&b, k, t, y);
        b.named(swing, SWING);
        b.named(pull, PULL);
        b.mark(pull, "the pull back", 0., None);
        let [s2, _, field] = slope(&b, k, at_t, at_y);
        b.join(s2, swing);
        b.hush(s2);
        b.hush(b.named(field, FIELD));
        rate
    } else {
        let rate = slope_part(&b, k, t, y);
        let field = slope_part(&b, k, at_t, at_y);
        b.join(field, rate);
        b.hush(b.named(field, FIELD));
        rate
    };
    let rate = b.named(rate, DY_DT);
    b.feed(y, rate);
    b.root(y);
    b.finish()
}

/// The part that keeps on, p(t) = 2 + A·sin(t + 1) + B·cos(t + 1) with A = k²/(1 + k²) and
/// B = −k/(1 + k²), and its slope.
fn kept(k: f64, t: f64) -> (f64, f64) {
    let (a, b) = (k * k / (1. + k * k), -k / (1. + k * k));
    let (s, c) = (t + PHASE).sin_cos();
    (LEVEL + a * s + b * c, a * c - b * s)
}

/// y(t) by the closed form: p(t) + (y₀ − p(0))·e^(−kt).
pub(crate) fn exact(k: f64, y0: f64, t: f64) -> f64 {
    kept(k, t).0 + (y0 - kept(k, 0.).0) * (-k * t).exp()
}

/// dy/dt by the closed form, its derivative.
pub(crate) fn exact_slope(k: f64, y0: f64, t: f64) -> f64 {
    kept(k, t).1 - k * (y0 - kept(k, 0.).0) * (-k * t).exp()
}

/// The slope f(t, y) = k·(2 + sin(t + 1) − y), worked apart.
fn slope_apart(k: f64, t: f64, y: f64) -> f64 {
    k * (LEVEL + (t + PHASE).sin() - y)
}

/// y after the steps of `h` taken by time `t` from y₀, by `method`, worked apart from the run
/// and every law: Euler's along the slope where each step starts, Runge–Kutta's four slopes.
fn stepped_apart(k: f64, y0: f64, h: f64, t: f64, method: Method) -> f64 {
    let f = |t: f64, y: f64| slope_apart(k, t, y);
    let n = (t / h).round().max(0.) as usize;
    let (mut s, mut y) = (0., y0);
    for _ in 0..n {
        y += match method {
            Method::Rk4 => {
                let k1 = f(s, y);
                let k2 = f(s + h / 2., y + k1 * h / 2.);
                let k3 = f(s + h / 2., y + k2 * h / 2.);
                let k4 = f(s + h, y + k3 * h);
                h / 6. * (k1 + 2. * k2 + 2. * k3 + k4)
            }
            Method::Euler | Method::Symplectic => h * f(s, y),
        };
        s += h;
    }
    y
}

/// The run's miss `y − law` against the same steps worked apart (`stepped_apart`); before a
/// first step is taken there is no miss to measure, and no law is shown.
pub(crate) fn miss_row(
    name: &'static str,
    run: &Run,
    y: f64,
    law: f64,
    method: Method,
) -> Observable {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.steps.t);
    let h = run.steps.h.s();
    let row = Row::new(name, pure(y - law))
        .against(pure(stepped_apart(k, y0, h, t, method) - law))
        .row();
    if t < h / 2. { row.unscored() } else { row }
}

/// The form's slope field where the closed form's path is now, against the path's slope
/// worked apart: on the path the two are one.
pub(crate) fn field_on_path(run: &Run) -> Observable {
    let (k, y0, t) = (run.get_param(0), run.get_param(1), run.t());
    let field = run.value_of(FIELD, [t, exact(k, y0, t), 0.]);
    Row::new("the field's slope on the path", pure(field))
        .against(pure(exact_slope(k, y0, t)))
        .row()
}

/// The run's steps set: `method` and step `h`, the law kept beside them.
pub(crate) fn steps(run: &mut Run, method: Method, h: f64) {
    run.steps.method = method;
    run.steps.h = crate::Step::new(h.max(1e-4)).unwrap_or(run.steps.h);
    run.steps.what = ("y", crate::units::Measure::PURE);
    let law = exact(run.get_param(0), run.get_param(1), run.steps.t);
    run.steps.exact(law);
}

/// The picture's window: twelve of time ending a little past now, y from −1.2 to 4.4.
pub(crate) struct Window {
    t0: f64,
}

const SPAN: f64 = 12.;
const YS: (f64, f64) = (-1.2, 4.4);

impl Window {
    pub fn now(run: &Run) -> Self {
        Self {
            t0: (run.t() - 10.).max(0.),
        }
    }
    pub fn to(&self, t: f64, y: f64) -> [f32; 2] {
        [
            (0.12 + 1.36 * (t - self.t0) / SPAN) as f32,
            (0.92 - 0.84 * (y - YS.0) / (YS.1 - YS.0)) as f32,
        ]
    }
    /// The axes, and the slope f(t, y) of the form as a short stroke on a grid of points.
    pub fn field(&self, run: &Run, stage: &mut Stage) {
        let (o, e) = (self.to(self.t0, 0.), self.to(self.t0 + SPAN, 0.));
        stage.line(o, e, 0.0015, ink::DIM, 1., 0.);
        stage.line(
            self.to(self.t0, YS.0),
            self.to(self.t0, YS.1),
            0.0015,
            ink::DIM,
            1.,
            0.,
        );
        let Some(f) = run.form.named("f(t, y)") else {
            return;
        };
        for i in 0..=18 {
            for j in 0..=10 {
                let t = self.t0 + SPAN * f64::from(i) / 18.;
                let y = YS.0 + (YS.1 - YS.0) * f64::from(j) / 10.;
                let s = run.value_at(f, [t, y, 0.]);
                // A stroke of fixed length on the stage along the slope.
                let (p, q) = (self.to(t, y), self.to(t + 0.1, y + 0.1 * s));
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let l = dx.hypot(dy).max(1e-9);
                let half = 0.018;
                let (ux, uy) = (dx / l * half, dy / l * half);
                let c = if s >= 0. { ink::GREEN } else { ink::HOT };
                stage.line(
                    [p[0] - ux, p[1] - uy],
                    [p[0] + ux, p[1] + uy],
                    0.0014,
                    c,
                    0.45,
                    0.,
                );
            }
        }
        stage.tag([e[0], e[1] + 0.04], "t", ink::MUTED, Anchor::End);
    }
    /// The closed form's curve from the window's start to now.
    pub fn law(&self, run: &Run, stage: &mut Stage) {
        let (k, y0) = (run.get_param(0), run.get_param(1));
        let t1 = run.t();
        let pts: Vec<[f32; 2]> = (0..=120)
            .map(|i| {
                let t = self.t0 + (t1 - self.t0) * f64::from(i) / 120.;
                self.to(t, exact(k, y0, t))
            })
            .collect();
        stage.path(&pts, 0.0016, ink::INK, 0.55, 0.);
    }
}

/// The stepper's steps inside the window, as stage points.
pub(crate) fn stepped(run: &Run, w: &Window) -> Vec<[f32; 2]> {
    run.steps
        .trace()
        .iter()
        .filter(|p| p[0] >= w.t0)
        .map(|p| w.to(p[0], p[1]))
        .collect()
}
