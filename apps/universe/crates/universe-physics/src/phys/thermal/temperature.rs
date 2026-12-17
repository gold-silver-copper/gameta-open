//! A thermometer dipped in water, made of its formulas: the water's temperature on the
//! kelvin scale is its Celsius temperature moved along a line by where 0 °C lies on it,
//! Tw = θw + 273.15 K, and the thermometer comes to the water's temperature, heat flowing
//! from the warmer to the colder: dT/dt = (Tw − T)/τ.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::differential::first_order;
use crate::math::functions::along;
use crate::phys::letters::{T, TIME};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The slider: the water's temperature on the Celsius scale.
const WATER: Slider<DegreeCelsius> = Slider::new(0, Range::new("water", -20., 100., 60.).sym("θw"));

pub const TEMPERATURE_PARAMS: &[Param] = &[WATER.param];

/// The room the thermometer starts in, °C, and how long it takes to follow, s.
const ROOM: f64 = 20.;
const TAU: f64 = 2.;
const FOLLOWS: Q<Second> = Q::new(TAU);

/// Where the Celsius scale's zero lies on the kelvin scale, K: the scale's own zero.
fn ice() -> f64 {
    Q::<DegreeCelsius>::new(0.).absolute::<Kelvin>().value()
}

/// The letters of the form, each with the unit it is read in.
const THETA: Letter<DegreeCelsius> = Letter::new("θw");
const ZERO: Letter<Kelvin> = Letter::new("T(0 °C)");
const TW: Letter<Kelvin> = Letter::new("Tw");
const GAP: Letter<Kelvin> = Letter::new("Tw − T");

/// How fast a thing at `reading` comes to the temperature of a body at `body` it touches,
/// following in a time `lag`: heat flows from the warmer to the colder, (T_body − T)/τ, its gap
/// closing as a first-order linear equation's (that equation's own: driven by T_body/τ, pulled
/// back at 1/τ).
fn toward_in<'b>(
    b: &'b Build<Second>,
    body: N<'b, Temperature>,
    reading: N<'b, Temperature>,
    lag: N<'b, Time>,
) -> N<'b, <Temperature as Per<Time>>::Out> {
    let one = b.number(1.);
    first_order(b, one / lag, body / lag, reading)
}

/// Temperature's own law, as a part of another lens's form: how fast a thing at `reading`
/// comes to the temperature of a body at `body` it touches, following in `lag`, heat flowing
/// from the warmer to the colder, (T_body − T)/τ, marked there as this lens.
pub fn toward<'b>(
    b: &'b Build<Second>,
    body: N<'b, Temperature>,
    reading: N<'b, Temperature>,
    lag: N<'b, Time>,
) -> N<'b, <Temperature as Per<Time>>::Out> {
    b.part(
        "temperature",
        "heat from the warmer to the colder",
        0.,
        || toward_in(b, body, reading, lag),
    )
}

/// The kelvin of a Celsius temperature `theta`: the Celsius scale moved along a line of slope
/// 1 from where 0 °C lies on the kelvin scale (the line's own), T = θ + 273.15 K.
fn kelvin_in<'b>(
    b: &'b Build<Second>,
    theta: N<'b, crate::units::Shifted<Temperature>>,
) -> N<'b, Temperature> {
    let zero = b.constant_as(ice(), ZERO);
    along(b, zero, b.number(1.), b.above_zero(theta))
}

/// Temperature's own law, as a part of another lens's form: a Celsius temperature `theta` on
/// the kelvin scale, T = θ + 273.15 K, marked there as this lens.
pub fn on_kelvin_scale<'b>(
    b: &'b Build<Second>,
    theta: N<'b, crate::units::Shifted<Temperature>>,
) -> N<'b, Temperature> {
    b.part("temperature", "the kelvin scale", 0., || {
        kelvin_in(b, theta)
    })
}

static LAW: Law = Law::new("temperature");

/// Temperature's own law, as a law called: a Celsius temperature `theta` on the kelvin scale,
/// T = θ + 273.15 K.
pub fn kelvin(theta: Q<DegreeCelsius>) -> Q<Kelvin> {
    LAW.gives(theta.absolute())
}

/// [`toward`] and [`on_kelvin_scale`], called once each ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let body = b.constant::<Kelvin>(330., "T_body");
    toward(
        &b,
        body,
        b.constant::<Kelvin>(293., "T"),
        b.constant::<Second>(TAU, "τ"),
    );
    on_kelvin_scale(&b, b.constant::<DegreeCelsius>(20., "θ"));
    b.finish()
}

