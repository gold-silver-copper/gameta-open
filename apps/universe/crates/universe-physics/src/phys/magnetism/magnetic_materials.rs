//! A paramagnetic core in a solenoid, made of its formulas: the coil's field B₀ = μ₀·n·I acts
//! on each of the core's atoms, a moment μ that lines up with it (s = +1) or against it (s =
//! −1); at temperature T each tick sets each anew, along with chance 1/(1 + e^(−2μB₀/kT)).
//! Over many atoms the mean ⟨s⟩ comes to tanh(μB₀/kT), the core's magnetization is M =
//! N·μ·⟨s⟩, and the field inside is B = B₀ + μ₀·M.

use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::functions::exp_of;
use crate::math::linear::sum_of_arrows;
use crate::math::probability::{mean_of, mean_so_far, thrown};
use crate::phys::constants::{BOLTZMANN, PERMEABILITY};
use crate::phys::magnetism::{coil_field, turning_of};
use crate::units::*;
use crate::{Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const CURRENT: Slider<Ampere> = Slider::new(0, Range::new("coil's current", 0., 10., 6.));
const TEMPERATURE: Slider<Kelvin> = Slider::new(1, Range::new("core's temperature", 0.5, 10., 1.));

pub const MAGNETIC_MATERIALS_PARAMS: &[Param] = &[CURRENT.param, TEMPERATURE.param];

/// The coil's turns a metre; each atom's moment (one Bohr magneton) and the atoms in a cubic
/// metre of the core.
const TURNS: Q<PerMetre> = Q::new(1e5);
const MOMENT: Q<BohrMagneton> = Q::new(1.);
const ATOMS: Q<PerCubicMetre> = Q::new(1e28);
/// The atoms followed, and how often each is set anew.
const MEMBERS: usize = 400;
const TICK: f64 = 1. / 20.;

/// Each atom's moment, in A·m².
fn moment() -> Q<AmpereSquareMetre> {
    MOMENT.to()
}

/// The letters of the form, each with the unit it is read in.
const I: Letter<Ampere> = Letter::new("I");
const T: Letter<Kelvin> = Letter::new("T");
const N: Letter<PerMetre> = Letter::new("n");
const MU0: Letter<HenryPerMetre> = Letter::new("μ₀");
const MU: Letter<AmpereSquareMetre> = Letter::new("μ");
const K: Letter<JoulePerKelvin> = Letter::new("k");
const B0: Letter<Tesla> = Letter::new("B₀");
const X: Letter<Pure> = Letter::new("μB₀/kT");
const UP: Letter<Pure> = Letter::new("chance along");
const S: Letter<Pure> = Letter::new("s");
const MEAN: Letter<Pure> = Letter::new("⟨s⟩");
const SETTLED: Letter<Pure> = Letter::new("⟨s⟩ so far");
const ATOMS_L: Letter<PerCubicMetre> = Letter::new("N");
const M: Letter<AmperePerMetre> = Letter::new("M");
const B: Letter<Tesla> = Letter::new("B");

/// One atom of the core, run as an ensemble: B₀ = μ₀nI, x = μB₀/kT, its s each tick +1 with
/// chance 1/(1 + e^(−2x)) and −1 otherwise; over the atoms ⟨s⟩, M = Nμ⟨s⟩, B = B₀ + μ₀M.
pub fn magnetic_materials_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.many(MEMBERS, crate::step!(TICK)));
    let i = b.slider(CURRENT, I);
    let t = b.slider(TEMPERATURE, T);
    let n = b.constant_as(TURNS.value(), N);
    let mu0 = b.constant_as(PERMEABILITY.value(), MU0);
    let mu = b.constant_as(moment().value(), MU);
    let k = b.constant_as(BOLTZMANN.value(), K);
    let b0 = b.named(coil_field(&b, mu0, n, i), B0);
    let x = b.named(b.mul(mu, b0) / b.mul(k, t), X);
    let one = b.number(1.);
    let two = b.number(2.);
    let up = b.named(one / (one + exp_of(&b, -b.mul(two, x))), UP);
    let u = thrown(&b, None, "U");
    let along = b.less(u, up);
    let s = b.hold::<Pure>(None, S.name);
    b.next(s, b.mul(two, along) - one);
    let mean = b.named(mean_of(&b, s, "⟨s⟩ of all"), MEAN);
    // Each atom's own mean so far over its ticks, settling as they add up (the law of large
    // numbers), and the mean of those.
    let own = mean_so_far(&b, s, "Σs");
    let settled = mean_of(&b, own, "⟨s⟩ so far of all");
    b.join(settled, mean);
    b.named(settled, SETTLED);
    let atoms = b.constant_as(ATOMS.value(), ATOMS_L);
    let m = b.named(b.mul3(atoms, mu, mean), M);
    let inside = b.named(b0 + b.mul(mu0, m), B);
    b.root(inside);
    b.finish()
}

