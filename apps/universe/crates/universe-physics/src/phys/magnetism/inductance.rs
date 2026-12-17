//! A coil and a resistor switched onto a battery, made of their formulas: the coil's own flux
//! is Φ = L·I, and as the current grows the changing flux drives back against it, −dΦ/dt
//! (Faraday); so the battery's drive less the resistor's drop I·R (Ohm) is what changes the
//! flux, L·dI/dt = V − I·R, and the current climbs to V/R in a time L/R.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::calculus::grow;
use crate::math::differential::solved_first_order;
use crate::phys::electricity::ohm_drop;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::drive_of;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const VOLTS: Slider<Volt> = Slider::new(0, Range::new("battery", 1., 12., 6.));
const RESISTANCE: Slider<Ohm> = Slider::new(1, Range::new("resistor", 1., 10., 4.));
const COIL: Slider<Henry> = Slider::new(2, Range::new("coil's inductance", 0.5, 5., 2.));

pub const INDUCTANCE_PARAMS: &[Param] = &[VOLTS.param, RESISTANCE.param, COIL.param];

/// The letters of the form, each with the unit it is read in.
const V: Letter<Volt> = Letter::new("V");
const R: Letter<Ohm> = Letter::new("R");
const L: Letter<Henry> = Letter::new("L");
const I: Letter<Ampere> = Letter::new("I");
const DROP: Letter<Volt> = Letter::new("I·R");
const PHI: Letter<Weber> = Letter::new("Φ");
const TAU_L: Letter<Second> = Letter::new("τ_L");
const T: Letter<Second> = Letter::new("t");
const AMPERE: Q<Ampere> = Q::new(1.);

/// I = ∫ (V − I·R)/L dt, I·R, Φ = L·I.
type Ad = <<Ampere as Unit>::D as Per<<Second as Unit>::D>>::Out;

/// A coil's own law: the voltage `v` left across it changes its current at v/L (its own
/// flux L·I changing as fast as the drive across it).
fn climbing<'b>(v: N<'b, <Volt as Unit>::D>, l: N<'b, <Henry as Unit>::D>) -> N<'b, Ad> {
    v / l
}

/// Inductance's own law, as a part of another lens's form: how fast the current through a
/// coil of inductance `l` changes with the voltage `v` across it, dI/dt = V/L, marked there
/// as this lens.
pub fn current_rate<'b, T: Unit>(
    b: &'b Build<T>,
    v: N<'b, <Volt as Unit>::D>,
    l: N<'b, <Henry as Unit>::D>,
) -> N<'b, Ad> {
    b.entry("inductance", || {
        let r = climbing(v, l);
        b.mark(r, "the coil's answer", 0., Some("inductance"));
        r
    })
}

/// [`current_rate`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    current_rate(&b, b.constant_as(1., V), b.constant_as(2., L));
    b.finish()
}

pub fn inductance_form() -> Form {
    let b = Build::<Second>::new();
    let v = b.slider(VOLTS, V);
    let r = b.slider(RESISTANCE, R);
    let l = b.slider(COIL, L);
    let i = b.integral_as(I);
    let drop = b.named(ohm_drop(&b, i, r), DROP);
    let rate = climbing(v - drop, l);
    b.feed(i, rate);
    b.named(b.mul(l, i), PHI);
    // The circuit's time, τ_L = L/R, and the time it has run, t.
    b.named(l / r, TAU_L);
    let t = b.named(b.t(), T);
    b.hush(t);
    b.root(i);
    b.finish()
}

/// The circuit's time L/R, from the sliders alone.
fn law_time(values: &[f64]) -> Q<Second> {
    (COIL.read(values) / RESISTANCE.read(values)).to()
}

/// The law's current at `t`: V/R·(1 − e^(−t·R/L)).
fn law_current(values: &[f64], t: Q<Second>) -> Q<Ampere> {
    let fall = (-(t / law_time(values)).value()).exp();
    (VOLTS.read(values) / RESISTANCE.read(values) * (1. - fall)).to()
}

