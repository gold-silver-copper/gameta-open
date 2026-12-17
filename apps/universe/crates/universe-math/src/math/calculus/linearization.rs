use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, room, sample};
use crate::math::calculus::slope_at;
use crate::math::functions::along;
use crate::math::number::{at_x, formed, to_the_real};
use crate::math::pure;
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};

const POINT: Slider<Pure> = Slider::new(0, Range::new("the point", 0.5, 3., 1.).sym("a"));
const POWER: Slider<Pure> = Slider::new(1, Range::new("power", 0.5, 3., 0.5).sym("p"));
const FIRST_DISTANCE: Slider<Pure> =
    Slider::new(2, Range::new("first distance", 0.2, 1.5, 1.).sym("h₀"));

pub(crate) const LIN_PARAMS: &[Param] = &[POINT.param, POWER.param, FIRST_DISTANCE.param];

const F_X: Letter<Pure> = Letter::new("f(x)");
const L_X: Letter<Pure> = Letter::new("L(x)");
const F_X_MINUS_L_X: Letter<Pure> = Letter::new("f(x) − L(x)");
const F_A: Letter<Pure> = Letter::new("f(a)");
const S: Letter<Pure> = Letter::new("s");
const X_MINUS_A: Letter<Pure> = Letter::new("x − a");

/// How many times the distance halves, one every 0.6 s.
const HALVINGS: usize = 8;

/// The tangent line as a form: f(x) = xᵖ and the line through (a, f(a)) with f's slope there,
/// L(x) = f(a) + s·(x − a); near a the line and the curve part by less than the distance
/// squared.
pub fn linearization_form() -> Form {
    let b = Build::<Pure>::new();
    let a = b.slider(POINT, Letter::new("a"));
    let p = b.slider(POWER, Letter::new("p"));
    let _h0 = b.slider(FIRST_DISTANCE, Letter::new("h₀"));
    let x = b.name::<Pure>(b.axis::<Pure>(0), "x");
    let fx = b.named(to_the_real(&b, x, p), F_X);
    let fa = b.named(to_the_real(&b, a, p), F_A);
    b.join(fa, fx);
    let s = b.constant_as(0., S);
    let gap = b.named(x - a, X_MINUS_A);
    // Along the line through (a, f(a)) with the slope there, by the line's own law.
    let line = b.named(along(&b, fa, s, gap), L_X);
    b.named(fx - line, F_X_MINUS_L_X);
    b.root(line);
    b.finish()
}

fn h_now(run: &Run) -> f64 {
    let k = ((run.t() / 0.6).floor().max(0.) as usize).min(HALVINGS);
    (0..k).fold(run.slider(FIRST_DISTANCE).value(), |h, _| h / 2.)
}

/// f's slope at a, by the derivative's own law.
fn slope_of_f(run: &Run) -> f64 {
    let a = run.slider(POINT).value();
    slope_at(|x| at_x(run, "f(x)", x), a, 0.25 * a)
}

/// The slope is measured, then given to the line; x is read a distance h past a.
fn lin_after(run: &mut Run) {
    let s = slope_of_f(run);
    if (run.get("s") - s).abs() > 1e-12 {
        run.set_const("s", s);
    }
    run.here = [run.slider(POINT).value() + h_now(run), 0., 0.];
}

/// The slope and the bend worked out apart: s = p·aᵖ⁻¹, and (f − L)/h² comes to
/// p(p − 1)·aᵖ⁻²/2 as h shrinks.
pub(crate) fn lin_law(a: f64, p: f64) -> (f64, f64) {
    (p * a.powf(p - 1.), p * (p - 1.) * a.powf(p - 2.) / 2.)
}

/// (f − L)/h² at the distance now (what is left of rounding, under 10⁻⁹, read as nothing).
fn bend(run: &Run) -> f64 {
    let h = h_now(run);
    let b = at_x(run, "f(x) − L(x)", run.slider(POINT).value() + h) / (h * h);
    if b.abs() < 1e-9 { 0. } else { b }
}

fn lin_rows(run: &Run) -> Vec<Observable> {
    let (a, p) = (run.slider(POINT).value(), run.slider(POWER).value());
    let (s, b) = lin_law(a, p);
    let h = h_now(run);
    let e = at_x(run, "f(x) − L(x)", a + h);
    vec![
        Row::new("slope of the line", run.q(S))
            .against(pure(s))
            .row(),
        // Judged once h has halved its last: (f − L)/h² comes to f″(a)/2 as h goes to 0.
        {
            let row = Row::new("(f − L)/h²", pure(bend(run)))
                .against(pure(b))
                .row();
            if run.t() / 0.6 >= HALVINGS as f64 {
                row
            } else {
                row.waiting()
            }
        },
        Row::new("distance h", pure(h)).row(),
        Row::new("f − L at a + h", pure(e)).row(),
    ]
}

/// The window: a ± twice the distance now, so it closes in on a as the distance halves.
fn frame(run: &Run) -> Frame {
    let a = run.slider(POINT).value();
    let w = 2. * h_now(run);
    let xs = ((a - w).max(1e-3), a + w);
    let pts = sample(xs.0, xs.1, 60, |x| at_x(run, "f(x)", x));
    let line = sample(xs.0, xs.1, 2, |x| at_x(run, "L(x)", x));
    Frame::new(xs, room(pts.iter().chain(&line).map(|q| q[1])))
}

