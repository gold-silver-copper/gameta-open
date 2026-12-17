//! A boat crossing a river, made of its formulas: its velocity through the water, aimed
//! across and a little upstream, and the water's own velocity, added head to tail into its
//! velocity over the ground; its place x = ∫ across dt, y = ∫ down dt. The current carries it
//! down while it crosses.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec, Vector};
use crate::kit::{self, Graph};
use crate::math::linear::added;
use crate::phys::kinematics::measure::{crossing, kept, logged, time, when};
use crate::phys::kinematics::velocity;
use crate::phys::letters::{X, Y};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const BOAT: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("boat's speed in the water", 1., 5., 3.));
const AIM: Slider<Degree> = Slider::new(1, Range::new("aimed upstream", 0., 60., 0.));
const CURRENT: Slider<MetrePerSecond> = Slider::new(2, Range::new("river's current", 0., 3., 1.5));

pub const RELATIVE_MOTION_PARAMS: &[Param] = &[BOAT.param, AIM.param, CURRENT.param];

const VB: Letter<MetrePerSecond> = Letter::new("v");
const PHI: Letter<Degree> = Letter::new("φ");
const W: Letter<MetrePerSecond> = Letter::new("w");
const ACROSS: Letter<MetrePerSecond> = Letter::new("v cos φ");
const UP: Letter<MetrePerSecond> = Letter::new("v sin φ");
const DOWN: Letter<MetrePerSecond> = Letter::new("w − v sin φ");
const GX: Letter<MetrePerSecond> = Letter::new("vₓ");

/// The river's width.
const WIDTH: Q<Metre> = Q::new(30.);

/// A velocity over the ground: the velocity `v` a body has in a frame, and the frame's own
/// velocity `frame` over the ground, added head to tail.
fn frames_added<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    v: Vector<'b, D, K>,
    frame: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    added(b, v, &[frame])
}

/// Relative motion's own law, as a part of another lens's form: the velocity over the ground
/// of a body moving at `v` in a frame that itself moves at `frame`, marked there as this lens
/// (its components taken away together).
pub fn over_ground<'b, T: Unit, D: Dimension, const K: usize>(
    b: &'b Build<T>,
    v: Vector<'b, D, K>,
    frame: Vector<'b, D, K>,
) -> Vector<'b, D, K> {
    b.entry("relative-motion", || {
        let g = frames_added(b, v, frame);
        if let Some((x, others)) = g.xs.split_first() {
            b.mark(
                *x,
                "the velocity over the ground",
                0.,
                Some("relative-motion"),
            );
            for o in others {
                b.join(*o, *x);
                b.hush(*o);
            }
        }
        g
    })
}

static LAW: crate::law::Law = crate::law::Law::new("relative-motion");

/// Relative motion's own law, as a law called: the velocity over the ground of a body moving
/// at `v` in a frame that moves at `frame`.
pub fn ground_velocity<const K: usize>(v: [f64; K], frame: [f64; K]) -> [f64; K] {
    let mut g = v;
    for (x, f) in g.iter_mut().zip(frame) {
        *x += f;
    }
    LAW.gives(g)
}

/// [`over_ground`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = |x: f64| Vector::new(&b, [b.constant::<MetrePerSecond>(x, "v")]);
    over_ground(&b, v(3.), v(-1.));
    b.finish()
}

/// Across and down over the ground: the boat's velocity through the water, (v cos φ,
/// −v sin φ), and the water's, (0, w), added head to tail; x and y their integrals. The
/// boat's velocity through the water is made as a velocity is, from its speed and its
/// heading (φ upstream: its heading's parts across and up).
pub fn relative_motion_form() -> Form {
    let b = Build::<Second>::new();
    let v = b.slider(BOAT, VB);
    let deg = b.slider(AIM, PHI);
    let w = b.slider(CURRENT, W);
    let (across, up) =
        velocity::velocity_part(&b, v, deg, (ACROSS, UP), "the boat's velocity across");
    let boat = Vector::new(&b, [across, -up]);
    let water = Vector::new(&b, [b.zero(), w]);
    let [gx, down] = frames_added(&b, boat, water).xs;
    let gx = b.named(gx, GX);
    let down = b.named(down, DOWN);
    let x = b.integral_as(X);
    let y = b.integral_as(Y);
    b.feed(x, gx);
    b.feed(y, down);
    b.root(x);
    b.finish()
}

