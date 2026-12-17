//! A loop of wire round a long solenoid whose current swings, made of its formulas: the
//! current I = I₀ sin ωt makes B = μ₀·n·I inside the solenoid (none outside), the flux
//! through the loop is Φ = B·πr² (only the solenoid's own section carries it), and as it
//! changes the loop is driven round by ε = −dΦ/dt, measured from the flux step by step.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::linear::along_axis;
use crate::math::trigonometry::sine;
use crate::math::vector_calculus::{circulation_from_curl, flux_through};
use crate::phys::constants::PERMEABILITY;
use crate::phys::kinematics::measure::kept;
use crate::phys::magnetism::coil_field;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::{PI, TAU};

/// The sliders, each in its unit.
const PEAK: Slider<Ampere> = Slider::new(0, Range::new("solenoid's peak current", 1., 10., 5.));
const FREQUENCY: Slider<Hertz> = Slider::new(1, Range::new("frequency", 0.1, 1., 0.25));
const TURNS: Slider<PerCentimetre> =
    Slider::new(2, Range::new("turns a centimetre", 10., 100., 50.));

pub const FARADAY_PARAMS: &[Param] = &[PEAK.param, FREQUENCY.param, TURNS.param];

/// The solenoid's radius, and the loop's.
const INNER: Q<Centimetre> = Q::new(2.);
const LOOP: Q<Centimetre> = Q::new(4.);

/// The letters of the form, each with the unit it is read in.
const I0: Letter<Ampere> = Letter::new("I₀");
const F: Letter<Hertz> = Letter::new("f");
const N: Letter<PerCentimetre> = Letter::new("n");
const MU: Letter<HenryPerMetre> = Letter::new("μ₀");
const I: Letter<Ampere> = Letter::new("I");
const B: Letter<Millitesla> = Letter::new("B");
const AREA: Letter<SquareMetre> = Letter::new("πr²");
const PHI: Letter<Microweber> = Letter::new("Φ");

/// I = I₀ sin 2πft, B = μ₀·n·I, Φ = B·πr².
pub fn faraday_form() -> Form {
    let b = Build::<Second>::new();
    let i0 = b.slider(PEAK, I0);
    let f = b.slider(FREQUENCY, F);
    let per_cm = b.convert(1e2);
    let n = b.scaled(b.slider(TURNS, N), &[per_cm]);
    let mu = b.constant_as(PERMEABILITY.value(), MU);
    let swing = sine(&b, b.mul3(b.number(TAU), f, b.t()));
    let i = b.named(b.mul(i0, swing), I);
    let field = coil_field(&b, mu, n, i);
    let milli = b.convert(1e3);
    b.named(b.scaled(field, &[milli]), B);
    let r = INNER.to::<Metre>().value();
    let area = b.constant_as(PI * r * r, AREA);
    // The solenoid's field along its axis (z) through the loop's flat face (its own section,
    // all that carries field), square on: the flux.
    let along = along_axis::<_, _, 3>(&b, field, 2);
    let face = along_axis::<_, _, 3>(&b, area, 2);
    // The face is the field's arrow's part too, along the same axis (its zeros are no part).
    let [.., fz] = along.xs;
    let [.., az] = face.xs;
    b.join(az, fz);
    let flux = flux_through(&b, along, face);
    let micro = b.convert(1e6);
    let shown = b.named(b.scaled(flux, &[micro]), PHI);
    b.root(shown);
    b.finish()
}

/// The loop's drive measured: −ΔΦ/Δt over the last step the run kept, at the step's
/// middle; none before it has kept two.
fn measured_emf(run: &Run) -> Option<(Q<Second>, Q<Millivolt>)> {
    let h = kept::<Second, Microweber>(run, PHI);
    let (a, b) = (*h.get(h.len().checked_sub(2)?)?, *h.last()?);
    (b.0 > a.0).then(|| {
        (
            (a.0 + b.0) / 2.,
            drive_of((b.1 - a.1).to(), b.0 - a.0, 1.).to(),
        )
    })
}

static LAW: crate::law::Law = crate::law::Law::new("faraday");

/// Faraday's law, as a law called: the drive round `turns` turns as the field through each
/// changes by `change` over the time `over`, ε = −N·ΔΦ/Δt.
pub fn drive_of(change: Q<Weber>, over: Q<Second>, turns: f64) -> Q<Volt> {
    LAW.gives((change / over * -turns).to())
}

/// The law's drive at `t`: −μ₀·n·πr²·I₀·ω·cos ωt, ω = 2πf, from the sliders alone.
fn law_emf(values: &[f64], t: Q<Second>) -> Q<Millivolt> {
    let w = angular(FREQUENCY.read(values));
    let r = INNER.to::<Metre>();
    let area: Q<SquareMetre> = (r * r * PI).to();
    let peak = PERMEABILITY * TURNS.read(values).to::<PerMetre>() * area * PEAK.read(values);
    let phase: Q<Radian> = (w * t).to();
    (peak * w * -phase.cos()).to()
}

