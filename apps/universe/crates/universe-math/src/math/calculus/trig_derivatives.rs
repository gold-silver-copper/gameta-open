use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::kit::{Frame, sample};
use crate::math::calculus::{limit_of, slope_at};
use crate::math::number::{at_x, formed};
use crate::math::pure;
use crate::math::trigonometry::{cosine, sine, sine_of_sum};
use crate::units::Pure;
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{PI, TAU};

const ANGLE: Slider<Pure> = Slider::new(0, Range::new("the angle", 0., TAU, 1.).sym("x"));
const FREQUENCY: Slider<Pure> = Slider::new(1, Range::new("frequency", 0.5, 2., 1.).sym("ω"));

pub(crate) const TRIG_PARAMS: &[Param] = &[ANGLE.param, FREQUENCY.param];

const SIN_OMEGA_X: Letter<Pure> = Letter::new("sin ωx");
const COS_OMEGA_X: Letter<Pure> = Letter::new("cos ωx");
const OMEGA_X: Letter<Pure> = Letter::new("ωx");
const X: Letter<Pure> = Letter::new("x");

const H0: f64 = 0.8;
const HALVINGS: usize = 6;
const MEASURED: usize = 40;

/// The derivatives of sine and cosine as a form: the point (cos ωx, sin ωx) on the unit circle.
/// A step h in x turns it through ω·h; its height rises by about cos ωx times that, and its
/// width falls by about sin ωx times that.
pub fn trig_derivatives_form() -> Form {
    let b = Build::<Pure>::new();
    let _x0 = b.slider(ANGLE, Letter::new("x₀"));
    let w = b.slider(FREQUENCY, Letter::new("ω"));
    let x = b.named(b.axis::<Pure>(0), X);
    let wx = b.named(w * x, OMEGA_X);
    // The sines by the sine's own law, the cosines by the cosine's (each one part).
    let s = b.named(sine(&b, wx), SIN_OMEGA_X);
    let c = b.named(cosine(&b, wx), COS_OMEGA_X);
    // A step h on, by the addition rule, the identities' own law:
    // sin(ωx + ωh) = sin ωx·cos ωh + cos ωx·sin ωh.
    let h = b.constant::<Pure>(H0, "h");
    let wh = w * h;
    let (sh, ch) = (sine(&b, wh), cosine(&b, wh));
    b.join(sh, s);
    b.join(ch, c);
    b.hush(sh);
    b.hush(ch);
    let on = b.name::<Pure>(sine_of_sum(&b, [s, c], [sh, ch]), "sin(ωx + ωh)");
    b.name::<Pure>((on - s) / h, "rise over h");
    b.root(s);
    b.finish()
}

fn h_now(run: &Run) -> f64 {
    let k = ((run.t() / 0.6).floor().max(0.) as usize).min(HALVINGS);
    (0..k).fold(H0, |h, _| h / 2.)
}

/// The slope of node `name` at the angle, by the derivative's own law.
fn slope(run: &Run, name: &str) -> f64 {
    let x = run.slider(ANGLE).value();
    let v = slope_at(|u| at_x(run, name, u), x, H0);
    // What is left of rounding where the slope is nothing, read as nothing.
    if v.abs() < 1e-9 { 0. } else { v }
}

fn trig_after(run: &mut Run) {
    run.here = [run.slider(ANGLE).value(), 0., 0.];
    let h = h_now(run);
    if (run.get("h") - h).abs() > 1e-15 {
        run.set_const("h", h);
    }
}

/// sin θ worked apart, θ taken back by whole half turns first, so it is exactly 0 where θ is
/// a whole number of half turns (at x = 2π, ω = 1, not 2·10⁻¹⁶).
fn sin_apart(theta: f64) -> f64 {
    let halves = (theta / PI).floor();
    let sign = if halves.rem_euclid(2.) == 0. { 1. } else { -1. };
    sign * (theta - halves * PI).sin()
}

