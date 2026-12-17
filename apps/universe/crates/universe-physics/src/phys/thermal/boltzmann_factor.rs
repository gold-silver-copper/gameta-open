//! The Boltzmann factor, made of its formulas: one small oscillator in touch with the rest,
//! N oscillators sharing Q quanta of energy ε with it. The chance the small one holds n
//! quanta goes as the ways the rest can hold the quanta left, W(Q − n) = C(Q − n + N − 1,
//! Q − n), so against holding none it is W(Q − n)/W(Q). The rest's entropy k·ln W gives it a
//! temperature, 1/kT = ln(1 + N/Q)/ε, and the count comes to the factor e^(−nε/kT).

use crate::algebra::{self, Algebra, Build, Form, Letter, N as Node, Run, Spec};
use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::algebra::chosen;
use crate::math::functions::{exp, exp_of};
use crate::math::probability::{chance_in, expected};
use crate::phys::constants::BOLTZMANN;
use crate::phys::energy::kept_along;
use crate::phys::thermal::store_temperature_of;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

/// The sliders, each in its unit.
const REST: Slider<count::Oscillators> = Slider::new(
    0,
    Range::new("oscillators in the rest", 10., 150., 60.).whole(),
);
const QUANTA: Slider<count::Quanta> =
    Slider::new(1, Range::new("quanta in all", 10., 150., 60.).whole());
const QUANTUM: Slider<ElectronVolt> = Slider::new(2, Range::new("a quantum", 0.005, 0.05, 0.02));
const LEVEL: Slider<count::Quanta> = Slider::new(
    3,
    Range::new("quanta the small one holds", 1., 6., 2.).whole(),
);

pub const FACTOR_PARAMS: &[Param] = &[REST.param, QUANTA.param, QUANTUM.param, LEVEL.param];

/// The letters of the form, each with the unit it is read in.
const N: Letter<count::Oscillators> = Letter::new("N");
const Q_ALL: Letter<count::Quanta> = Letter::new("Q");
const EPS: Letter<ElectronVolt> = Letter::new("ε");
const LV: Letter<count::Quanta> = Letter::new("n");
const K: Letter<JoulePerKelvin> = Letter::new("k");
const W: Letter<Pure> = Letter::new("W(Q − n)");
const W0: Letter<Pure> = Letter::new("W(Q)");
const RATIO: Letter<Pure> = Letter::new("W(Q − n)/W(Q)");
const T: Letter<Kelvin> = Letter::new("T");
const FACTOR: Letter<Pure> = Letter::new("e^(−nε/kT)");

/// The chance of `n` quanta against none when the rest is `rest` oscillators sharing
/// `quanta` with the small one, counted: Π_{i<n} (Q − i)/(Q + N − 1 − i).
pub fn counted(n: usize, rest: usize, quanta: usize) -> f64 {
    (0..n)
        .map(|i| {
            let left = quanta as f64 - i as f64;
            (left / (left + rest as f64 - 1.)).max(0.)
        })
        .product()
}

/// The chance of a state `e` above the ground against the ground, in touch with a store at
/// `kt`: e^(−E/kT), the exponential's own.
fn factor_in<'b, T: Unit, D>(b: &'b Build<T>, e: Node<'b, D>, kt: Node<'b, D>) -> Node<'b, One>
where
    D: Dimension + Per<D, Out = One>,
{
    exp_of(b, -(e / kt))
}

/// The Boltzmann factor's own law, as a part of another lens's form: the chance of a state `e`
/// above the ground against the ground, in touch with a store at `kt`, e^(−E/kT), marked
/// there as this lens.
pub fn weight<'b, T: Unit, D>(b: &'b Build<T>, e: Node<'b, D>, kt: Node<'b, D>) -> Node<'b, One>
where
    D: Dimension + Per<D, Out = One>,
{
    b.part(
        "boltzmann-factor",
        "the Boltzmann factor, e^(−E/kT)",
        0.,
        || factor_in(b, e, kt),
    )
}

/// [`weight`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    weight(
        &b,
        b.constant::<Joule>(4e-21, "E"),
        b.constant::<Joule>(4e-21, "kT"),
    );
    b.finish()
}

static LAW: Law = Law::new("boltzmann-factor");

/// The Boltzmann factor's own law, as a law called: e^(−E/kT) of a state `e` above the ground
/// in touch with a store at `kt` (both in one unit of energy).
pub fn boltzmann(e: f64, kt: f64) -> f64 {
    LAW.gives(exp(-e / kt))
}

