//! An electron and a positron fly at each other at the same speed, meet and are gone: two
//! photons fly apart, each with the energy one of them had, γmc², its rest energy mc² and
//! what its motion added. Mass is energy.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::number::{power_of, product};
use crate::phys::constants::{ELECTRON_MASS, LIGHT, PLANCK};
use crate::phys::relativity::{clock_rate, moving_energy};
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, ink};

/// Each one's speed before they meet, a share of light's.
const SPEED: Slider<Pure> = Slider::new(
    0,
    Range::new("each one's speed, share of light's", 0.05, 0.95, 0.5),
);

pub const MASS_ENERGY_PARAMS: &[Param] = &[SPEED.param];

/// How far apart each starts from the middle.
const START: Q<Metre> = Q::new(1.);

const C: Letter<MetrePerSecond> = Letter::new("c");
const M: Letter<Kilogram> = Letter::new("m");
const H: Letter<JouleSecond> = Letter::new("h");
const BETA: Letter<Pure> = Letter::new("β");
const V: Letter<MetrePerSecond> = Letter::new("v");
const GAMMA: Letter<Pure> = Letter::new("γ");
const REST: Letter<Joule> = Letter::new("mc²");
const PHOTON: Letter<Joule> = Letter::new("E");
const P: Letter<KilogramMetrePerSecond> = Letter::new("p");
const LAMBDA: Letter<Metre> = Letter::new("λ");
const X: Letter<Metre> = Letter::new("x");
const X0: Letter<Metre> = Letter::new("x₀");

/// The square of light's speed, by the power's own law.
fn c_squared<T: Unit>(b: &Build<T>) -> N<'_, SpecificEnergy> {
    b.constant::<JoulePerKilogram>(power_of(LIGHT.value(), 2), "c²")
}

/// A mass `m` as energy, m·c², the square of light's speed `c2` given.
fn at_rest<'b, T: Unit>(
    b: &'b Build<T>,
    m: N<'b, Mass>,
    c2: N<'b, SpecificEnergy>,
) -> N<'b, Energy> {
    b.mul(m, c2)
}

/// Mass–energy's own law, as a part of another lens's form: the energy m·c² a mass `m` is,
/// marked there as this lens.
pub fn rest_energy<'b, T: Unit>(b: &'b Build<T>, m: N<'b, Mass>) -> N<'b, Energy> {
    b.entry("mass-energy", || {
        let e = at_rest(b, m, c_squared(b));
        b.mark(e, "its mass as energy, mc²", 0., Some("mass-energy"));
        e
    })
}

/// [`rest_energy`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    rest_energy(&b, b.constant::<Kilogram>(ELECTRON_MASS.value(), "m"));
    b.finish()
}

static LAW: Law = Law::new("mass-energy");

/// Mass–energy's own law, as a law called: the energy m·c² a mass `m` is.
pub fn energy_of_mass(m: Q<Kilogram>) -> Q<Joule> {
    LAW.gives((m * LIGHT * LIGHT).to())
}

/// v = β·c, γ = 1/(the moving clock's rate); mc² = m·c²; the electron's momentum p = γ·m·v, and
/// each photon the energy it carries, E = √((pc)² + (mc²)²), of wavelength λ = hc/E; the
/// electron at x = x₀ + ∫v dt, x₀ = −1 m (the positron the same from the other side).
pub fn mass_energy_form() -> Form {
    let b = Build::<Second>::new();
    let c = b.constant_as(LIGHT.value(), C);
    let m = b.constant_as(ELECTRON_MASS.value(), M);
    let h = b.constant_as(PLANCK.value(), H);
    let beta = b.slider(SPEED, BETA);
    let v = b.named(b.mul(beta, c), V);
    let gamma = b.named(b.number(1.) / clock_rate(&b, v), GAMMA);
    b.named(at_rest(&b, m, c_squared(&b)), REST);
    // The electron's momentum, and the energy it carries with it: all of it the photon's.
    let p = b.named(b.mul3(gamma, m, v), P);
    let e = b.named(moving_energy(&b, p, m), PHOTON);
    b.named(b.mul(h, c) / e, LAMBDA);
    let start = b.constant_as(-START.value(), X0);
    let x = b.integral::<Metre>(Some(start));
    b.named(x, X);
    b.feed(x, v);
    b.root(e);
    b.finish()
}

/// When they meet, from the start: 1 m at v.
fn meet(run: &Run) -> f64 {
    START.value() / run.q(V).value().max(1.)
}

fn rows(run: &Run) -> Vec<Observable> {
    // Apart: the electron's rest energy, and γmc² at the slider's speed.
    let rest: Q<MegaelectronVolt> = (ELECTRON_MASS * LIGHT * LIGHT).to();
    // Measured: the electron's mass times the square of light's speed, by multiplication's own
    // law.
    let c = run.q(C);
    let c2: Q<JoulePerKilogram> = (c * c).to();
    let mc2: Q<MegaelectronVolt> = product(run.q(M), c2).to();
    let beta = run.q(BETA).value();
    let total = rest / (1. - beta * beta).sqrt();
    vec![
        Row::new(
            "each photon's energy",
            run.q(PHOTON).to::<MegaelectronVolt>(),
        )
        .against(total)
        .row(),
        Row::new("rest energy, mc²", mc2).against(rest).row(),
        Row::new("each photon's wavelength", run.q(LAMBDA).to::<Picometre>()).row(),
    ]
}

fn after(run: &mut Run) {
    if run.t() > 2.2 * meet(run) {
        run.again();
    }
}

