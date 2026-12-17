//! Entropy counts the ways: the gas let into an empty half, its molecules wandering, counted
//! as how many of them are in the right half. The ways N molecules can be with n on the right
//! are W = C(N, n), and the entropy is S = k·ln W. As the gas spreads, W grows to its most,
//! C(N, N/2), and stays near it.

use crate::Switch;
use crate::algebra::{Build, Form, N};
use crate::kit::Graph;
use crate::law::Law;
use crate::math::algebra::ways;
use crate::math::functions::{ln, ln_of};
use crate::math::probability::entropy_of;
use crate::phys::Spreading;
use crate::phys::constants::BOLTZMANN;
use crate::phys::thermal::entropy_taken;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// The slider: how many molecules.
const MOLECULES: Slider<count::Molecules> =
    Slider::new(0, Range::new("molecules", 50., 600., 300.).whole().sym("N"));

pub const WAYS_PARAMS: &[Param] = &[MOLECULES.param];

/// ln C(n, k): the logarithm (the logarithm's own law) of the ways to choose k of n
/// (choosing's own law).
pub fn ln_ways(n: usize, k: usize) -> f64 {
    ln(ways(n as u64, k as u64))
}

/// ln C(n, k): the logarithm of the ways to choose k of n, summed term by term (apart, for
/// the laws).
pub fn ln_choose(n: usize, k: usize) -> f64 {
    let k = k.min(n - k.min(n));
    (1..=k).map(|i| ((n - k + i) as f64 / i as f64).ln()).sum()
}

/// A temperature the doubling is taken back at slowly, K (any: it cancels).
const WARM: f64 = 300.;

/// ln of every arrangement `n` molecules have in the whole box, Σₖ C(n, k) over every split,
/// counted one split from the last (C(n, k + 1) = C(n, k)·(n − k)/(k + 1)): against the one
/// way all of them have in the left half, what the doubling multiplies the ways by.
fn ln_all(n: usize) -> f64 {
    let (mut ln_c, mut most, mut terms) = (0., 0., vec![0.]);
    for k in 0..n {
        ln_c += ((n - k) as f64 / (k + 1) as f64).ln();
        most = f64::max(most, ln_c);
        terms.push(ln_c);
    }
    most + terms.iter().map(|t| (t - most).exp()).sum::<f64>().ln()
}

static LAW: Law = Law::new("boltzmann-entropy");

/// Boltzmann's entropy of `ln_w`, the logarithm of the ways: S = k·ln W, as a law called.
pub fn boltzmann_entropy(ln_w: f64) -> Q<JoulePerKelvin> {
    LAW.gives(BOLTZMANN * ln_w)
}

/// Boltzmann's entropy, as a part of another lens's form: the temperature its entropy
/// S = k·ln W gives a store of `rest` oscillators sharing `quanta` quanta of `eps`,
/// T = ε/(k·ln(1 + N/Q)), marked there as this lens: S, with W = C(Q + N − 1, Q), grows by
/// k·ln(1 + N/Q) a quantum, and a quantum over that is kT.
pub fn store_temperature_of<'b>(
    b: &'b Build<Second>,
    rest: N<'b, One>,
    quanta: N<'b, One>,
    eps: N<'b, Energy>,
) -> N<'b, Temperature> {
    b.part(
        "boltzmann-entropy",
        "the temperature S = k ln W gives",
        0.,
        || {
            let k = b.constant::<JoulePerKelvin>(BOLTZMANN.value(), "k");
            let one = b.number(1.);
            eps / b.mul(k, ln_of(b, b.sum(&[one, rest / quanta])))
        },
    )
}

/// [`store_temperature_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    let eps = b.constant::<Joule>(3e-21, "ε");
    store_temperature_of(&b, b.number(60.), b.number(60.), eps);
    b.finish()
}

/// The gas spreading, its ways counted.
#[derive(Clone)]
pub struct Ways {
    pub gas: Spreading,
    /// ln W over time.
    pub trace: crate::Tape,
}

impl Ways {
    pub fn new(seed: u64) -> Self {
        Self {
            gas: Spreading::new(seed),
            trace: crate::Tape::new(600),
        }
    }
    pub fn n(&self) -> usize {
        self.gas.walk.walkers.pos.len()
    }
    pub fn right(&self) -> usize {
        self.gas
            .walk
            .walkers
            .pos
            .iter()
            .filter(|p| p[0] > 0.)
            .count()
    }
    /// ln W now.
    pub fn ln_w(&self) -> f64 {
        ln_ways(self.n(), self.right())
    }
    /// The most ln W can be: half on each side.
    pub fn most(&self) -> f64 {
        ln_choose(self.n(), self.n() / 2)
    }
}