/// W(Q − n) = C(Q − n + N − 1, Q − n), its ratio to W(Q) (choosing's own, one part); T from the
/// rest's entropy, ε/(k·ln(1 + N/Q)) (Boltzmann's entropy's own); e^(−nε/kT) (the exponential's).
pub fn factor_form() -> Form {
    let b = Build::<Second>::new();
    let rest = b.slider(REST, N);
    let quanta = b.slider(QUANTA, Q_ALL);
    let eps = b.slider(QUANTUM, EPS);
    let n = b.slider(LEVEL, LV);
    let one = b.number(1.);
    let left = quanta - n;
    let w = b.named(chosen(&b, b.sum(&[left, rest]) - one, left), W);
    let w0 = b.named(chosen(&b, b.sum(&[quanta, rest]) - one, quanta), W0);
    b.join(w0, w);
    let ratio = b.named(w / w0, RATIO);
    let k = b.constant_as(BOLTZMANN.value(), K);
    // Electronvolts as joules.
    let joules = b.mul(eps, b.convert(ELECTRON_VOLT_J));
    let t = b.named(store_temperature_of(&b, rest, quanta, joules), T);
    b.named(factor_in(&b, b.mul(n, joules), b.mul(k, t)), FACTOR);
    b.root(ratio);
    b.finish()
}

/// The sliders' whole numbers: the rest, the quanta, the level.
fn counts(run: &Run) -> (usize, usize, usize) {
    let whole = |i: usize| run.get_param(i).round().max(0.) as usize;
    (whole(REST.index), whole(QUANTA.index), whole(LEVEL.index))
}

fn rows(run: &Run) -> Vec<Observable> {
    let (rest, quanta, n) = counts(run);
    // The factor e^(−nε/kT) with kT = ε/ln(1 + N/Q) is (Q/(Q + N))ⁿ.
    let boltzmann = (quanta as f64 / (quanta + rest) as f64).powi(n as i32);
    vec![
        Row::new("n quanta against none, counted", run.q(RATIO))
            // The kernel's number, in a pure number (SI by construction).
            .against(Q::<Pure>::from_si(boltzmann))
            .row(),
        Row::new("e^(−nε/kT), from the cards", run.q(FACTOR))
            // The kernel's number, in a pure number (SI by construction).
            .against(Q::<Pure>::from_si(counted(n, rest, quanta)))
            .row(),
        // The chance of n quanta or more, the energy spread as the density e^(−E/kT)/kT from
        // nε on (the density's own, the rest's temperature from the cards), against the
        // count's (Q/(Q + N))ⁿ.
        Row::new(
            "n quanta or more, by the density",
            Q::<Pure>::from_si(tail(run)),
        )
        // The kernel's number, in a pure number (SI by construction).
        .against(Q::<Pure>::from_si(boltzmann))
        .row(),
        // The small one's mean quanta, each n weighed by its chance W(Q − n)/W(Q) counted
        // (expectation's own), against the even share: no one of the N + 1 oscillators is
        // set apart, so each holds Q/(N + 1) on average.
        Row::new(
            "the small one's mean quanta, by expectation",
            Q::<count::Quanta>::from_si(mean_quanta(rest, quanta)),
        )
        // The kernel's number, a count of quanta (SI by construction).
        .against(Q::<count::Quanta>::from_si(
            quanta as f64 / (rest + 1) as f64,
        ))
        .row(),
        Row::new("the rest's temperature", run.q(T)).row(),
    ]
}

/// The small one's mean quanta: every n from none to all Q, weighed by its chance against
/// none, counted (expectation's own law).
fn mean_quanta(rest: usize, quanta: usize) -> f64 {
    let ns: Vec<f64> = (0..=quanta).map(|n| n as f64).collect();
    let chances: Vec<f64> = (0..=quanta).map(|n| counted(n, rest, quanta)).collect();
    expected(&ns, &chances)
}

/// How stiff the small one's spring is, N/m: an atom held in a solid.
const STIFF: Q<NewtonPerMetre> = Q::new(50.);

/// The energy of the small one's level `n`, J: the small one swings on its spring out to where
/// all of it is the spring's, ½·k·A² = nε, and that is the energy kept against the spring's
/// pull −k·x on the way out (potential energy's own law, −∫F dx).
fn level_energy(n: usize, eps: Q<ElectronVolt>) -> f64 {
    let k = STIFF.value();
    let e = n as f64 * eps.value() * ELECTRON_VOLT_J;
    let turn = (2. * e / k).sqrt();
    kept_along(|x| -k * x, 0., turn)
}

