//! The partition function, made of its formulas: an oscillator whose levels are 0, ε, 2ε, …,
//! each taken as often as its Boltzmann factor, qⁿ with q = e^(−ε/kT). Summed over the
//! levels, Z = Σ qⁿ, a geometric series, 1/(1 − q) when all are summed; each level's share is
//! qⁿ/Z, and the mean energy Σ nε·qⁿ/Z over the m levels summed is ε·(q/(1 − q) − m·qᵐ/(1 − qᵐ)),
//! ε/(e^(ε/kT) − 1) when all are summed.

use crate::algebra::{self, Algebra, Build, Form, Letter, N, Run, Spec};
use crate::kit::{self, Graph};
use crate::math::algebra::summed as summed_in;
use crate::math::functions::ln_of;
use crate::math::number::to_the_real;
use crate::math::series::geometric_sum;
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::weight;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const TEMPERATURE: Slider<Kelvin> = Slider::new(0, Range::new("temperature", 30., 1000., 300.));
const QUANTUM: Slider<ElectronVolt> = Slider::new(1, Range::new("a quantum", 0.005, 0.05, 0.02));
const SUMMED: Slider<count::Levels> =
    Slider::new(2, Range::new("levels summed", 1., 40., 40.).whole());

pub const PARTITION_PARAMS: &[Param] = &[TEMPERATURE.param, QUANTUM.param, SUMMED.param];

/// The most levels the form holds; the levels drawn.
const MOST: usize = 40;
const DRAWN: usize = 10;

/// The letters of the form, each with the unit it is read in.
const T: Letter<Kelvin> = Letter::new("T");
const EPS: Letter<ElectronVolt> = Letter::new("ε");
const M: Letter<count::Levels> = Letter::new("levels");
const K: Letter<JoulePerKelvin> = Letter::new("k");
const X: Letter<Pure> = Letter::new("ε/kT");
const QF: Letter<Pure> = Letter::new("q = e^(−ε/kT)");
const Z: Letter<Pure> = Letter::new("Z");
const E: Letter<ElectronVolt> = Letter::new("⟨E⟩");
const LN_Z: Letter<Pure> = Letter::new("ln Z");

/// The sum of a geometric series of `terms` terms from 1, ratio `q`: (1 − qᵐ)/(1 − q).
pub fn geometric(q: f64, terms: f64) -> f64 {
    if (1. - q).abs() < 1e-12 {
        terms
    } else {
        (1. - q.powf(terms)) / (1. - q)
    }
}

/// An oscillator's mean energy at `t`, its quantum `eps`, every level summed: ε/(e^(ε/kT) − 1).
pub fn mean_energy(eps: Q<ElectronVolt>, t: Q<Kelvin>) -> Q<ElectronVolt> {
    let x = (eps / (BOLTZMANN * t)).to::<Pure>().value();
    eps / x.exp_m1()
}

/// An oscillator's mean energy at `t`, its quantum `eps`, its lowest `levels` levels summed,
/// worked apart: ε·(q/(1 − q) − m·qᵐ/(1 − qᵐ)), q = e^(−ε/kT), m the levels.
pub fn mean_energy_of(eps: Q<ElectronVolt>, t: Q<Kelvin>, levels: f64) -> Q<ElectronVolt> {
    let q = (-(eps / (BOLTZMANN * t)).to::<Pure>().value()).exp();
    let qm = q.powf(levels);
    eps * (q / (1. - q) - levels * qm / (1. - qm))
}

/// The levels 0, ε, 2ε, … of a store at `kt`, `levels` of them: each level's factor
/// q = e^(−ε/kT) (the Boltzmann factor's own), the n-th level's n = k − 1 of the sum's k-th term
/// and its factor qⁿ (power's own), and Z = Σ qⁿ (the sum's own).
#[allow(clippy::type_complexity)]
fn levels_in<'b, T: Unit, D>(
    b: &'b Build<T>,
    eps: N<'b, D>,
    kt: N<'b, D>,
    levels: N<'b, One>,
) -> (N<'b, One>, N<'b, One>, N<'b, One>, N<'b, One>)
where
    D: Dimension + Per<D, Out = One>,
{
    let q = weight(b, eps, kt);
    let n = b.index() - b.number(1.);
    let qn = to_the_real(b, q, n);
    (q, n, qn, summed_in(b, levels, qn))
}

/// The partition function's own law, as a part of another lens's form: Z = Σ e^(−nε/kT) over
/// `levels` levels 0, ε, 2ε, … (two: 1 + e^(−ε/kT)) of a store at `kt`, marked there as this
/// lens.
pub fn partition_of<'b, T: Unit, D>(
    b: &'b Build<T>,
    eps: N<'b, D>,
    kt: N<'b, D>,
    levels: N<'b, One>,
) -> N<'b, One>
where
    D: Dimension + Per<D, Out = One>,
{
    b.entry("partition-function", || {
        let (.., z) = levels_in(b, eps, kt, levels);
        b.mark(
            z,
            "the partition function, Σ e^(−nε/kT)",
            1.,
            Some("partition-function"),
        );
        z
    })
}