/// What Stokes's theorem finds on this run: the drive round the loop, ∮E·dl, as the induced
/// field's curl, −∂B/∂t (inside the solenoid; none outside), added over the loop's disc; the
/// field's change measured from the run's last two steps.
fn stokes(run: &Run) -> Option<Q<Millivolt>> {
    let h = kept::<Second, Millitesla>(run, B);
    let (a, b) = (*h.get(h.len().checked_sub(2)?)?, *h.last()?);
    if b.0 <= a.0 {
        return None;
    }
    let change = ((b.1 - a.1).to::<Tesla>() / (b.0 - a.0)).value();
    let inner = INNER.to::<Metre>().value();
    let curl = |p: [f64; 3]| {
        if p[0] * p[0] + p[1] * p[1] < inner * inner {
            -change
        } else {
            0.
        }
    };
    let ring = LOOP.to::<Metre>().value();
    circulation_from_curl(curl, [0.; 3], [0., 0., 1.], ring, 16).map(|v| (VOLT * v).to())
}

/// A volt: the unit a drive is read in.
const VOLT: Q<Volt> = Q::new(1.);

fn rows(run: &Run) -> Vec<Observable> {
    let mut out = vec![
        Row::new("flux through it", run.q(PHI)).row(),
        Row::new("solenoid's current", run.q(I)).row(),
    ];
    if let (Some(found), Some((_, emf))) = (stokes(run), measured_emf(run)) {
        out.push(
            Row::new("∬(∇×E)·dA, Stokes's", found)
                .against(emf)
                .checks("stokes")
                .row(),
        );
    }
    if let Some((mid, emf)) = measured_emf(run) {
        out.insert(
            0,
            Row::new("drive round the loop", emf)
                .against(law_emf(&run.params, mid))
                .row(),
        );
    }
    out
}

/// The solenoid's middle on the stage (seen end on), and stage units a centimetre.
const MIDDLE: [f32; 2] = [0.55, 0.5];
const SCALE: f32 = 0.07;

