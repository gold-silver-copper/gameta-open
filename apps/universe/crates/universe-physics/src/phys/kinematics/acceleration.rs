//! A car on a straight road, made of its formulas: its speed v = ∫a dt from v₀, its place
//! x = ∫v dt. The acceleration is how much the speed changes in a second; braking, it is
//! against the motion.

use crate::algebra::{self, Algebra, Build, Form, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::product_slope;
use crate::phys::kinematics::average_velocity;
use crate::phys::kinematics::measure::{change_over, kept, marks, time};
use crate::phys::letters::{A, V, V0, X};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const START: Slider<MetrePerSecond> = Slider::new(0, Range::new("speed at the start", 0., 12., 4.));
const PEDAL: Slider<MetrePerSecondSquared> =
    Slider::new(1, Range::new("acceleration", -3., 3., 1.5));

pub const ACCELERATION_PARAMS: &[Param] = &[START.param, PEDAL.param];

/// The road's length, and the longest drive (not a whole share of the link gate's 20 s, so a
/// drive is under way when it judges).
const ROAD: Q<Metre> = Q::new(60.);
const LONGEST: Q<Second> = Q::new(8.);

/// A velocity that changes at the rate `a`: v = ∫a dt from `v0` (from 0 without one); the
/// rate as the velocity is fed it, and the velocity.
fn gaining<'b>(
    b: &'b Build<Second>,
    v0: Option<N<'b, <MetrePerSecond as Unit>::D>>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
) -> (
    N<'b, <MetrePerSecondSquared as Unit>::D>,
    N<'b, <MetrePerSecond as Unit>::D>,
) {
    let rate = b.sum(&[a]);
    let v = b.integral::<MetrePerSecond>(v0);
    b.feed(v, rate);
    (rate, v)
}

/// Acceleration's own law, as a part of another lens's form: the velocity from `v0` changing
/// at the rate `a` a second, v = ∫a dt, its rate marked there as this lens (taken away, the
/// velocity stays as it was).
pub fn speeding<'b>(
    b: &'b Build<Second>,
    v0: Option<N<'b, <MetrePerSecond as Unit>::D>>,
    a: N<'b, <MetrePerSecondSquared as Unit>::D>,
) -> (
    N<'b, <MetrePerSecondSquared as Unit>::D>,
    N<'b, <MetrePerSecond as Unit>::D>,
) {
    b.entry("acceleration", || {
        let (rate, v) = gaining(b, v0, a);
        b.mark(
            rate,
            "the velocity's rate of change",
            0.,
            Some("acceleration"),
        );
        (rate, v)
    })
}

static LAW: crate::law::Law = crate::law::Law::new("acceleration");

/// Acceleration's own law, as a law called: the change of velocity `dv` over the time `dt`.
pub fn rate_of_velocity(dv: Q<MetrePerSecond>, dt: Q<Second>) -> Q<MetrePerSecondSquared> {
    LAW.gives((dv / dt).to())
}

/// [`speeding`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    speeding(&b, None, b.constant::<MetrePerSecondSquared>(1.5, "a"));
    b.finish()
}

/// v = ∫a dt from v₀, x = ∫v dt.
pub fn acceleration_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(START, V0);
    let a = b.slider(PEDAL, A);
    let (_, v) = gaining(&b, Some(v0), a);
    let v = b.named(v, V);
    let x = b.integral_as(X);
    b.feed(x, v);
    b.root(v);
    b.finish()
}

/// How much the speed changed over the last second, a second over: none until it has
/// driven a whole second.
fn change(run: &Run) -> Option<Q<MetrePerSecondSquared>> {
    let dv = change_over(&kept::<Second, MetrePerSecond>(run, V), SECOND)?;
    Some(rate_of_velocity(dv, SECOND))
}

/// The mean speed since the start, the road covered over the time, by velocity's own law.
fn speed_over_road(run: &Run) -> Option<Q<MetrePerSecond>> {
    let t = time::<Second>(run);
    (t.value() > 0.).then(|| average_velocity(run.q(X), t))
}

/// The time the change in speed is taken over.
const SECOND: Q<Second> = Q::new(1.);

/// Off the road's end, stopped, or long enough: from the start again.
fn after(run: &mut Run) {
    if run.q(X) > ROAD || run.q(V).value() < 0. || time(run) > LONGEST {
        run.restart();
    }
}

