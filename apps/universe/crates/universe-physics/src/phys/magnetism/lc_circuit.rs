//! A charged capacitor closed onto a coil, made of their formulas: the capacitor's voltage
//! q/C drives the coil, whose current changes as L·dI/dt = −q/C, and the current empties the
//! capacitor, dq/dt = I. The charge rings back and forth, an oscillator of period 2π√(LC),
//! its energy passing between the capacitor's field and the coil's.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::differential::{characteristic_roots, swing_at};
use crate::math::number::squared;
use crate::phys::electricity::voltage_of;
use crate::phys::kinematics::measure::kept;
use crate::phys::magnetism::current_rate;
use crate::phys::oscillations::rate;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const COIL: Slider<Henry> = Slider::new(0, Range::new("coil", 1., 10., 4.));
const CAPACITOR: Slider<Microfarad> =
    Slider::new(1, Range::new("capacitor", 1000., 20000., 10000.));
const CHARGED: Slider<Volt> = Slider::new(2, Range::new("charged to", 1., 12., 9.));

pub const LC_CIRCUIT_PARAMS: &[Param] = &[COIL.param, CAPACITOR.param, CHARGED.param];

/// The letters of the form, each with the unit it is read in.
const L: Letter<Henry> = Letter::new("L");
const CU: Letter<Microfarad> = Letter::new("C");
const V0: Letter<Volt> = Letter::new("V₀");
const Q_: Letter<Coulomb> = Letter::new("q");
const I: Letter<Ampere> = Letter::new("I");
const VC: Letter<Volt> = Letter::new("q/C");
const EC: Letter<Joule> = Letter::new("q²/2C");
const EL: Letter<Joule> = Letter::new("LI²/2");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");

/// q = ∫ I dt from C·V₀, I = ∫ −(q/C)/L dt, and the two energies.
pub fn lc_circuit_form() -> Form {
    let b = Build::<Second>::new();
    let l = b.slider(COIL, L);
    let micro = b.convert(1e-6);
    let c = b.scaled(b.slider(CAPACITOR, CU), &[micro]);
    let v0 = b.slider(CHARGED, V0);
    let q = b.integral::<Coulomb>(Some(b.mul(c, v0)));
    b.named(q, Q_);
    let i = b.integral_as(I);
    let across = b.named(voltage_of(&b, q, c), VC);
    let drive = current_rate(&b, -across, l);
    b.feed(i, drive);
    b.feed(q, i);
    let half = b.number(0.5);
    b.named(b.mul(half, b.mul(q, across)), EC);
    b.named(b.mul3(half, l, squared(&b, i)), EL);
    // How fast it rings, ω = √(1/(LC)): the rate a pull back of 1/(LC) for each coulomb swings
    // at (simple harmonic motion's own law).
    let per = b.number(1.) / b.mul(l, c);
    b.named(rate(&b, per), OMEGA);
    b.root(q);
    b.finish()
}

/// The law's period, 2π√(LC), from the sliders alone.
fn law_period(values: &[f64]) -> Q<Second> {
    (COIL.read(values) * CAPACITOR.read(values).to::<Farad>())
        .sqrt()
        .to::<Second>()
        * TAU
}

