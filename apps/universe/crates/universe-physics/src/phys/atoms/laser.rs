//! A laser of four levels: atoms are pumped to the upper level at the rate P and fall back
//! on their own after τ; a photon in the cavity makes a twin of itself with each upper atom
//! it passes, at the rate B·n·N; the cavity lets its photons out after τc; a few atoms falling
//! on their own give a photon into the beam. Below the threshold, P·B·τ·τc < 1, the light is
//! only that faint glow; above it the photons grow, the upper level is held at 1/(Bτc), and
//! all the pumping beyond the threshold comes out as light, hc/λ a photon.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::probability::meeting_rate;
use crate::phys::constants::{BOLTZMANN, LIGHT, PLANCK};
use crate::phys::line_photon;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The pumping rate, atoms a second.
const PUMP: Slider<PerSecond> = Slider::new(0, Range::new("pumping rate", 2e19, 3e20, 2e20));

pub const LASER_PARAMS: &[Param] = &[PUMP.param];

/// The upper level's life, the cavity's hold on a photon, the twin-making rate, the share
/// of the atoms' own light that goes into the beam, and the light's wavelength.
const TAU: f64 = 1e-4;
const TAU_C: f64 = 1e-6;
const TWINS: f64 = 1e-10;
const SHARE: f64 = 1e-8;
const WAVELENGTH: f64 = 1064.;
/// How long a run lasts: long enough for the light to settle.
const RUN: f64 = 1.5e-3;

const P: Letter<PerSecond> = Letter::new("P");
const T: Letter<Second> = Letter::new("τ");
const TC: Letter<Second> = Letter::new("τc");
const B: Letter<PerSecond> = Letter::new("B");
const BETA: Letter<Pure> = Letter::new("β");
const N: Letter<count::Atoms> = Letter::new("N");
const PHOTONS: Letter<count::Photons> = Letter::new("n");
const ATOM: Q<count::Atoms> = Q::new(1.);
const WATT: Q<Watt> = Q::new(1.);
const PER_SECOND: Q<PerSecond> = Q::new(1.);
const STIM: Letter<PerSecond> = Letter::new("B·n·N");
const LAMBDA: Letter<Nanometre> = Letter::new("λ");
const HF: Letter<Joule> = Letter::new("hc/λ");
const OUT: Letter<Watt> = Letter::new("light out");

/// dN/dt = P − N/τ − B·n·N; dn/dt = B·n·N − n/τc + β·N/τ; hc/λ; light out = hc/λ · n/τc.
pub fn laser_form() -> Form {
    let b = Build::<Second>::new();
    let pump = b.slider(PUMP, P);
    let tau = b.constant_as(TAU, T);
    let tau_c = b.constant_as(TAU_C, TC);
    let twins = b.constant_as(TWINS, B);
    let share = b.constant_as(SHARE, BETA);
    let upper = b.integral_as(N);
    let photons = b.integral_as(PHOTONS);
    let stim = b.named(b.mul3(twins, photons, upper), STIM);
    b.mark(stim, "each photon makes its twin", 0., None);
    let fall = upper / tau;
    b.feed(upper, pump - fall - stim);
    let leak = photons / tau_c;
    b.feed(photons, stim - leak + b.mul(share, fall));
    b.constant_as(WAVELENGTH, LAMBDA);
    // Each photon the gap between the laser's two levels, a line's photon.
    let hf = b.constant_as(line_photon(Q::<Nanometre>::new(WAVELENGTH)).value(), HF);
    b.mark(hf, "a photon's energy, the levels' gap", 0., None);
    let out = b.named(b.mul(hf, leak), OUT);
    b.root(out);
    b.finish()
}

/// The steady state apart, from the two balances: photons n the root of
/// B·n² + (1/τ − P·B·τc)·n − P·β·τc/τ = 0, the upper level N = P/(1/τ + B·n); the light out
/// hc/λ · n/τc.
pub fn laser_steady(pump: Q<PerSecond>) -> (Q<count::Atoms>, Q<Watt>) {
    let p = pump.value();
    let b = 1. / TAU - p * TWINS * TAU_C;
    let n = (-b + (b * b + 4. * TWINS * p * SHARE * TAU_C / TAU).sqrt()) / (2. * TWINS);
    let upper = p / (1. / TAU + TWINS * n);
    let hf = PLANCK * LIGHT / Q::<Nanometre>::new(WAVELENGTH);
    (ATOM * upper, (hf * n / Q::<Second>::new(TAU_C)).to())
}

