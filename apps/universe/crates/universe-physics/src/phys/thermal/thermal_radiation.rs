//! A hot plate in a cold room, made of its formulas: each square metre of it radiates
//! j = σ·T⁴, takes in σ·Ts⁴ from the walls round it (their Celsius temperature on the
//! kelvin scale, temperature's own law), and cools by what it loses:
//! dT/dt = −(j − σ·Ts⁴)·A/C.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{power_of, squared};
use crate::phys::constants::STEFAN_BOLTZMANN;
use crate::phys::letters::{P, T};
use crate::phys::thermal::on_kelvin_scale;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const START: Slider<Kelvin> = Slider::new(0, Range::new("plate starts at", 400., 1500., 1200.));
const WALLS: Slider<DegreeCelsius> =
    Slider::new(1, Range::new("walls", -273., 127., 27.).sym("θs"));

pub const RADIATION_PARAMS: &[Param] = &[START.param, WALLS.param];

/// The plate's two faces' area, m², and what it takes to warm it a kelvin, J/K.
const AREA: f64 = 0.01;
const CAPACITY: f64 = 200.;

/// The letters of the form, each with the unit it is read in.
const T0: Letter<Kelvin> = Letter::new("T₀");
const THETA_S: Letter<DegreeCelsius> = Letter::new("θs");
const TS: Letter<Kelvin> = Letter::new("Ts");
const SIGMA: Letter<WattPerSquareMetreKelvinFourth> = Letter::new("σ");
const J: Letter<WattPerSquareMetre> = Letter::new("j");
const IN: Letter<WattPerSquareMetre> = Letter::new("σ·Ts⁴");
const NET: Letter<WattPerSquareMetre> = Letter::new("j − σ·Ts⁴");
const A: Letter<SquareMetre> = Letter::new("A");
const C: Letter<JoulePerKelvin> = Letter::new("C");

/// What a square metre of a black surface at `t` radiates: σ T⁴.
pub fn stefan_boltzmann(t: Q<Kelvin>) -> Q<WattPerSquareMetre> {
    (STEFAN_BOLTZMANN * t * t * t * t).to()
}

/// What a square metre of a black surface at `t` radiates: j = σ·T⁴, T⁴ as T²·T² (power's own
/// square, once; a square of a square would read T²²).
fn emitted<'b>(
    b: &'b Build<Second>,
    sigma: N<'b, <WattPerSquareMetreKelvinFourth as Unit>::D>,
    t: N<'b, Temperature>,
) -> N<'b, Irradiance> {
    let t2 = squared(b, t);
    b.mul(sigma, b.mul(t2, t2))
}

/// The Stefan–Boltzmann law, as a part of another lens's form: what a square metre of a black
/// surface at `t` radiates, j = σ·T⁴, marked there as this lens.
pub fn radiated_by<'b>(b: &'b Build<Second>, t: N<'b, Temperature>) -> N<'b, Irradiance> {
    b.entry("thermal-radiation", || {
        let sigma = b.constant::<WattPerSquareMetreKelvinFourth>(STEFAN_BOLTZMANN.value(), "σ");
        let j = emitted(b, sigma, t);
        b.mark(j, "radiated, σ·T⁴", 0., Some("thermal-radiation"));
        j
    })
}

/// [`radiated_by`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    radiated_by(&b, b.constant::<Kelvin>(300., "T"));
    b.finish()
}

static LAW: Law = Law::new("thermal-radiation");

/// The Stefan–Boltzmann law, as a law called: what a square metre of a black surface at `t`
/// kelvin radiates, σ·T⁴ in W/m².
pub fn radiated(t: f64) -> f64 {
    LAW.gives(STEFAN_BOLTZMANN.value() * power_of(t, 4))
}