/// The law's mean alignment, tanh(μB₀/kT), from the sliders alone.
fn law_mean(values: &[f64]) -> Q<Pure> {
    let b0 = PERMEABILITY * TURNS * CURRENT.read(values);
    let x: Q<Pure> = (moment() * b0 / (BOLTZMANN * TEMPERATURE.read(values))).to();
    ONE * x.value().tanh()
}

/// One: a share of the atoms, all of them lined up.
const ONE: Q<Pure> = Q::new(1.);

/// The law's field inside: μ₀·(nI + Nμ·tanh(μB₀/kT)).
fn law_field(values: &[f64]) -> Q<Tesla> {
    let h = (TURNS * CURRENT.read(values)).to::<AmperePerMetre>();
    let m = (ATOMS * moment() * law_mean(values)).to::<AmperePerMetre>();
    (PERMEABILITY * (h + m)).to()
}

fn rows(run: &Run) -> Vec<Observable> {
    let p = law_mean(&run.params);
    // The spread chance alone gives a mean of this many ±1s.
    let sd: Q<Pure> = ((ONE - (p * p).to()) / MEMBERS as f64).sqrt().to();
    // Until the first tick no atom has been set by the field (each s is still none).
    let unset = run.t() < TICK;
    vec![
        Row::new("atoms lined up, mean", run.q(MEAN))
            .against(p)
            .spread(sd)
            .row()
            .waiting_if(unset),
        Row::new("field inside the core", run.q(B))
            .against(law_field(&run.params))
            .spread((PERMEABILITY * ATOMS * moment() * sd).to())
            .row()
            .waiting_if(unset),
        Row::new("magnetization", run.q(M)).row(),
        Row::new("atoms lined up, mean so far", run.q(SETTLED))
            .against(p)
            .spread(sd)
            .row()
            .waiting_if(unset),
        // The atoms' moments added head to tail, for each atom (the vector sum), against its
        // share along the field.
        Row::new("moment for each atom, added", moments(run))
            .against(MOMENT * p.value())
            .spread(MOMENT * sd.value())
            .row()
            .waiting_if(unset),
        // Each atom a little loop the coil's field turns, across it (the motor's law).
        Row::new(
            "turning on an atom across the field, of μB₀",
            ONE * turned(&run.params),
        )
        .against(ONE)
        .row(),
    ]
}

/// The motor's turning on an atom's moment across the coil's field, over μ·B₀ worked out
/// apart (1 with no field).
fn turned(values: &[f64]) -> f64 {
    let field = law_coil(values);
    let apart = (moment() * field).to::<NewtonMetre>().value();
    if apart.abs() > 0. {
        turning_of(moment(), field, Q::<Degree>::new(90.).to()).value() / apart
    } else {
        1.
    }
}

/// The coil's field from the sliders: μ₀·n·I.
fn law_coil(values: &[f64]) -> Q<Tesla> {
    (PERMEABILITY * TURNS * CURRENT.read(values)).to()
}

/// The atoms' moments, each s·μ along the field, added as arrows, over how many atoms.
fn moments(run: &Run) -> Q<BohrMagneton> {
    let arrows: Vec<[f64; 2]> = run
        .form
        .named(S.name)
        .map(|i| run.along(i))
        .unwrap_or_default()
        .into_iter()
        .map(|s| [s * MOMENT.value(), 0.])
        .collect();
    let [x, _] = sum_of_arrows(&arrows);
    MOMENT * (x / MOMENT.value() / arrows.len().max(1) as f64)
}

/// The core on the stage: its corners; the atoms in a grid inside it.
const CORE: ([f32; 2], [f32; 2]) = ([0.3, 0.25], [1.2, 0.75]);
const COLS: usize = 25;

fn draw(run: &Run, stage: &mut Stage) {
    let (a, z) = CORE;
    kit::wash(stage, a, z, ink::WALL, 0.25);
    kit::outline(stage, a, z, kit::pen::HAIR, ink::MUTED, 0.8);
    // The coil's windings round the core.
    for k in 0..24 {
        let x = a[0] + (z[0] - a[0]) * (k as f32 + 0.5) / 24.;
        stage.line(
            [x - 0.008, a[1] - 0.04],
            [x + 0.008, z[1] + 0.04],
            kit::pen::FINE,
            kit::shade(ink::GOLD, 0.3),
            0.8,
            0.,
        );
    }
    // Each atom followed, a short arrow along the field (right) or against it, as the form
    // has its s.
    let s = run.form.named(S.name).map_or(Vec::new(), |i| {
        run.columns(&[i]).into_iter().next().unwrap_or_default()
    });
    let rows = MEMBERS.div_ceil(COLS);
    for (k, v) in s.iter().enumerate() {
        let (c, r) = (k % COLS, k / COLS);
        let at = [
            a[0] + (z[0] - a[0]) * (c as f32 + 0.5) / COLS as f32,
            a[1] + (z[1] - a[1]) * (r as f32 + 0.5) / rows as f32,
        ];
        let d = 0.012 * if *v > 0. { 1. } else { -1. };
        let col = if *v > 0. { ink::HOT } else { ink::COOL };
        stage.arrow(
            [at[0] - d, at[1]],
            [at[0] + d, at[1]],
            kit::pen::HAIR,
            col,
            0.9,
            0.,
        );
    }
    kit::readout(
        stage,
        [(a[0] + z[0]) / 2., a[1] - 0.09],
        format!(
            "B₀ = {}  B inside = {}",
            crate::phys::electricity::quantity_text(run.q(B0)),
            crate::phys::electricity::quantity_text(run.q(B))
        ),
        ink::VIOLET,
    );
    kit::note(
        stage,
        format!("{MEMBERS} atoms of a core in a coil; the coil's field points right"),
    );
}

