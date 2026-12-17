use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::{chained, limit_of, power_slope, promised_c};
use crate::math::number::{at_x, formed, to_the_real};
use crate::math::{finite, pure};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT: Slider<Pure> = Slider::new(0, Range::new("the point", 0.5, 2., 1.2).sym("a"));
const POWER_TOP: Slider<Pure> =
    Slider::new(1, Range::new("power on top", 1., 5., 3.).whole().sym("m"));
const POWER_BELOW: Slider<Pure> =
    Slider::new(2, Range::new("power below", 1., 5., 2.).whole().sym("n"));

pub(crate) const LH_PARAMS: &[Param] = &[POINT.param, POWER_TOP.param, POWER_BELOW.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const G_X: Letter<Pure> = Letter::new("g(x)");
const F_OVER_G: Letter<Pure> = Letter::new("f/g");
const X_M: Letter<Pure> = Letter::new("x^m");
const XN: Letter<Pure> = Letter::new("xⁿ");
const X: Letter<Pure> = Letter::new("x");
const DF_OVER_DG: Letter<Pure> = Letter::new("df/dg");

const REACH: f64 = 0.4;
const SHOWN: usize = 10;
const MEASURED: usize = 44;

/// L'Hôpital's rule as a form: f(x) = xᵐ − aᵐ over g(x) = xⁿ − aⁿ, both zero at a, so f/g
/// there is 0/0; near a the ratio comes to the ratio of their slopes, f′(a)/g′(a).
pub fn lhopital_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(POINT, Letter::new("a"));
    let m = b.slider(POWER_TOP, Letter::new("m"));
    let n = b.slider(POWER_BELOW, Letter::new("n"));
    let x = b.named(b.axis::<Pure>(0), X);
    let xm = b.named(to_the_real(&b, x, m), X_M);
    let am = to_the_real(&b, a, m);
    let top = b.named(xm - am, F_X);
    let xn = b.named(to_the_real(&b, x, n), XN);
    let an = to_the_real(&b, a, n);
    let below = b.named(xn - an, G_X);
    let q = b.named(top / below, F_OVER_G);
    // Their slopes by the power rule, and the path (g, f) on the right: by the chain rule its
    // slope df/dg is df/dx times dx/dg.
    let fp = b.name::<Pure>(power_slope(&b, x, m), "f′(x)");
    b.hush(fp);
    let gp = b.name::<Pure>(power_slope(&b, x, n), "g′(x)");
    b.hush(gp);
    b.join(gp, fp);
    b.named(chained(&b, fp, b.number(1.) / gp), DF_OVER_DG);
    b.root(q);
    b.finish()
}

/// The slope of node `name` at `x`, from the form's own derivative.
fn slope_at(run: &Run, name: &str, x: f64) -> f64 {
    run.form.named(name).map_or(0., |i| {
        run.field([x, 0., 0.]).get(i).map_or(0., |(_, g)| g[0])
    })
}

/// Cauchy's c, by the mean value theorem's own code on F(t) = f(t)·g(x) − g(t)·f(x), zero at
/// a and at x: between them a c where its slope is zero, f′(c)/g′(c) = f(x)/g(x).
fn cauchy_c(run: &Run) -> Option<f64> {
    let (a, x) = (run.slider(POINT).value(), run.here[0]);
    let (fx, gx) = (at_x(run, "f(x)", x), at_x(run, "g(x)", x));
    let big_f = |t: f64| at_x(run, "f(x)", t) * gx - at_x(run, "g(x)", t) * fx;
    let big_f_slope = |t: f64| slope_at(run, "f(x)", t) * gx - slope_at(run, "g(x)", t) * fx;
    promised_c(big_f, big_f_slope, a, x, 16)
}

fn step_now(run: &Run) -> usize {
    ((run.t() * 2.).floor().max(0.) as usize).min(SHOWN)
}

fn lh_after(run: &mut Run) {
    let k = step_now(run);
    let h = (0..k).fold(REACH, |h, _| h / 2.);
    run.here = [run.slider(POINT).value() + h, 0., 0.];
}

/// What f/g comes to as x comes to a (the nearest value when it does not settle).
fn ratio_limit(run: &Run) -> f64 {
    let a = run.slider(POINT).value();
    limit_of(|x| at_x(run, "f/g", x), a, REACH, MEASURED)
}

