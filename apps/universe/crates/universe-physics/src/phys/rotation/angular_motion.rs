//! A wheel spun up at a steady angular acceleration, made of its formulas: the spin ω = ∫α dt
//! from ω₀, the angle turned θ = ∫ω dt; a point on the rim has gone the arc s = r·θ (the angle
//! in radians) at the speed v = r·ω along the circle, sped up by a = r·α.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::trigonometry::{arc_angle_of, radius_through};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::kinematics::toward_centre;
use crate::phys::letters::{R, S, TH, V, W};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const ALPHA: Slider<RadianPerSecondSquared> =
    Slider::new(0, Range::new("angular acceleration", -0.5, 1.5, 0.4));
const SPIN: Slider<RadianPerSecond> = Slider::new(1, Range::new("spin at the start", 0., 3., 1.));
const RADIUS: Slider<Metre> = Slider::new(2, Range::new("radius", 0.2, 1.5, 0.6));

pub const ANGULAR_MOTION_PARAMS: &[Param] = &[ALPHA.param, SPIN.param, RADIUS.param];

/// The letters of the form, each with the unit it is read in.
const A: Letter<RadianPerSecondSquared> = Letter::new("α");
const W0: Letter<RadianPerSecond> = Letter::new("ω₀");
const AT: Letter<MetrePerSecondSquared> = Letter::new("a");
const AC: Letter<MetrePerSecondSquared> = Letter::new("v²/r");

/// How long a spin runs before it starts again.
const RUN: f64 = 8.;
/// The longest run, as a time.
const LONGEST: Q<Second> = Q::new(RUN);

/// What a turning gives a point at the radius `r`: the radius times the angle, the spin or
/// the angular acceleration (in radians), its arc, speed or speeding up along the circle.
fn on_rim<'b, T: Unit, D>(
    b: &'b Build<T>,
    r: N<'b, <Metre as Unit>::D>,
    x: N<'b, D>,
) -> N<'b, <<Metre as Unit>::D as Times<D>>::Out>
where
    <Metre as Unit>::D: Times<D>,
{
    b.mul(r, x)
}