/// Where it reached the far bank, how far down, from the places kept.
fn landing(run: &Run) -> Option<Q<Metre>> {
    let t = crossing(&kept::<Second, Metre>(run, X), WIDTH, true)?;
    when(&kept(run, Y), t)
}

/// At the far bank, two seconds there, then across again; each landing kept by the aim.
fn after(run: &mut Run) {
    if let Some(y) = landing(run) {
        let aim = run.q(PHI).value();
        run.log.retain(|p| (p[0] - aim).abs() > 1e-9);
        run.log.push([aim, y.value()]);
    }
    let cross: Q<Second> = (WIDTH / run.q(GX).max(Q::new(1e-3))).to();
    let t = time::<Second>(run);
    if t > cross + ASHORE || t > LONGEST {
        run.restart();
    }
}

/// How long it waits at the far bank, and the longest crossing.
const ASHORE: Q<Second> = Q::new(2.);
const LONGEST: Q<Second> = Q::new(60.);

/// The drift at the far bank, worked from the speeds apart: W (w − v sin φ) / (v cos φ).
fn drift(v: Q<MetrePerSecond>, aim: Q<Degree>, w: Q<MetrePerSecond>) -> Q<Metre> {
    (WIDTH * (w - v * aim.sin()) / (v * aim.cos())).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (v, aim, w) = (run.q(VB), run.q(PHI), run.q(W));
    let ground = (v * v + w * w - v * w * (2. * aim.sin()))
        .sqrt()
        .to::<MetrePerSecond>();
    let landed = landing(run).or_else(|| {
        logged::<Degree, Metre>(run)
            .into_iter()
            .find(|(a, _)| (*a - aim).abs().value() < 1e-9)
            .map(|(_, y)| y)
    });
    let mut out = vec![
        Row::new("across", run.q(X)).row(),
        Row::new("carried down", run.q(Y)).row(),
    ];
    let speed = QV::of([run.q(GX), run.q(DOWN)]).norm();
    out.insert(
        0,
        Row::new("speed over the ground", speed)
            .against(ground)
            .row(),
    );
    if let Some(y) = landed {
        out.insert(
            0,
            Row::new("down the bank at landing", y)
                .against(drift(v, aim, w))
                .row(),
        );
    }
    out
}

const LEFT: f32 = 0.35;
const SCALE: f32 = 0.024;
const TOP: f32 = 0.12;

fn at(x: f64, y: f64) -> [f32; 2] {
    [LEFT + x as f32 * SCALE, TOP + y as f32 * SCALE]
}

fn draw(run: &Run, stage: &mut Stage) {
    // The river, its banks, its water drawn moving at the current.
    let (a, b) = (at(0., -2.), at(WIDTH.value(), 34.));
    kit::wash(stage, [a[0], 0.04], [b[0], 0.96], ink::COOL, 0.2);
    kit::support(stage, [a[0], 0.04], [a[0], 0.96], -1.);
    kit::support(stage, [b[0], 0.04], [b[0], 0.96], 1.);
    let w = run.q(W).value();
    let drift = (w * run.t()) as f32 * SCALE;
    for k in 0..24 {
        let x = a[0] + 0.03 + (k % 6) as f32 * 0.12;
        let y = 0.04 + ((k / 6) as f32 * 0.23 + drift).rem_euclid(0.9);
        stage.line([x, y], [x, y + 0.03], kit::pen::HAIR, ink::COOL, 0.5, 0.);
    }
    // The path so far.
    let pts: Vec<[f32; 2]> = run
        .paired_history(X, Y)
        .iter()
        .map(|&[x, y]| at(x, y))
        .collect();
    kit::glow_path(stage, &pts, 0.0015, ink::WARM, 0.6);
    // The boat and its three velocities, each where it goes in two seconds.
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let (across, up, down) = (
        run.q(ACROSS).value(),
        run.q(UP).value(),
        run.q(DOWN).value(),
    );
    let here = at(x, y);
    let k = 2.;
    stage.arrow(
        here,
        at(x + across * k, y - up * k),
        kit::pen::FINE,
        ink::VIOLET,
        0.9,
        0.,
    );
    stage.arrow(here, at(x, y + w * k), kit::pen::FINE, ink::COOL, 0.9, 0.);
    let by = [across * k, down * k].map(|d| d as f32 * SCALE);
    kit::push(stage, here, by, ink::GOLD);
    kit::block(
        stage,
        [here[0] - 0.02, here[1] - 0.01],
        [here[0] + 0.02, here[1] + 0.01],
        ink::WARM,
        0.,
    );
    stage.tag(
        [0.04, 0.07],
        "violet: through the water",
        ink::VIOLET,
        Anchor::Start,
    );
    stage.tag([0.04, 0.12], "blue: the water", ink::COOL, Anchor::Start);
    stage.tag(
        [0.04, 0.17],
        "gold: over the ground",
        ink::GOLD,
        Anchor::Start,
    );
}