/// [`partition_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let (eps, kt) = (
        b.constant::<Joule>(4e-21, "ε"),
        b.constant::<Joule>(4e-21, "kT"),
    );
    partition_of(&b, eps, kt, b.number(2.));
    b.finish()
}

/// q = e^(−ε/kT) (the Boltzmann factor's own); Z = Σ_{n < levels} qⁿ (the sum's own, each qⁿ
/// power's own); ⟨E⟩ = Σ_{n < levels} nε·qⁿ/Z; ln Z (the logarithm's own).
pub fn partition_form() -> Form {
    let b = Build::<Second>::new();
    let t = b.slider(TEMPERATURE, T);
    let eps = b.slider(QUANTUM, EPS);
    let levels = b.slider(SUMMED, M);
    let k = b.constant_as(BOLTZMANN.value(), K);
    // Electronvolts as joules.
    let joules = b.mul(eps, b.convert(ELECTRON_VOLT_J));
    b.named(joules / b.mul(k, t), X);
    let (q, n, qn, z) = levels_in(&b, joules, b.mul(k, t), levels);
    b.named(q, QF);
    let z = b.named(z, Z);
    let weighted = summed_in(&b, levels, b.mul(n, qn));
    b.join(weighted, z);
    let e = b.named(b.mul(eps, weighted / z), E);
    b.named(ln_of(&b, z), LN_Z);
    b.root(e);
    b.finish()
}

/// The levels summed, as a count.
fn summed(run: &Run) -> f64 {
    run.get_param(SUMMED.index).round().clamp(1., MOST as f64)
}

/// The Boltzmann factor of a quantum at the slider's values (the law reads the sliders, not
/// the form, where the factor can be taken away).
fn factor_set(run: &Run) -> f64 {
    let (eps, t) = (run.slider(QUANTUM), run.slider(TEMPERATURE));
    (-(eps / (BOLTZMANN * t)).to::<Pure>().value()).exp()
}

fn rows(run: &Run) -> Vec<Observable> {
    let (eps, t) = (run.slider(QUANTUM), run.slider(TEMPERATURE));
    vec![
        Row::new("Z, the factors summed", run.q(Z))
            // The kernel's number, in a pure number (SI by construction).
            .against(Q::<Pure>::from_si(geometric(factor_set(run), summed(run))))
            .row(),
        // Against the levels summed, worked apart; every level summed on its own row.
        Row::new("mean energy", run.q(E))
            .against(mean_energy_of(eps, t, summed(run)))
            .row(),
        Row::new("mean energy, every level", mean_energy(eps, t)).row(),
        Row::new("ln Z", run.q(LN_Z))
            // The kernel's number, a pure number (SI by construction).
            .against(Q::<Pure>::from_si(
                geometric(factor_set(run), summed(run)).ln(),
            ))
            .row(),
        // Every level summed by the geometric series' own law, 1/(1 − q), against its closed
        // form at the sliders.
        Row::new(
            "every level summed, the geometric series",
            // The law's number, a pure number (SI by construction).
            Q::<Pure>::from_si(geometric_sum(run.q(QF).value())),
        )
        .against(Q::<Pure>::from_si(1. / (1. - factor_set(run))))
        .row(),
        Row::new("kT", (BOLTZMANN * t).to::<ElectronVolt>()).row(),
    ]
}

/// The ladder of levels on the stage.
const LADDER: (f32, f32) = (0.3, 0.85);
const STEP: f32 = 0.07;

