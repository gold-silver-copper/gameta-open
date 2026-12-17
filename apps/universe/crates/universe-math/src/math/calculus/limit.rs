use crate::algebra::{self, Build, Form, Letter, Limit, N, Run, Spec, Toward};
use crate::kit::{Frame, room, sample};
use crate::law::Law;
use crate::math::functions::{halved, one_output};
use crate::math::number::{at_x, closes_in, formed, size, to_the};
use crate::math::pure;
use crate::units::{Dimension, Pure, Unit};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT_X: Slider<Pure> =
    Slider::new(0, Range::new("the point x comes to", 0.5, 2., 1.).sym("a"));
const POWER: Slider<Pure> = Slider::new(1, Range::new("power", 2., 4., 3.).whole().sym("n"));
const TOLERANCE: Slider<Pure> =
    Slider::new(2, Range::new("tolerance", 0.02, 0.5, 0.3).log().sym("ε"));

pub(crate) const LIMIT_PARAMS: &[Param] = &[POINT_X.param, POWER.param, TOLERANCE.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const X: Letter<Pure> = Letter::new("x");
const X_MINUS_A: Letter<Pure> = Letter::new("x − a");
const A: Letter<Pure> = Letter::new("a");
const XN: Letter<Pure> = Letter::new("xⁿ");
const AN: Letter<Pure> = Letter::new("aⁿ");
const EPS: Letter<Pure> = Letter::new("ε");

/// How far from a the approach starts.
const REACH: f64 = 1.;
/// The approach's steps the picture shows, one every half second.
const SHOWN: usize = 12;
/// The approach's steps the verdict is read from.
const MEASURED: usize = 44;
/// Points the bound is checked on, either side.
const FINE: usize = 120;

/// The limit as a form: f(x) = (xⁿ − aⁿ)/(x − a), which has no value at x = a itself (0/0),
/// read as x comes toward a from either side. Both powers are the power's own law.
pub fn limit_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(POINT_X, A);
    let n = b.slider(POWER, Letter::new("n"));
    let _eps = b.slider(TOLERANCE, EPS);
    let x = b.named(b.axis::<Pure>(0), X);
    let xn = b.named(to_the(&b, x, n), XN);
    let an = b.named(to_the(&b, a, n), AN);
    let top = b.name::<Pure>(xn - an, "xⁿ − aⁿ");
    let gap = b.named(x - a, X_MINUS_A);
    let q = b.named(top / gap, F_X);
    b.root(q);
    b.finish()
}

/// The limit's own law, as a part of another lens's form: what `expr` comes to as its axis
/// `x` comes toward `toward`, approached from `reach` away by halving (its approach and
/// verdict, the same machine this lens measures with), marked there as this lens.
pub fn approach<'b, T: Unit, D: Dimension, X: Dimension>(
    b: &'b Build<T>,
    expr: N<'b, D>,
    x: N<'b, X>,
    toward: N<'b, X>,
    reach: N<'b, X>,
) -> N<'b, D> {
    b.part("limit", "the limit, approached", 0., || {
        b.limit_at(expr, x, toward, reach)
    })
}

/// The limit's own law as x grows without bound, as a part of another lens's form: what
/// `expr` comes to as its axis `x` grows from `from`, marked there as this lens.
pub fn approach_far<'b, T: Unit, D: Dimension, X: Dimension>(
    b: &'b Build<T>,
    expr: N<'b, D>,
    x: N<'b, X>,
    from: N<'b, X>,
) -> N<'b, D> {
    b.part("limit", "the limit, approached", 0., || {
        b.limit_far(expr, x, from)
    })
}

/// The limit's law as a function, for a lens that reads one from its numbers.
static LAW: Law = Law::new("limit");

/// What `f` comes to as its input comes toward `a`, approached from `reach` away by halving
/// `steps` times from either side (the same approach this lens measures with); where the two
/// sides do not settle on one value, the last value reached from above.
pub fn limit_of(f: impl Fn(f64) -> f64, a: f64, reach: f64, steps: usize) -> f64 {
    let lim = Limit::of(f, Toward::At(a), reach, steps);
    let l = lim
        .value()
        .unwrap_or_else(|| lim.above.last().map_or(0., |p| p[1]));
    LAW.gives(l)
}

