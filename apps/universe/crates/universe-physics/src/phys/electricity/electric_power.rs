//! A heater on a battery, made of its formulas: Ohm's law gives its current I = V/R, the
//! power it turns to heat is P = I²·R, the heat it has taken is ∫P dt, and with no heat lost
//! it warms by that heat over its heat capacity.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::{squared, times_in};
use crate::phys::electricity::ohm_current;
use crate::phys::energy::power_of_work;
use crate::phys::kinematics::measure::{kept, time};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const VOLTS: Slider<Volt> = Slider::new(0, Range::new("battery", 1., 12., 6.));
const RESISTANCE: Slider<Ohm> = Slider::new(1, Range::new("heater's resistance", 2., 20., 4.));
const CAPACITY: Slider<JoulePerKelvin> =
    Slider::new(2, Range::new("heater's heat capacity", 5., 50., 20.));

pub const ELECTRIC_POWER_PARAMS: &[Param] = &[VOLTS.param, RESISTANCE.param, CAPACITY.param];

/// From the start again after this long.
const SPAN: f64 = 30.;

/// The letters of the form, each with the unit it is read in.
const V: Letter<Volt> = Letter::new("V");
const R: Letter<Ohm> = Letter::new("R");
const C: Letter<JoulePerKelvin> = Letter::new("C");
const I: Letter<Ampere> = Letter::new("I");
const P: Letter<Watt> = Letter::new("P");
const HEAT: Letter<Joule> = Letter::new("Q");
const WARMED: Letter<Kelvin> = Letter::new("ΔT");

/// I = V/R, P = I²·R (the product by multiplication's own law), Q = ∫P dt, ΔT = Q/C.
pub fn electric_power_form() -> Form {
    let b = Build::<Second>::new();
    let v = b.slider(VOLTS, V);
    let r = b.slider(RESISTANCE, R);
    let c = b.slider(CAPACITY, C);
    let i = b.named(ohm_current(&b, v, r), I);
    let p = b.named(times_in(&b, squared(&b, i), r), P);
    let heat = b.integral_as(HEAT);
    b.feed(heat, p);
    b.named(heat / c, WARMED);
    b.root(heat);
    b.finish()
}

/// The law's power from the sliders alone: V²/R.
fn law_power(values: &[f64]) -> Q<Watt> {
    let v = VOLTS.read(values);
    (v * v / RESISTANCE.read(values)).to()
}

fn after(run: &mut Run) {
    if run.t() > SPAN {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let p = law_power(&run.params);
    let heat: Q<Joule> = (p * t).to();
    // The heat's own rate, the work done on it over the last step: mechanical power's law.
    let made = match run.history_of(HEAT).as_slice() {
        [.., a, b] if b[0] > a[0] => {
            Some(power_of_work(JOULE * (b[1] - a[1]), SECOND * (b[0] - a[0])))
        }
        _ => None,
    };
    let mut out = vec![
        Row::new("power", run.q(P)).against(p).row(),
        Row::new("heat taken", run.q(HEAT)).against(heat).row(),
        Row::new("warmed by", run.q(WARMED))
            .against((heat / CAPACITY.read(&run.params)).to())
            .row(),
        Row::new("current", run.q(I)).row(),
    ];
    if let Some(made) = made {
        out.push(Row::new("heat made a second", made).against(p.to()).row());
    }
    out
}

/// A joule and a second: the units a step's heat and time are read in.
const JOULE: Q<Joule> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);

/// The heater's coil across the top of the circuit, between these ends.
const COIL: ([f32; 2], [f32; 2]) = ([0.45, 0.3], [1.15, 0.3]);

/// The heater's coil as a zigzag of `turns` between its ends.
fn coil(turns: usize) -> Vec<[f32; 2]> {
    let (a, b) = COIL;
    (0..=turns * 2)
        .map(|k| {
            let f = k as f32 / (turns * 2) as f32;
            let up = match k % 2 {
                0 if k == 0 || k == turns * 2 => 0.,
                0 => -0.04,
                _ => 0.04,
            };
            [a[0] + (b[0] - a[0]) * f, a[1] + up]
        })
        .collect()
}

