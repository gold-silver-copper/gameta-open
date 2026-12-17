use super::{Frame, pi_of, unit_in};
use crate::algebra::{self, Build, Form, Letter, Run, Spec};
use crate::math::number::{formed, ratio_of};
use crate::units::{Degree, Pure, Q, Radian};
use crate::{
    Anchor, Axis, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink,
};
use std::f64::consts::{PI, TAU};

const ARC: Slider<Pure> = Slider::new(0, Range::new("arc length", 0.2, 15., 4.).sym("s"));
const RADIUS: Slider<Pure> = Slider::new(1, Range::new("radius", 0.5, 2., 1.5).sym("r"));

pub(crate) const RAD_PARAMS: &[Param] = &[ARC.param, RADIUS.param];

const S: Letter<Pure> = Letter::new("s");
const R: Letter<Pure> = Letter::new("r");
const THETA: Letter<Radian> = Letter::new("θ");
const PI_CIRCLE: Letter<Pure> = Letter::new("π");
const TURNS: Letter<Pure> = Letter::new("turns");
const DEGREES: Letter<Degree> = Letter::new("degrees");
const TURN: Letter<Pure> = Letter::new("2π");
/// A whole turn, π's twice.
const TWO_PI: Q<Pure> = Q::new(TAU);

/// An angle as an arc measured in radii: θ = s/r (ratio's own law); a whole turn is 2π of them, π the
/// circle's (the perimeter over the diameter of the circle lens's polygon of 384 sides, in a
/// circle of this radius), so the turns are θ/(2π) and the degrees 360 a turn.
pub fn radians_form() -> Form {
    let b = Build::<Pure>::new();
    let s = b.slider(ARC, S);
    let r = b.slider(RADIUS, R);
    // The arc measured in radii, by ratio's own law.
    let th = b.named(ratio_of(&b, s, r), THETA);
    let pi = b.named(pi_of(&b, r), PI_CIRCLE);
    let turn = b.named(b.number(2.) * pi, TURN);
    let turns = b.named(th / turn, TURNS);
    let full = b.number(360.);
    b.with(|f| unit_in::<Degree>(f, full.id));
    b.named(full * turns, DEGREES);
    b.root(th);
    b.finish()
}

/// The angle in degrees and in turns, with the circle's π, against the arc over the radius
/// with π itself.
fn rad_rows(run: &Run) -> Vec<Observable> {
    let (s, r) = (run.slider(ARC), run.slider(RADIUS));
    let theta = Q::<Radian>::of_arc((s / r).to());
    vec![
        Row::new("degrees", run.q(DEGREES))
            .against(theta.to())
            .row(),
        Row::new("turns", run.q(TURNS))
            .against((s / (TWO_PI * r)).to())
            .row(),
        Row::new("θ", run.q(THETA)).row(),
    ]
}

const BOX: ([f32; 2], [f32; 2]) = ([0.45, 0.1], [1.15, 0.9]);

/// The largest arc (two radii out after five turns) fills the box.
fn frame() -> Frame {
    Frame::fit(&[[-2.6, -2.6], [2.6, 2.6]], BOX)
}

/// The arc's point at angle `a`: on the circle the first turn, a little further out each
/// turn after, so the turns lie side by side.
fn on_arc(r: f64, a: f64) -> [f64; 2] {
    let rr = r * (1. + 0.06 * (a / (2. * PI)).floor().max(0.));
    [rr * a.cos(), rr * a.sin()]
}