/// The limit's own law as the input grows without bound, as a law called: what `f` comes to
/// as its input doubles from `from`, `steps` times (the same machine as [`approach_far`]);
/// none when the values do not settle.
pub fn limit_far_of(f: impl Fn(f64) -> f64, from: f64, steps: usize) -> Option<f64> {
    LAW.gives(Limit::of(f, Toward::Infinity, from, steps).value())
}

/// The first place of `values` (place, value), in order, from which every value is within
/// `eps` of `l` (the place after the last when the last is not): the limit's bound.
fn inside_from(values: &[[f64; 2]], l: f64, eps: f64) -> f64 {
    let mut from = values.last().map_or(0., |p| p[0] + 1.);
    for p in values.iter().rev() {
        if size(p[1] - l) < eps {
            from = p[0];
        } else {
            break;
        }
    }
    from
}

/// The limit's own bound, as a law called: the first place n of `values` (n, value) from
/// which every value is within `eps` of `l`, the N of "for every ε there is an N".
pub fn within_from(values: &[[f64; 2]], l: f64, eps: f64) -> f64 {
    LAW.gives(inside_from(values, l, eps))
}

/// [`approach`] and [`approach_far`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let x = b.axis::<Pure>(0);
    approach(&b, x, x, b.number(0.), b.number(0.1));
    approach_far(&b, b.number(1.) / x, x, b.number(1.));
    b.finish()
}

/// f at `x`, from the form.
fn f_at(run: &Run, x: f64) -> f64 {
    at_x(run, "f(x)", x)
}

/// The approach's step now, from the time: one every half second, up to [`SHOWN`].
fn step_now(run: &Run) -> usize {
    ((run.t() * 2.).floor().max(0.) as usize).min(SHOWN)
}

/// The largest δ within which every value on the grid either side stays within `eps` of `l`
/// (the distance read by order's own law), from `from`: halved until it holds, doubled while
/// it holds, then halved between.
fn sharpen(f: impl Fn(f64) -> f64, a: f64, l: f64, eps: f64, from: f64) -> f64 {
    // Every value of the grid, from the farthest in, within ε: the bound from its first place.
    let holds = |d: f64| {
        let side = |s: f64| -> Vec<[f64; 2]> {
            (0..FINE)
                .map(|j| {
                    let h = d * (FINE - j) as f64 / FINE as f64;
                    [j as f64, f(a + s * h)]
                })
                .collect()
        };
        inside_from(&side(-1.), l, eps) == 0. && inside_from(&side(1.), l, eps) == 0.
    };
    let mut lo = from;
    for _ in 0..60 {
        if holds(lo) {
            break;
        }
        lo /= 2.;
    }
    let mut hi = lo * 2.;
    while hi < REACH && holds(hi) {
        lo = hi;
        hi *= 2.;
    }
    halved(holds, lo, hi, 40).0
}

/// What the approach measured, kept in the run's log for the settings it was made at:
/// [a, n], [ε, parts present], [limit, δ]; with no limit, the nearest value and a δ of 0 (none
/// works).
fn measure(run: &mut Run) {
    let key = [
        [run.slider(POINT_X).value(), run.slider(POWER).value()],
        [run.slider(TOLERANCE).value(), run.parts_mask()],
    ];
    if run.log.get(..2) == Some(&key[..]) {
        return;
    }
    let (a, eps) = (run.slider(POINT_X).value(), run.slider(TOLERANCE).value());
    let f = |x: f64| f_at(run, x);
    let lim = Limit::of(f, Toward::At(a), REACH, MEASURED);
    let (l, d) = match lim.value() {
        Some(l) => {
            let d = lim
                .bound(f, eps, FINE)
                .map_or(0., |d| sharpen(f, a, l, eps, d));
            (l, d)
        }
        None => (lim.above.last().map_or(0., |p| p[1]), 0.),
    };
    run.log = vec![key[0], key[1], [l, d]];
}

fn limit_after(run: &mut Run) {
    measure(run);
    let k = step_now(run);
    let h = (0..k).fold(REACH, |h, _| h / 2.);
    run.here = [run.slider(POINT_X).value() + h, 0., 0.];
}