/// Where it lands against the aim: aimed far enough upstream it lands straight across.
fn plot(run: &Run) -> Plot {
    let (v, w) = (run.q(VB), run.q(W));
    let most = drift(BOAT.min(), Q::new(0.), CURRENT.max()).value();
    Graph::<Degree, Metre>::new(
        Axis::new("aimed upstream", 0., 60.),
        Axis::new("down the bank at landing", -most * 0.5, most),
    )
    .law(|aim| drift(v, aim, w))
    .measured(
        "landed",
        Trace::Dots,
        logged::<Degree, Metre>(run),
        ink::WARM,
    )
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let (across, up, down, w) = (
        run.q(ACROSS).value(),
        run.q(UP).value(),
        run.q(DOWN).value(),
        run.q(W).value(),
    );
    algebra::places(
        run,
        &[
            X.at(at(x, y - 1.5)),
            Y.at(at(x - 1.5, y)),
            ACROSS.at(at(x + across * 2., y)),
            UP.at(at(x + across * 2., y - up * 2.)),
            W.at(at(x, y + w * 2.)),
            DOWN.at(at(x + across * 2., y + down * 2.)),
            VB.at(at(x + across, y - up)),
            PHI.at(at(x + 1., y - 0.5)),
        ],
    )
}

pub static RELATIVE_MOTION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(relative_motion_form, rows, draw, plot, places)
};

pub const RELATIVE_MOTION: crate::Lens = crate::Lens {
    scale: Some(1),
    params: RELATIVE_MOTION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Cross again"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("relative-motion", "4A", |_| {
        Box::new(Algebra::new(&RELATIVE_MOTION_SPEC, RELATIVE_MOTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn crossed(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&RELATIVE_MOTION_SPEC, RELATIVE_MOTION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(12 * 60) {
            m.step(crate::dt!(1. / 60.));
            if landing(&m.run).is_some() {
                break;
            }
        }
        m
    }

    #[test]
    fn the_boat_lands_as_far_down_as_the_current_carries_it_while_crossing() {
        // Straight across at 3 m/s, 30 m takes 10 s; the current, 1.5 m/s, carries it 15 m.
        let y = landing(&crossed(&[3., 0., 1.5], None).run).map_or(0., Q::value);
        assert!((y - 15.).abs() < 0.05, "{y}");
        // Aimed upstream by asin(w/v) = 30°, it lands straight across.
        let y = landing(&crossed(&[3., 30., 1.5], None).run).map_or(9., Q::value);
        assert!(y.abs() < 0.05, "{y}");
    }

    #[test]
    fn without_the_sum_or_its_velocity_across_it_never_crosses() {
        let m = crossed(&[3., 0., 1.5], Some(1));
        assert!(landing(&m.run).is_none() && m.run.q(Y).value().abs() < 1e-12);
        let m = crossed(&[3., 0., 1.5], Some(0));
        assert!(landing(&m.run).is_none() && m.run.q(X).value().abs() < 1e-12);
    }
}