/// Tw = θw + 273.15 K; T = ∫ (Tw − T)/τ dt from the room's temperature (its gap to the
/// water closing as a first-order linear equation's, by that equation's own law).
pub fn temperature_form() -> Form {
    let b = Build::<Second>::new();
    let theta = b.slider(WATER, THETA);
    let tw = b.named(kelvin_in(&b, theta), TW);
    let room = b.constant::<Kelvin>(ROOM + ice(), "room");
    b.hush(room);
    let t = b.integral::<Kelvin>(Some(room));
    let t = b.named(t, T);
    let tau = b.constant_as(TAU, TIME);
    b.named(tw - t, GAP);
    b.feed(t, toward_in(&b, tw, t, tau));
    b.root(t);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    // The water on the kelvin scale is the Celsius reading moved by the scale's zero, the
    // form's own sum: shown, not scored. The thermometer's kelvin are read against the water
    // once it has had five times its following time to come to it (within e⁻⁵ of the gap it
    // began with); before, it is on its way, read in Celsius.
    let law: Q<Kelvin> = run.q(THETA).absolute();
    let mut out = vec![Row::new("water, in kelvin", run.q(TW)).row()];
    let t = Q::<Second>::from_si(run.t());
    if t >= FOLLOWS * 5. {
        out.push(Row::new("thermometer reads", run.q(T)).against(law).row());
    }
    // On its way, the gap to the water closes as e^(−t/τ) (the first-order equation's own
    // answer, worked apart): half of it closed after τ·ln 2.
    if let Some(half) = super::halfway(&run.history_of(GAP), 0.) {
        out.push(
            Row::new(
                "half the gap to the water closed after",
                // The run's time, in seconds (SI by construction).
                Q::<Second>::from_si(half),
            )
            .against(FOLLOWS * std::f64::consts::LN_2)
            .row(),
        );
    }
    out.push(
        Row::new(
            "thermometer reads, in Celsius",
            Q::<DegreeCelsius>::from_absolute(run.q(T)),
        )
        .row(),
    );
    out
}

/// The reading since the water was set, a point a tenth of a second.
fn after(run: &mut Run) {
    let (t, reading) = (run.t(), run.q(T).value());
    if run.log.last().is_some_and(|p| p[0] > t) {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| t - p[0] >= 0.1) {
        run.log.push([t, reading]);
        if run.log.len() > 400 {
            run.log.remove(0);
        }
    }
}

/// The scales' range, K, and the column's ends on the stage.
const LOW: f64 = 240.;
const HIGH: f64 = 390.;
const COLUMN: (f32, f32, f32) = (0.8, 0.86, 0.12);

/// The height on the stage of a temperature in kelvin, up the thermometer's column.
fn height(k: f64) -> f32 {
    let (_, bottom, top) = COLUMN;
    bottom - (bottom - top) * ((k - LOW) / (HIGH - LOW)).clamp(0., 1.) as f32
}

