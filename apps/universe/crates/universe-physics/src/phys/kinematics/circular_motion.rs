//! A ball on a turning disc, made of its formulas: its angle θ = ∫ω dt in radians, its place
//! x = r cos θ, y = r sin θ. Its speed stays the same while its velocity turns; the turning
//! is an acceleration toward the middle, v²/r.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::slope_of_sin;
use crate::math::linear::toward;
use crate::math::number::squared;
use crate::math::trigonometry::arc_angle_of;
use crate::math::trigonometry::sin;
use crate::phys::kinematics::measure::kept;
use crate::phys::kinematics::{average_velocity, rate_of_velocity};
use crate::phys::letters::{OMEGA, R, TH, V, X, Y};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

const RADIUS: Slider<Metre> = Slider::new(0, Range::new("radius", 0.2, 1.5, 1.));
const TURNING: Slider<RadianPerSecond> = Slider::new(1, Range::new("turning rate", 0.5, 4., 2.));

pub const CIRCULAR_MOTION_PARAMS: &[Param] = &[RADIUS.param, TURNING.param];

const AC: Letter<MetrePerSecondSquared> = Letter::new("v²/r");

/// The acceleration toward the middle of a body going round at the speed `v` on a circle of
/// radius `r`: v²/r, the speed squared by the power's own law.
fn to_middle<'b, T: Unit>(
    b: &'b Build<T>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <MetrePerSecondSquared as Unit>::D> {
    squared(b, v) / r
}

/// Circular motion's own law, as a part of another lens's form: the acceleration toward the
/// middle, v²/r, of a body going round at the speed `v` on a circle of radius `r`, marked
/// there as this lens.
pub fn toward_centre<'b, T: Unit>(
    b: &'b Build<T>,
    v: N<'b, <MetrePerSecond as Unit>::D>,
    r: N<'b, <Metre as Unit>::D>,
) -> N<'b, <MetrePerSecondSquared as Unit>::D> {
    b.part(
        "circular-motion",
        "the acceleration toward the middle",
        0.,
        || to_middle(b, v, r),
    )
}

/// [`toward_centre`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let v = b.constant::<MetrePerSecond>(2., "v");
    toward_centre(&b, v, b.constant::<Metre>(1., "r"));
    b.finish()
}

/// θ = ∫ω dt; (x, y) the arrow of length r at θ, by the vector's own law; v = rω and its
/// acceleration toward the middle, v²/r.
pub fn circular_motion_form() -> Form {
    let b = Build::<Second>::new();
    let r = b.slider(RADIUS, R);
    let w = b.slider(TURNING, OMEGA);
    let th = b.integral_as(TH);
    b.feed(th, w);
    let [x, y] = toward(&b, r, th).xs;
    b.named(x, X);
    let y = b.named(y, Y);
    let v = b.named(b.mul(r, w), V);
    b.named(to_middle(&b, v, r), AC);
    b.root(y);
    b.finish()
}

/// The mean speed and the mean size of the acceleration over the last whole turn, from the
/// places kept: the path's length over the time, and the change of each step's velocity.
fn measured(run: &Run) -> Option<(Q<MetrePerSecond>, Q<MetrePerSecondSquared>)> {
    let (xs, ys) = (kept::<Second, Metre>(run, X), kept::<Second, Metre>(run, Y));
    let turn: Q<Second> = (FULL_TURN / run.q(OMEGA)).to();
    let (now, _) = xs.last().copied()?;
    let pts: Vec<(Q<Second>, QV<Metre, 2>)> = xs
        .into_iter()
        .zip(ys)
        .filter(|((t, _), _)| *t >= now - turn)
        .map(|((t, x), (_, y))| (t, QV::of([x, y])))
        .collect();
    let span = pts.last()?.0 - pts.first()?.0;
    if span < turn * 0.98 || pts.len() < 8 {
        return None;
    }
    let vel: Vec<(Q<Second>, QV<MetrePerSecond, 2>)> = pts
        .windows(2)
        .filter_map(|w| match w {
            [(ta, a), (tb, b)] if tb > ta => {
                Some(((*ta + *tb) * 0.5, ((*b - *a) / (*tb - *ta)).to()))
            }
            _ => None,
        })
        .collect();
    let path: Q<Metre> = vel.windows(2).fold(Q::new(0.), |sum, w| match w {
        [(ta, _), (tb, b)] => sum + (b.norm() * (*tb - *ta)).to(),
        _ => sum,
    });
    let turned: Q<MetrePerSecond> = vel.windows(2).fold(Q::new(0.), |sum, w| match w {
        [(_, a), (_, b)] => sum + (*b - *a).norm(),
        _ => sum,
    });
    let span_v = vel.last()?.0 - vel.first()?.0;
    (span_v.value() > 0.).then(|| {
        (
            average_velocity(path, span_v),
            rate_of_velocity(turned, span_v),
        )
    })
}

