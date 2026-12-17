use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::kit::Frame;
use crate::math::calculus::{chained, limit_of, power_slope, slope_of};
use crate::math::number::{formed, power_of, to_the_real};
use crate::math::trigonometry::tan;
use crate::math::{finite, pure};
use crate::units::{One, Pure};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const SIZE_LOOP: Slider<Pure> =
    Slider::new(0, Range::new("size of the loop", 0.5, 2., 1.).sym("c"));
const ALONG_LOOP: Slider<Pure> =
    Slider::new(1, Range::new("along the loop", 0.06, 0.5, 0.3).sym("s"));

pub(crate) const IMP_PARAMS: &[Param] = &[SIZE_LOOP.param, ALONG_LOOP.param];

const F_X_Y: Letter<Pure> = Letter::new("F(x, y)");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const X3: Letter<Pure> = Letter::new("x³");
const Y3: Letter<Pure> = Letter::new("y³");
const MINUS_3C_X_Y: Letter<Pure> = Letter::new("−3c·x·y");
const D_Y3_OVER_DX_3Y2_DY_OVER_DX: Letter<Pure> = Letter::new("d(y³)/dx = 3y²·dy/dx");

const H0: f64 = 0.3;
const HALVINGS: usize = 6;
/// Cells of the grid the curve is traced on, each way.
const CELLS: usize = 90;

/// Implicit differentiation as a form: the curve F(x, y) = x³ + y³ − 3c·x·y = 0 (a loop with
/// two arms), which no single y = f(x) gives. Its slope is read two ways: by following the
/// curve a step h in x (solving F = 0 for y again), and from F's own derivatives,
/// dy/dx = −F_x/F_y.
pub fn implicit_form() -> Form {
    let b = Build::<Pure>::new();
    let c = b.slider(SIZE_LOOP, Letter::new("c"));
    let _s = b.slider(ALONG_LOOP, Letter::new("s"));
    let x = b.named(b.axis::<Pure>(0), X);
    let y = b.named(b.axis::<Pure>(1), Y);
    let [x3, y3, xy] = cubic(&b, x, y, c);
    b.named(x3, X3);
    b.named(y3, Y3);
    b.join(y3, x3);
    let xy = b.named(xy, MINUS_3C_X_Y);
    b.term(xy, "the crossed term");
    let big_f = b.named(b.sum(&[x3, y3, xy]), F_X_Y);
    // F's slope along x with y held, and along y with x held: each the derivative's own law,
    // a small step h (the third axis) shrinking.
    let h = b.axis::<Pure>(2);
    let along = |u: N<'_, One>, v: N<'_, One>| {
        let [u3, v3, uv] = cubic(&b, u, v, c);
        for p in [u3, v3] {
            b.join(p, x3);
        }
        b.join(uv, xy);
        b.sum(&[u3, v3, uv])
    };
    let reach = b.number(0.01);
    let fx = slope_of(&b, along(x + h, y), big_f, h, reach);
    let fy = slope_of(&b, along(x, y + h), big_f, h, reach);
    b.join(fy, fx);
    b.hush(fx);
    b.hush(fy);
    let slope = b.name::<Pure>(-fx / fy, "dy/dx");
    // y³ followed along the curve by the chain rule, its outside slope 3y² by the power rule.
    let outside = power_slope(&b, y, b.number(3.));
    b.hush(outside);
    b.named(chained(&b, outside, slope), D_Y3_OVER_DX_3Y2_DY_OVER_DX);
    b.root(big_f);
    b.finish()
}

/// x³, y³ (the power's) and −3c·x·y.
fn cubic<'b>(b: &'b Build<Pure>, x: N<'b, One>, y: N<'b, One>, c: N<'b, One>) -> [N<'b, One>; 3] {
    let three = b.number(3.);
    [
        to_the_real(b, x, three),
        to_the_real(b, y, three),
        b.mul4(b.number(-3.), c, x, y),
    ]
}

/// F and its derivatives in x and y at (x, y), from the form.
fn f_at(run: &Run, x: f64, y: f64) -> (f64, f64, f64) {
    run.form.named("F(x, y)").map_or((0., 0., 0.), |i| {
        run.field([x, y, 0.])
            .get(i)
            .map_or((0., 0., 0.), |(v, g)| (*v, g[0], g[1]))
    })
}

/// The y near `y0` where F(x, y) = 0, by Newton's steps in y (y0 when they fail).
fn solve_y(run: &Run, x: f64, y0: f64) -> f64 {
    let mut y = y0;
    for _ in 0..60 {
        let (v, _, fy) = f_at(run, x, y);
        if fy.abs() < 1e-12 || !v.is_finite() {
            return y0;
        }
        let next = y - v / fy;
        if (next - y).abs() < 1e-15 {
            return next;
        }
        y = next;
    }
    y
}