/// At the run's end: the light out and the upper level then, kept by the pump, and again.
fn after(run: &mut Run) {
    if run.t() > RUN {
        let pump = run.q(P).value();
        run.log.retain(|q| q[1] != pump);
        run.log.push([run.q(OUT).value(), pump]);
        run.again();
    }
}

fn rows(run: &Run) -> Vec<Observable> {
    let (upper, out) = laser_steady(run.q(P));
    let mut rows = vec![
        Row::new("light out now", run.q(OUT)).row(),
        Row::new("atoms in the upper level", run.q(N)).row(),
        Row::new("photons in the cavity", run.q(PHOTONS)).row(),
        // Photons meeting upper atoms, each meeting a twin: mass action's rate B·n·N.
        Row::new(
            "twins made a second, by mass action",
            Q::<PerSecond>::new(1.)
                * meeting_rate(TWINS, &[run.q(PHOTONS).value(), run.q(N).value()]),
        )
        .against(run.q(STIM))
        .row(),
        // Unpumped, even in a glow as warm as the Sun's face, the upper level holds only the
        // Boltzmann factor's share of the lower's: no light grows from that.
        Row::new(
            "upper over lower in a 5800 K glow, unpumped",
            Q::<Pure>::new(1.) * boltzmann(run.q(HF).value(), (BOLTZMANN * GLOW).value()),
        )
        .against(
            Q::<Pure>::new(1.) * (-(run.q(HF) / (BOLTZMANN * GLOW)).to::<Pure>().value()).exp(),
        )
        .row(),
    ];
    let pump = run.q(P).value();
    if let Some([steady, _]) = run.log.iter().find(|q| q[1] == pump).copied() {
        rows.insert(
            0,
            Row::new("light out, settled", WATT * steady)
                .against(out)
                .row(),
        );
    }
    if run.t() > RUN * 0.8 {
        rows.insert(
            1,
            Row::new("upper level, settled", run.q(N))
                .against(upper)
                .row(),
        );
    }
    rows
}

/// A glow as warm as the Sun's face.
const GLOW: Q<Kelvin> = Q::new(5800.);

