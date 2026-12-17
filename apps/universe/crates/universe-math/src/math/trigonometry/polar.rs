use super::{Frame, angle_to, cosine, hypotenuse, path_of, pure, sine};
use crate::algebra::{self, Build, Form, Letter, N, Run, Spec};
use crate::math::functions::point_of;
use crate::math::number::formed;
use crate::units::{Dimension, One, Pure, Q, Radian, Times};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{PI, TAU};

const AT_SIDE: Slider<Pure> =
    Slider::new(0, Range::new("distance at the side", 0.2, 1.5, 1.).sym("a"));
const SWING: Slider<Pure> =
    Slider::new(1, Range::new("swing with the angle", 0., 1., 0.6).sym("b"));

pub(crate) const POLAR_PARAMS: &[Param] = &[AT_SIDE.param, SWING.param];

const A: Letter<Pure> = Letter::new("a");
const B: Letter<Pure> = Letter::new("b");
const THETA: Letter<Radian> = Letter::new("θ");
const R: Letter<Pure> = Letter::new("r");
const BACK: Letter<Pure> = Letter::new("√(x² + y²)");
const ANGLE_BACK: Letter<Radian> = Letter::new("angle to (x, y)");
const X: Letter<Pure> = Letter::new("x");
const Y: Letter<Pure> = Letter::new("y");
const COS: Letter<Pure> = Letter::new("cos θ");
/// An angle of one radian.
const RADIAN: Q<Radian> = Q::new(1.);

/// Seconds a turn of the angle takes.
const TURN: f64 = 7.;

/// A point given by its distance and angle, r = a + b·cos θ with θ turning, put on the
/// plane as x = r cos θ, y = r sin θ (the cosine's and the sine's own laws), and read back:
/// its distance √(x² + y²), by Pythagoras, and its angle, the angle to the point (x, y).
pub fn polar_form() -> Form {
    let f = Build::<Pure>::new();
    let a = f.slider(AT_SIDE, A);
    let b = f.slider(SWING, B);
    let rate = f.constant::<Pure>(TAU / TURN, "2π/7 s");
    let th = f.named(rate * f.t(), THETA);
    let c = f.named(cosine(&f, th), COS);
    let s = sine(&f, th);
    let r = f.named(a + b * c, R);
    let [x, y] = placed(r, c, s);
    let x = f.named(x, X);
    let y = f.named(y, Y);
    f.named(hypotenuse(&f, x, y), BACK);
    f.named(angle_to(&f, y, x), ANGLE_BACK);
    f.root(y);
    f.finish()
}

/// The point at distance `r` along the direction whose cosine and sine are `c` and `s`.
fn placed<'b, D>(r: N<'b, D>, c: N<'b, One>, s: N<'b, One>) -> [N<'b, D>; 2]
where
    D: Dimension + Times<One, Out = D>,
{
    [r * c, r * s]
}

/// The angle and distance the point was given, as the angle to it and its distance read
/// back should be: a negative distance is the same distance the other way.
fn given(run: &Run) -> (f64, f64) {
    let (a, b) = (run.slider(AT_SIDE).value(), run.slider(SWING).value());
    let th = TAU / TURN * run.t();
    let r = a + b * th.cos();
    let ang = if r < 0. { th + PI } else { th };
    (r.abs(), (ang + PI).rem_euclid(TAU) - PI)
}

fn polar_rows(run: &Run) -> Vec<Observable> {
    let (r, ang) = given(run);
    let got = run.q(ANGLE_BACK).value();
    // The same angle a whole turn on reads the same.
    let got = if (got - ang).abs() > PI {
        got - TAU * ((got - ang) / TAU).round()
    } else {
        got
    };
    vec![
        Row::new("distance read back", run.q(BACK))
            .against(pure(r))
            .row(),
        Row::new("angle read back", RADIAN * got)
            .against(RADIAN * ang)
            .row(),
        Row::new("r", run.q(R)).row(),
        // The point the graph plots at the time now, by the graph's own law.
        Row::new(
            "the plotted point's height",
            pure(point_of(|_| run.get("y"), run.t()).1),
        )
        .against(pure({
            let th = TAU / TURN * run.t();
            (run.slider(AT_SIDE).value() + run.slider(SWING).value() * th.cos()) * th.sin()
        }))
        .row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.06], [1.3, 0.94]);

fn frame() -> Frame {
    Frame::fit(&[[-1.6, -2.6], [2.6, 2.6]], BOX)
}

fn polar_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    // The polar grid: rings of equal distance and rays of equal angle.
    for k in 1..=5 {
        stage.ring(o, fr.len(0.5 * f64::from(k)), 0.0012, ink::WALL, 0.9, 0.);
    }
    for k in 0..12 {
        let a = TAU * f64::from(k) / 12.;
        stage.line(
            o,
            fr.at([2.5 * a.cos(), 2.5 * a.sin()]),
            0.0012,
            ink::WALL,
            0.9,
            0.,
        );
    }
    // The curve the point has traced, from the form's x and y.
    // The whole curve as the law gives it, faint; the form's own trace over it.
    let (a, b) = (run.slider(AT_SIDE).value(), run.slider(SWING).value());
    let law: Vec<[f32; 2]> = (0..=240)
        .map(|i| {
            let t = TAU * f64::from(i) / 240.;
            let r = a + b * t.cos();
            fr.at([r * t.cos(), r * t.sin()])
        })
        .collect();
    stage.path(&law, 0.0015, ink::MUTED, 0.35, 0.);
    let trail: Vec<[f32; 2]> = path_of(run, X, Y).iter().map(|p| fr.at(*p)).collect();
    stage.path(&trail, 0.0035, ink::VIOLET, 0.95, 0.4);
    let (x, y, r) = (run.get("x"), run.get("y"), run.get("r"));
    let th = run.get("θ");
    let p = fr.at([x, y]);
    // The angle's ray, the distance along it, the point's x and y.
    let ray = fr.at([2.5 * th.cos(), 2.5 * th.sin()]);
    stage.line(o, ray, 0.0015, ink::GOLD, 0.5, 0.);
    stage.line(o, p, 0.004, ink::GOLD, 1., 0.5);
    stage.line(fr.at([x, 0.]), p, 0.002, ink::GREEN, 0.8, 0.);
    stage.line(o, fr.at([x, 0.]), 0.002, ink::COOL, 0.8, 0.);
    stage.disc(p, 0.012, ink::INK, 1., 0.8);
    stage.tag(
        [p[0] + 0.02, p[1] - 0.02],
        format!("r = {}", crate::short(r)),
        ink::GOLD,
        Anchor::Start,
    );
}