/// T = T₀ − ∫ (σ T⁴ − σ Ts⁴)·A/C dt, each σ·T⁴ by power's own square, the walls' Ts their
/// θs on the kelvin scale (temperature's own law).
pub fn radiation_form() -> Form {
    let b = Build::<Second>::new();
    let t0 = b.slider(START, T0);
    let ts = b.named(on_kelvin_scale(&b, b.slider(WALLS, THETA_S)), TS);
    let sigma = b.constant_as(STEFAN_BOLTZMANN.value(), SIGMA);
    let t = b.integral::<Kelvin>(Some(t0));
    let t = b.named(t, T);
    let j = b.named(emitted(&b, sigma, t), J);
    let back = b.named(emitted(&b, sigma, ts), IN);
    let net = b.named(j - back, NET);
    let area = b.constant_as(AREA, A);
    let c = b.constant_as(CAPACITY, C);
    // What the whole plate radiates: P = σ·A·T⁴.
    b.named(b.mul(j, area), P);
    b.feed(t, -(b.mul(net, area) / c));
    b.root(t);
    b.finish()
}

fn rows(run: &Run) -> Vec<Observable> {
    let t = run.q(T);
    // The walls' kelvin worked apart from the slider's Celsius, not read off the form.
    let walls: Q<Kelvin> = run.q(THETA_S).absolute();
    vec![
        Row::new("radiated, a square metre", run.q(J))
            .against(stefan_boltzmann(t))
            .row(),
        Row::new("from the walls, a square metre", run.q(IN))
            .against(stefan_boltzmann(walls))
            .row(),
        Row::new("lost, a square metre", run.q(NET))
            .against(stefan_boltzmann(t) - stefan_boltzmann(walls))
            .row(),
        Row::new("plate", t).row(),
    ]
}

/// What the plate radiates against its temperature as it cools.
fn after(run: &mut Run) {
    let (t, j) = (run.q(T).value(), run.q(J).value());
    if run.t() < 0.02 {
        run.log.clear();
    }
    if run.log.last().is_none_or(|p| (p[0] - t).abs() >= 5.) {
        run.log.push([t, j]);
    }
}