/// The coil's back drive at `t`: −V·e^(−t·R/L).
fn law_back(values: &[f64], t: Q<Second>) -> Q<Volt> {
    VOLTS.read(values) * -(-(t / law_time(values)).value()).exp()
}

/// The back drive measured: −ΔΦ/Δt over the last step, at the step's middle.
fn measured_back(run: &Run) -> Option<(Q<Second>, Q<Volt>)> {
    let h = kept::<Second, Weber>(run, PHI);
    let (a, b) = (*h.get(h.len().checked_sub(2)?)?, *h.last()?);
    (b.0 > a.0).then(|| ((a.0 + b.0) / 2., drive_of(b.1 - a.1, b.0 - a.0, 1.)))
}

/// From the start again after six times L/R.
fn after(run: &mut Run) {
    if run.t() > 6. * law_time(&run.params).value() {
        run.restart();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let (v, r, l) = (
        VOLTS.read(&run.params).value(),
        RESISTANCE.read(&run.params).value(),
        COIL.read(&run.params).value(),
    );
    // Its current solves a first-order linear equation, I′ = V/L − (R/L)·I: that equation's
    // own law from none; what it has left to climb shrinks as a growth of rate −R/L.
    let solved = solved_first_order(r / l, v / l, 0., t.value());
    let left = grow(v / r, -r / l, t.value());
    let mut out = vec![
        Row::new("current", run.q(I))
            .against(law_current(&run.params, t))
            .row(),
        Row::new("coil's flux", run.q(PHI)).row(),
        Row::new("current, the linear equation's", AMPERE * solved)
            .against(run.q(I))
            .row(),
        Row::new("left to climb, by growth", AMPERE * left)
            .against(AMPERE * (v / r) - run.q(I))
            .row(),
    ];
    // Scored once the run has kept two values of the flux to take its change from.
    if let Some((mid, back)) = measured_back(run) {
        out.insert(
            1,
            Row::new("coil's back drive", back)
                .against(law_back(&run.params, mid))
                .row(),
        );
    }
    out
}

/// The circuit's corners on the stage.
const LEFT: f32 = 0.25;
const RIGHT: f32 = 1.25;
const TOP: f32 = 0.25;
const BOTTOM: f32 = 0.78;

fn draw(run: &Run, stage: &mut Stage) {
    let most = VOLTS.max().value() / RESISTANCE.min().value();
    let flow = (run.q(I).value() / most).clamp(0., 1.) as f32;
    let wire = [
        [LEFT, BOTTOM],
        [LEFT, TOP],
        [RIGHT, TOP],
        [RIGHT, BOTTOM],
        [0.95, BOTTOM],
    ];
    stage.path(&wire, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
    stage.line(
        [0.55, BOTTOM],
        [LEFT, BOTTOM],
        kit::pen::LINE,
        kit::shade(ink::GOLD, 0.25),
        1.,
        0.,
    );
    if flow > 0.01 {
        kit::glow_path(stage, &wire, kit::pen::FINE, ink::GOLD, 0.2 + 0.6 * flow);
    }
    kit::Battery {
        from: [0.55, BOTTOM],
        to: [0.95, BOTTOM],
        volts: run.q(V).value(),
    }
    .draw(stage);
    // The coil on the top wire: loops, its flux as violet lines through it, as many as Φ.
    let (c0, c1) = (0.45, 0.85);
    let loops = 8;
    for k in 0..loops {
        let x = c0 + (c1 - c0) * (k as f32 + 0.5) / loops as f32;
        stage.ring([x, TOP], 0.04, kit::pen::FINE, ink::GOLD, 0.9, 0.);
    }
    // As many lines as the flux's share of what it climbs to, L·V/R.
    let most_flux = run.q(L).value() * run.q(V).value() / run.q(R).value().max(1e-9);
    let lines = ((run.q(PHI).value() / most_flux) * 8.)
        .round()
        .clamp(0., 8.) as usize;
    for k in 0..lines {
        let y = TOP - 0.03 + 0.06 * (k as f32 + 0.5) / 8.;
        stage.line(
            [c0 - 0.06, y],
            [c1 + 0.06, y],
            kit::pen::HAIR,
            ink::VIOLET,
            0.6,
            0.,
        );
    }
    // The resistor on the right wire.
    let zig: Vec<[f32; 2]> = (0..=8)
        .map(|k| {
            let side = match k {
                0 | 8 => 0.,
                k if k % 2 == 0 => -0.025,
                _ => 0.025,
            };
            [RIGHT + side, 0.38 + 0.3 * k as f32 / 8.]
        })
        .collect();
    stage.path(&zig, kit::pen::LINE, ink::HOT, 0.9, 0.);
    let back = measured_back(run).map_or(Q::new(0.), |(_, b)| b);
    kit::readout(
        stage,
        [0.65, TOP - 0.1],
        format!("−dΦ/dt = {}", crate::phys::electricity::quantity_text(back)),
        ink::VIOLET,
    );
    kit::readout(
        stage,
        [RIGHT + 0.1, 0.5],
        format!("I = {}", crate::phys::electricity::quantity_text(run.q(I))),
        ink::GOLD,
    );
    kit::note(stage, "a coil and a resistor on a battery");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let end = law_time(&values) * 6.;
    let most = VOLTS.read(&values).value() / RESISTANCE.read(&values).value() * 1.2;
    let currents = kept::<Second, Ampere>(run, I);
    Graph::<Second, Ampere>::new(
        Axis::new("time", 0., end.value()),
        Axis::new("current", 0., most),
    )
    .law(move |t| law_current(&values, t))
    .measured("the coil", Trace::Line, currents, ink::GOLD)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            V.at([0.75, BOTTOM]),
            R.at([RIGHT, 0.45]),
            DROP.at([RIGHT, 0.6]),
            L.at([0.55, TOP]),
            PHI.at([0.7, TOP]),
            I.at([LEFT, 0.5]),
        ],
    )
}