fn plot(run: &Run) -> Plot {
    let values = run.params.clone();
    Graph::<Kelvin, Pure>::new(
        Axis::new("core's temperature", 0., TEMPERATURE.max().value()),
        Axis::new("atoms lined up, mean", 0., 1.),
    )
    .law(move |t| {
        let mut v = values.clone();
        if let Some(x) = v.get_mut(1) {
            *x = t.value().max(0.05);
        }
        law_mean(&v)
    })
    .measured("now", Trace::Dots, [(run.q(T), run.q(MEAN))], ink::HOT)
    .done()
}

/// Each formula where it is at work.
fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (a, z) = CORE;
    algebra::places(
        run,
        &[
            I.at([a[0], a[1] - 0.04]),
            N.at([a[0] + 0.1, a[1] - 0.04]),
            MU0.at([a[0] + 0.2, a[1] - 0.04]),
            B0.at([(a[0] + z[0]) / 2., a[1] - 0.04]),
            T.at([a[0] + 0.05, z[1] + 0.04]),
            K.at([a[0] + 0.15, z[1] + 0.04]),
            MU.at([a[0] + 0.25, z[1] + 0.04]),
            X.at([(a[0] + z[0]) / 2., z[1] + 0.04]),
            UP.at([z[0] - 0.15, z[1] + 0.04]),
            S.at([(a[0] + z[0]) / 2., (a[1] + z[1]) / 2.]),
            MEAN.at([z[0], (a[1] + z[1]) / 2.]),
            ATOMS_L.at([z[0] + 0.04, a[1] + 0.05]),
            M.at([z[0] + 0.04, a[1] + 0.15]),
            B.at([z[0] + 0.04, z[1] - 0.05]),
        ],
    )
}

pub static MAGNETIC_MATERIALS_SPEC: Spec = Spec {
    h: crate::step!(1e-3),
    ..Spec::new(magnetic_materials_form, rows, draw, plot, places)
};

pub const MAGNETIC_MATERIALS: crate::Lens = crate::Lens {
    scale: Some(-9),
    params: MAGNETIC_MATERIALS_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("magnetic-materials", "4C", |_| {
        Box::new(Algebra::new(
            &MAGNETIC_MATERIALS_SPEC,
            MAGNETIC_MATERIALS_PARAMS,
        ))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn the_mean_alignment_comes_to_tanh_of_mu_b_over_k_t() {
        for (i, t) in [(6., 1.), (10., 0.5), (3., 5.)] {
            let mut m = Algebra::new(&MAGNETIC_MATERIALS_SPEC, MAGNETIC_MATERIALS_PARAMS);
            m.set(&[i, t]);
            let mut sum = 0.;
            let mut seen = 0.;
            for k in 0..600 {
                m.step(crate::dt!(1. / 60.));
                if k > 60 {
                    sum += m.run.q(MEAN).value();
                    seen += 1.;
                }
            }
            // Closed form: tanh(μ_B·μ₀·n·I/(k·T)), from the constants.
            let x = 9.274_010_078_3e-24 * 1.256_637_062_12e-6 * 1e5 * i / (1.380_649e-23 * t);
            let want = x.tanh();
            let got = sum / seen;
            assert!((got - want).abs() < 0.03, "{i} {t}: {got} {want}");
        }
        // Without the coil's field, or without the exponential's lean in each atom's chance,
        // the atoms point either way as often.
        for part in [0, 1] {
            let mut m = Algebra::new(&MAGNETIC_MATERIALS_SPEC, MAGNETIC_MATERIALS_PARAMS);
            m.switch(part, false);
            let mut sum = 0.;
            for _ in 0..300 {
                m.step(crate::dt!(1. / 60.));
                sum += m.run.q(MEAN).value();
            }
            assert!((sum / 300.).abs() < 0.05, "{part}");
        }
    }
}