/// The plate's middle on the stage.
const PLATE: [f32; 2] = [0.8, 0.5];

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let [x, y] = PLATE;
    algebra::places(
        run,
        &[
            T.at([x, y]),
            T0.at([x, y + 0.08]),
            J.at([x + 0.25, y - 0.1]),
            SIGMA.at([x + 0.18, y - 0.18]),
            IN.at([x - 0.4, y - 0.1]),
            TS.at([0.12, y]),
            THETA_S.at([0.12, y + 0.1]),
            NET.at([x - 0.2, y + 0.18]),
            A.at([x, y - 0.12]),
            C.at([x + 0.06, y + 0.12]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // A plate hanging in a room whose walls are as warm as set; the plate glows as hot as the
    // form holds it; rays leave it as many as it radiates (a ray for each 2 kW/m²) and come
    // back from the walls as many as they send.
    let [x, y] = PLATE;
    let (t, ts) = (run.q(T).value(), run.q(TS).value());
    let walls = (ts / 1500.) as f32;
    kit::wash(stage, [0.05, 0.05], [1.55, 0.95], ink::heat(walls), 0.08);
    kit::outline(
        stage,
        [0.05, 0.05],
        [1.55, 0.95],
        kit::pen::BOLD,
        ink::WALL,
        1.,
    );
    let hot = (t / 1500.).clamp(0., 1.) as f32;
    kit::block(
        stage,
        [x - 0.012, y - 0.15],
        [x + 0.012, y + 0.15],
        ink::heat(hot),
        hot,
    );
    stage.line(
        [x, 0.05],
        [x, y - 0.15],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    let rays = |n: usize, out: bool, stage: &mut Stage| {
        for k in 0..n.min(40) {
            let a = (k as f32 + 0.5) / n.min(40) as f32 * std::f32::consts::TAU;
            let (s, c) = (a.sin(), a.cos());
            let (r0, r1) = if out { (0.18, 0.36) } else { (0.62, 0.44) };
            stage.arrow(
                [x + r0 * c, y + r0 * s * 0.9],
                [x + r1 * c, y + r1 * s * 0.9],
                kit::pen::FINE,
                if out {
                    ink::heat(hot)
                } else {
                    ink::heat(walls)
                },
                0.8,
                0.4,
            );
        }
    };
    let j = run.q(J).value();
    rays((j / 2000.).round() as usize, true, stage);
    rays((run.q(IN).value() / 2000.).round() as usize, false, stage);
    kit::readout(
        stage,
        [x, y + 0.22],
        format!("{t} K", t = crate::short(t)),
        ink::INK,
    );
    stage.tag(
        [0.08, 0.12],
        format!("walls {ts} K", ts = crate::short(ts)),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [1.52, 0.12],
        format!("{} kW/m² out", crate::short(j / 1000.)),
        ink::GOLD,
        Anchor::End,
    );
}

fn plot(run: &Run) -> Plot {
    let top = stefan_boltzmann(START.max()).value();
    let mut plot = Graph::<Kelvin, WattPerSquareMetre>::new(
        Axis::new("plate", 0., 1550.),
        Axis::new("radiated, a square metre", 0., top * 1.05),
    )
    .law(stefan_boltzmann)
    .measured(
        "the plate",
        Trace::Dots,
        // The log holds kelvin and watts a square metre.
        crate::phys::kinematics::measure::logged(run),
        ink::HOT,
    )
    .done();
    // Where the plate comes to rest: as warm as the walls, what it sends out what comes back.
    plot.series.push(Series::theory(
        "the walls",
        Trace::Rule,
        vec![[run.q(TS).value(), 0.]],
    ));
    plot
}

fn spots(_: &Run) -> Vec<Option<[f32; 2]>> {
    vec![Some(PLATE)]
}

pub static RADIATION_SPEC: Spec = Spec {
    after: Some(after),
    spots,
    ..Spec::new(radiation_form, rows, draw, plot, places)
};

pub const RADIATION: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("stefan-boltzmann"),
    offer: Some(offered),
    params: RADIATION_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Hot again"),
    ..crate::phys::spine::lens_of("thermal-radiation", "5E", |_| {
        Box::new(Algebra::new(&RADIATION_SPEC, RADIATION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn a_plate_radiates_sigma_t_to_the_fourth_and_cools_to_its_walls() {
        let mut a = Algebra::new(&RADIATION_SPEC, RADIATION_PARAMS);
        // The walls at 26.85 °C: 300 K.
        a.set(&[1000., 26.85]);
        assert!((a.run.q(TS).value() - 300.).abs() < 1e-9);
        a.step(crate::dt!(1. / 60.));
        // σ T⁴ at 1000 K: 5.670374419e-8 × 10¹² W/m².
        let j = a.run.q(J).value();
        let t = a.run.q(T).value();
        assert!((j - 5.670_374_419e-8 * t.powi(4)).abs() < 1e-6 * j, "{j}");
        assert!((stefan_boltzmann(Q::new(1000.)).value() - 56_703.744_19).abs() < 1e-3);
        // Cooling: dT/dt = −σA(T⁴ − Ts⁴)/C, summed here in steps a hundred times finer.
        for _ in 0..(20 * 60) {
            a.step(crate::dt!(1. / 60.));
        }
        let (mut want, mut time) = (1000., 0.);
        let k = 5.670_374_419e-8 * AREA / CAPACITY;
        while time < a.run.t() {
            let h = (a.run.t() - time).min(1e-4);
            want -= k * (f64::powi(want, 4) - 300f64.powi(4)) * h;
            time += h;
        }
        let got = a.run.q(T).value();
        assert!((got - want).abs() < 0.5, "{got} {want}");
        // At the walls' temperature it neither cools nor warms.
        let mut still = Algebra::new(&RADIATION_SPEC, RADIATION_PARAMS);
        still.set(&[400., 126.85]);
        for _ in 0..600 {
            still.step(crate::dt!(1. / 60.));
        }
        assert!((still.run.q(T).value() - 400.).abs() < 1e-9);
    }

    #[test]
    fn without_the_fourth_power_or_the_kelvin_scale_a_row_breaks() {
        let off = |switch: usize, name: &str| {
            let mut a = Algebra::new(&RADIATION_SPEC, RADIATION_PARAMS);
            a.switch(switch, false);
            for _ in 0..120 {
                a.step(crate::dt!(1. / 60.));
            }
            let row = a.observables().into_iter().find(|o| o.name() == name);
            row.and_then(|r| r.off())
        };
        // Marks in order: the walls' kelvin scale, the square.
        assert!(off(0, "from the walls, a square metre").is_some_and(|f| f > 0.5));
        assert!(off(1, "radiated, a square metre").is_some_and(|f| f > 0.5));
    }
}