/// Worked out apart: f′(a)/g′(a) = m·aᵐ⁻¹/(n·aⁿ⁻¹) = (m/n)·aᵐ⁻ⁿ (at any x, the path's slope
/// df/dg there).
pub(crate) fn lh_law(a: f64, m: f64, n: f64) -> f64 {
    m / n * a.powf(m - n)
}

fn lh_rows(run: &Run) -> Vec<Observable> {
    let (a, m, n) = (
        run.slider(POINT).value(),
        run.slider(POWER_TOP).value(),
        run.slider(POWER_BELOW).value(),
    );
    let law = lh_law(a, m, n);
    let (df, dg) = (slope_at(run, "f(x)", a), slope_at(run, "g(x)", a));
    let slopes = if dg.abs() > 1e-300 { df / dg } else { 0. };
    let x = run.here[0];
    let found = cauchy_c(run);
    // f(x)/g(x) worked out apart.
    let promise = (x.powf(m) - a.powf(m)) / (x.powf(n) - a.powf(n));
    let mut out = vec![
        Row::new("what f/g comes to", pure(ratio_limit(run)))
            .against(pure(law))
            .row(),
        Row::new("f′(a)/g′(a)", pure(slopes))
            .against(pure(law))
            .row(),
        Row::new("f/g now", pure(at_x(run, "f/g", x))).row(),
    ];
    out.extend(match found {
        Some(c) => {
            let at_c = slope_at(run, "f(x)", c) / slope_at(run, "g(x)", c);
            vec![
                Row::new("c, the mean value theorem's", pure(c)).row(),
                Row::new("f′(c)/g′(c), c between a and x", pure(finite(at_c)))
                    .against(pure(promise))
                    .checks("mean-value")
                    .row(),
            ]
        }
        None => vec![
            Row::new("c, the mean value theorem's", pure(0.))
                .row()
                .found_none(),
            Row::new("f′(c)/g′(c), c between a and x", pure(0.))
                .against(pure(promise))
                .checks("mean-value")
                .row()
                .found_none(),
        ],
    });
    out.extend([
        Row::new(
            "the path's slope df/dg, by the chain rule",
            pure(finite(at_x(run, "df/dg", x))),
        )
        .against(pure(finite(lh_law(x, m, n))))
        .row(),
        Row::new("x − a", pure(x - run.slider(POINT).value())).row(),
    ]);
    out
}

/// Two windows side by side: f and g against x on the left, the path (g, f) on the right.
fn frames(run: &Run) -> (Frame, Frame) {
    let a = run.slider(POINT).value();
    let xs = (a - REACH, a + REACH);
    let fs = sample(xs.0, xs.1, 40, |x| at_x(run, "f(x)", x));
    let gs = sample(xs.0, xs.1, 40, |x| at_x(run, "g(x)", x));
    let both = room(fs.iter().chain(&gs).map(|p| p[1]));
    let left = Frame::in_box([0.12, 0.15], [0.72, 0.85], xs, both);
    let gx = room(gs.iter().map(|p| p[1]));
    let fy = room(fs.iter().map(|p| p[1]));
    let right = Frame::in_box([0.9, 0.15], [1.5, 0.85], gx, fy);
    (left, right)
}

fn lh_draw(run: &Run, stage: &mut Stage) {
    let a = run.slider(POINT).value();
    let (left, right) = frames(run);
    left.axes(stage);
    let fs = sample(left.x.0, left.x.1, 120, |x| at_x(run, "f(x)", x));
    let gs = sample(left.x.0, left.x.1, 120, |x| at_x(run, "g(x)", x));
    left.curve(stage, &fs, 0.003, ink::WARM, 0.95);
    left.curve(stage, &gs, 0.003, ink::COOL, 0.95);
    stage.disc(left.at([a, 0.]), 0.01, ink::INK, 1., 0.5);
    if let Some(c) = cauchy_c(run).filter(|c| *c > left.x.0 && *c < left.x.1) {
        stage.disc(left.at([c, 0.]), 0.008, ink::VIOLET, 1., 0.6);
    }
    let p = left.at([left.x.1, fs.last().map_or(0., |q| q[1])]);
    stage.tag([p[0] + 0.01, p[1]], "f", ink::WARM, Anchor::Start);
    let p = left.at([left.x.1, gs.last().map_or(0., |q| q[1])]);
    stage.tag([p[0] + 0.01, p[1]], "g", ink::COOL, Anchor::Start);
    // The path (g(x), f(x)): through (0, 0) at x = a, its slope there the ratio f/g comes to.
    right.axes(stage);
    let path: Vec<[f32; 2]> = gs
        .iter()
        .zip(&fs)
        .map(|(g, f)| right.at([g[1], f[1]]))
        .collect();
    stage.path(&path, 0.003, ink::VIOLET, 0.95, 0.3);
    let x = run.here[0];
    let (gx, fx) = (at_x(run, "g(x)", x), at_x(run, "f(x)", x));
    stage.line(
        right.at([0., 0.]),
        right.at([gx, fx]),
        0.002,
        ink::GOLD,
        0.9,
        0.3,
    );
    stage.disc(right.at([gx, fx]), 0.011, ink::GOLD, 1., 0.7);
    stage.disc(left.at([x, fx]), 0.009, ink::WARM, 1., 0.6);
    stage.disc(left.at([x, gx]), 0.009, ink::COOL, 1., 0.6);
    let o = right.at([0., 0.]);
    stage.tag(
        [o[0], right.max[1] + 0.09],
        format!("f/g = {}", crate::short(at_x(run, "f/g", x))),
        ink::GOLD,
        Anchor::Middle,
    );
}