/// A whole turn.
const FULL_TURN: Q<Radian> = Q::new(std::f64::consts::TAU);

/// The velocity and the acceleration now, from the last three places kept: each step's
/// velocity by velocity's own law, their change by acceleration's.
fn rates(run: &Run) -> Option<(QV<MetrePerSecond, 2>, QV<MetrePerSecondSquared, 2>)> {
    let (xs, ys) = (kept::<Second, Metre>(run, X), kept::<Second, Metre>(run, Y));
    let at = |k: usize| -> Option<(Q<Second>, [Q<Metre>; 2])> {
        let (t, x) = *xs.get(xs.len().checked_sub(k)?)?;
        let (_, y) = *ys.get(ys.len().checked_sub(k)?)?;
        Some((t, [x, y]))
    };
    let ((ta, a), (tb, bb), (tc, c)) = (at(3)?, at(2)?, at(1)?);
    if tb <= ta || tc <= tb {
        return None;
    }
    let step = |p: [Q<Metre>; 2], q: [Q<Metre>; 2], h: Q<Second>| {
        let [(px, py), (qx, qy)] = [(p[0], p[1]), (q[0], q[1])];
        QV::of([average_velocity(qx - px, h), average_velocity(qy - py, h)])
    };
    let (v1, v2) = (step(a, bb, tb - ta), step(bb, c, tc - tb));
    let mid = (tc - ta) * 0.5;
    let dv = v2 - v1;
    let a = [dv.get(0), dv.get(1)].map(|d| rate_of_velocity(d, mid));
    Some((v2, QV::of(a)))
}

fn rows(run: &Run) -> Vec<Observable> {
    let (r, w) = (run.q(R), run.q(OMEGA));
    // v = rω, its turning v²/r, worked from the radius and the rate.
    let v: Q<MetrePerSecond> = (r * w).to();
    let toward: Q<MetrePerSecondSquared> = (v * v / r).to();
    let radian: Q<Radian> = Q::new(1.);
    // Its height by the sine's own law, r·sin θ, against where the arrow's tip is.
    let up: Q<Metre> = r * sin(run.q(TH).value());
    let mut out = vec![
        Row::new("toward the middle, v²/r", run.q(AC))
            .against(toward)
            .row(),
        Row::new("height, r·sin θ", up).against(run.q(Y)).row(),
        // Its speed up, r·d(sin ωt)/dt, by the sine's slope's own law.
        Row::new(
            "speed up, r·d(sin ωt)/dt",
            r * slope_of_sin(w.value(), run.t()),
        )
        .against(r * w.value() * (w.value() * run.t()).cos())
        .row(),
        Row::new("angle turned", run.q(TH)).row(),
        // The arc gone, v·t, over the radius: the angle in radians, by the radians' own law.
        Row::new(
            "the arc over the radius",
            radian * arc_angle_of(v.value() * run.t(), r.value()),
        )
        .against(run.q(TH))
        .row(),
    ];
    if let Some((now, turning)) = rates(run) {
        out.push(Row::new("speed now", now.norm()).against(v).row());
        out.push(
            Row::new("acceleration now", turning.norm())
                .against(toward)
                .row(),
        );
    }
    if let Some((speed, acc)) = measured(run) {
        out.insert(0, Row::new("speed, a turn's mean", speed).against(v).row());
        out.insert(
            1,
            Row::new("acceleration, a turn's mean", acc)
                .against(toward)
                .row(),
        );
    }
    out
}

const MIDDLE: [f32; 2] = [0.6, 0.5];
const SCALE: f32 = 0.27;

