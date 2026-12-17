use super::{Frame, pure, sine};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::number::{clipped_on, formed};
use crate::units::{Pure, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{FRAC_PI_2, TAU};

const ANGLE: Slider<Radian> =
    Slider::new(0, Range::new("angle from the axis", 0., TAU, 0.9).sym("θ"));

pub(crate) const COS_PARAMS: &[Param] = &[ANGLE.param];

const THETA: Letter<Radian> = Letter::new("θ");
const SIN: Letter<Pure> = Letter::new("sin θ");
const COS: Letter<Pure> = Letter::new("cos θ");
const TAN: Letter<Pure> = Letter::new("tan θ");
const AHEAD: Letter<Radian> = Letter::new("θ + π/2");

/// The point at angle θ on the circle of radius one: its height sin θ, its reach across
/// cos θ, the sine a quarter turn ahead, cos θ = sin(θ + π/2), and where its ray meets the
/// upright line through (1, 0), at the height tan θ = sin θ / cos θ.
pub fn cosine_form() -> Form {
    let b = Build::<Pure>::new();
    let th = b.slider(ANGLE, THETA);
    let q = b.constant_as(FRAC_PI_2, Letter::<Radian>::new("π/2"));
    b.mark(q, "a quarter turn ahead", 0., None);
    // Both by the sine's own law, one part.
    let s = b.named(sine(&b, th), SIN);
    let ahead = b.named(th + q, AHEAD);
    let c = b.named(sine(&b, ahead), COS);
    b.join(c, s);
    b.named(s / c, TAN);
    b.root(c);
    b.finish()
}

fn cos_rows(run: &Run) -> Vec<Observable> {
    let th = run.slider(ANGLE);
    vec![
        Row::new("cos θ", run.q(COS)).against(pure(th.cos())).row(),
        Row::new("tan θ", run.q(TAN))
            .against(pure(th.value().tan()))
            .row(),
        Row::new("sin θ", run.q(SIN)).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.06], [1.3, 0.94]);
/// The plane the picture shows, y up: the circle and the tangent line beside it.
const VIEW: ([f64; 2], [f64; 2]) = ([-1.25, -2.2], [1.6, 2.2]);

fn frame() -> Frame {
    Frame::fit(&[VIEW.0, VIEW.1], BOX)
}

/// The point on the circle, from the form: (cos θ, sin θ).
fn point(run: &Run) -> [f64; 2] {
    [run.get("cos θ"), run.get("sin θ")]
}

fn cos_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let o = fr.at([0., 0.]);
    let ([x0, y0], [x1, y1]) = VIEW;
    stage.line(fr.at([x0, 0.]), fr.at([x1, 0.]), 0.0015, ink::DIM, 0.9, 0.);
    stage.line(
        fr.at([0., -1.2]),
        fr.at([0., 1.2]),
        0.0015,
        ink::DIM,
        0.9,
        0.,
    );
    stage.ring(o, fr.len(1.), 0.002, ink::WALL, 0.9, 0.);
    // The upright line touching the circle at (1, 0).
    stage.line(fr.at([1., y0]), fr.at([1., y1]), 0.002, ink::MUTED, 0.6, 0.);
    let [c, s] = point(run);
    let p = fr.at([c, s]);
    let t = run.get("tan θ");
    // The ray through P out to the line, where it meets it at the height tan θ.
    if t.is_finite() && c.abs() > 1e-9 {
        let hit = [1., t];
        let far = if c > 0. { hit } else { [-1.2, -1.2 * t] };
        let mut line = vec![[0., 0.], [c, s]];
        if c > 0. {
            line.push(far);
        } else {
            line.insert(0, hit);
        }
        for pts in clipped_on(&line, y0, y1, |q| fr.at(q)) {
            stage.path(&pts, 0.0015, ink::GOLD, 0.5, 0.);
        }
        if (y0..=y1).contains(&t) {
            let h = fr.at(hit);
            stage.line(fr.at([1., 0.]), h, 0.0045, ink::GOLD, 1., 0.6);
            stage.disc(h, 0.009, ink::GOLD, 1., 0.6);
            stage.tag(
                [h[0] + 0.02, h[1]],
                format!("tan θ = {}", crate::short(t)),
                ink::GOLD,
                Anchor::Start,
            );
        }
    }
    // The radius, its height and its reach across.
    stage.line(o, p, 0.0035, ink::INK, 1., 0.4);
    stage.line(fr.at([c, 0.]), p, 0.0045, ink::GREEN, 1., 0.5);
    stage.line(o, fr.at([c, 0.]), 0.0045, ink::COOL, 1., 0.5);
    stage.disc(p, 0.011, ink::INK, 1., 0.7);
    // The angle, an arc near the centre.
    let th = run.slider(ANGLE).value();
    stage.path(&fr.arc(0.18, 0., th), 0.002, ink::INK, 0.8, 0.);
    stage.tag(
        [fr.at([c, 0.])[0], o[1] + if s >= 0. { 0.04 } else { -0.03 }],
        format!("cos θ = {}", crate::short(c)),
        ink::COOL,
        Anchor::Middle,
    );
    stage.tag(
        [
            p[0] + if c >= 0. { 0.02 } else { -0.02 },
            (p[1] + o[1]) / 2.,
        ],
        format!("sin θ = {}", crate::short(s)),
        ink::GREEN,
        if c >= 0. { Anchor::Start } else { Anchor::End },
    );
}