/// Each formula where it is at work: the water's two temperatures in the beaker, the kelvin's
/// zero on the scales, the reading at the column's top, the gap at the bulb.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, bottom, _) = COLUMN;
    algebra::places(
        run,
        &[
            THETA.at([0.5, 0.78]),
            TW.at([0.5, 0.66]),
            ZERO.at([x + 0.12, height(ice())]),
            T.at([x + 0.03, height(run.q(T).value())]),
            GAP.at([x, bottom + 0.03]),
            TIME.at([x + 0.05, bottom + 0.06]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A beaker of water as warm as set, and a thermometer standing in it: its column as high
    // as the form's reading, a Celsius scale to its left and a kelvin scale to its right, the
    // same column read on both.
    let theta = run.q(THETA).value();
    let warm = ((theta + 20.) / 120.).clamp(0., 1.) as f32;
    let (x, bottom, top) = COLUMN;
    kit::liquid(
        stage,
        [0.36, 0.6],
        [1.24, 0.95],
        ink::mix(ink::COOL, ink::HOT, warm),
        0.55,
    );
    kit::glass(stage, [0.35, 0.5], [1.25, 0.96]);
    // The tube and its bulb.
    stage.rect(
        [x - 0.012, top - 0.02],
        [x + 0.012, bottom],
        0.004,
        ink::WALL,
        0.9,
        0.,
    );
    let reading = run.q(T).value();
    stage.rect(
        [x - 0.006, height(reading)],
        [x + 0.006, bottom],
        0.,
        ink::HOT,
        0.95,
        0.4,
    );
    kit::ball(stage, [x, bottom + 0.02], 0.025, ink::HOT, 0.4);
    // The two scales: a tick every 20 °C on the left, every 20 K on the right.
    for c in (-20..=100).step_by(20) {
        let y = height(f64::from(c) + ice());
        stage.line(
            [x - 0.05, y],
            [x - 0.015, y],
            kit::pen::HAIR,
            ink::INK,
            0.8,
            0.,
        );
        stage.tag(
            [x - 0.06, y + 0.01],
            format!("{c} °C"),
            ink::MUTED,
            Anchor::End,
        );
    }
    for k in (260..=380).step_by(20) {
        let y = height(f64::from(k));
        stage.line(
            [x + 0.015, y],
            [x + 0.05, y],
            kit::pen::HAIR,
            ink::INK,
            0.8,
            0.,
        );
        stage.tag(
            [x + 0.06, y + 0.01],
            format!("{k} K"),
            ink::MUTED,
            Anchor::Start,
        );
    }
    // Where the water is, on both scales.
    let water = run.q(TW).value();
    let y = height(water);
    stage.line(
        [x - 0.2, y],
        [x + 0.2, y],
        kit::pen::HAIR,
        ink::GOLD,
        0.8,
        0.2,
    );
    kit::readout(
        stage,
        [0.5, 0.9],
        format!(
            "water {theta} °C, {water} K",
            theta = crate::short(theta),
            water = crate::short(water)
        ),
        ink::INK,
    );
    stage.tag(
        [0.06, 0.07],
        format!("thermometer {reading} K", reading = crate::short(reading)),
        ink::HOT,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    let law: Q<Kelvin> = run.q(THETA).absolute();
    let end = run.log.last().map_or(10., |p| p[0].max(10.));
    Graph::<Second, Kelvin>::new(Axis::new("time", 0., end), Axis::new("reading", LOW, HIGH))
        .measured(
            "thermometer",
            Trace::Line,
            // The log holds seconds and kelvin.
            crate::phys::kinematics::measure::logged(run),
            ink::HOT,
        )
        .level("the water", law)
        .done()
}

/// Where the parts are at work: the small step at the bulb.
fn spots(_: &Run) -> Vec<Option<[f32; 2]>> {
    vec![Some([COLUMN.0, COLUMN.1 + 0.02])]
}

pub static TEMPERATURE_SPEC: Spec = Spec {
    after: Some(after),
    spots,
    ..Spec::new(temperature_form, rows, draw, plot, places)
};

pub const TEMPERATURE: crate::Lens = crate::Lens {
    scale: Some(-1),
    offer: Some(offered),
    params: TEMPERATURE_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Out of the water and in again"),
    ..crate::phys::spine::lens_of("temperature", "5E", |_| {
        Box::new(Algebra::new(&TEMPERATURE_SPEC, TEMPERATURE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(theta: f64, off: Option<usize>, seconds: f64) -> Algebra {
        let mut a = Algebra::new(&TEMPERATURE_SPEC, TEMPERATURE_PARAMS);
        a.set(&[theta]);
        if let Some(i) = off {
            a.switch(i, false);
        }
        for _ in 0..(seconds * 60.) as usize {
            a.step(crate::dt!(1. / 60.));
        }
        a
    }

    #[test]
    fn the_thermometer_comes_to_the_water_on_the_kelvin_scale() {
        for theta in [-10., 37., 95.] {
            // Closed forms: the kelvin of θ, and the gap closing as e^(−t/τ).
            let k = theta + 273.15;
            let a = run(theta, None, 3.);
            let t = a.run.t();
            let want = k + (ROOM + 273.15 - k) * (-t / TAU).exp();
            let got = a.run.q(T).value();
            assert!((got - want).abs() < 0.05, "{theta}: {got} {want}");
            assert!((a.run.q(TW).value() - k).abs() < 1e-9);
            let settled = run(theta, None, 25.);
            assert!((settled.run.q(T).value() - k).abs() < 0.01);
        }
    }

    /// The thermometer starts in the room, 293.15 K, while the water is at 60 °C = 333.15 K:
    /// scored against the water from the start it read 12% off (red) for its first seconds.
    /// It is scored once it has had 5τ = 10 s to follow, and then agrees.
    #[test]
    fn the_thermometer_is_scored_once_it_has_followed_the_water() {
        let row = |a: &Algebra| {
            a.observables()
                .into_iter()
                .find(|r| r.name() == "thermometer reads")
        };
        let early = run(60., None, 0.1);
        assert!(row(&early).is_none());
        let late = run(60., None, 11.);
        let r = row(&late);
        assert!(
            r.and_then(|r| r.predicted())
                .is_some_and(|p| (p - 333.15).abs() < 1e-9)
        );
        assert!(r.and_then(|r| r.off()).is_some_and(|x| x < 0.01));
    }

    #[test]
    fn without_the_flow_the_thermometer_misses() {
        let off = |off: Option<usize>| {
            let a = run(60., off, 25.);
            let o = a.observables();
            let row = o.iter().find(|r| r.name() == "thermometer reads");
            row.and_then(|r| r.off()).unwrap_or(1.)
        };
        assert!(off(None) < 1e-4);
        // The flow gone: the thermometer stays at the room's 293 K against 333 K.
        assert!(off(Some(0)) > 0.1);
    }
}