/// The energy it was charged with, C·V₀²/2.
fn law_energy(values: &[f64]) -> Q<Joule> {
    let v = CHARGED.read(values);
    (CAPACITOR.read(values).to::<Farad>() * v * v * 0.5).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let both = run.q(EC) + run.q(EL);
    // The law's charge now: C·V₀·cos(t/√(LC)), from the sliders alone (the run starts again
    // when they move).
    let q0: Q<Coulomb> =
        (CAPACITOR.read(&run.params).to::<Farad>() * CHARGED.read(&run.params)).to();
    let turn = run.t() / (law_period(&run.params).value() / TAU);
    let mut out = vec![
        Row::new("charge on the capacitor", run.q(Q_))
            .against(q0 * turn.cos())
            .row(),
        Row::new("energy, both together", both)
            .against(law_energy(&run.params))
            .row(),
        Row::new("in the capacitor", run.q(EC)).row(),
        Row::new("in the coil", run.q(EL)).row(),
    ];
    if let Some(s) = run.swing(run.form.root) {
        out.insert(
            0,
            Row::new("period", Q::<Second>::from_si(s.period))
                .against(law_period(&run.params))
                .row(),
        );
    }
    // The charge as an oscillator swings from its start (the oscillator's own law), and how
    // fast it rings from the roots of L·r² + 1/C = 0 (the characteristic equation's own law).
    let (l, c) = (
        COIL.read(&run.params).value(),
        CAPACITOR.read(&run.params).to::<Farad>().value(),
    );
    let w = TAU / law_period(&run.params).value();
    let swung = swing_at(q0.value(), w, run.t());
    let [[_, ring], _] = characteristic_roots(l, 0., 1. / c);
    out.extend([
        Row::new("charge, the oscillator's swing", COULOMB * swung)
            .against(run.q(Q_))
            .row(),
        Row::new("ringing rate", run.q(OMEGA))
            .against(RADIAN_A_SECOND * w)
            .row(),
        Row::new(
            "ringing rate, the characteristic roots'",
            RADIAN_A_SECOND * ring.abs(),
        )
        .against(RADIAN_A_SECOND * w)
        .row(),
    ]);
    out
}

static LAW: crate::law::Law = crate::law::Law::new("lc-circuit");

/// An LC circuit's own law, as a law called: how fast a coil `l` and a capacitor `c` ring
/// together, ω₀ = 1/√(LC) (the root by its own law).
pub fn ring_rate(l: Q<Henry>, c: Q<Farad>) -> Q<RadianPerSecond> {
    LAW.gives(Q::from_si(
        1. / crate::math::number::square_root_of((l * c).si()),
    ))
}

/// A coulomb and a radian a second: the units a swing and a rate are read in.
const COULOMB: Q<Coulomb> = Q::new(1.);
const RADIAN_A_SECOND: Q<RadianPerSecond> = Q::new(1.);

/// The capacitor on the left and the coil on the right of the loop.
const LEFT: f32 = 0.35;
const RIGHT: f32 = 1.15;
const TOP: f32 = 0.25;
const BOTTOM: f32 = 0.75;