fn lin_draw(run: &Run, stage: &mut Stage) {
    let a = run.slider(POINT).value();
    let h = h_now(run);
    let fr = frame(run);
    fr.axes(stage);
    let line = sample(fr.x.0, fr.x.1, 2, |x| at_x(run, "L(x)", x));
    fr.curve(stage, &line, 0.003, ink::GOLD, 0.9);
    let pts = sample(fr.x.0, fr.x.1, 160, |x| at_x(run, "f(x)", x));
    fr.curve(stage, &pts, 0.0035, ink::VIOLET, 0.95);
    let fa = at_x(run, "f(x)", a);
    stage.disc(fr.at([a, fa]), 0.012, ink::INK, 1., 0.6);
    // The gap between the curve and the line, a distance h past a.
    let x = a + h;
    let (fx, lx) = (at_x(run, "f(x)", x), at_x(run, "L(x)", x));
    stage.line(fr.at([x, fx]), fr.at([x, lx]), 0.004, ink::HOT, 0.95, 0.5);
    stage.disc(fr.at([x, fx]), 0.009, ink::VIOLET, 1., 0.5);
    stage.disc(fr.at([x, lx]), 0.009, ink::GOLD, 1., 0.5);
    let mid = fr.at([x, (fx + lx) / 2.]);
    stage.tag(
        [mid[0] + 0.015, mid[1]],
        format!("f − L = {}", crate::short(fx - lx)),
        ink::HOT,
        Anchor::Start,
    );
    let foot = fr.at([a, fr.y.0]);
    stage.tag(
        [foot[0], foot[1] + 0.09],
        format!("seen within {} of a", crate::short(2. * h)),
        ink::MUTED,
        Anchor::Middle,
    );
}

/// The gap at each distance tried, against (f − L)/h² times h², on logarithmic steps.
fn lin_plot(run: &Run) -> Plot {
    let (a, p, h0) = (
        run.slider(POINT).value(),
        run.slider(POWER).value(),
        run.slider(FIRST_DISTANCE).value(),
    );
    let (_, b) = lin_law(a, p);
    let pts: Vec<[f64; 2]> = (0..=HALVINGS)
        .map(|k| {
            let h = h0 * 0.5f64.powi(k as i32);
            [k as f64, at_x(run, "f(x) − L(x)", a + h) / (h * h)]
        })
        .collect();
    Plot {
        x: Axis::new("halvings of h", 0., HALVINGS as f64),
        y: Axis::around("(f − L)/h²", pts.iter().map(|q| q[1]).chain([b])),
        series: vec![
            Series::measured("(f − L)/h²", Trace::Dots, pts, ink::HOT),
            Series::theory("p(p − 1)·a^(p − 2)/2", Trace::Level, vec![[0., b]]),
        ],
    }
}

fn lin_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let a = run.slider(POINT).value();
    let h = h_now(run);
    let fr = frame(run);
    let x = a + h;
    let (fx, lx) = (at_x(run, "f(x)", x), at_x(run, "L(x)", x));
    let back = a - 1.5 * h;
    algebra::places(
        run,
        &[
            F_X.at(fr.at([x, fx])),
            L_X.at(fr.at([x, lx])),
            F_X_MINUS_L_X.at(fr.at([x, (fx + lx) / 2.])),
            F_A.at(fr.at([a, at_x(run, "f(x)", a)])),
            S.at(fr.at([back, at_x(run, "L(x)", back)])),
            X_MINUS_A.at(fr.at([a + h / 2., fr.y.0])),
        ],
    )
}

pub static LINEARIZATION_SPEC: Spec = Spec {
    after: Some(lin_after),
    ..Spec::new(linearization_form, lin_rows, lin_draw, lin_plot, lin_places)
};

pub const LINEARIZATION: Lens = Lens {
    formula: Some("linear-approximation"),
    params: LIN_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Close in again"),
    ..crate::math::spine::lens_of("linearization", |_| formed(&LINEARIZATION_SPEC, LIN_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("linearization");

/// The tangent line's own law, as a part of another lens's form: where the line through
/// (`x`, `g`) with slope `slope` crosses zero, x − g/slope, marked there as this lens.
pub fn tangent_zero<'b, T, D, X>(
    b: &'b Build<T>,
    g: crate::algebra::N<'b, D>,
    slope: crate::algebra::N<'b, <D as crate::units::Per<X>>::Out>,
    x: crate::algebra::N<'b, X>,
) -> crate::algebra::N<'b, X>
where
    T: crate::units::Unit,
    D: crate::units::Per<X>,
    X: crate::units::Dimension,
    D: crate::units::Per<<D as crate::units::Per<X>>::Out, Out = X>,
{
    b.part(
        "linearization",
        "where the tangent crosses zero",
        0.,
        || x - g / slope,
    )
}

/// [`tangent_zero`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    tangent_zero(&b, b.number(1.), b.number(2.), b.number(3.));
    b.finish()
}

/// The tangent line's own law, as a law called: f(a) + f′(a)·(x − a), the value at `x` of
/// the line through (a, f(a)) with the slope there.
pub fn tangent_line(f_a: f64, slope_a: f64, a: f64, x: f64) -> f64 {
    LAW.gives(f_a + slope_a * (x - a))
}