fn trig_rows(run: &Run) -> Vec<Observable> {
    let (x, w) = (run.slider(ANGLE).value(), run.slider(FREQUENCY).value());
    // sin h/h, read from the form at x = h/ω (so ωx = h).
    let ratio = limit_of(|h| at_x(run, "sin ωx", h / w) / h, 0., 1., MEASURED);
    vec![
        Row::new("slope of sin ωx", pure(slope(run, "sin ωx")))
            .against(pure(w * (w * x).cos()))
            .row(),
        Row::new("slope of cos ωx", pure(slope(run, "cos ωx")))
            .against(pure(-w * sin_apart(w * x)))
            .row(),
        Row::new("sin h / h as h → 0", pure(ratio))
            .against(pure(1.))
            .row(),
        // Read at the slider's angle, where the law is (the picture's place is set a step on).
        Row::new(
            "rise over h, by the addition rule",
            pure(run.value_of(Letter::<Pure>::new("rise over h"), [x, 0., 0.])),
        )
        .against(pure(
            ((w * (x + h_now(run))).sin() - (w * x).sin()) / h_now(run),
        ))
        .row(),
        Row::new("step h", pure(h_now(run))).row(),
    ]
}

/// The circle's centre and radius on the stage.
const CENTRE: [f32; 2] = [0.4, 0.5];
const RADIUS: f32 = 0.3;

fn on_circle(cos: f64, sin: f64) -> [f32; 2] {
    [
        CENTRE[0] + RADIUS * cos as f32,
        CENTRE[1] - RADIUS * sin as f32,
    ]
}

const GRAPH: Frame = Frame::in_box([0.85, 0.2], [1.5, 0.8], (0., TAU), (-1.15, 1.15));

fn trig_draw(run: &Run, stage: &mut Stage) {
    let x = run.slider(ANGLE).value();
    let h = h_now(run);
    let (s0, c0) = (at_x(run, "sin ωx", x), at_x(run, "cos ωx", x));
    let (s1, c1) = (at_x(run, "sin ωx", x + h), at_x(run, "cos ωx", x + h));
    // The unit circle, the point and where a step h turns it.
    stage.ring(CENTRE, RADIUS, 0.002, ink::DIM, 0.9, 0.);
    stage.line(
        [CENTRE[0] - RADIUS, CENTRE[1]],
        [CENTRE[0] + RADIUS, CENTRE[1]],
        0.0015,
        ink::WALL,
        1.,
        0.,
    );
    let (p0, p1) = (on_circle(c0, s0), on_circle(c1, s1));
    stage.line(CENTRE, p0, 0.002, ink::MUTED, 0.9, 0.);
    // The rise in height (sine) and the change in width (cosine) over the step.
    stage.line(p0, [p0[0], p1[1]], 0.004, ink::WARM, 0.95, 0.4);
    stage.line([p0[0], p1[1]], p1, 0.004, ink::COOL, 0.95, 0.4);
    stage.disc(p1, 0.009, ink::INK, 1., 0.5);
    stage.disc(p0, 0.013, ink::GOLD, 1., 0.8);
    stage.tag(
        [p0[0] + 0.015, (p0[1] + p1[1]) / 2.],
        format!("rise/h = {}", crate::short((s1 - s0) / h)),
        ink::WARM,
        Anchor::Start,
    );
    // The sine's graph with its chord over the step.
    let fr = GRAPH;
    fr.axes(stage);
    let pts = sample(0., TAU, 160, |t| at_x(run, "sin ωx", t));
    fr.curve(stage, &pts, 0.003, ink::VIOLET, 0.95);
    let cos = sample(0., TAU, 160, |t| at_x(run, "cos ωx", t));
    fr.curve(stage, &cos, 0.002, ink::COOL, 0.5);
    let m = (s1 - s0) / h;
    let chord = [[x - 0.6, s0 - 0.6 * m], [x + h + 0.6, s1 + 0.6 * m]];
    fr.curve(stage, &chord, 0.002, ink::GOLD, 0.9);
    stage.disc(fr.at([x, s0]), 0.01, ink::GOLD, 1., 0.7);
    stage.disc(fr.at([x, c0]), 0.008, ink::COOL, 1., 0.5);
    stage.tag(
        [CENTRE[0] - RADIUS, 0.92],
        format!("h = {}", crate::short(h)),
        ink::INK,
        Anchor::Start,
    );
}

