use super::{Frame, cosine, leg, pure, sine};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::functions::inverse_at;
use crate::math::number::formed;
use crate::units::{Pure, Q, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::FRAC_PI_2;

const VALUE: Slider<Pure> = Slider::new(0, Range::new("value", -1., 1., 0.6).sym("v"));

pub(crate) const INV_PARAMS: &[Param] = &[VALUE.param];

const V: Letter<Pure> = Letter::new("v");
const ARCSIN: Letter<Radian> = Letter::new("arcsin v");
const ARCCOS: Letter<Radian> = Letter::new("arccos v");
const SIN_BACK: Letter<Pure> = Letter::new("sin(arcsin v)");
const COS_BACK: Letter<Pure> = Letter::new("cos(arccos v)");
const W: Letter<Pure> = Letter::new("√(1 − v²)");
/// An angle of one radian.
const RADIAN: Q<Radian> = Q::new(1.);

/// The angle back from a value. On the circle of radius one the height v is reached where
/// the reach across is √(1 − v²) (Pythagoras's other side): arcsin v is the angle to
/// (√(1 − v²), v), arccos v the angle to (v, √(1 − v²)), each found by the angle to a point;
/// the sine of the one and the cosine of the other give v back. And arcsin v as the sine
/// undone, the inverse function's own law.
pub fn inverse_form() -> Form {
    let b = Build::<Pure>::new();
    let v = b.slider(VALUE, V);
    let w = b.named(leg(&b, b.number(1.), v), W);
    let th = b.named(b.atan2(v, w), ARCSIN);
    let ph = b.named(b.atan2(w, v), ARCCOS);
    let back = b.named(sine(&b, th), SIN_BACK);
    b.named(cosine(&b, ph), COS_BACK);
    let x = b.axis::<Pure>(0);
    let lo = b.number(-FRAC_PI_2);
    let hi = b.number(FRAC_PI_2);
    let sx = sine(&b, x);
    b.join(sx, back);
    b.hush(sx);
    let undone = inverse_at(&b, sx, x, v, lo, hi);
    b.name::<Pure>(undone, "the sine undone");
    b.root(th);
    b.finish()
}

/// The angles found by the angle to a point, against the inverse functions; the sine given
/// back, the inverse's definition, unscored; the cosine given back scored, as the cosine is
/// the cosine lens's sine a quarter turn ahead.
fn inv_rows(run: &Run) -> Vec<Observable> {
    let v = run.slider(VALUE).value();
    vec![
        Row::new("arcsin v", run.q(ARCSIN))
            .against(RADIAN * v.asin())
            .row(),
        Row::new("arccos v", run.q(ARCCOS))
            .against(RADIAN * v.acos())
            .row(),
        Row::new("sin(arcsin v)", run.q(SIN_BACK))
            .against(run.slider(VALUE))
            .row(),
        Row::new(
            "arcsin v, the sine undone",
            pure(run.get("the sine undone")),
        )
        .against(pure(v.asin()))
        .row(),
        Row::new("cos(arccos v)", run.q(COS_BACK))
            .against(run.slider(VALUE))
            .row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.35, 0.08], [1.25, 0.92]);

fn frame() -> Frame {
    Frame::fit(&[[-1.25, -1.25], [1.25, 1.25]], BOX)
}

fn inv_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    fr.axes(stage, [1.2, 1.2], 0.0015, ink::DIM, 0.9);
    stage.ring(o, fr.len(1.), 0.002, ink::WALL, 0.9, 0.);
    let v = run.slider(VALUE).value();
    let (th, ph) = (run.get("arcsin v"), run.get("arccos v"));
    // The height v across the circle, and the angle whose sine it is.
    stage.line(
        fr.at([-1.2, v]),
        fr.at([1.2, v]),
        0.0018,
        ink::GREEN,
        0.5,
        0.,
    );
    let ps = fr.at([th.cos(), th.sin()]);
    stage.line(o, ps, 0.0035, ink::GREEN, 1., 0.4);
    stage.disc(ps, 0.011, ink::GREEN, 1., 0.7);
    stage.path(&fr.arc(0.3, 0., th), 0.003, ink::GREEN, 0.9, 0.3);
    stage.tag(
        [ps[0] + 0.02, ps[1] - 0.02],
        format!("arcsin v = {}", crate::short(th)),
        ink::GREEN,
        Anchor::Start,
    );
    // The reach v along, and the angle whose cosine it is.
    stage.line(
        fr.at([v, -1.2]),
        fr.at([v, 1.2]),
        0.0018,
        ink::COOL,
        0.5,
        0.,
    );
    let pc = fr.at([ph.cos(), ph.sin()]);
    stage.line(o, pc, 0.0035, ink::COOL, 1., 0.4);
    stage.disc(pc, 0.011, ink::COOL, 1., 0.7);
    stage.path(&fr.arc(0.42, 0., ph), 0.003, ink::COOL, 0.9, 0.3);
    stage.tag(
        [pc[0], pc[1] - 0.035],
        format!("arccos v = {}", crate::short(ph)),
        ink::COOL,
        Anchor::Middle,
    );
    stage.tag(
        [fr.at([-1.2, v])[0], fr.at([-1.2, v])[1] - 0.015],
        format!("v = {}", crate::short(v)),
        ink::INK,
        Anchor::Start,
    );
}