/// The loop's point for `s` (the turn θ = s·π/2 of t = tan θ): x = 3ct/(1 + t³) along, its y
/// then found on the curve from the form.
fn point(run: &Run) -> (f64, f64) {
    let (c, s) = (
        run.slider(SIZE_LOOP).value(),
        run.slider(ALONG_LOOP).value(),
    );
    let t = tan(s * std::f64::consts::FRAC_PI_2);
    let x = 3. * c * t / (1. + power_of(t, 3));
    let y = 3. * c * t * t / (1. + power_of(t, 3));
    (x, solve_y(run, x, y))
}

fn h_now(run: &Run) -> f64 {
    let k = ((run.t() / 0.6).floor().max(0.) as usize).min(HALVINGS);
    (0..k).fold(H0 * run.slider(SIZE_LOOP).value(), |h, _| h / 2.)
}

/// The rise of the curve over a step h in x, y found on the curve again.
fn rise(run: &Run, h: f64) -> f64 {
    let (x, y) = point(run);
    (solve_y(run, x + h, y) - y) / h
}

/// The rise across a step h either side, over 2h (its miss falls with h², so the approach
/// settles before rounding takes over where the curve bends hard).
fn rise_across(run: &Run, h: f64) -> f64 {
    let (x, y) = point(run);
    (solve_y(run, x + h, y) - solve_y(run, x - h, y)) / (2. * h)
}

fn imp_after(run: &mut Run) {
    let (x, y) = point(run);
    run.here = [x, y, 0.];
}

/// The slope worked out apart: 3x² + 3y²·y′ − 3c(y + x·y′) = 0, so y′ = (c·y − x²)/(y² − c·x).
pub(crate) fn imp_law(c: f64, x: f64, y: f64) -> f64 {
    (c * y - x * x) / (y * y - c * x)
}

fn imp_rows(run: &Run) -> Vec<Observable> {
    let c = run.slider(SIZE_LOOP).value();
    let (x, y) = point(run);
    let law = imp_law(c, x, y);
    // Both rates as the step shrinks, by the limit's own law.
    let along = limit_of(|h| rise_across(run, h), 0., 0.05 * c, 40);
    let (v, _, _) = f_at(run, x, y);
    let by_f = finite(
        run.form
            .named("dy/dx")
            .map_or(0., |i| run.value_at(i, [x, y, 0.])),
    );
    // How fast y³ changes as the point moves along the curve, worked apart: 3y²·y′.
    let cube_rate = 3. * y * y * law;
    // Of no number where F is flat in y (its slope along the curve none): 0, as −F_x/F_y is.
    let chain = finite(run.value_of(D_Y3_OVER_DX_3Y2_DY_OVER_DX, [x, y, 0.]));
    vec![
        Row::new("slope along the curve", pure(along))
            .against(pure(law))
            .row(),
        Row::new("−F_x/F_y", pure(by_f)).against(pure(law)).row(),
        Row::new("d(y³)/dx, by the chain rule", pure(chain))
            .against(pure(cube_rate))
            .row(),
        Row::new("F at the point", pure(v)).row(),
        Row::new("x of the point", pure(x))
            .against(pure({
                let t = (run.slider(ALONG_LOOP).value() * std::f64::consts::FRAC_PI_2).tan();
                3. * c * t / (1. + t * t * t)
            }))
            .row(),
        Row::new("step h", pure(h_now(run))).row(),
    ]
}

fn frame(run: &Run) -> Frame {
    let c = run.slider(SIZE_LOOP).value();
    Frame::new((-1.2 * c, 2.2 * c), (-1.2 * c, 2.2 * c))
}