/// The chance the small one holds `n` quanta or more, its energy spread as the density
/// e^(−E/kT)/kT (J), kT from the rest's temperature on the cards: the density's own chance
/// from its level's energy to forty kT past it.
fn tail(run: &Run) -> f64 {
    let (_, _, n) = counts(run);
    let kt = BOLTZMANN.value() * run.q(T).value();
    if kt <= 0. {
        return 0.;
    }
    let from = level_energy(n, run.q(EPS));
    chance_in(|e| exp(-e / kt) / kt, from, from + 40. * kt)
}

/// The ladder of the small one's levels on the stage, and the rest's box.
const LADDER: (f32, f32, f32) = (0.18, 0.82, 0.12);
const BOX: ([f32; 2], [f32; 2]) = ([0.85, 0.2], [1.5, 0.8]);
const LEVELS: usize = 8;

fn level_y(run: &Run, n: usize) -> f32 {
    // A quantum's height on the stage grows with ε, the most a level apart a tenth.
    let step = 0.035 + 1.3 * run.q(EPS).value() as f32;
    LADDER.1 - step.min(0.1) * n as f32 * 0.8
}

fn places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (_, _, n) = counts(run);
    let (x, _, _) = LADDER;
    let mid = [(BOX.0[0] + BOX.1[0]) / 2., (BOX.0[1] + BOX.1[1]) / 2.];
    algebra::places(
        run,
        &[
            LV.at([x - 0.08, level_y(run, n)]),
            EPS.at([x + 0.25, level_y(run, 1)]),
            N.at([BOX.0[0] + 0.05, BOX.0[1] - 0.04]),
            Q_ALL.at([BOX.1[0] - 0.05, BOX.0[1] - 0.04]),
            W.at([mid[0], mid[1]]),
            W0.at([mid[0], BOX.1[1] + 0.05]),
            K.at([BOX.1[0] - 0.05, BOX.1[1] + 0.05]),
            T.at([mid[0] + 0.15, BOX.1[1] + 0.1]),
            RATIO.at([x + 0.3, level_y(run, n)]),
            FACTOR.at([x + 0.45, level_y(run, n) - 0.05]),
        ],
    )
}