fn measured(run: &Run) -> (f64, f64) {
    run.log.get(2).map_or((0., 0.), |p| (p[0], p[1]))
}

/// The limit worked out apart: n·aⁿ⁻¹.
pub(crate) fn limit_law(a: f64, n: f64) -> f64 {
    n * a.powf(n - 1.)
}

/// The δ for `eps` worked out apart: f(a + h) − n·aⁿ⁻¹ is the sum over j from 2 to n of
/// C(n, j)·aⁿ⁻ʲ·hʲ⁻¹, which grows with h > 0 faster than it does on the other side (a > 0),
/// so δ is where it reaches `eps` on the right, found by halving.
pub(crate) fn delta_law(a: f64, n: u32, eps: f64) -> f64 {
    let over = |h: f64| {
        let mut c = f64::from(n);
        let mut s = 0.;
        for j in 2..=n {
            c *= f64::from(n + 1 - j) / f64::from(j);
            s += c * a.powi((n - j) as i32) * h.powi(j as i32 - 1);
        }
        s
    };
    halved(|h| over(h) < eps, 0., REACH * 4., 80).0
}

fn limit_rows(run: &Run) -> Vec<Observable> {
    let (a, n, eps) = (
        run.slider(POINT_X).value(),
        run.slider(POWER).value(),
        run.slider(TOLERANCE).value(),
    );
    let (l, d) = measured(run);
    let x = run.here[0];
    let mut rows = vec![
        Row::new("what f(x) comes to", pure(l))
            .against(pure(limit_law(a, n)))
            .row(),
        Row::new("δ for this ε", pure(d))
            .against(pure(delta_law(a, n.round() as u32, eps)))
            .row(),
        Row::new("x − a", pure(x - a)).row(),
        Row::new("f(x)", pure(f_at(run, x))).row(),
        Row::new("|f(x) − L|", pure(size(f_at(run, x) - l))).row(),
    ];
    // The real numbers' own code on the run's brackets: f from below and from above a, the
    // steps halving, nest and close on one number (the line has no gaps).
    let hs: Vec<f64> = (0..BRACKETS).map(|k| REACH / 4. * 0.5f64.powi(k)).collect();
    let lower: Vec<f64> = hs.iter().map(|h| f_at(run, a - h)).collect();
    let upper: Vec<f64> = hs.iter().map(|h| f_at(run, a + h)).collect();
    rows.extend(match closes_in(&lower, &upper) {
        Some(on) => [Row::new("the number the brackets close on", pure(on))
            .against(pure(limit_law(a, n)))
            .checks("real-numbers")
            .row()],
        None => [Row::new("the number the brackets close on", pure(0.))
            .against(pure(limit_law(a, n)))
            .checks("real-numbers")
            .row()
            .found_none()],
    });
    // The function's own code on the run's samples: the one output at x, against f(x) worked
    // out apart.
    let xs: Vec<f64> = (0..=SHOWN)
        .flat_map(|k| {
            let h = REACH * 0.5f64.powi(k as i32);
            [a - h, a + h]
        })
        .collect();
    let ys: Vec<f64> = xs.iter().map(|&u| f_at(run, u)).collect();
    rows.extend(match one_output(&xs, &ys, x) {
        Some(y) => [Row::new("f(x), its one output", pure(y))
            .against(pure((x.powf(n) - a.powf(n)) / (x - a)))
            .checks("function")
            .row()],
        None => [Row::new("f gives no one output at x", pure(0.)).row()],
    });
    rows
}

/// The brackets the real numbers' check is run on.
const BRACKETS: i32 = 40;

fn frame(run: &Run) -> Frame {
    let a = run.slider(POINT_X).value();
    let (l, _) = measured(run);
    let xs = (a - REACH, a + REACH);
    let pts = sample(xs.0, xs.1, 60, |x| f_at(run, x));
    let ys = room(pts.iter().map(|p| p[1]).chain([l]));
    Frame::new(xs, ys)
}