/// The speed the law gives at time t: v₀ + a t.
fn law(run: &Run, t: Q<Second>) -> Q<MetrePerSecond> {
    run.q(V0) + (PEDAL.read(&run.params) * t).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let mut out = vec![
        Row::new("speed", run.q(V))
            .against(law(run, time(run)))
            .row(),
        Row::new("along the road", run.q(X)).row(),
    ];
    // The speed as the place's slope: v₀ + d(½a·t·t)/dt, by the product rule's own law.
    let (t, a) = (time::<Second>(run).value(), PEDAL.read(&run.params).value());
    let mps: Q<MetrePerSecond> = Q::new(1.);
    out.push(
        Row::new(
            "speed, the place's slope by the product rule",
            run.q(V0) + mps * product_slope(0.5 * a * t, 0.5 * a, t, 1.),
        )
        .against(run.q(V))
        .row(),
    );
    if let Some(dv) = change(run) {
        out.insert(
            1,
            Row::new("speed gained in a second", dv)
                .against(PEDAL.read(&run.params))
                .row(),
        );
    }
    if let Some(v) = speed_over_road(run) {
        // At a steady acceleration the mean speed is the speed halfway through.
        out.insert(
            1,
            Row::new("road over time", v)
                .against(law(run, time(run) * 0.5))
                .row(),
        );
    }
    out
}

const LEFT: f32 = 0.08;
const SCALE: f32 = 0.024;
const ROAD_Y: f32 = 0.62;

fn draw(run: &Run, stage: &mut Stage) {
    let x = |m: f64| LEFT + m as f32 * SCALE;
    kit::block(stage, [0.04, ROAD_Y], [1.56, ROAD_Y + 0.05], ink::WALL, 0.);
    crate::phys::metre_ticks(stage, (0..=60).step_by(10), x, ROAD_Y + 0.05);
    // Where the car was at every whole second: the marks spread as it speeds up.
    for p in marks(run.history_of(X), 1.) {
        stage.line(
            [x(p[1]), ROAD_Y - 0.01],
            [x(p[1]), ROAD_Y + 0.02],
            kit::pen::FINE,
            ink::GOLD,
            0.9,
            0.,
        );
    }
    let here = x(run.q(X).value());
    kit::block(
        stage,
        [here - 0.05, ROAD_Y - 0.05],
        [here + 0.03, ROAD_Y - 0.005],
        ink::COOL,
        0.,
    );
    kit::ball(stage, [here - 0.035, ROAD_Y - 0.005], 0.01, ink::INK, 0.);
    kit::ball(stage, [here + 0.015, ROAD_Y - 0.005], 0.01, ink::INK, 0.);
    // The acceleration as an arrow along the road, its sign the model's.
    let a = PEDAL.read(&run.params).value() as f32;
    kit::push(stage, [here, ROAD_Y - 0.09], [a * 0.04, 0.], ink::HOT);
    kit::note(
        stage,
        "gold: where the car was each second; red: its acceleration",
    );
}

/// The speed against the time: a straight line, as steep as the acceleration.
fn plot(run: &Run) -> Plot {
    let top = START.max() + (PEDAL.max() * LONGEST).to();
    Graph::<Second, MetrePerSecond>::new(
        Axis::new("time", 0., LONGEST.value()),
        Axis::new("speed", 0., top.value().min(40.)),
    )
    .law(|t| law(run, t))
    .measured("driven", Trace::Line, kept(run, V), ink::COOL)
    .done()
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let here = LEFT + run.q(X).value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            A.at([here, ROAD_Y - 0.09]),
            V.at([here + 0.03, ROAD_Y - 0.04]),
            X.at([here, ROAD_Y + 0.03]),
            V0.at([LEFT, ROAD_Y - 0.04]),
        ],
    )
}

pub static ACCELERATION_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    ..Spec::new(acceleration_form, rows, draw, plot, places)
};

pub const ACCELERATION: crate::Lens = crate::Lens {
    scale: Some(1),
    params: ACCELERATION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    offer: Some(offered),
    ..crate::phys::spine::lens_of("acceleration", "4A", |_| {
        Box::new(Algebra::new(&ACCELERATION_SPEC, ACCELERATION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn driven(values: &[f64], off: Option<usize>, frames: usize) -> Algebra {
        let mut m = Algebra::new(&ACCELERATION_SPEC, ACCELERATION_PARAMS);
        m.set(values);
        if let Some(k) = off {
            m.switch(k, false);
        }
        for _ in 0..frames {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn the_speed_grows_by_the_acceleration_every_second() {
        for (v0, a) in [(4., 1.5), (10., -2.)] {
            let m = driven(&[v0, a], None, 180);
            let t = m.run.t();
            // v = v₀ + a t, x = v₀ t + ½ a t², worked here.
            assert!((m.run.q(V).value() - (v0 + a * t)).abs() < 1e-9);
            assert!((m.run.q(X).value() - (v0 * t + a * t * t / 2.)).abs() < 1e-6);
            let dv = change(&m.run).map_or(0., Q::value);
            assert!((dv - a).abs() < 1e-9, "{dv}");
        }
    }

    #[test]
    fn the_road_over_the_time_is_the_speed_halfway_through() {
        let m = driven(&[4., 1.5], None, 180);
        let t = Q::new(m.run.t());
        let v = speed_over_road(&m.run).map_or(0., Q::value);
        assert!((v - law(&m.run, t * 0.5).value()).abs() < 1e-6, "{v}");
    }
}