fn polar_plot(run: &Run) -> Plot {
    let (a, b) = (run.slider(AT_SIDE).value(), run.slider(SWING).value());
    let th = (TAU / TURN * run.t()).rem_euclid(TAU);
    Plot {
        x: Axis::new("angle θ", 0., TAU).word("rad"),
        y: Axis::new("r", -1., 2.6),
        series: vec![
            Series::law("a + b·cos θ", 0., TAU, 120, |t| a + b * t.cos()),
            Series::measured("r", Trace::Dots, vec![[th, run.get("r")]], ink::GOLD),
        ],
    }
}

fn polar_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let (x, y) = (run.get("x"), run.get("y"));
    let th = run.get("θ");
    algebra::places(
        run,
        &[
            THETA.at(fr.at([0.3 * (th / 2.).cos(), 0.3 * (th / 2.).sin()])),
            R.at(fr.at([x / 2., y / 2.])),
            X.at(fr.at([x / 2., 0.])),
            Y.at(fr.at([x, y / 2.])),
            BACK.at(fr.at([x * 0.75, y * 0.75])),
            ANGLE_BACK.at(fr.at([0.45 * (th / 2.).cos(), 0.45 * (th / 2.).sin()])),
            COS.at(fr.at([x / 2., -0.1])),
        ],
    )
}

pub static POLAR_SPEC: Spec =
    Spec::new(polar_form, polar_rows, polar_draw, polar_plot, polar_places);

pub const POLAR: Lens = Lens {
    formula: Some("polar-form"),
    params: POLAR_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Trace it again"),
    ..crate::math::spine::lens_of("polar", |_| formed(&POLAR_SPEC, POLAR_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("polar");

/// Polar coordinates, as a law called: [r, θ] of the point (x, y).
pub fn to_polar(x: f64, y: f64) -> [f64; 2] {
    use crate::math::trigonometry::{angle, long_side};
    LAW.gives([long_side(x, y), angle(y, x)])
}

/// Polar coordinates, as a law called: the point (r·cos θ, r·sin θ).
pub fn from_polar(r: f64, theta: f64) -> [f64; 2] {
    use crate::math::trigonometry::{cos, sin};
    LAW.gives([r * cos(theta), r * sin(theta)])
}

/// Polar coordinates, as a part of another lens's form: the point (r·cos θ, r·sin θ) of a
/// distance `r` of any unit, marked there as this lens (both coordinates taken away
/// together).
pub fn from_polar_in<'b, T, D>(
    b: &'b crate::algebra::Build<T>,
    r: crate::algebra::N<'b, D>,
    theta: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::Vector<'b, D, 2>
where
    T: crate::units::Unit,
    D: crate::units::Dimension + crate::units::Times<crate::units::One, Out = D>,
{
    b.entry("polar", || {
        let c = crate::math::trigonometry::cosine(b, theta);
        let s = crate::math::trigonometry::sine(b, theta);
        let [x, y] = placed(r, c, s);
        b.mark(x, "the point from r and θ", 0., Some("polar"));
        b.join(y, x);
        b.hush(y);
        crate::algebra::Vector::new(b, [x, y])
    })
}

/// Polar coordinates, as a part of another lens's form: the distance r of the point (`x`,
/// `y`) from the origin, read back as this lens reads it (by Pythagoras), marked there as this
/// lens.
pub fn distance_of<'b, T, D>(b: &'b Build<T>, x: N<'b, D>, y: N<'b, D>) -> N<'b, D>
where
    T: crate::units::Unit,
    D: Dimension + Times<D>,
    <D as Times<D>>::Out: crate::units::Root<Out = D>,
{
    b.part("polar", "the distance, read in polar", 0., || {
        hypotenuse(b, x, y)
    })
}

/// [`from_polar_in`] and [`distance_of`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = crate::algebra::Build::<crate::units::Pure>::new();
    from_polar_in(&b, b.number(2.), b.number(0.5));
    distance_of(&b, b.number(3.), b.number(4.));
    b.finish()
}