fn draw(run: &Run, stage: &mut Stage) {
    let all = law_energy(&[0., CAPACITOR.max().value(), CHARGED.max().value()]).value();
    let i = run.q(I).value();
    let most = (law_energy(&run.params).value() * 2. / run.q(L).value())
        .sqrt()
        .max(1e-9);
    let flow = (i.abs() / most).clamp(0., 1.) as f32;
    let wire = [
        [LEFT, 0.45],
        [LEFT, TOP],
        [RIGHT, TOP],
        [RIGHT, BOTTOM],
        [LEFT, BOTTOM],
        [LEFT, 0.55],
    ];
    stage.path(&wire, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
    if flow > 0.01 {
        kit::glow_path(stage, &wire, kit::pen::FINE, ink::GOLD, 0.2 + 0.6 * flow);
    }
    // The capacitor: its two plates, + and − signs as many as its charge (the top plate's
    // sign the charge's).
    for y in [0.45, 0.55] {
        kit::block(
            stage,
            [LEFT - 0.08, y - 0.006],
            [LEFT + 0.08, y + 0.006],
            ink::WALL,
            0.,
        );
    }
    let q = run.q(Q_).value();
    let q_most = (CAPACITOR.read(&run.params).to::<Farad>() * CHARGED.read(&run.params)).value();
    let signs = ((q.abs() / q_most.max(1e-12)) * 6.).round() as usize;
    for k in 0..signs {
        let x = LEFT - 0.06 + 0.12 * (k as f32 + 0.5) / 6.;
        kit::sign(stage, [x, 0.42], 0.008, q > 0., ink::HOT);
        kit::sign(stage, [x, 0.58], 0.008, q < 0., ink::COOL);
    }
    // The coil, its loops glowing with the energy it holds.
    let coil_glow = (run.q(EL).value() / all).clamp(0., 1.).sqrt() as f32;
    for k in 0..7 {
        let y = 0.33 + 0.34 * (k as f32 + 0.5) / 7.;
        stage.ring(
            [RIGHT, y],
            0.035,
            kit::pen::FINE,
            ink::mix(ink::GOLD, ink::VIOLET, coil_glow),
            0.9,
            0.3 * coil_glow,
        );
    }
    // The current's way round: clockwise as seen when it is positive (out of the top plate).
    if flow > 0.02 {
        let way = 0.05f32.copysign(i as f32);
        kit::push(stage, [0.75 - way, TOP], [2. * way, 0.], ink::COOL);
    }
    kit::readout(
        stage,
        [LEFT - 0.2, 0.5],
        format!(
            "q/C = {}",
            crate::phys::electricity::quantity_text(run.q(VC))
        ),
        ink::HOT,
    );
    kit::readout(
        stage,
        [RIGHT + 0.15, 0.5],
        format!("I = {}", crate::phys::electricity::quantity_text(run.q(I))),
        ink::COOL,
    );
    kit::note(stage, "a capacitor closed onto a coil");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let period = law_period(&values).value();
    let span = 2. * period;
    let t0 = (run.t() - span).max(0.);
    let q0 = (CAPACITOR.read(&values).to::<Farad>() * CHARGED.read(&values)).to::<Coulomb>();
    let top = (CAPACITOR.max().to::<Farad>() * CHARGED.max())
        .to::<Coulomb>()
        .value();
    let history = kept::<Second, Coulomb>(run, Q_);
    Graph::<Second, Coulomb>::new(
        Axis::new("time", t0, t0 + span),
        Axis::new("charge", -top, top),
    )
    .law(move |t| q0 * (TAU * t.value() / period).cos())
    .measured(
        "the capacitor",
        Trace::Line,
        history.into_iter().filter(|p| p.0.value() >= t0),
        ink::HOT,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            CU.at([LEFT + 0.1, 0.5]),
            V0.at([LEFT - 0.1, 0.45]),
            Q_.at([LEFT, 0.42]),
            VC.at([LEFT, 0.58]),
            EC.at([LEFT + 0.12, 0.6]),
            L.at([RIGHT - 0.06, 0.4]),
            EL.at([RIGHT - 0.06, 0.6]),
            I.at([0.75, TOP]),
        ],
    )
}

pub static LC_CIRCUIT_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small steps, where the charge and the current change.
    spots: |_| vec![Some([0.75, TOP])],
    ..Spec::new(lc_circuit_form, rows, draw, plot, places)
};

pub const LC_CIRCUIT: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("lc-frequency"),
    params: LC_CIRCUIT_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("lc-circuit", "4C", |_| {
        Box::new(Algebra::new(&LC_CIRCUIT_SPEC, LC_CIRCUIT_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_charge_rings_with_period_two_pi_root_lc_and_keeps_its_energy() {
        let mut m = Algebra::new(&LC_CIRCUIT_SPEC, LC_CIRCUIT_PARAMS);
        m.set(&[4., 10000., 9.]);
        // Closed form: q = 0.09 C cos(t/√(LC)), √(LC) = √(4 H × 0.01 F) = 0.2 s; energy 0.405 J.
        for _ in 0..600 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let q = m.run.q(Q_).value();
            assert!((q - 0.09 * (t / 0.2).cos()).abs() < 1e-5, "{t}: {q}");
            let e = m.run.q(EC).value() + m.run.q(EL).value();
            assert!((e - 0.405).abs() < 1e-5);
        }
        let period = m.run.swing(m.run.form.root).map_or(0., |s| s.period);
        assert!((period / (TAU * 0.2) - 1.).abs() < 1e-2, "{period}");
        // Without the capacitor's voltage, or without the coil's answer, nothing rings.
        for part in [0, 1] {
            let mut m = Algebra::new(&LC_CIRCUIT_SPEC, LC_CIRCUIT_PARAMS);
            m.switch(part, false);
            for _ in 0..60 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!(m.run.q(I).value().abs() < 1e-12, "{part}");
        }
    }
}