fn cos_plot(run: &Run) -> Plot {
    let th = run.slider(ANGLE).value();
    let sin = crate::curve(0., TAU, 160, f64::sin);
    let cos = crate::curve(0., TAU, 160, f64::cos);
    Plot {
        x: Axis::new("angle θ", 0., TAU).word("rad"),
        y: Axis::new("", -1.15, 1.15),
        series: vec![
            Series::theory("sin", Trace::Line, sin).tinted(ink::GREEN),
            Series::theory("cos", Trace::Line, cos).tinted(ink::COOL),
            Series::measured(
                "now",
                Trace::Dots,
                vec![[th, run.get("sin θ")], [th, run.get("cos θ")]],
                ink::INK,
            ),
        ],
    }
}

fn cos_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let [c, s] = point(run);
    let t = run.get("tan θ");
    let t = if t.is_finite() { t.clamp(-2., 2.) } else { 0. };
    let th = run.slider(ANGLE).value();
    algebra::places(
        run,
        &[
            THETA.at(fr.at([0.25 * (th / 2.).cos(), 0.25 * (th / 2.).sin()])),
            SIN.at(fr.at([c, s / 2.])),
            COS.at(fr.at([c / 2., 0.])),
            AHEAD.at(fr.at([-s * 0.6, c * 0.6])),
            TAN.at(fr.at([1., t / 2.])),
        ],
    )
}

pub static COSINE_SPEC: Spec = Spec::new(cosine_form, cos_rows, cos_draw, cos_plot, cos_places);

pub const COSINE_TANGENT: Lens = Lens {
    params: COS_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("cosine-tangent", |_| formed(&COSINE_SPEC, COS_PARAMS))
};

/// The cosine's own law, as a part of another lens's form: cos θ of an angle in radians,
/// marked there as this lens.
pub fn cosine<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("cosine-tangent", "the cosine", 1., || b.cos(x))
}

/// The tangent's own law, as a part of another lens's form: sin θ / cos θ, marked there as
/// this lens.
pub fn tangent<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    x: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("cosine-tangent", "the tangent", 0., || b.sin(x) / b.cos(x))
}

static LAW: crate::law::Law = crate::law::Law::new("cosine-tangent");

/// The cosine's own law, as a law called: cos θ of an angle in radians, the sine a quarter
/// turn ahead (the sine's own law), as the lens works it.
pub fn cos(x: f64) -> f64 {
    LAW.gives(super::sin(x + FRAC_PI_2))
}

/// The tangent's own law, as a law called: tan θ of an angle in radians, the sine over the
/// sine a quarter turn ahead (the sine's own law), as the lens works it.
pub fn tan(x: f64) -> f64 {
    LAW.gives(super::sin(x) / super::sin(x + FRAC_PI_2))
}

/// [`cosine`] and [`tangent`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    cosine(&b, b.number(0.5));
    tangent(&b, b.number(0.5));
    b.finish()
}