/// The curve F = 0 traced on a grid: in each cell, a segment between the edges where F changes
/// sign.
fn trace(run: &Run, fr: &Frame) -> Vec<([f64; 2], [f64; 2])> {
    let n = CELLS;
    let (x0, x1, y0, y1) = (fr.x.0, fr.x.1, fr.y.0, fr.y.1);
    let gx = |i: usize| x0 + (x1 - x0) * i as f64 / n as f64;
    let gy = |j: usize| y0 + (y1 - y0) * j as f64 / n as f64;
    let vals: Vec<Vec<f64>> = (0..=n)
        .map(|i| {
            (0..=n)
                .map(|j| run.value_of(F_X_Y, [gx(i), gy(j), 0.]))
                .collect()
        })
        .collect();
    let v = |i: usize, j: usize| vals.get(i).and_then(|r| r.get(j)).copied().unwrap_or(0.);
    let mut out = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let corners = [
                ([gx(i), gy(j)], v(i, j)),
                ([gx(i + 1), gy(j)], v(i + 1, j)),
                ([gx(i + 1), gy(j + 1)], v(i + 1, j + 1)),
                ([gx(i), gy(j + 1)], v(i, j + 1)),
            ];
            let mut cuts = Vec::new();
            for (&(p, a), &(q, b)) in corners.iter().zip(corners.iter().cycle().skip(1)) {
                if (a < 0.) != (b < 0.) {
                    let t = a / (a - b);
                    cuts.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
                }
            }
            if let [a, b, ..] = cuts[..] {
                out.push((a, b));
            }
        }
    }
    out
}

fn imp_draw(run: &Run, stage: &mut Stage) {
    let fr = frame(run);
    fr.axes(stage);
    for (a, b) in trace(run, &fr) {
        stage.line(fr.at(a), fr.at(b), 0.003, ink::VIOLET, 0.95, 0.3);
    }
    let (x, y) = point(run);
    let (_, fx, fy) = f_at(run, x, y);
    let s = if fy.abs() > 1e-300 { -fx / fy } else { 0. };
    let d = 0.5 * run.slider(SIZE_LOOP).value() / (1. + s * s).sqrt();
    stage.line(
        fr.at([x - d, y - s * d]),
        fr.at([x + d, y + s * d]),
        0.003,
        ink::GOLD,
        0.95,
        0.5,
    );
    // The step h in x and the rise the curve makes over it.
    let h = h_now(run);
    let y2 = solve_y(run, x + h, y);
    stage.line(
        fr.at([x, y]),
        fr.at([x + h, y]),
        0.003,
        ink::COOL,
        0.95,
        0.3,
    );
    stage.line(
        fr.at([x + h, y]),
        fr.at([x + h, y2]),
        0.003,
        ink::WARM,
        0.95,
        0.3,
    );
    stage.disc(fr.at([x + h, y2]), 0.009, ink::WARM, 1., 0.5);
    stage.disc(fr.at([x, y]), 0.013, ink::GOLD, 1., 0.8);
    let p = fr.at([x + h, (y + y2) / 2.]);
    stage.tag(
        [p[0] + 0.015, p[1]],
        format!("rise/h = {}", crate::short((y2 - y) / h)),
        ink::WARM,
        Anchor::Start,
    );
}

/// The rise over each step tried, against the slope worked out apart.
fn imp_plot(run: &Run) -> Plot {
    let c = run.slider(SIZE_LOOP).value();
    let (x, y) = point(run);
    let law = imp_law(c, x, y);
    let pts: Vec<[f64; 2]> = (0..=HALVINGS)
        .map(|k| [k as f64, rise(run, H0 * c * 0.5f64.powi(k as i32))])
        .collect();
    Plot {
        x: Axis::new("halvings of h", 0., HALVINGS as f64),
        y: Axis::around("rise over h", pts.iter().map(|p| p[1]).chain([law])),
        series: vec![
            Series::measured("rise over h", Trace::Dots, pts, ink::WARM),
            Series::theory("(cy − x²)/(y² − cx)", Trace::Level, vec![[0., law]]),
        ],
    }
}

fn imp_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let c = run.slider(SIZE_LOOP).value();
    let fr = frame(run);
    let (x, y) = point(run);
    algebra::places(
        run,
        &[
            F_X_Y.at(fr.at([x, y])),
            X.at(fr.at([x, fr.y.0])),
            Y.at(fr.at([fr.x.0, y])),
            X3.at(fr.at([2. * c, -0.9 * c])),
            Y3.at(fr.at([-0.9 * c, 2. * c])),
            MINUS_3C_X_Y.at(fr.at([1.5 * c, 1.5 * c])),
            D_Y3_OVER_DX_3Y2_DY_OVER_DX.at(fr.at([-0.9 * c, -0.9 * c])),
        ],
    )
}

pub static IMPLICIT_SPEC: Spec = Spec {
    after: Some(imp_after),
    ..Spec::new(implicit_form, imp_rows, imp_draw, imp_plot, imp_places)
};

pub const IMPLICIT: Lens = Lens {
    formula: Some("implicit-differentiation"),
    params: IMP_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Shrink the step again"),
    ..crate::math::spine::lens_of("implicit", |_| formed(&IMPLICIT_SPEC, IMP_PARAMS))
};