fn rad_draw(run: &Run, stage: &mut Stage) {
    let fr = frame();
    let r = run.slider(RADIUS).value();
    let th = run.get("θ");
    let th = crate::math::finite(th).clamp(0., 40.);
    let shown = th;
    let o = fr.at([0., 0.]);
    stage.ring(o, fr.len(r), 0.002, ink::WALL, 0.9, 0.);
    let n = ((shown * 40.).ceil() as usize).max(2);
    let arc: Vec<[f32; 2]> = (0..=n)
        .map(|i| fr.at(on_arc(r, shown * i as f64 / n as f64)))
        .collect();
    stage.path(&arc, 0.0045, ink::GOLD, 1., 0.7);
    stage.line(o, fr.at([r, 0.]), 0.0025, ink::INK, 0.9, 0.);
    stage.line(o, fr.at(on_arc(r, shown)), 0.0025, ink::INK, 0.9, 0.);
    // A mark at each whole radius laid along the arc: one radian each.
    let mut j = 1.;
    while j <= shown {
        let p = on_arc(r, j);
        let q = [p[0] * 1.08, p[1] * 1.08];
        stage.line(fr.at(p), fr.at(q), 0.002, ink::GOLD, 0.9, 0.);
        let l = [p[0] * 1.2, p[1] * 1.2];
        stage.tag(fr.at(l), crate::short(j), ink::MUTED, Anchor::Middle);
        j += 1.;
    }
}

fn rad_plot(run: &Run) -> Plot {
    let (s, r) = (run.slider(ARC).value(), run.slider(RADIUS).value());
    let law = crate::curve(0., 15., 60, |x| x / r);
    Plot {
        x: Axis::new("arc length s", 0., 15.),
        y: Axis::fit("θ", law.iter().map(|p| p[1])).word("rad"),
        series: vec![
            Series::theory("s/r", Trace::Line, law),
            Series::measured("θ", Trace::Dots, vec![[s, run.get("θ")]], ink::GOLD),
        ],
    }
}

fn rad_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let fr = frame();
    let r = run.slider(RADIUS).value();
    let th = run.get("θ");
    let th = crate::math::finite(th).clamp(0., 40.);
    algebra::places(
        run,
        &[
            R.at(fr.at([r / 2., 0.])),
            S.at(fr.at(on_arc(r, th / 2.))),
            THETA.at(fr.at(on_arc(r * 0.3, th.min(6.) / 2.))),
            TURN.at(fr.at([-r * 0.6, -r * 0.6])),
            DEGREES.at(fr.at(on_arc(r, th))),
        ],
    )
}

pub static RADIANS_SPEC: Spec = Spec::new(radians_form, rad_rows, rad_draw, rad_plot, rad_places);

pub const RADIANS: Lens = Lens {
    formula: Some("arc-length"),
    params: RAD_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::math::spine::lens_of("radians", |_| formed(&RADIANS_SPEC, RAD_PARAMS))
};

static LAW: crate::law::Law = crate::law::Law::new("radians");

/// An angle in degrees in radians, as a law called: θ·π/180.
pub fn radians_of(deg: f64) -> f64 {
    LAW.gives(deg * std::f64::consts::PI / 180.)
}

/// An angle in radians in degrees, as a law called: θ·180/π.
pub fn degrees_of(rad: f64) -> f64 {
    LAW.gives(rad * 180. / std::f64::consts::PI)
}

/// An angle as an arc over its radius, as a law called: s/r.
pub fn arc_angle_of(s: f64, r: f64) -> f64 {
    LAW.gives(s / r)
}

/// Radians' own law, as a part of another lens's form: an angle of `deg` degrees in radians,
/// θ·π/180, marked there as this lens.
pub fn to_radians<'b, T: crate::units::Unit>(
    b: &'b Build<T>,
    deg: crate::algebra::N<'b, crate::units::One>,
) -> crate::algebra::N<'b, crate::units::One> {
    b.part("radians", "in radians", 0., || {
        deg * b.number(std::f64::consts::PI / 180.)
    })
}

/// Radians' own law, as a part of another lens's form: the angle an arc `arc` makes over the
/// radius `radius`, s/r (of any units: a speed over a radius is a turning rate), marked there
/// as this lens.
pub fn arc_angle<'b, T, D, E>(
    b: &'b Build<T>,
    arc: crate::algebra::N<'b, D>,
    radius: crate::algebra::N<'b, E>,
) -> crate::algebra::N<'b, <D as crate::units::Per<E>>::Out>
where
    T: crate::units::Unit,
    D: crate::units::Per<E>,
{
    b.part("radians", "the arc over the radius", 0., || arc / radius)
}

/// [`to_radians`] and [`arc_angle`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    to_radians(&b, b.number(90.));
    arc_angle(&b, b.number(2.), b.number(1.));
    b.finish()
}
