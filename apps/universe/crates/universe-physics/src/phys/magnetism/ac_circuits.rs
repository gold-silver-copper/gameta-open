//! A resistor, a coil and a capacitor in series on an alternating source, made of their
//! formulas: L·dI/dt = V₀ sin ωt − I·R − q/C, dq/dt = I. Once its own ringing has died
//! away the current swings at the source's frequency, as large as V₀/|Z| with the impedance
//! Z = R + i(ωL − 1/ωC): largest at resonance, ω = 1/√(LC).

use crate::algebra::{self, Algebra, Build, Complex, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::differential::steady_amplitude;
use crate::math::number::square_root;
use crate::math::series::e_to_the_i;
use crate::math::trigonometry::complex_product_in;
use crate::phys::electricity::{ohm_drop, time_constant, voltage_of};
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::{current_rate, ring_rate};
use crate::phys::oscillations::resonant_rate;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const FREQUENCY: Slider<Hertz> = Slider::new(0, Range::new("source's frequency", 0.1, 1.5, 0.3));
const RESISTANCE: Slider<Ohm> = Slider::new(1, Range::new("resistor", 1., 20., 2.));
const PEAK: Slider<Volt> = Slider::new(2, Range::new("source's peak", 1., 10., 5.));

pub const AC_CIRCUITS_PARAMS: &[Param] = &[FREQUENCY.param, RESISTANCE.param, PEAK.param];

/// The coil and the capacitor: their resonance is at 1/(2π√(LC)) = 0.503 Hz.
const COIL: Q<Henry> = Q::new(1.);
const CAPACITOR: Q<Farad> = Q::new(0.1);

/// The letters of the form, each with the unit it is read in.
const F: Letter<Hertz> = Letter::new("f");
const R: Letter<Ohm> = Letter::new("R");
const V0: Letter<Volt> = Letter::new("V₀");
const L: Letter<Henry> = Letter::new("L");
const C: Letter<Farad> = Letter::new("C");
const V: Letter<Volt> = Letter::new("V");
const Q_: Letter<Coulomb> = Letter::new("q");
const I: Letter<Ampere> = Letter::new("I");
const VR: Letter<Volt> = Letter::new("I·R");
const VC: Letter<Volt> = Letter::new("q/C");
const OMEGA: Letter<RadianPerSecond> = Letter::new("ω");
const XL: Letter<Ohm> = Letter::new("X_L");
const XC: Letter<Ohm> = Letter::new("X_C");
const Z: Letter<Ohm> = Letter::new("Z");
const IRE: Letter<Ampere> = Letter::new("Re Ĩ");
const IIM: Letter<Ampere> = Letter::new("Im Ĩ");
const AMPERE: Q<Ampere> = Q::new(1.);
const RADIAN_A_SECOND: Q<RadianPerSecond> = Q::new(1.);

/// V = V₀ sin 2πft, I = ∫ (V − I·R − q/C)/L dt, q = ∫ I dt.
pub fn ac_circuits_form() -> Form {
    let b = Build::<Second>::new();
    let f = b.slider(FREQUENCY, F);
    let r = b.slider(RESISTANCE, R);
    let v0 = b.slider(PEAK, V0);
    let l = b.constant_as(COIL.value(), L);
    let c = b.constant_as(CAPACITOR.value(), C);
    // The source, a turning arrow e^(iωt) (Euler's formula), its upright part.
    let turning = e_to_the_i(&b, b.mul3(b.number(TAU), f, b.t()));
    let v = b.named(b.mul(v0, turning.im), V);
    let q = b.integral_as(Q_);
    let i = b.integral_as(I);
    // Round the loop: the resistor's drop (Ohm), the capacitor's voltage (capacitance), and
    // what is left changes the coil's current (inductance).
    let drop = b.named(ohm_drop(&b, i, r), VR);
    let across = b.named(voltage_of(&b, q, c), VC);
    b.feed(i, current_rate(&b, v - drop - across, l));
    b.feed(q, i);
    // The impedance at the source's frequency: the coil's and the capacitor's reactances,
    // X_L = ωL and X_C = 1/(ωC), and Z = √(R² + (X_L − X_C)²).
    let w = b.named(b.mul(b.number(TAU), f), OMEGA);
    let xl = b.named(b.mul(w, l), XL);
    let xc = b.named(b.number(1.) / b.mul(w, c), XC);
    // Z = R + i(X_L − X_C), its size the root of R² + X².
    let x = xl - xc;
    let zz = b.mul(r, r) + b.mul(x, x);
    b.named(square_root(&b, zz), Z);
    // The steady current's turning arrow, Ĩ = V₀e^(iωt)/Z = V₀e^(iωt)·Z*/|Z|²: the source's
    // arrow times Z's mirror image (the complex product's own law).
    let mirror = Complex::new(r, -x);
    let source = Complex::new(b.mul(v0, turning.re), b.mul(v0, turning.im));
    let product = complex_product_in(&b, source, mirror);
    b.hush(b.named(product.re / zz, IRE));
    b.hush(b.named(product.im / zz, IIM));
    b.root(i);
    b.finish()
}

/// The impedance at the source's frequency, Z = R + i(ωL − 1/ωC).
fn impedance(values: &[f64]) -> QC<Ohm> {
    let w = angular(FREQUENCY.read(values));
    let one: Q<Pure> = Q::new(1.);
    let x: Q<Ohm> = (w * COIL).to::<Ohm>() - (one / (w * CAPACITOR)).to();
    QC::real(RESISTANCE.read(values)) + QC::new(0., x.value())
}

/// The law's peak current, V₀/|Z|.
fn law_peak(values: &[f64]) -> Q<Ampere> {
    (PEAK.read(values) / impedance(values).abs()).to()
}

/// The current's peak over the last whole swing of the source, measured.
fn measured_peak(run: &Run) -> Q<Ampere> {
    let span: Q<Second> = (Q::<Pure>::new(1.) / FREQUENCY.read(&run.params)).to();
    let t: Q<Second> = time(run);
    kept::<Second, Ampere>(run, I)
        .into_iter()
        .filter(|p| p.0 >= t - span)
        .fold(Q::new(0.), |m, p| m.max(p.1.abs()))
}

/// The steady swing's size from the form's turning arrow Ĩ: |Ĩ|.
fn steady_peak(run: &Run) -> Q<Ampere> {
    let (re, im) = (run.q(IRE), run.q(IIM));
    (re * re + im * im).sqrt().to()
}

/// When the circuit has settled: its own ringing, dying as e^(−Rt/2L), down five times
/// 2L/R (to under 1%), and a whole swing of the source after it to take the peak over.
fn settled(values: &[f64]) -> Q<Second> {
    let ringing: Q<Second> = (COIL * 2. / RESISTANCE.read(values)).to();
    let swing: Q<Second> = (Q::<Pure>::new(1.) / FREQUENCY.read(values)).to();
    ringing * 5. + swing
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let r = RESISTANCE.read(&run.params);
    let apart: Q<RadianPerSecond> = (Q::<Pure>::new(1.) / (COIL * CAPACITOR).sqrt()).to();
    let mut out = vec![
        Row::new("impedance |Z|", run.q(Z))
            .against(impedance(&run.params).abs())
            .row(),
        Row::new("current", run.q(I)).row(),
        // The steady swing's size from its turning arrow, |V₀e^(iωt)·Z*|/|Z|², whatever the
        // circuit is doing now.
        Row::new("steady peak, from V₀e^(iωt)/Z", steady_peak(run))
            .against(law_peak(&run.params))
            .row(),
        // The coil and capacitor alone ring at ω₀ (the LC circuit's law), which is where
        // the loop answers most (resonance's), and the resistor fills the capacitor in RC.
        Row::new("its own ringing, the LC's", ring_rate(COIL, CAPACITOR))
            .against(apart)
            .row(),
        Row::new(
            "answers most at, resonance's",
            RADIAN_A_SECOND * resonant_rate(COIL.value(), CAPACITOR.value()),
        )
        .against(apart)
        .row(),
        Row::new("R and C alone settle in", time_constant(r, CAPACITOR))
            .against((r * CAPACITOR).to())
            .row(),
    ];
    // The peak is shown once the circuit has settled, against the law; the driven swing's
    // own law gives the charge's swing, ω times it the current's.
    let w = angular(FREQUENCY.read(&run.params)).value();
    let swing = steady_amplitude(
        (PEAK.read(&run.params) / COIL).value(),
        apart.value(),
        w,
        (r / COIL).value(),
    );
    if t > settled(&run.params) {
        out.insert(
            0,
            Row::new("current's peak", measured_peak(run))
                .against(law_peak(&run.params))
                .row(),
        );
        out.push(
            Row::new("current's peak, the driven swing's", AMPERE * (w * swing))
                .against(measured_peak(run))
                .row(),
        );
    }
    out
}

/// The loop's corners on the stage, and where the resistor, coil and capacitor sit on it.
const LEFT: f32 = 0.25;
const RIGHT: f32 = 1.25;
const TOP: f32 = 0.25;
const BOTTOM: f32 = 0.78;

fn draw(run: &Run, stage: &mut Stage) {
    let most = PEAK.max().value() / RESISTANCE.min().value();
    let i = run.q(I).value();
    let flow = (i.abs() / most).clamp(0., 1.).sqrt() as f32;
    let wire = [
        [LEFT, BOTTOM],
        [LEFT, TOP],
        [RIGHT, TOP],
        [RIGHT, BOTTOM],
        [LEFT, BOTTOM],
    ];
    stage.path(&wire, kit::pen::LINE, kit::shade(ink::GOLD, 0.25), 1., 0.);
    if flow > 0.01 {
        kit::glow_path(stage, &wire, kit::pen::FINE, ink::GOLD, 0.15 + 0.7 * flow);
    }
    // The source: a ring with a wave in it, on the left.
    let src = [LEFT, 0.52];
    stage.disc(src, 0.05, kit::shade(ink::WALL, 0.3), 1., 0.);
    stage.ring(src, 0.05, kit::pen::FINE, ink::GOLD, 1., 0.);
    let wave: Vec<[f32; 2]> = (0..=20)
        .map(|k| {
            let x = k as f32 / 20.;
            [
                src[0] - 0.03 + 0.06 * x,
                src[1] - 0.02 * (x * std::f32::consts::TAU).sin(),
            ]
        })
        .collect();
    stage.path(&wave, kit::pen::HAIR, ink::GOLD, 1., 0.);
    // The resistor (top), the coil (right), the capacitor (bottom).
    let zig: Vec<[f32; 2]> = (0..=8)
        .map(|k| {
            let up = match k {
                0 | 8 => 0.,
                k if k % 2 == 0 => -0.025,
                _ => 0.025,
            };
            [0.6 + 0.3 * k as f32 / 8., TOP + up]
        })
        .collect();
    stage.path(&zig, kit::pen::LINE, ink::HOT, 0.9, 0.);
    for k in 0..6 {
        let y = 0.38 + 0.28 * (k as f32 + 0.5) / 6.;
        stage.ring([RIGHT, y], 0.03, kit::pen::FINE, ink::VIOLET, 0.9, 0.);
    }
    for x in [0.73, 0.77] {
        kit::block(
            stage,
            [x - 0.005, BOTTOM - 0.06],
            [x + 0.005, BOTTOM + 0.06],
            ink::WALL,
            0.,
        );
    }
    if flow > 0.02 {
        let way = 0.05f32.copysign(i as f32);
        kit::push(stage, [0.42 - way, TOP], [2. * way, 0.], ink::COOL);
    }
    kit::readout(
        stage,
        [0.75, 0.5],
        format!(
            "peak {}",
            crate::phys::electricity::quantity_text(measured_peak(run))
        ),
        ink::COOL,
    );
    kit::note(
        stage,
        "a resistor, a coil and a capacitor on an alternating source",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let top = law_peak(&[0.503, RESISTANCE.min().value(), PEAK.max().value()]).value();
    Graph::<Hertz, Ampere>::new(
        Axis::new(
            "source's frequency",
            FREQUENCY.min().value(),
            FREQUENCY.max().value(),
        ),
        Axis::new("current's peak", 0., top),
    )
    .law(move |f| {
        let mut v = values.clone();
        if let Some(x) = v.get_mut(0) {
            *x = f.value();
        }
        law_peak(&v)
    })
    .measured(
        "now",
        Trace::Dots,
        [(run.q(F), measured_peak(run))],
        ink::COOL,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    algebra::places(
        run,
        &[
            F.at([LEFT + 0.06, 0.45]),
            V0.at([LEFT + 0.06, 0.6]),
            V.at([LEFT, 0.52]),
            R.at([0.65, TOP + 0.05]),
            VR.at([0.85, TOP + 0.05]),
            L.at([RIGHT - 0.06, 0.45]),
            I.at([0.42, TOP]),
            C.at([0.75, BOTTOM - 0.08]),
            VC.at([0.75, BOTTOM + 0.08]),
            Q_.at([0.68, BOTTOM]),
        ],
    )
}

pub static AC_CIRCUITS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small steps, round the loop.
    spots: |_| vec![Some([0.42, TOP])],
    ..Spec::new(ac_circuits_form, rows, draw, plot, places)
};

pub const AC_CIRCUITS: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("impedance"),
    params: AC_CIRCUITS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("ac-circuits", "4C", |_| {
        Box::new(Algebra::new(&AC_CIRCUITS_SPEC, AC_CIRCUITS_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// The peak is the law's only once the circuit's own ringing has died away: at the
    /// defaults (f = 0.3 Hz, R = 2 Ω, L = 1 H, C = 0.1 F) the law is 5 V/|Z| = 5 V/
    /// √(2² + (1.885 − 5.305)²) Ω = 1.262 A, while at t = 0 nothing has flowed (0 A, all of
    /// it off) and the ringing, dying as e^(−Rt/2L) over 2L/R = 1 s, is in the first
    /// seconds' swings. No row is scored against the law before it is settled.
    #[test]
    fn the_peak_is_not_scored_before_the_ringing_dies() {
        let mut m = Algebra::new(&AC_CIRCUITS_SPEC, AC_CIRCUITS_PARAMS);
        for k in 0..=600 {
            if k % 60 == 0 {
                for r in m.observables() {
                    let off = r.off().unwrap_or(0.);
                    assert!(off <= 0.05, "{} at {} s: {off}", r.name(), m.run.t());
                }
            }
            m.step(crate::dt!(1. / 60.));
        }
    }

    #[test]
    fn the_settled_current_is_v0_over_the_impedance_largest_at_resonance() {
        for (f, r) in [(0.4, 5.), (0.503, 5.), (1.2, 2.)] {
            let mut m = Algebra::new(&AC_CIRCUITS_SPEC, AC_CIRCUITS_PARAMS);
            m.set(&[f, r, 5.]);
            for _ in 0..1200 {
                m.step(crate::dt!(1. / 60.));
            }
            // Closed form: 5 V/√(R² + (ωL − 1/ωC)²), L = 1 H, C = 0.1 F.
            let w = TAU * f;
            let want = 5. / (r * r + (w - 10. / w).powi(2)).sqrt();
            let got = measured_peak(&m.run).value();
            assert!((got / want - 1.).abs() < 0.01, "{f} {r}: {got} {want}");
        }
        // Without the drive it dies away; without the capacitor it is an RL circuit, whose
        // current is not the law's.
        for part in [0, 1] {
            let mut m = Algebra::new(&AC_CIRCUITS_SPEC, AC_CIRCUITS_PARAMS);
            for _ in 0..1200 {
                m.step(crate::dt!(1. / 60.));
            }
            let law = law_peak(&m.run.params).value();
            let mut m = Algebra::new(&AC_CIRCUITS_SPEC, AC_CIRCUITS_PARAMS);
            m.switch(part, false);
            for _ in 0..1200 {
                m.step(crate::dt!(1. / 60.));
            }
            assert!(
                (measured_peak(&m.run).value() / law - 1.).abs() > 0.2,
                "{part}"
            );
        }
    }
}