const MIRRORS: [f32; 2] = [0.12, 0.92];
const BEAM: f32 = 0.42;
const LEVELS: [f32; 2] = [1.08, 1.36];

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let mid = (MIRRORS[0] + MIRRORS[1]) / 2.;
    algebra::places(
        run,
        &[
            PHOTONS.at([mid, BEAM - 0.05]),
            STIM.at([mid - 0.15, BEAM + 0.05]),
            N.at([LEVELS[0], 0.3]),
            P.at([LEVELS[0] - 0.04, 0.6]),
            T.at([LEVELS[1], 0.6]),
            TC.at([MIRRORS[1], BEAM + 0.1]),
            OUT.at([MIRRORS[1] + 0.08, BEAM]),
            HF.at([MIRRORS[1] + 0.08, BEAM - 0.06]),
            LAMBDA.at([MIRRORS[1] + 0.08, BEAM - 0.12]),
            B.at([mid + 0.15, BEAM + 0.05]),
            BETA.at([mid + 0.25, BEAM + 0.05]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The cavity: two mirrors and the rod between; the beam inside as bright as its photons
    // are many against the most the pump can give, and out through the right mirror; at the
    // right the upper level's atoms as a bar, with the threshold's level marked.
    let most_out = laser_steady(PUMP.max()).1.value();
    let out = run.q(OUT).value();
    let glow = (out / most_out.max(1e-30)).clamp(0., 1.) as f32;
    for x in MIRRORS {
        stage.line(
            [x, BEAM - 0.12],
            [x, BEAM + 0.12],
            kit::pen::LINE,
            ink::INK,
            0.9,
            0.,
        );
    }
    stage.rect(
        [MIRRORS[0] + 0.12, BEAM - 0.05],
        [MIRRORS[1] - 0.12, BEAM + 0.05],
        kit::pen::HAIR,
        ink::VIOLET,
        0.7,
        0.,
    );
    let red = crate::phys::wavelength_color(700.);
    if glow > 0.002 {
        stage.line(
            [MIRRORS[0], BEAM],
            [MIRRORS[1], BEAM],
            0.004 + 0.01 * glow,
            red,
            0.3 + 0.7 * glow,
            glow,
        );
        stage.line(
            [MIRRORS[1], BEAM],
            [MIRRORS[1] + 0.06, BEAM],
            0.002 + 0.006 * glow,
            red,
            0.3 + 0.7 * glow,
            glow,
        );
    }
    let most = (PUMP.max().value() * TAU).max(1.);
    let foot = 0.8;
    let tall = 0.55;
    let level = |n: f64| foot - tall * (n / most).clamp(0., 1.) as f32;
    stage.rect(
        [LEVELS[0], level(run.q(N).value())],
        [LEVELS[0] + 0.1, foot],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.2,
    );
    let at = level(1. / (TWINS * TAU_C));
    stage.line(
        [LEVELS[0] - 0.02, at],
        [LEVELS[1], at],
        kit::pen::HAIR,
        ink::MUTED,
        0.8,
        0.,
    );
    stage.tag([LEVELS[1], at - 0.02], "1/Bτc", ink::MUTED, Anchor::End);
    stage.tag(
        [MIRRORS[0], 0.1],
        format!("{} W out", crate::short(out)),
        red,
        Anchor::Start,
    );
}

fn plot(run: &Run) -> Plot {
    Graph::<PerSecond, Watt>::new(
        Axis::new("pumping rate", 0., PUMP.max().value()),
        Axis::new(
            "light out, settled",
            0.,
            laser_steady(PUMP.max()).1.value() * 1.1,
        ),
    )
    .law(|p| laser_steady(p).1)
    .measured(
        "measured",
        Trace::Dots,
        run.log.iter().map(|q| (PER_SECOND * q[1], WATT * q[0])),
        ink::COOL,
    )
    .done()
}

pub static LASER_SPEC: Spec = Spec {
    h: crate::step!(2e-8),
    pace: |_| RUN / 4.,
    after: Some(after),
    ..Spec::new(laser_form, rows, draw, plot, places)
};

pub const LASER: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: LASER_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Again"),
    ..crate::phys::spine::lens_of("laser", "4E", |_| {
        Box::new(Algebra::new(&LASER_SPEC, LASER_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The threshold, apart: P·B·τ·τc = 1.
    fn laser_threshold() -> Q<PerSecond> {
        let (b, t, tc) = (
            Q::<PerSecond>::new(TWINS),
            Q::<Second>::new(TAU),
            Q::<Second>::new(TAU_C),
        );
        (Q::<Pure>::new(1.) / (b * t * tc)).to()
    }
    use crate::Model;

    fn settled(pump: f64) -> Algebra {
        let mut m = Algebra::new(&LASER_SPEC, LASER_PARAMS);
        m.set(&[pump]);
        // A run lasts four seconds of the viewer's; past its end the light is logged.
        for _ in 0..(4.2 * 60.) as usize {
            m.step(crate::dt!(1. / 60.));
        }
        m
    }

    #[test]
    fn above_the_threshold_the_pumping_past_it_comes_out_as_light() {
        // Closed forms apart: the threshold 1/(Bττc) = 1e20 /s; above it the light out is
        // nearly hc/λ·(P − P_th), hc/λ at 1064 nm = 1.8669e-19 J.
        let th = 1. / (1e-10 * 1e-4 * 1e-6);
        assert!((laser_threshold().value() / th - 1.).abs() < 1e-12);
        for pump in [2e20, 3e20] {
            let m = settled(pump);
            let got = m.run.log.last().map_or(0., |q| q[0]);
            let near = 1.866_9e-19 * (pump - th);
            assert!((got / near - 1.).abs() < 0.02, "{pump}: {got} {near}");
            let law = laser_steady(Q::new(pump)).1.value();
            assert!((got / law - 1.).abs() < 0.01, "{pump}: {got} {law}");
        }
        // Below it, only the faint glow.
        let m = settled(5e19);
        let got = m.run.log.last().map_or(1., |q| q[0]);
        assert!(got < 1e-3 * 1.866_9e-19 * 1e20, "{got}");
    }

    #[test]
    fn without_twins_or_the_photons_energy_a_row_breaks() {
        for part in 0..2 {
            let mut m = Algebra::new(&LASER_SPEC, LASER_PARAMS);
            m.switch(part, false);
            for _ in 0..(4.2 * 60.) as usize {
                m.step(crate::dt!(1. / 60.));
            }
            let broken = m
                .observables()
                .iter()
                .any(|o| o.off().is_some_and(|off| off > 0.05));
            assert!(broken, "part {part}");
        }
    }
}