/// The rise of sin ωx over each step tried, against ω·cos ωx.
fn trig_plot(run: &Run) -> Plot {
    let (x, w) = (run.slider(ANGLE).value(), run.slider(FREQUENCY).value());
    let law = w * (w * x).cos();
    let y = at_x(run, "sin ωx", x);
    let pts: Vec<[f64; 2]> = (0..=HALVINGS)
        .map(|k| {
            let h = H0 * 0.5f64.powi(k as i32);
            [k as f64, (at_x(run, "sin ωx", x + h) - y) / h]
        })
        .collect();
    Plot {
        x: Axis::new("halvings of h", 0., HALVINGS as f64),
        y: Axis::around("rise over h", pts.iter().map(|p| p[1]).chain([law])),
        series: vec![
            Series::measured("rise over h", Trace::Dots, pts, ink::WARM),
            Series::theory("ω·cos ωx", Trace::Level, vec![[0., law]]),
        ],
    }
}

fn trig_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = run.slider(ANGLE).value();
    let (s0, c0) = (at_x(run, "sin ωx", x), at_x(run, "cos ωx", x));
    let fr = GRAPH;
    let p0 = on_circle(c0, s0);
    algebra::places(
        run,
        &[
            SIN_OMEGA_X.at(fr.at([x, s0])),
            COS_OMEGA_X.at(fr.at([x, c0])),
            OMEGA_X.at([(CENTRE[0] + p0[0]) / 2., (CENTRE[1] + p0[1]) / 2.]),
            X.at(fr.at([x, fr.y.0])),
        ],
    )
}

pub static TRIG_DERIVATIVES_SPEC: Spec = Spec {
    after: Some(trig_after),
    ..Spec::new(
        trig_derivatives_form,
        trig_rows,
        trig_draw,
        trig_plot,
        trig_places,
    )
};

pub const TRIG_DERIVATIVES: Lens = Lens {
    params: TRIG_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Shrink the step again"),
    ..crate::math::spine::lens_of("trig-derivatives", |_| {
        formed(&TRIG_DERIVATIVES_SPEC, TRIG_PARAMS)
    })
};

static LAW: crate::law::Law = crate::law::Law::new("trig-derivatives");

/// The sine's slope, as a law called: d sin(c·x)/dx = c·cos(c·x).
pub fn slope_of_sin(c: f64, x: f64) -> f64 {
    LAW.gives(c * crate::math::trigonometry::cos(c * x))
}

/// The cosine's slope, as a law called: d cos(c·x)/dx = −c·sin(c·x).
pub fn slope_of_cos(c: f64, x: f64) -> f64 {
    LAW.gives(-c * crate::math::trigonometry::sin(c * x))
}

/// The cosine's slope, as a part of another lens's form: d cos(c·x)/dx = −c·sin(c·x),
/// marked there as this lens.
pub fn slope_of_cos_in<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    c: crate::algebra::N<'b, crate::units::One>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("trig-derivatives", "the cosine's slope", 0., || {
        -(c * crate::math::trigonometry::sine(b, c * x))
    })
}

/// The sine's slopes, as a part of another lens's form: its `j`-th slope at `a`, the sine a
/// quarter turn on for each, sin(a + j·π/2), marked there as this lens.
pub fn nth_slope_of_sin<'b, T: crate::units::Unit>(
    b: &'b crate::algebra::Build<T>,
    a: crate::algebra::N<'b, crate::units::One>,
    j: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("trig-derivatives", "the sine's j-th slope", 0., || {
        let turn = b.number(std::f64::consts::FRAC_PI_2);
        crate::math::trigonometry::sine(b, a + j * turn)
    })
}

/// [`slope_of_cos_in`], called once ([`crate::Lens::offer`]).
fn offered() -> crate::algebra::Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    slope_of_cos_in(&b, b.number(2.), b.number(0.5));
    cos_rate(&b, b.number(2.), b.number(3.), b.number(0.5));
    nth_slope_of_sin(&b, b.number(0.5), b.number(2.));
    b.finish()
}

/// The cosine's slope, as a part of another lens's form: the rate of A·cos θ as θ turns at
/// `omega`, −A·ω·sin θ (A of any unit, ω any rate), marked there as this lens.
pub fn cos_rate<'b, T, D, W>(
    b: &'b crate::algebra::Build<T>,
    amplitude: crate::algebra::N<'b, D>,
    omega: crate::algebra::N<'b, W>,
    theta: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, <D as crate::units::Times<W>>::Out>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<W>,
    <D as crate::units::Times<W>>::Out:
        crate::units::Times<crate::units::One, Out = <D as crate::units::Times<W>>::Out>,
{
    b.part("trig-derivatives", "the rate of A·cos θ", 0., || {
        -((amplitude * omega) * crate::math::trigonometry::sine(b, theta))
    })
}