/// Angular motion's own law, as a part of another lens's form: what a turning gives a point
/// at the radius `r`, r times the angle, the spin or the angular acceleration `x` (its arc,
/// speed or speeding up along the circle), marked there as this lens.
pub fn on_rim_of<'b, T: Unit, D>(
    b: &'b Build<T>,
    r: N<'b, <Metre as Unit>::D>,
    x: N<'b, D>,
) -> N<'b, <<Metre as Unit>::D as Times<D>>::Out>
where
    <Metre as Unit>::D: Times<D>,
{
    b.part("angular-motion", "the turning at the rim", 0., || {
        on_rim(b, r, x)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("angular-motion");

/// Angular motion's own law, as a law called: the speed along the circle of a point at the
/// radius `r` turning at `w`.
pub fn rim_speed(r: Q<Metre>, w: Q<RadianPerSecond>) -> Q<MetrePerSecond> {
    LAW.gives((r * w).to())
}

/// [`on_rim_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let r = b.constant::<Metre>(0.5, "r");
    on_rim_of(&b, r, b.constant::<RadianPerSecond>(2., "ω"));
    b.finish()
}

/// ω = ∫α dt from ω₀, θ = ∫ω dt; s = r·θ, v = r·ω, a = r·α; the rim point's acceleration
/// toward the axle, v²/r, by circular motion's own law. The root is θ.
pub fn angular_motion_form() -> Form {
    let b = Build::<Second>::new();
    let alpha = b.slider(ALPHA, A);
    let w0 = b.slider(SPIN, W0);
    let r = b.slider(RADIUS, R);
    let w = b.named(b.integral::<RadianPerSecond>(Some(w0)), W);
    let th = b.integral_as(TH);
    b.feed(w, alpha);
    b.feed(th, w);
    // The arc is the radius times the angle only when the angle is in radians.
    b.named(on_rim(&b, r, th), S);
    // The rim point goes round the circle at r·ω.
    let v = b.named(on_rim(&b, r, w), V);
    b.named(on_rim(&b, r, alpha), AT);
    b.named(toward_centre(&b, v, r), AC);
    b.root(th);
    b.finish()
}

/// The angle the closed form gives after `t`: ω₀t + ½αt².
fn turned(run: &Run, t: Q<Second>) -> Q<Radian> {
    (run.q(W0) * t + run.q(A) * t * t * 0.5).to()
}

/// The spin the closed form gives after `t`: ω₀ + αt.
fn spin(run: &Run, t: Q<Second>) -> Q<RadianPerSecond> {
    run.q(W0) + (run.q(A) * t).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = time::<Second>(run);
    let r = run.q(R);
    let radian: Q<Radian> = Q::new(1.);
    vec![
        Row::new("angle turned", run.q(TH))
            .against(turned(run, t))
            .row(),
        Row::new("spin", run.q(W)).against(spin(run, t)).row(),
        Row::new("arc gone on the rim", run.q(S))
            .against((r * turned(run, t)).to())
            .row(),
        Row::new("rim's speed", run.q(V))
            .against((r * spin(run, t)).to())
            .row(),
        Row::new("rim's acceleration toward the axle", run.q(AC))
            .against((r * spin(run, t) * spin(run, t)).to())
            .row(),
        Row::new("time", t).row(),
        // The arc gone on the rim over the radius: the angle in radians, by the radians' own law.
        Row::new(
            "the arc over the radius",
            radian * arc_angle_of(run.q(S).value(), r.value()),
        )
        .against(run.q(TH))
        .row(),
        // The rim's path: the circle through three of the rim point's places, by the circle's own
        // law.
        Row::new(
            "the circle through three places on the rim",
            path_radius(run),
        )
        .against(r)
        .row(),
    ]
}

/// The radius of the circle through the rim point's place now and at two earlier angles,
/// by the circle's own law.
fn path_radius(run: &Run) -> Q<Metre> {
    let (r, th) = (run.q(R).value(), run.q(TH).value());
    let at = |a: f64| [r * a.cos(), r * a.sin()];
    let metre: Q<Metre> = Q::new(1.);
    metre * radius_through(at(th), at(th - 1.), at(th - 2.))
}

fn after(run: &mut Run) {
    if run.t() > RUN {
        run.restart();
    }
}

/// The wheel's middle and its drawn radius: 0.32 of the stage at the most radius.
fn wheel(run: &Run) -> ([f32; 2], f32) {
    let r = run.q(R).value() as f32;
    ([0.62, 0.5], 0.32 * r / RADIUS.max().value() as f32)
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, k) = wheel(run);
    let th = run.q(TH).value();
    algebra::places(
        run,
        &[
            A.at([c[0] - 0.05, c[1] + 0.05]),
            W0.at([c[0] - 0.05, c[1] - 0.05]),
            W.at([c[0] + 0.05, c[1] - 0.05]),
            R.at(kit::at_angle(c, k / 2., th)),
            TH.at(kit::at_angle(c, 0.4 * k, th / 2.)),
            S.at(kit::at_angle(c, k * 1.08, th / 2.)),
            V.at(kit::at_angle(c, k + 0.08, th)),
            AT.at(kit::at_angle(c, k + 0.14, th)),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    let (c, k) = wheel(run);
    let th = run.q(TH).value();
    // The wheel: a rim, six spokes turned to the model's angle, the axle on its stand.
    kit::support(stage, [c[0] - 0.08, 0.9], [c[0] + 0.08, 0.9], 1.);
    stage.line(c, [c[0], 0.9], kit::pen::LINE, ink::WALL, 1., 0.);
    stage.ring(c, k, kit::pen::BOLD, ink::MUTED, 0.9, 0.);
    kit::spokes(stage, c, k, th, 6, ink::MUTED);
    stage.disc(c, 0.012, ink::INK, 1., 0.);
    // The arc the rim point has gone since the start, round as many times as it has.
    let n = (th.abs() * 20.).clamp(2., 400.) as usize;
    let arc: Vec<[f32; 2]> = (0..=n)
        .map(|i| {
            let a = th * i as f64 / n as f64;
            kit::at_angle(
                c,
                k * (1. + 0.02 * (a.abs() / std::f64::consts::TAU) as f32),
                a,
            )
        })
        .collect();
    if run.form.named(S.name).is_some_and(|i| run.present(i)) {
        kit::glow_path(stage, &arc, 0.003, ink::GOLD, 0.8);
    }
    // The rim point, and its velocity along the circle as long as the model's speed.
    let p = kit::at_angle(c, k, th);
    let v = run.q(V).value();
    let tangent = [-(th.sin() as f32), -(th.cos() as f32)];
    kit::push(stage, p, tangent.map(|u| u * (0.06 * v) as f32), ink::COOL);
    kit::ball(stage, p, 0.02, ink::HOT, 0.4);
    stage.tag(
        [c[0] + 0.1, 0.8],
        format!(
            "{} rad turned, {} turns; arc {} m",
            crate::short(th),
            crate::short(th / std::f64::consts::TAU),
            crate::short(run.q(S).value())
        ),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [c[0] + 0.1, 0.85],
        "gold: the arc gone; blue: the rim's velocity",
        ink::MUTED,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let (a, w0) = (run.q(A), run.q(W0));
    let law = move |t: Q<Second>| -> Q<Radian> { (w0 * t + a * t * t * 0.5).to() };
    let ends = [0., 0.5, 1.].map(|share| law(LONGEST * share).value());
    Graph::<Second, Radian>::new(
        Axis::new("time", 0., RUN),
        Axis::around("angle turned", ends.into_iter().chain([0.])),
    )
    .law(law)
    .measured("stepped", Trace::Line, kept(run, TH), ink::COOL)
    .done()
}

pub static ANGULAR_MOTION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(angular_motion_form, rows, draw, plot, places)
};

pub const ANGULAR_MOTION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: ANGULAR_MOTION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Spin again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("angular-motion", "4A", |_| {
        Box::new(Algebra::new(&ANGULAR_MOTION_SPEC, ANGULAR_MOTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn spun(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ANGULAR_MOTION_SPEC, ANGULAR_MOTION_PARAMS);
        m.set(values);
        if let Some(i) = off {
            m.switch(i, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    fn row(m: &Algebra, name: &str) -> Option<Observable> {
        m.observables().into_iter().find(|o| o.name() == name)
    }

    #[test]
    fn the_wheel_turns_as_the_closed_forms_of_steady_angular_acceleration() {
        for (alpha, w0, r) in [(0.4, 1., 0.6), (-0.5, 3., 1.2), (1.5, 0., 0.2)] {
            let m = spun(&[alpha, w0, r], None, 300);
            let t = m.run.t();
            // θ = ω₀t + ½αt², ω = ω₀ + αt; the rim's arc and speed r times them.
            let th = w0 * t + 0.5 * alpha * t * t;
            let w = w0 + alpha * t;
            assert!((m.run.q(TH).value() - th).abs() < 1e-6, "{t}: {th}");
            assert!((m.run.q(W).value() - w).abs() < 1e-9);
            assert!((m.run.q(S).value() - r * th).abs() < 1e-6);
            assert!((m.run.q(V).value() - r * w).abs() < 1e-9);
            assert!((m.run.q(AT).value() - r * alpha).abs() < 1e-12);
            for o in m.observables() {
                assert!(
                    o.off().is_none_or(|x| x < 1e-3),
                    "{}: {:?}",
                    o.name(),
                    o.off()
                );
            }
        }
    }

    #[test]
    fn taking_away_circular_motion_breaks_the_acceleration_toward_the_axle() {
        let m = spun(&[0.4, 1., 0.6], Some(0), 120);
        assert!(
            row(&m, "rim's acceleration toward the axle")
                .and_then(|o| o.off())
                .is_some_and(|x| x > 0.5)
        );
    }
}