impl Model for Ways {
    fn set(&mut self, values: &[f64]) {
        let n = MOLECULES.read(values).value();
        self.gas.set(&[n]);
        self.trace.clear();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != (self.gas.walk.walkers.step > 0.) {
            // The molecules' random steps, inside the spreading gas; all to the left again,
            // so that without them the gas stays there.
            self.gas.switch(1, on);
            self.gas.poke();
            self.trace.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.gas.step(dt);
        self.trace.push_timed([self.gas.time.value(), self.ln_w()]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (now, most) = (self.ln_w(), self.most());
        let share = self.right() as f64 / self.n().max(1) as f64;
        // Near half, ln W falls short of its most by about 2δ²/N, δ how far from half: by
        // chance about a half (δ² about N/4), a small share of the most.
        // The entropy itself is some 10⁻²¹ J/K, too small for a share of its law to show in
        // joules a kelvin: it is held to its law through ln W.
        let ways_now = Row::new("ln W", Q::<Pure>::from_si(now))
            // The kernel's number is in SI by construction.
            .against(Q::from_si(most))
            .row();
        vec![
            Row::new("entropy, k ln W", boltzmann_entropy(now)).row(),
            // Let into its half, the gas spreads until it has had its time (the spreading
            // gas's own sign): until then ln W climbs toward its most.
            ways_now.waiting_if(!self.gas.has_spread()),
            // The second law's entropy of the doubling, the heat a slow way back gives at a
            // temperature over that temperature (its own Q/T), N·k·T·ln 2/T, in k: against
            // the ways the whole box has over the left half's one, counted.
            Row::new(
                "ln W the second law gives the doubling",
                // The law's number over k, a pure number (SI by construction).
                Q::<Pure>::from_si(
                    entropy_taken(self.n() as f64 * BOLTZMANN.value() * WARM * ln(2.), WARM)
                        / BOLTZMANN.value(),
                ),
            )
            .against(Q::from_si(ln_all(self.n())))
            .row(),
            Count::new("in the right half", self.right() as u64, "molecules").row(),
            // The share of all 2^N arrangements that have this split, W/2^N, the ways by
            // choosing's own law, against the same worked apart: read as its logarithm (the
            // logarithm's own law), as the ways are (a share of 2⁻³⁰⁰ is under any unit).
            Row::new(
                "ln(W/2^N), this split's share of the arrangements",
                // The law's number, a pure number (SI by construction).
                Q::<Pure>::from_si(ln(
                    ways(self.n() as u64, self.right() as u64) * 0.5f64.powi(self.n() as i32)
                )),
            )
            .against(Q::from_si(
                ln_choose(self.n(), self.right()) - self.n() as f64 * std::f64::consts::LN_2,
            ))
            .row(),
            // The sides' chances' entropy (entropy's own law) N times over, against ln W: the
            // ways counted come to N·H for many molecules.
            Row::new(
                "N·H of the sides' chances",
                // The law's number, a pure number (SI by construction).
                Q::<Pure>::from_si(self.n() as f64 * entropy_of(&[share, 1. - share])),
            )
            .against(Q::from_si(now))
            .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The gas in its two halves as the spreading lens draws it; above, a bar of ln W
        // against its most.
        self.gas.draw(stage);
        let (now, most) = (self.ln_w(), self.most().max(1.));
        let (x0, x1, y) = (0.2f32, 1.4f32, 0.09f32);
        stage.rect([x0, y - 0.012], [x1, y + 0.012], 0.004, ink::WALL, 1., 0.);
        stage.rect(
            [x0, y - 0.01],
            [x0 + (x1 - x0) * (now / most).clamp(0., 1.) as f32, y + 0.01],
            0.,
            ink::GOLD,
            0.9,
            0.3,
        );
        stage.tag(
            [x1, y + 0.045],
            format!(
                "ln W {now} of {most}",
                now = crate::short(now),
                most = crate::short(most)
            ),
            ink::GOLD,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let t1 = self.gas.time.value().max(1.);
        let t0 = self.trace.to_vec().first().map_or(0., |p| p[0]);
        let mut plot = Graph::<Second, Pure>::new(
            Axis::new("time", t0, t1.max(t0 + 1.)),
            Axis::new("ln W", 0., self.most() * 1.1),
        )
        .measured(
            "the gas",
            Trace::Line,
            crate::phys::kinematics::measure::taped(&self.trace.to_vec()),
            ink::GOLD,
        )
        // The kernel's number is in SI by construction.
        .level("half on each side", Q::from_si(self.most()))
        .done();
        plot.y = plot.y.word("ln W");
        plot
    }
    fn poke(&mut self) {
        self.gas.poke();
        self.trace.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("spreading-gas", &self.gas)]
    }
    crate::inside!(gas);
}

pub const BOLTZMANN_ENTROPY: crate::Lens = crate::Lens {
    scale: Some(-8),
    params: WAYS_PARAMS,
    switches: &[Switch::part(
        "the molecules' random steps",
        "spreading-gas",
        &["ln W"],
    )],
    offer: Some(offered),
    poke: Some("All to the left again"),
    ..crate::phys::spine::lens_of("boltzmann-entropy", "5E", |seed| Box::new(Ways::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_are_choosing_and_the_gas_comes_to_the_most() {
        // C(10, 5) = 252, C(6, 2) = 15, C(4, 0) = 1.
        assert!((ln_choose(10, 5) - 252f64.ln()).abs() < 1e-12);
        assert!((ln_choose(6, 2) - 15f64.ln()).abs() < 1e-12);
        assert!(ln_choose(4, 0).abs() < 1e-12);
        let mut w = Ways::new(3);
        assert!(w.ln_w().abs() < 1e-12);
        for _ in 0..(40 * 60) {
            w.step(crate::dt!(1. / 60.));
        }
        // Near the most: within a few of chance's half.
        assert!(w.most() - w.ln_w() < 3., "{} {}", w.ln_w(), w.most());
        // S = k ln W.
        let s = boltzmann_entropy(w.ln_w()).value();
        assert!((s / (1.380_649e-23 * w.ln_w()) - 1.).abs() < 1e-12);
        let mut still = Ways::new(3);
        still.switch(0, false);
        for _ in 0..600 {
            still.step(crate::dt!(1. / 60.));
        }
        assert!(still.ln_w().abs() < 1e-12);
    }
}
