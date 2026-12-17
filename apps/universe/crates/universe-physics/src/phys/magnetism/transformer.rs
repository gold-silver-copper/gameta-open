//! Two coils on one iron core, made of their formulas: the primary's alternating voltage
//! V_p = V₀ sin ωt drives the core's flux through each of its N_p turns, dΦ/dt = V_p/N_p; the
//! same flux changes through each of the secondary's N_s turns, so the secondary gives V_s =
//! N_s·dΦ/dt: the voltages stand as the turns, V_s/V_p = N_s/N_p.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::number::ratio_of;
use crate::math::trigonometry::sine;
use crate::phys::kinematics::measure::{kept, time};
use crate::phys::magnetism::current_rate;
use crate::units::count::Turns;
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};
use std::f64::consts::TAU;

/// The sliders, each in its unit.
const PEAK: Slider<Volt> = Slider::new(0, Range::new("primary's peak", 1., 20., 10.));
const PRIMARY: Slider<Turns> =
    Slider::new(1, Range::new("primary's turns", 50., 500., 200.).whole());
const SECONDARY: Slider<Turns> =
    Slider::new(2, Range::new("secondary's turns", 10., 1000., 100.).whole());

pub const TRANSFORMER_PARAMS: &[Param] = &[PEAK.param, PRIMARY.param, SECONDARY.param];

/// The primary's frequency.
const FREQUENCY: Q<Hertz> = Q::new(0.5);

/// The letters of the form, each with the unit it is read in.
const V0: Letter<Volt> = Letter::new("V₀");
const NP: Letter<Turns> = Letter::new("N_P");
const NS: Letter<Turns> = Letter::new("N_S");
const VP: Letter<Volt> = Letter::new("V_P");
const PHI: Letter<Weber> = Letter::new("Φ");
const VS: Letter<Volt> = Letter::new("V_S");
const LP: Letter<Henry> = Letter::new("L_P");
const RATIO: Letter<Pure> = Letter::new("N_S/N_P");
/// The primary coil's own inductance.
const PRIMARY_COIL: Q<Henry> = Q::new(1.);

/// V_p = V₀ sin ωt, dΦ/dt = V_p/N_p, Φ = ∫ dΦ/dt dt, V_s = N_s·dΦ/dt.
pub fn transformer_form() -> Form {
    let b = Build::<Second>::new();
    let v0 = b.slider(PEAK, V0);
    let np = b.slider(PRIMARY, NP);
    let ns = b.slider(SECONDARY, NS);
    let w = b.constant::<RadianPerSecond>(TAU * FREQUENCY.value(), "ω");
    b.hush(w);
    let vp = b.named(b.mul(v0, sine(&b, b.mul(w, b.t()))), VP);
    // The primary, a coil of inductance L_P, takes a current changing as its voltage over
    // L_P (the coil's own law); its turns' flux L_P·I is shared through the core by each of
    // its N_P turns: the core's flux changes at L_P/N_P times that.
    let lp = b.constant_as(PRIMARY_COIL.value(), LP);
    let rate = current_rate(&b, vp, lp);
    let change = b.mul(lp / np, rate);
    let flux = b.integral::<Weber>(Some(b.zero()));
    b.named(flux, PHI);
    b.feed(flux, change);
    // The secondary's turns for each of the primary's.
    b.named(ratio_of(&b, ns, np), RATIO);
    let vs = b.named(b.mul(ns, change), VS);
    b.root(vs);
    b.finish()
}

/// The law's secondary voltage at `t`: (N_s/N_p)·V₀ sin ωt, from the sliders alone.
fn law_secondary(values: &[f64], t: Q<Second>) -> Q<Volt> {
    let ratio = SECONDARY.read(values).value() / PRIMARY.read(values).value().max(1.);
    PEAK.read(values) * (ratio * (TAU * FREQUENCY.value() * t.value()).sin())
}

fn rows(run: &Run) -> Vec<Observable> {
    let t: Q<Second> = time(run);
    let ratio = SECONDARY.read(&run.params).value() / PRIMARY.read(&run.params).value().max(1.);
    vec![
        Row::new("secondary's voltage", run.q(VS))
            .against(law_secondary(&run.params, t))
            .row(),
        Row::new(
            "secondary's peak, N_s/N_p·V₀",
            PEAK.read(&run.params) * run.q(RATIO).value(),
        )
        .against(PEAK.read(&run.params) * ratio)
        .row(),
        Row::new("primary's voltage", run.q(VP)).row(),
    ]
}

/// The core on the stage: its outer corners and its limbs' width.
const CORE: ([f32; 2], [f32; 2]) = ([0.4, 0.2], [1.1, 0.8]);
const LIMB: f32 = 0.08;