fn at(x: f64) -> f32 {
    0.78 + 0.6 * x as f32
}

const ROW: f32 = 0.5;

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let x = run.q(X).value().min(0.);
    algebra::places(
        run,
        &[
            X.at([at(x), ROW + 0.06]),
            V.at([at(x), ROW - 0.06]),
            BETA.at([at(x) - 0.05, ROW - 0.06]),
            GAMMA.at([at(-x), ROW - 0.06]),
            M.at([at(-x), ROW + 0.06]),
            REST.at([0.78, ROW + 0.16]),
            PHOTON.at([0.78, ROW - 0.16]),
            LAMBDA.at([0.84, ROW - 0.16]),
            H.at([0.9, ROW - 0.16]),
            C.at([0.72, ROW - 0.16]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // Before they meet, the electron (blue) and the positron (red) at ±x; after, the two
    // photons flying apart along the other line at c, each a wave of its wavelength (drawn
    // longer as it is longer), the flash where they met.
    let x = run.q(X).value();
    let t_meet = meet(run);
    if x < 0. {
        kit::ball(stage, [at(x), ROW], 0.014, ink::COOL, 0.8);
        kit::ball(stage, [at(-x), ROW], 0.014, ink::HOT, 0.8);
        stage.tag([at(x), ROW + 0.05], "e⁻", ink::COOL, Anchor::Middle);
        stage.tag([at(-x), ROW + 0.05], "e⁺", ink::HOT, Anchor::Middle);
    } else {
        let gone = (run.t() - t_meet) * LIGHT.value();
        let flash = (1. - gone / 0.3).max(0.) as f32;
        stage.disc(
            [0.78, ROW],
            0.03 * flash + 0.002,
            ink::INK,
            flash,
            3. * flash,
        );
        // The wave's length, drawn: 2.43 pm at rest is a twentieth of the stage.
        let lambda = run.q(LAMBDA).to::<Picometre>().value() as f32 * 0.02;
        for side in [-1f32, 1.] {
            let reach = (0.6 * gone as f32).min(0.42);
            let pts: Vec<[f32; 2]> = (0..=80)
                .map(|i| {
                    let s = reach * i as f32 / 80.;
                    let wave = 0.02 * (std::f32::consts::TAU * s / lambda.max(1e-3)).sin();
                    [0.78 + wave, ROW + side * s]
                })
                .collect();
            stage.path(&pts, kit::pen::FINE, ink::GOLD, 0.9, 0.5);
        }
    }
    kit::note(
        stage,
        format!(
            "each photon {} MeV: rest {} MeV and motion {} MeV",
            crate::short(run.q(PHOTON).to::<MegaelectronVolt>().value()),
            crate::short(run.q(REST).to::<MegaelectronVolt>().value()),
            crate::short(
                (run.q(PHOTON) - run.q(REST))
                    .to::<MegaelectronVolt>()
                    .value()
            )
        ),
    );
}

fn plot(run: &Run) -> Plot {
    let rest: Q<MegaelectronVolt> = (ELECTRON_MASS * LIGHT * LIGHT).to();
    Graph::<Pure, MegaelectronVolt>::new(
        Axis::new("each one's speed, share of light's", 0., 1.),
        Axis::new("each photon's energy", 0., 2.),
    )
    .law(|b| rest / (1. - b.value() * b.value()).max(1e-6).sqrt())
    .level("rest energy", rest)
    .now((run.q(BETA), run.q(PHOTON).to()), ink::COOL)
    .done()
}

pub static MASS_ENERGY_SPEC: Spec = Spec {
    h: crate::step!(1e-11),
    pace: |_| 2e-9,
    after: Some(after),
    ..Spec::new(mass_energy_form, rows, draw, plot, places)
};

pub const MASS_ENERGY: crate::Lens = crate::Lens {
    scale: Some(-12),
    formula: Some("mass-energy"),
    params: MASS_ENERGY_PARAMS,
    offer: Some(offered),
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("mass-energy", "4E", |_| {
        Box::new(Algebra::new(&MASS_ENERGY_SPEC, MASS_ENERGY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn each_photon_carries_gamma_m_c_squared_and_at_rest_half_an_mev() {
        // Closed forms apart: mc² = 0.51099895 MeV; λ = hc/E = 2.4263 pm at rest.
        for beta in [0.05f64, 0.5, 0.9] {
            let mut m = Algebra::new(&MASS_ENERGY_SPEC, MASS_ENERGY_PARAMS);
            m.set(&[beta]);
            m.step(crate::dt!(1. / 60.));
            let e = m.run.q(PHOTON).to::<MegaelectronVolt>().value();
            let law = 0.510_998_95 / (1. - beta * beta).sqrt();
            assert!((e / law - 1.).abs() < 1e-6, "{beta}: {e} {law}");
        }
        let mut m = Algebra::new(&MASS_ENERGY_SPEC, MASS_ENERGY_PARAMS);
        m.set(&[0.05]);
        m.step(crate::dt!(1. / 60.));
        let lambda = m.run.q(LAMBDA).to::<Picometre>().value();
        assert!(
            (lambda * (1. - 0.0025f64).powf(-0.5) - 2.4263).abs() < 1e-3,
            "{lambda}"
        );
    }

    #[test]
    fn without_each_part_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&MASS_ENERGY_SPEC, MASS_ENERGY_PARAMS);
            m.set(&[0.9]);
            m.switch(part, false);
            m.step(crate::dt!(1. / 60.));
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