fn draw(run: &Run, stage: &mut Stage) {
    // The small oscillator's ladder: each level a bar as long as its chance against none,
    // counted, the level the slider picks in gold; beside it, the rest: N oscillators, the
    // quanta left to them shared out one way of the W(Q − n) there are.
    let (rest, quanta, n) = counts(run);
    let (x, _, _) = LADDER;
    for level in 0..LEVELS {
        let y = level_y(run, level);
        let share = counted(level, rest, quanta) as f32;
        let c = if level == n { ink::GOLD } else { ink::COOL };
        stage.line(
            [x - 0.04, y],
            [x + 0.04, y],
            kit::pen::FINE,
            ink::INK,
            0.8,
            0.,
        );
        stage.rect(
            [x + 0.06, y - 0.008],
            [x + 0.06 + 0.5 * share, y + 0.008],
            0.,
            c,
            0.85,
            0.2,
        );
        stage.tag(
            [x - 0.06, y + 0.01],
            format!(
                "{} meV",
                crate::short(1000. * run.q(EPS).value() * level as f64)
            ),
            ink::MUTED,
            Anchor::End,
        );
    }
    kit::ball(stage, [x, level_y(run, n)], 0.014, ink::GOLD, 0.5);
    kit::outline(stage, BOX.0, BOX.1, kit::pen::FINE, ink::WALL, 1.);
    let across = (rest as f64).sqrt().ceil().max(1.) as usize;
    let size = (BOX.1[0] - BOX.0[0]) / across as f32;
    let left = quanta.saturating_sub(n);
    for i in 0..rest {
        let (col, row) = (i % across, i / across);
        let at = [
            BOX.0[0] + (col as f32 + 0.5) * size,
            BOX.0[1] + (row as f32 + 0.5) * size,
        ];
        stage.ring(at, size * 0.35, kit::pen::HAIR, ink::DIM, 0.7, 0.);
        // One of the ways: the quanta dealt round in turn.
        let here = left / rest.max(1) + usize::from(i < left % rest.max(1));
        for d in 0..here.min(6) {
            let a = d as f32 / here.min(6) as f32 * std::f32::consts::TAU;
            let r = size * 0.18;
            kit::ball(
                stage,
                [at[0] + r * a.cos(), at[1] + r * a.sin()],
                size * 0.06,
                ink::GOLD,
                0.2,
            );
        }
    }
    stage.tag(
        [(BOX.0[0] + BOX.1[0]) / 2., BOX.1[1] + 0.05],
        format!(
            "the rest: {rest} oscillators, {left} quanta, {} K",
            crate::short(run.q(T).value())
        ),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn plot(run: &Run) -> Plot {
    // The chance of each level against none, counted, and the Boltzmann factor.
    let (rest, quanta, n) = counts(run);
    let x = quanta as f64 / (quanta + rest) as f64;
    Graph::<count::Quanta, Pure>::new(
        Axis::new("quanta the small one holds", 0., LEVELS as f64),
        Axis::new("chance against none", 0., 1.05),
    )
    .measured(
        "counted",
        Trace::Bars,
        // The kernel's number is in SI by construction.
        (0..LEVELS).map(|l| (Q::from_si(l as f64), Q::from_si(counted(l, rest, quanta)))),
        ink::COOL,
    )
    // The kernel's number is in SI by construction.
    .law_named("e^(−nε/kT)", move |l| Q::from_si(x.powf(l.value())))
    .measured(
        "this level",
        Trace::Dots,
        // The kernel's number is in SI by construction.
        [(Q::from_si(n as f64), run.q(RATIO))],
        ink::GOLD,
    )
    .done()
}

pub static FACTOR_SPEC: Spec = Spec::new(factor_form, rows, draw, plot, places);

pub const BOLTZMANN_FACTOR: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("boltzmann"),
    offer: Some(offered),
    params: FACTOR_PARAMS,
    switches: algebra::FROM_PARTS,
    ..crate::phys::spine::lens_of("boltzmann-factor", "5E", |_| {
        Box::new(Algebra::new(&FACTOR_SPEC, FACTOR_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn run(values: &[f64], off: Option<usize>) -> Algebra {
        let mut a = Algebra::new(&FACTOR_SPEC, FACTOR_PARAMS);
        a.set(values);
        if let Some(i) = off {
            a.switch(i, false);
        }
        a.step(crate::dt!(1. / 60.));
        a
    }

    #[test]
    fn the_count_of_ways_comes_to_the_boltzmann_factor() {
        for v in [
            [60., 60., 0.02, 2.],
            [150., 40., 0.01, 1.],
            [20., 150., 0.05, 5.],
        ] {
            let a = run(&v, None);
            let (rest, quanta, n) = (v[0], v[1], v[3]);
            // Closed form of the count: C(Q − n + N − 1, Q − n)/C(Q + N − 1, Q).
            let ln_c = |r: f64, k: f64| {
                (1..=k as usize)
                    .map(|i| ((r - k + i as f64) / i as f64).ln())
                    .sum::<f64>()
            };
            let want =
                (ln_c(quanta - n + rest - 1., quanta - n) - ln_c(quanta + rest - 1., quanta)).exp();
            let ratio = a.run.q(RATIO).value();
            assert!((ratio / want - 1.).abs() < 1e-9, "{v:?}: {ratio} {want}");
            assert!((counted(n as usize, rest as usize, quanta as usize) / want - 1.).abs() < 1e-9);
            // kT = ε/ln(1 + N/Q), and the factor is within a few n/N of the count.
            let kt = v[2] * ELECTRON_VOLT_J / (1. + rest / quanta).ln();
            let t = a.run.q(T).value();
            assert!((t * 1.380_649e-23 / kt - 1.).abs() < 1e-9);
            let factor = (-n * v[2] * ELECTRON_VOLT_J / kt).exp();
            assert!((a.run.q(FACTOR).value() / factor - 1.).abs() < 1e-9);
            assert!(
                (factor / want - 1.).abs() < 4. * n * n / rest.min(quanta),
                "{v:?}"
            );
        }
    }

    #[test]
    fn without_the_counting_or_the_exponential_a_row_breaks() {
        let v = [60., 60., 0.02, 2.];
        let off = |a: &Algebra, name: &str| {
            a.observables()
                .into_iter()
                .find(|o| o.name() == name)
                .and_then(|o| o.off())
                .unwrap_or(1.)
        };
        let whole = run(&v, None);
        assert!(off(&whole, "n quanta against none, counted") < 0.05);
        assert!(off(&whole, "e^(−nε/kT), from the cards") < 0.05);
        // Marks in order: the ways, the store's temperature, the exponential.
        assert!(off(&run(&v, Some(0)), "n quanta against none, counted") > 0.5);
        assert!(off(&run(&v, Some(1)), "e^(−nε/kT), from the cards") > 0.5);
        assert!(off(&run(&v, Some(2)), "e^(−nε/kT), from the cards") > 0.5);
    }
}