fn lh_plot(run: &Run) -> Plot {
    let (a, m, n) = (
        run.slider(POINT).value(),
        run.slider(POWER_TOP).value(),
        run.slider(POWER_BELOW).value(),
    );
    let law = lh_law(a, m, n);
    let side = |s: f64| -> Vec<[f64; 2]> {
        (0..=SHOWN)
            .map(|k| {
                [
                    k as f64,
                    at_x(run, "f/g", a + s * REACH * 0.5f64.powi(k as i32)),
                ]
            })
            .collect()
    };
    let (below, above) = (side(-1.), side(1.));
    Plot {
        x: Axis::new("steps of halving", 0., SHOWN as f64),
        y: Axis::around("f/g", below.iter().chain(&above).map(|p| p[1]).chain([law])),
        series: vec![
            Series::measured("from below", Trace::Dots, below, ink::COOL),
            Series::measured("from above", Trace::Dots, above, ink::WARM),
            Series::theory("f′(a)/g′(a)", Trace::Level, vec![[0., law]]),
        ],
    }
}

fn lh_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.slider(POINT).value();
    let (left, right) = frames(run);
    let x = run.here[0];
    let (gx, fx) = (at_x(run, "g(x)", x), at_x(run, "f(x)", x));
    let end = a + REACH * 0.8;
    algebra::places(
        run,
        &[
            F_X.at(left.at([x, fx])),
            G_X.at(left.at([x, gx])),
            F_OVER_G.at(right.at([gx, fx])),
            X_M.at(left.at([end, at_x(run, "f(x)", end)])),
            XN.at(left.at([end, at_x(run, "g(x)", end)])),
            X.at(left.at([x, left.y.0])),
            DF_OVER_DG.at(right.at([gx, fx])),
        ],
    )
}

pub static LHOPITAL_SPEC: Spec = Spec {
    after: Some(lh_after),
    ..Spec::new(lhopital_form, lh_rows, lh_draw, lh_plot, lh_places)
};

pub const LHOPITAL: Lens = Lens {
    formula: Some("lhopital"),
    params: LH_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Approach again"),
    ..crate::math::spine::lens_of("lhopital", |_| formed(&LHOPITAL_SPEC, LH_PARAMS))
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Model, Shape};

    #[test]
    fn the_picture_marks_c_where_the_mean_value_theorem_finds_it() {
        let mut m = crate::algebra::Algebra::new(&LHOPITAL_SPEC, LH_PARAMS);
        m.step(crate::dt!(1.));
        // The rows: what f/g comes to, f′(a)/g′(a), f/g now, then c.
        let c = m
            .observables()
            .get(3)
            .map(crate::Observable::value)
            .expect("c");
        let mut stage = Stage::default();
        lh_draw(&m.run, &mut stage);
        let at = frames(&m.run).0.at([c, 0.]);
        let near = |p: [f32; 2]| (p[0] - at[0]).abs() < 1e-4 && (p[1] - at[1]).abs() < 1e-4;
        let marked = stage
            .sprites
            .iter()
            .any(|s| s.shape == Shape::Disc && s.color == ink::VIOLET && near(s.a));
        assert!(marked, "no mark at c = {c}");
    }
}