fn inv_plot(run: &Run) -> Plot {
    let v = run.slider(VALUE).value();
    Plot {
        x: Axis::new("value v", -1., 1.),
        y: Axis::new("angle", -1.7, 3.3).word("rad"),
        series: vec![
            Series::law("arcsin", -1., 1., 120, f64::asin).tinted(ink::GREEN),
            Series::law("arccos", -1., 1., 120, f64::acos).tinted(ink::COOL),
            Series::measured(
                "now",
                Trace::Dots,
                vec![[v, run.get("arcsin v")], [v, run.get("arccos v")]],
                ink::INK,
            ),
        ],
    }
}

fn inv_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let v = run.slider(VALUE).value();
    let (th, ph) = (run.get("arcsin v"), run.get("arccos v"));
    let w = run.get("√(1 − v²)");
    algebra::places(
        run,
        &[
            V.at(fr.at([-0.9, v])),
            W.at(fr.at([w / 2., v])),
            ARCSIN.at(fr.at([0.3 * (th / 2.).cos(), 0.3 * (th / 2.).sin()])),
            ARCCOS.at(fr.at([0.42 * (ph / 2.).cos(), 0.42 * (ph / 2.).sin()])),
            SIN_BACK.at(fr.at([th.cos(), th.sin()])),
            COS_BACK.at(fr.at([ph.cos(), ph.sin()])),
        ],
    )
}

pub static INVERSE_SPEC: Spec = Spec::new(inverse_form, inv_rows, inv_draw, inv_plot, inv_places);

pub const INVERSE_TRIG: Lens = Lens {
    params: INV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("inverse-trig", |_| formed(&INVERSE_SPEC, INV_PARAMS))
};

/// The inverse tangent's own law, as a part of another lens's form: the angle from the x
/// axis to the point (`x`, `y`), in radians, marked there as this lens.
pub fn angle_to<'b, T: crate::units::Unit, D: crate::units::Dimension>(
    b: &'b Build<T>,
    y: crate::algebra::N<'b, D>,
    x: crate::algebra::N<'b, D>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("inverse-trig", "the angle back", 0., || b.atan2(y, x))
}

static LAW: crate::law::Law = crate::law::Law::new("inverse-trig");

/// The inverse tangent's own law, as a law called: the angle from the x axis to (`x`, `y`),
/// in radians.
pub fn angle(y: f64, x: f64) -> f64 {
    LAW.gives(y.atan2(x))
}

/// The inverse sine's own law, as a law called: the angle in −π/2..π/2 whose sine is `s`, the
/// angle to the point (√(1 − s²), s) Pythagoras's other side reaches, as the lens works it.
pub fn arcsine(s: f64) -> f64 {
    LAW.gives(s.atan2(super::short_side(1., s)))
}

/// The inverse cosine's own law, as a law called: the angle in 0..π whose cosine is `c`, the
/// angle to the point (c, √(1 − c²)), as the lens works it.
pub fn arccosine(c: f64) -> f64 {
    LAW.gives(super::short_side(1., c).atan2(c))
}

/// [`angle_to`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    angle_to(&b, b.number(1.), b.number(2.));
    b.finish()
}