fn level_y(n: usize) -> f32 {
    LADDER.1 - STEP * n as f32
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (x, _) = LADDER;
    let mean = (run.q(E) / run.q(EPS)).to::<Pure>().value() as f32;
    algebra::places(
        run,
        &[
            T.at([1.3, 0.2]),
            EPS.at([x - 0.12, level_y(1) + STEP / 2.]),
            M.at([x - 0.12, level_y(DRAWN) - 0.03]),
            K.at([1.42, 0.2]),
            X.at([1.3, 0.3]),
            QF.at([x + 0.35, level_y(1)]),
            Z.at([x + 0.55, level_y(0) + 0.06]),
            E.at([x + 0.9, LADDER.1 - STEP * mean]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The levels as rungs, each with a bar as long as its share qⁿ/Z (those summed; the rest
    // dim), the mean energy as a gold line across.
    let (x, _) = LADDER;
    let (q, z) = (run.q(QF).value(), run.q(Z).value().max(1e-12));
    let m = summed(run) as usize;
    for n in 0..DRAWN {
        let y = level_y(n);
        let share = if n < m { q.powi(n as i32) / z } else { 0. };
        stage.line(
            [x - 0.05, y],
            [x + 0.05, y],
            kit::pen::FINE,
            ink::INK,
            0.8,
            0.,
        );
        stage.rect(
            [x + 0.07, y - 0.012],
            [x + 0.07 + 0.7 * share as f32, y + 0.012],
            0.,
            if n < m { ink::COOL } else { ink::DIM },
            0.85,
            0.2,
        );
        stage.tag(
            [x - 0.07, y + 0.01],
            format!("{n}ε"),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [x + 0.09 + 0.7 * share as f32, y + 0.01],
            crate::short(share),
            ink::MUTED,
            Anchor::Start,
        );
    }
    let mean = (run.q(E) / run.q(EPS)).to::<Pure>().value() as f32;
    let y = LADDER.1 - STEP * mean;
    stage.line(
        [x - 0.08, y],
        [x + 0.85, y],
        kit::pen::LINE,
        ink::GOLD,
        0.9,
        0.3,
    );
    stage.tag(
        [x + 0.87, y + 0.01],
        format!("mean {} eV", crate::short(run.q(E).value())),
        ink::GOLD,
        Anchor::Start,
    );
    kit::note(
        stage,
        format!("Z = {}, levels {m}", crate::short(run.q(Z).value())),
    );
}

fn plot(run: &Run) -> Plot {
    // The mean energy against the temperature, the slider's levels summed, and where the form
    // is.
    let (eps, levels) = (run.q(EPS), summed(run));
    Graph::<Kelvin, ElectronVolt>::new(
        Axis::new("temperature", 0., 1000.),
        Axis::new(
            "mean energy",
            0.,
            mean_energy(eps, Q::new(1000.)).value() * 1.1,
        ),
    )
    .law(move |t| mean_energy_of(eps, t.max(Q::new(1.)), levels))
    .measured("summed", Trace::Dots, [(run.q(T), run.q(E))], ink::GOLD)
    .done()
}

pub static PARTITION_SPEC: Spec = Spec::new(partition_form, rows, draw, plot, places);

pub const PARTITION_FUNCTION: crate::Lens = crate::Lens {
    scale: Some(-9),
    offer: Some(offered),
    params: PARTITION_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("partition-function", "5E", |_| {
        Box::new(Algebra::new(&PARTITION_SPEC, PARTITION_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&PARTITION_SPEC, PARTITION_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    fn off(a: &Algebra, name: &str) -> f64 {
        a.observables()
            .into_iter()
            .find(|o| o.name() == name)
            .and_then(|o| o.off())
            .unwrap_or(1.)
    }

    #[test]
    fn z_is_the_geometric_sum_and_the_mean_energy_einsteins() {
        for v in [[300., 0.02, 40.], [1000., 0.005, 40.], [100., 0.05, 3.]] {
            let a = run(&v, None);
            // Closed forms: q = e^(−ε/kT), Z = (1 − qᵐ)/(1 − q), ⟨E⟩ → ε/(e^(ε/kT) − 1).
            let x = v[1] * 1.602_176_634e-19 / (1.380_649e-23 * v[0]);
            let q = (-x).exp();
            let z = (1. - q.powf(v[2])) / (1. - q);
            assert!((a.run.q(Z).value() / z - 1.).abs() < 1e-9, "{v:?}");
            let mean: f64 = (0..v[2] as usize)
                .map(|n| n as f64 * v[1] * q.powi(n as i32))
                .sum::<f64>()
                / z;
            assert!((a.run.q(E).value() / mean - 1.).abs() < 1e-9, "{v:?}");
            // All summed at 300 K, a 0.02 eV quantum: Einstein's ε/(e^x − 1).
            if v[0] == 300. {
                assert!((mean / (v[1] / x.exp_m1()) - 1.).abs() < 1e-9);
            }
        }
    }

    /// The mean energy is set against the levels summed: few levels, or a small quantum at a
    /// high temperature (where forty levels are far from all of them), it agrees.
    #[test]
    fn the_mean_energy_is_scored_against_the_levels_summed() {
        for v in [[1000., 0.005, 40.], [300., 0.02, 1.], [100., 0.05, 3.]] {
            let a = run(&v, None);
            assert!(
                off(&a, "mean energy") < 1e-6,
                "{v:?}: {}",
                off(&a, "mean energy")
            );
        }
    }

    #[test]
    fn without_the_factor_or_the_sum_a_row_breaks() {
        let v = [300., 0.02, 40.];
        assert!(off(&run(&v, None), "Z, the factors summed") < 1e-9);
        assert!(off(&run(&v, None), "mean energy") < 1e-6);
        // Marks in order: the factor, the power, the sum.
        for i in 0..3 {
            assert!(off(&run(&v, Some(i)), "Z, the factors summed") > 0.2, "{i}");
        }
    }
}