pub static INDUCTANCE_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    after: Some(after),
    // The small step that grows the current, at the coil.
    spots: |_| vec![Some([0.65, TOP])],
    ..Spec::new(inductance_form, rows, draw, plot, places)
};

pub const INDUCTANCE: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("rl-current"),
    params: INDUCTANCE_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    ..crate::phys::spine::lens_of("inductance", "4C", |_| {
        Box::new(Algebra::new(&INDUCTANCE_SPEC, INDUCTANCE_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Before the run has kept two values of the coil's flux there is no change to measure:
    /// the back drive was shown as 0 V against the law's −V e^(−t R/L) = −6 V at t = 0, all
    /// of it off. No row is scored until it is measured.
    #[test]
    fn the_change_is_not_scored_before_it_is_measured() {
        let m = Algebra::new(&INDUCTANCE_SPEC, INDUCTANCE_PARAMS);
        for r in m.observables() {
            assert!(r.off().unwrap_or(0.) <= 0.05, "{}: {:?}", r.name(), r.off());
        }
    }

    #[test]
    fn the_current_climbs_to_v_over_r_in_l_over_r_against_the_back_drive() {
        let mut m = Algebra::new(&INDUCTANCE_SPEC, INDUCTANCE_PARAMS);
        m.set(&[6., 4., 2.]);
        // Closed form: I = 1.5 A (1 − e^(−2t)), the back drive −6 V e^(−2t).
        for _ in 0..150 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let i = m.run.q(I).value();
            assert!((i - 1.5 * (1. - (-2. * t).exp())).abs() < 1e-6, "{t}: {i}");
            let Some((mid, back)) = measured_back(&m.run) else {
                continue;
            };
            let want = -6. * (-2. * mid.value()).exp();
            assert!(
                (back.value() - want).abs() < 1e-3 * 6.,
                "{t}: {} {want}",
                back.value()
            );
        }
        // Without the resistor's drop it climbs without end.
        let mut m = Algebra::new(&INDUCTANCE_SPEC, INDUCTANCE_PARAMS);
        m.switch(0, false);
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!((m.run.q(I).value() - 3. * m.run.t()).abs() < 1e-6);
    }
}