fn draw(run: &Run, stage: &mut Stage) {
    let most = law_power(&[VOLTS.max().value(), RESISTANCE.min().value()]).value();
    let glow = (run.q(P).value() / most).clamp(0., 1.) as f32;
    // The copper: from the battery's ends round to the heater's.
    let low = 0.78;
    let wires = [
        [[0.62, low], [0.2, low], [0.2, COIL.0[1]], COIL.0],
        [[0.98, low], [1.4, low], [1.4, COIL.1[1]], COIL.1],
    ];
    for w in &wires {
        stage.path(w, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
    }
    kit::Battery {
        from: [0.62, low],
        to: [0.98, low],
        volts: run.q(V).value(),
    }
    .draw(stage);
    // The coil, glowing as much as the power it turns to heat.
    let zig = coil(9);
    stage.path(&zig, kit::pen::LINE, kit::shade(ink::HOT, 0.3), 1., 0.);
    if glow > 0.01 {
        kit::glow_path(stage, &zig, kit::pen::FINE, ink::HOT, 0.2 + 0.7 * glow);
    }
    // A thermometer beside the coil: its column as high as the warming, to 40 K.
    let (x, top, bottom) = (1.27, 0.12, 0.5);
    let warmed = (run.q(WARMED).value() / 40.).clamp(0., 1.) as f32;
    kit::outline(
        stage,
        [x - 0.012, top],
        [x + 0.012, bottom],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
    );
    stage.rect(
        [x - 0.008, bottom - (bottom - top) * warmed],
        [x + 0.008, bottom],
        0.004,
        ink::HOT,
        0.9,
        0.2,
    );
    kit::ball(stage, [x, bottom + 0.02], 0.022, ink::HOT, 0.3);
    kit::readout(
        stage,
        [x, top - 0.04],
        format!("+{}", super::quantity_text(run.q(WARMED))),
        ink::HOT,
    );
    kit::readout(
        stage,
        [0.8, COIL.0[1] - 0.1],
        format!("P = {}", super::quantity_text(run.q(P))),
        ink::HOT,
    );
    kit::readout(
        stage,
        [0.3, 0.55],
        format!("I = {}", super::quantity_text(run.q(I))),
        ink::COOL,
    );
    kit::note(stage, "a heater on a battery; no heat lost");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_power(&values) * Q::<Second>::new(SPAN) / CAPACITY.read(&values) * 1.1;
    let warmed = kept::<Second, Kelvin>(run, WARMED);
    Graph::<Second, Kelvin>::new(
        Axis::new("time", 0., SPAN),
        Axis::new("warmed by", 0., most.value().max(1e-6)),
    )
    .law(move |t| (law_power(&values) * t / CAPACITY.read(&values)).to())
    .measured("the heater", Trace::Line, warmed, ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            V.at([0.8, 0.78]),
            I.at([0.2, 0.55]),
            R.at([0.6, 0.3]),
            P.at([0.8, 0.3]),
            HEAT.at([1.0, 0.3]),
            C.at([1.27, 0.45]),
            WARMED.at([1.27, 0.3]),
        ],
    )
}

pub static ELECTRIC_POWER_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    // The small step where the heat piles up in the coil.
    spots: |_| vec![Some([1.0, 0.3])],
    ..Spec::new(electric_power_form, rows, draw, plot, places)
};

pub const ELECTRIC_POWER: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("electric-power"),
    params: ELECTRIC_POWER_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("electric-power", "4C", |_| {
        Box::new(Algebra::new(&ELECTRIC_POWER_SPEC, ELECTRIC_POWER_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_heater_takes_v_squared_over_r_and_warms_by_it_over_its_capacity() {
        let mut m = Algebra::new(&ELECTRIC_POWER_SPEC, ELECTRIC_POWER_PARAMS);
        m.set(&[6., 4., 20.]);
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
        }
        // Closed form: (6 V)²/4 Ω = 9 W; after t, 9 t J and 9 t / 20 K.
        let t = m.run.t();
        assert!((m.run.q(P).value() - 9.).abs() < 1e-9);
        assert!((m.run.q(HEAT).value() / (9. * t) - 1.).abs() < 1e-3);
        assert!((m.run.q(WARMED).value() / (0.45 * t) - 1.).abs() < 1e-3);
        // Twice the voltage, four times the power.
        m.set(&[12., 4., 20.]);
        m.step(crate::dt!(1. / 60.));
        assert!((m.run.q(P).value() - 36.).abs() < 1e-9);
        // Without Ohm's current, without squaring it, or without the product, the power is
        // not V²/R.
        for part in [0, 1, 2] {
            let mut m = Algebra::new(&ELECTRIC_POWER_SPEC, ELECTRIC_POWER_PARAMS);
            m.set(&[6., 4., 20.]);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            assert!((m.run.q(P).value() / 9. - 1.).abs() > 0.5, "{part}");
        }
    }
}