fn draw(run: &Run, stage: &mut Stage) {
    let inner = INNER.value() as f32 * SCALE;
    let outer = LOOP.value() as f32 * SCALE;
    // As many marks as the field's share of its peak now, μ₀·n·I₀.
    let peak = (PERMEABILITY * TURNS.read(&run.params).to::<PerMetre>() * PEAK.read(&run.params))
        .to::<Millitesla>()
        .value();
    let field = run.q(B).value();
    // The solenoid end on: its field out of the page (dots) or into it (crosses), as many
    // as it is strong.
    kit::wash(
        stage,
        [MIDDLE[0] - inner, MIDDLE[1] - inner],
        [MIDDLE[0] + inner, MIDDLE[1] + inner],
        ink::VIOLET,
        0.0,
    );
    stage.ring(
        MIDDLE,
        inner,
        kit::pen::LINE,
        kit::shade(ink::GOLD, 0.3),
        1.,
        0.,
    );
    let marks = ((field.abs() / peak) * 12.).round() as usize;
    for k in 0..marks {
        let turn = k as f32 * 2.399_963;
        let rr = inner * 0.75 * ((k as f32 + 0.5) / 12.).sqrt();
        let at = [MIDDLE[0] + rr * turn.cos(), MIDDLE[1] + rr * turn.sin()];
        if field > 0. {
            stage.disc(at, 0.005, ink::VIOLET, 0.9, 0.2);
        } else {
            let d = 0.007;
            stage.line(
                [at[0] - d, at[1] - d],
                [at[0] + d, at[1] + d],
                kit::pen::HAIR,
                ink::VIOLET,
                0.9,
                0.,
            );
            stage.line(
                [at[0] - d, at[1] + d],
                [at[0] + d, at[1] - d],
                kit::pen::HAIR,
                ink::VIOLET,
                0.9,
                0.,
            );
        }
    }
    // The loop round it, glowing with its drive, an arrow the way it is driven round.
    let emf = measured_emf(run).map_or(Q::new(0.), |(_, e)| e);
    let most = law_emf(
        &[
            PEAK.max().value(),
            FREQUENCY.max().value(),
            TURNS.max().value(),
        ],
        Q::new(0.),
    )
    .value()
    .abs();
    let glow = (emf.value().abs() / most).clamp(0., 1.) as f32;
    stage.ring(MIDDLE, outer, kit::pen::LINE, ink::GOLD, 0.95, 0.4 * glow);
    if emf.value().abs() > 1e-3 * most {
        // Counterclockwise as seen when positive (the right hand, out of the page).
        let way = -0.06f32.copysign(emf.value() as f32);
        kit::push(stage, [MIDDLE[0] + outer, MIDDLE[1]], [0., way], ink::HOT);
    }
    kit::readout(
        stage,
        [MIDDLE[0] + outer + 0.25, MIDDLE[1] - 0.1],
        format!("ε = {}", crate::phys::electricity::quantity_text(emf)),
        ink::HOT,
    );
    kit::readout(
        stage,
        [MIDDLE[0] + outer + 0.25, MIDDLE[1] + 0.05],
        format!(
            "Φ = {}",
            crate::phys::electricity::quantity_text(run.q(PHI))
        ),
        ink::VIOLET,
    );
    kit::note(
        stage,
        "a long solenoid seen end on, a loop of wire round it",
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let most = law_emf(&values, Q::new(0.)).value().abs() * 1.2;
    let end = 2. / FREQUENCY.read(&values).value();
    let t0 = (run.t() - end).max(0.);
    let now = measured_emf(run);
    Graph::<Second, Millivolt>::new(
        Axis::new("time", t0, t0 + end),
        Axis::new("drive round the loop", -most, most),
    )
    .law(move |t| law_emf(&values, t))
    .measured("now", Trace::Dots, now, ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let inner = INNER.value() as f32 * SCALE;
    let outer = LOOP.value() as f32 * SCALE;
    algebra::places(
        run,
        &[
            I0.at([MIDDLE[0] - inner, MIDDLE[1] - inner]),
            F.at([MIDDLE[0] + inner, MIDDLE[1] - inner]),
            I.at([MIDDLE[0], MIDDLE[1] - inner]),
            N.at([MIDDLE[0] - inner, MIDDLE[1]]),
            MU.at([MIDDLE[0] - inner, MIDDLE[1] + inner]),
            B.at(MIDDLE),
            AREA.at([MIDDLE[0] + inner * 0.5, MIDDLE[1] + inner * 0.5]),
            PHI.at([MIDDLE[0] + outer, MIDDLE[1] - 0.05]),
        ],
    )
}

pub static FARADAY_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(faraday_form, rows, draw, plot, places)
};

pub const FARADAY: crate::Lens = crate::Lens {
    scale: Some(-1),
    params: FARADAY_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("faraday", "4C", |_| {
        Box::new(Algebra::new(&FARADAY_SPEC, FARADAY_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    /// Before the run has kept two values of the flux there is no change to measure: the
    /// drive was shown as 0 mV against the law's −Φ₀ω = −μ₀·5000/m·π(0.02 m)²·5 A·π/2 /s
    /// = −0.0620 mV at t = 0, all of it off. No row is shown until it is measured.
    #[test]
    fn the_drive_is_not_scored_before_it_is_measured() {
        let m = Algebra::new(&FARADAY_SPEC, FARADAY_PARAMS);
        for r in m.observables() {
            assert!(r.off().unwrap_or(0.) <= 0.05, "{}: {:?}", r.name(), r.off());
        }
    }

    #[test]
    fn the_loop_is_driven_by_minus_the_flux_change() {
        let mut m = Algebra::new(&FARADAY_SPEC, FARADAY_PARAMS);
        m.set(&[5., 0.25, 50.]);
        // Closed form: Φ = μ₀·5000/m·π(0.02 m)²·5 A·sin ωt, ε = −Φ₀ω cos ωt, ω = π/2 /s.
        let phi0 = 1.256_637_062_12e-6 * 5000. * PI * 4e-4 * 5.;
        let w = TAU * 0.25;
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let phi = m.run.q(PHI).value() * 1e-6;
            assert!((phi - phi0 * (w * t).sin()).abs() < 1e-9 * phi0.max(1.));
            let Some((mid, emf)) = measured_emf(&m.run) else {
                continue;
            };
            let want = -phi0 * w * (w * mid.value()).cos() * 1e3;
            assert!(
                (emf.value() - want).abs() < 1e-3 * phi0 * w * 1e3,
                "{t}: {} {want}",
                emf.value()
            );
        }
        // Without the solenoid's field, or without its flux through the loop, no drive (the
        // parts: the sine, the field, the arrows, the flux).
        for part in [1, 3] {
            let mut m = Algebra::new(&FARADAY_SPEC, FARADAY_PARAMS);
            m.switch(part, false);
            for _ in 0..30 {
                m.step(crate::dt!(1. / 60.));
            }
            let emf = measured_emf(&m.run).map_or(f64::NAN, |(_, e)| e.value());
            assert!(emf.abs() < 1e-12, "{part}");
        }
    }
}