fn limit_draw(run: &Run, stage: &mut Stage) {
    let (a, eps) = (run.slider(POINT_X).value(), run.slider(TOLERANCE).value());
    let (l, d) = measured(run);
    let fr = frame(run);
    // The band of values within ε of the limit, and the band of x within δ of a.
    if l.is_finite() {
        fr.level_band(stage, l - eps, l + eps, ink::GOLD, 0.16);
    }
    if d > 0. {
        fr.width_band(stage, a - d, a + d, ink::COOL, 0.14);
    }
    fr.axes(stage);
    // The curve, each side apart: it has no value at a itself.
    for (lo, hi) in [(a - REACH, a - 1e-3), (a + 1e-3, a + REACH)] {
        let pts = sample(lo, hi, 120, |x| f_at(run, x));
        fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    }
    if l.is_finite() {
        stage.ring(fr.at([a, l]), 0.012, 0.004, ink::INK, 0.9, 0.2);
        let p = fr.at([a + REACH, l]);
        stage.tag(
            [p[0] + 0.01, p[1]],
            format!("{} ± {}", crate::short(l), crate::short(eps)),
            ink::GOLD,
            Anchor::Start,
        );
    }
    if d > 0. {
        let p = fr.at([a + d, fr.y.1]);
        stage.tag(
            [p[0], p[1] - 0.02],
            format!("δ = {}", crate::short(d)),
            ink::COOL,
            Anchor::Start,
        );
    }
    // The approach so far: x halving its distance to a from each side.
    let k = step_now(run);
    for j in 0..=k {
        let h = REACH * 0.5f64.powi(j as i32);
        let newest = j == k;
        let r = if newest { 0.013 } else { 0.007 };
        for (x, c) in [(a - h, ink::COOL), (a + h, ink::WARM)] {
            let y = f_at(run, x);
            if y.is_finite() && y >= fr.y.0 && y <= fr.y.1 {
                stage.disc(fr.at([x, y]), r, c, 0.95, if newest { 0.8 } else { 0.2 });
            }
        }
    }
    let h = REACH * 0.5f64.powi(k as i32);
    let p = fr.at([a, fr.y.0]);
    stage.tag(
        [p[0], p[1] + 0.09],
        format!("x = a ± {}", crate::short(h)),
        ink::INK,
        Anchor::Middle,
    );
}

fn limit_plot(run: &Run) -> Plot {
    let a = run.slider(POINT_X).value();
    let (l, _) = measured(run);
    let side = |s: f64| -> Vec<[f64; 2]> {
        (0..=SHOWN)
            .map(|j| {
                let x = a + s * REACH * 0.5f64.powi(j as i32);
                [j as f64, f_at(run, x)]
            })
            .collect()
    };
    let (below, above) = (side(-1.), side(1.));
    Plot {
        x: Axis::new("steps of halving", 0., SHOWN as f64),
        y: Axis::around("f(x)", below.iter().chain(&above).map(|p| p[1]).chain([l])),
        series: vec![
            Series::measured("from below", Trace::Dots, below, ink::COOL),
            Series::measured("from above", Trace::Dots, above, ink::WARM),
            Series::theory("n·aⁿ⁻¹", Trace::Level, vec![[0., l]]),
        ],
    }
}

fn limit_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.slider(POINT_X).value();
    let fr = frame(run);
    let x = run.here[0];
    let fx = f_at(run, x).clamp(fr.y.0, fr.y.1);
    let right = a + REACH * 0.8;
    algebra::places(
        run,
        &[
            F_X.at(fr.at([x, fx])),
            X.at(fr.at([x, fr.y.0])),
            X_MINUS_A.at(fr.at([(a + x) / 2., fr.y.0])),
            A.at(fr.at([a, fr.y.0])),
            XN.at(fr.at([right, f_at(run, right).clamp(fr.y.0, fr.y.1)])),
            AN.at(fr.at([a - REACH * 0.3, fr.y.0])),
            EPS.at(fr.at([a + REACH, measured(run).0])),
        ],
    )
}

pub static LIMIT_SPEC: Spec = Spec {
    after: Some(limit_after),
    ..Spec::new(limit_form, limit_rows, limit_draw, limit_plot, limit_places)
};

pub const LIMIT: Lens = Lens {
    formula: Some("limit-definition"),
    params: LIMIT_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Approach again"),
    ..crate::math::spine::lens_of("limit", |_| formed(&LIMIT_SPEC, LIMIT_PARAMS))
};