fn draw(run: &Run, stage: &mut Stage) {
    let (a, b) = CORE;
    // The iron: a square ring.
    kit::block(stage, a, [b[0], a[1] + LIMB], ink::WALL, 0.);
    kit::block(stage, [a[0], b[1] - LIMB], b, ink::WALL, 0.);
    kit::block(stage, a, [a[0] + LIMB, b[1]], ink::WALL, 0.);
    kit::block(stage, [b[0] - LIMB, a[1]], b, ink::WALL, 0.);
    // The flux round the core, as bright as it is large.
    let phi = run.q(PHI).value();
    let most = PEAK.max().value() / PRIMARY.min().value() / (TAU * FREQUENCY.value());
    let bright = (phi.abs() / most).clamp(0., 1.).sqrt() as f32;
    let mid = [
        [a[0] + LIMB / 2., a[1] + LIMB / 2.],
        [b[0] - LIMB / 2., a[1] + LIMB / 2.],
        [b[0] - LIMB / 2., b[1] - LIMB / 2.],
        [a[0] + LIMB / 2., b[1] - LIMB / 2.],
        [a[0] + LIMB / 2., a[1] + LIMB / 2.],
    ];
    kit::glow_path(stage, &mid, kit::pen::FINE, ink::VIOLET, 0.1 + 0.7 * bright);
    // The two coils: as many loops drawn as their turns (one for each 25).
    let coil = |stage: &mut Stage, x: f32, turns: f64, v: f64, peak: f64| {
        let loops = (turns / 25.).ceil().clamp(1., 40.) as usize;
        let glow = (v.abs() / peak.max(1e-9)).clamp(0., 1.) as f32;
        for k in 0..loops {
            let y = a[1] + LIMB + (b[1] - a[1] - 2. * LIMB) * (k as f32 + 0.5) / loops as f32;
            stage.line(
                [x - 0.06, y],
                [x + 0.06, y + 0.01],
                kit::pen::FINE,
                ink::mix(ink::GOLD, ink::HOT, glow),
                0.95,
                0.3 * glow,
            );
        }
    };
    let vp = run.q(VP).value();
    let vs = run.q(VS).value();
    let top = PEAK.max().value() * SECONDARY.max().value() / PRIMARY.min().value();
    coil(
        stage,
        a[0] + LIMB / 2.,
        run.q(NP).value(),
        vp,
        PEAK.max().value(),
    );
    coil(stage, b[0] - LIMB / 2., run.q(NS).value(), vs, top);
    kit::readout(
        stage,
        [a[0] - 0.12, 0.5],
        format!(
            "V_p = {}",
            crate::phys::electricity::quantity_text(run.q(VP))
        ),
        ink::GOLD,
    );
    kit::readout(
        stage,
        [b[0] + 0.14, 0.5],
        format!(
            "V_s = {}",
            crate::phys::electricity::quantity_text(run.q(VS))
        ),
        ink::HOT,
    );
    kit::note(stage, "two coils on one iron core");
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    let span = 2. / FREQUENCY.value();
    let t0 = (run.t() - span).max(0.);
    let top = PEAK.read(&values).value() * SECONDARY.read(&values).value()
        / PRIMARY.read(&values).value().max(1.)
        * 1.2;
    let vs = kept::<Second, Volt>(run, VS);
    Graph::<Second, Volt>::new(
        Axis::new("time", t0, t0 + span),
        Axis::new("secondary's voltage", -top, top),
    )
    .law(move |t| law_secondary(&values, t))
    .measured(
        "the secondary",
        Trace::Line,
        vs.into_iter().filter(|p| p.0.value() >= t0),
        ink::HOT,
    )
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, b) = CORE;
    algebra::places(
        run,
        &[
            V0.at([a[0] - 0.1, 0.4]),
            VP.at([a[0] - 0.05, 0.5]),
            NP.at([a[0] + LIMB / 2., 0.6]),
            PHI.at([0.75, a[1] + LIMB / 2.]),
            NS.at([b[0] - LIMB / 2., 0.6]),
            VS.at([b[0] + 0.05, 0.5]),
        ],
    )
}

pub static TRANSFORMER_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    // The small step, where the flux goes round the core.
    spots: |_| vec![Some([0.75, CORE.0[1] + LIMB / 2.])],
    ..Spec::new(transformer_form, rows, draw, plot, places)
};

pub const TRANSFORMER: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("transformer"),
    params: TRANSFORMER_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("transformer", "4C", |_| {
        Box::new(Algebra::new(&TRANSFORMER_SPEC, TRANSFORMER_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_secondary_gives_the_primary_times_the_turns_ratio() {
        let mut m = Algebra::new(&TRANSFORMER_SPEC, TRANSFORMER_PARAMS);
        m.set(&[10., 200., 100.]);
        // Closed form: V_s = 100/200 × 10 V × sin πt; the flux −(10/200)/π cos πt + its start.
        for _ in 0..240 {
            m.step(crate::dt!(1. / 60.));
            let t = m.run.t();
            let want = 5. * (std::f64::consts::PI * t).sin();
            assert!((m.run.q(VS).value() - want).abs() < 1e-9, "{t}");
            let flux = 0.05 / std::f64::consts::PI * (1. - (std::f64::consts::PI * t).cos());
            assert!((m.run.q(PHI).value() - flux).abs() < 1e-6, "{t}");
        }
        // Without the primary coil's answer the core's flux never changes and the secondary
        // gives nothing (the parts: the sine, the coil's answer, the ratio).
        let mut m = Algebra::new(&TRANSFORMER_SPEC, TRANSFORMER_PARAMS);
        m.switch(1, false);
        m.step(crate::dt!(0.5));
        assert!(m.run.q(VS).value().abs() < 1e-12);
    }
}