fn at(x: f64, y: f64) -> [f32; 2] {
    [MIDDLE[0] + x as f32 * SCALE, MIDDLE[1] - y as f32 * SCALE]
}

fn draw(run: &Run, stage: &mut Stage) {
    let r = run.q(R).value();
    let disc = SCALE * 1.6;
    stage.disc(MIDDLE, disc, kit::shade(ink::WALL, 0.1), 0.8, 0.);
    stage.ring(MIDDLE, r as f32 * SCALE, kit::pen::HAIR, ink::DIM, 0.8, 0.);
    // Spokes turned with the disc.
    kit::spokes(stage, MIDDLE, disc, run.q(TH).value(), 6, ink::MUTED);
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    let here = at(x, y);
    // Its velocity and its acceleration, from its last places; each drawn as far as it
    // goes in a fifth and a twenty-fifth of a second.
    if let Some(([vx, vy], [ax, ay])) = rates(run).map(|(v, a)| (v.values(), a.values())) {
        let by = |dx: f64, dy: f64| [dx as f32 * SCALE, -dy as f32 * SCALE];
        kit::push(stage, here, by(vx * 0.2, vy * 0.2), ink::GOLD);
        kit::push(stage, here, by(ax * 0.04, ay * 0.04), ink::HOT);
    }
    kit::ball(stage, here, 0.02, ink::COOL, 0.3);
    stage.disc(MIDDLE, 0.008, ink::INK, 1., 0.);
    kit::note(
        stage,
        "gold: velocity; red: acceleration, toward the middle",
    );
}

/// The acceleration toward the middle against the turning rate: it grows as its square.
fn plot(run: &Run) -> Plot {
    let r = run.q(R);
    let top = (RADIUS.max() * TURNING.max() * TURNING.max()).to::<MetrePerSecondSquared>();
    let now = measured(run).map(|(_, a)| (run.q(OMEGA), a));
    let g = Graph::<RadianPerSecond, MetrePerSecondSquared>::new(
        Axis::new("turning rate", 0., TURNING.max().value()),
        Axis::new("acceleration toward the middle", 0., top.value()),
    )
    .law(|w| (r * w * w).to());
    match now {
        Some(p) => g.now(p, ink::HOT).done(),
        None => g.done(),
    }
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, y) = (run.q(X).value(), run.q(Y).value());
    algebra::places(
        run,
        &[
            R.at(at(x / 2., y / 2.)),
            OMEGA.at(at(0., 0.15)),
            TH.at(at(0.25, 0.)),
            X.at(at(x, 0.)),
            Y.at(at(0., y)),
        ],
    )
}

pub static CIRCULAR_MOTION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(circular_motion_form, rows, draw, plot, places)
};

pub const CIRCULAR_MOTION: crate::Lens = crate::Lens {
    scale: Some(0),
    params: CIRCULAR_MOTION_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    formula: Some("centripetal-acceleration"),
    ..crate::phys::spine::lens_of("circular-motion", "4A", |_| {
        Box::new(Algebra::new(&CIRCULAR_MOTION_SPEC, CIRCULAR_MOTION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn turned(values: &[f64], off: Option<usize>) -> Algebra {
        let mut m = Algebra::new(&CIRCULAR_MOTION_SPEC, CIRCULAR_MOTION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..(8 * 60) {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_ball_keeps_its_speed_and_turns_toward_the_middle_at_v_squared_over_r() {
        for (r, w) in [(1., 2.), (0.5, 3.5), (1.5, 1.)] {
            let m = turned(&[r, w], None);
            let (v, a) = measured(&m.run).map_or((0., 0.), |(v, a)| (v.value(), a.value()));
            // v = rω, a = v²/r, worked here.
            let (lv, la) = (r * w, r * w * w);
            assert!((v / lv - 1.).abs() < 0.01, "{r} {w}: {v} {lv}");
            assert!((a / la - 1.).abs() < 0.02, "{r} {w}: {a} {la}");
        }
    }

    #[test]
    fn without_the_vector_it_does_not_move() {
        let m = turned(&[1., 2.], Some(0));
        let (v, a) = measured(&m.run).map_or((1., 1.), |(v, a)| (v.value(), a.value()));
        assert!(v.abs() < 1e-12 && a.abs() < 1e-12, "{v} {a}");
    }
}
