//! Which way a reaction runs: the free energy of the mixture, G = U − T·S by Helmholtz's own
//! law (the energy U of the C made, −RT ln K a mole of it; the mixture's entropy S, −R Σ n(ln c
//! − 1), its logarithms by the logarithm's own law); ΔG is its slope at the state now, set
//! against RT ln(Q/K) worked apart, and the events counted each way run down it.

use super::equilibrium::{EQ_PARAMS, Equilibrium};
use super::first_order::PER_MICROMOLAR;
use crate::math::functions::{exp, ln};
use crate::phys::constants::GAS;
use crate::phys::thermal::free_energy_of;
use crate::units::*;
use crate::{Anchor, Axis, Model, Observable, Plot, Row, Series, Stage, Switch, Tape, Trace, ink};

const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const UM_S: Q<MicromolarPerSecond> = Q::new(1.);
const PER_UM: Q<PerMicromolar> = Q::new(1.);
const SLOPE: &str = "ΔG, the slope of G";
/// Faraday's constant, the charge of a mole of electrons.
const FARADAY: Q<CoulombPerMole> = Q::new(crate::FARADAY);

static LAW: crate::law::Law = crate::law::Law::new("free-energy");

/// Free energy's own law for a cell, as a law called: the free energy a mole of reaction gives
/// up as its `n` electrons go round a cell at the voltage `e`, ΔG = −nFE.
pub fn cell_free_energy(n: f64, e: Q<Volt>) -> Q<KilojoulePerMole> {
    LAW.gives((FARADAY * e * -n).to())
}
/// The size ΔG swings within near balance, kJ/mol (it crosses 0 there).
const SWING: Q<KilojoulePerMole> = Q::new(1.);

/// Which way a reaction runs: ΔG, the free energy's slope, against the events counted each way.
#[derive(Clone)]
pub struct Direction {
    pub eq: Equilibrium,
    /// Net forward events a second (a running mean), the same running mean of mass action's
    /// net rate (so both carry the same lag), and the fired counts last read.
    pub net: Q<MicromolarPerSecond>,
    pub law_net: Q<MicromolarPerSecond>,
    pub last: (u64, u64),
    pub trace: Tape,
    pub pushes: u32,
    /// Whether the mixture's entropy is in its free energy (taken away: G is its energy alone).
    pub entropy: bool,
}

impl Direction {
    pub fn new(seed: u64) -> Self {
        Self {
            eq: Equilibrium::new(seed),
            net: UM_S * 0.,
            law_net: UM_S * 0.,
            last: (0, 0),
            trace: Tape::new(600),
            pushes: 0,
            entropy: true,
        }
    }
    /// ΔG as the model has it, kJ/mol: the free energy's slope at the state now, a molecule of
    /// C more made less one fewer, in RT a mole.
    pub fn slope_g(&self) -> f64 {
        let c = self.eq.m.count(2) as f64;
        crate::phys::R * self.eq.kelvin.value() * (self.g(c + 0.5) - self.g(c - 0.5))
    }
    /// ΔG = RT ln(Q/K), kJ/mol, worked apart from the counts now: the law the slope is set
    /// against.
    pub fn delta_g(&self) -> f64 {
        let q = self.eq.quotient().max(1e-12);
        crate::phys::R * self.eq.kelvin.value() * (q / self.eq.constant()).ln()
    }
    /// Free energy against the C made (µM) at the totals now, over RT (molecules × the
    /// natural log of concentrations in µM, less C's share of ln K), and the state now:
    /// its slope at any point is ln(Q/K) a molecule, so ΔG = RT ln(Q/K) a mole.
    pub fn g_curve(&self) -> (Vec<[f64; 2]>, [f64; 2]) {
        let n = |i: usize| self.eq.m.count(i) as f64;
        let most = (n(0) + n(2)).min(n(1) + n(2)).max(1.);
        let pts = (0..=120)
            .map(|i| {
                let c = most * (0.002 + 0.996 * f64::from(i) / 120.);
                [c / PER_MICROMOLAR, self.g(c)]
            })
            .collect();
        (pts, [n(2) / PER_MICROMOLAR, self.g(n(2))])
    }
    /// G over RT with `c` molecules of C made, at the totals now, by Helmholtz's law
    /// G = U − T·S: U, C's standard free energy, −RT ln K for each molecule made; S, the
    /// mixture's, −R times each kind's molecules times the logarithm of its concentration in µM
    /// less one; each logarithm by the logarithm's own law (a mole of each molecule counted).
    pub fn g(&self, c: f64) -> f64 {
        let n = |i: usize| self.eq.m.count(i) as f64;
        let (ta, tb) = (n(0) + n(2), n(1) + n(2));
        let f = |x: f64| {
            if x > 0. {
                x * (ln(x / PER_MICROMOLAR) - 1.)
            } else {
                0.
            }
        };
        let rt = crate::phys::R * self.eq.kelvin.value();
        let u = KJ_MOL * (-c * rt * ln(self.eq.constant().max(1e-12)));
        let mixing = if self.entropy {
            f(ta - c) + f(tb - c) + f(c)
        } else {
            0.
        };
        free_energy_of(u, self.eq.kelvin, GAS * -mixing).value() / rt
    }
    /// Mass action's net forward rate from the counts now, µM/s.
    pub fn net_law(&self) -> f64 {
        let c = |i: usize| self.eq.m.count(i) as f64 / PER_MICROMOLAR;
        self.eq.kf() * c(0) * c(1) - self.eq.kr.value() * c(2)
    }
    /// The events counted since the time `before`: the net forward rate, a running mean (and
    /// the law's net rate over the step, from `was` at its start to now, in the same running
    /// mean), and ΔG on the record; nothing over a step of no time.
    pub fn tally(&mut self, before: f64, was: f64) {
        let span = self.eq.m.e.time - before;
        if span.is_nan() || span <= 0. {
            return;
        }
        let f = |i: usize| self.eq.m.e.fired.get(i).copied().unwrap_or(0);
        let (fw, bw) = (f(0), f(1));
        let now = (fw.saturating_sub(self.last.0) as f64 - bw.saturating_sub(self.last.1) as f64)
            / PER_MICROMOLAR
            / span;
        self.last = (fw, bw);
        let k = exp(-span / 0.5);
        self.net = self.net * k + UM_S * (now * (1. - k));
        self.law_net = self.law_net * k + UM_S * ((was + self.net_law()) / 2. * (1. - k));
        self.trace.push_timed([self.eq.m.e.time, self.slope_g()]);
    }
}

impl Model for Direction {
    fn set(&mut self, values: &[f64]) {
        self.eq.set(values);
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.entropy = on,
            // The reaction's backward step, its own switch.
            1 => self.eq.switch(0, on),
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let (before, was) = (self.eq.m.e.time, self.net_law());
        self.eq.step(dt);
        self.tally(before, was);
    }
    fn observables(&self) -> Vec<Observable> {
        let net = Row::new("net forward", self.net);
        vec![
            Row::new(SLOPE, KJ_MOL * self.slope_g())
                .against(KJ_MOL * self.delta_g())
                .sized(SWING)
                .row(),
            // Near balance both are noise about zero: the law's rate is shown once it is off balance.
            if self.net_law().abs() > 0.05 && !self.eq.drained {
                // No reaction counted yet: no rate measured.
                net.against(self.law_net)
                    .row()
                    .waiting_if(self.last == (0, 0))
            } else {
                net.row()
            },
            if self.eq.drained {
                Row::new("Q", PER_UM * self.eq.quotient()).row()
            } else {
                self.eq.quotient_row()
            },
        ]
    }
    /// The reacting flask, the way it runs as counted (an arrow as long as the net rate),
    /// and the free energy against how much C is made, its slope at the state now ΔG.
    /// The free energy as a landscape: G against C made at the totals now, filled below, the
    /// state now a ball on it with the tangent there (slope ΔG), the least marked where Q = K,
    /// and the way the mixture runs as counted (an arrow as long as the net rate); the stoppered
    /// flask it describes small beside it.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Shape, bench, reacting};
        use crate::kit::{glow_path, pen};
        bench(stage, 0.04, 1.56, 0.9);
        let (pts, now) = self.g_curve();
        let (lo, hi) = pts
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        let c_max = pts.last().map_or(1., |p| p[0]).max(1e-9);
        let (x0, x1, y0, y1) = (0.1f32, 1.06f32, 0.2f32, 0.8f32);
        let at = |p: [f64; 2]| {
            [
                x0 + (x1 - x0) * (p[0] / c_max) as f32,
                y1 - (y1 - y0) * ((p[1] - lo) / (hi - lo).max(1e-9)) as f32,
            ]
        };
        let line: Vec<[f32; 2]> = pts.iter().map(|p| at(*p)).collect();
        // The valley filled below the curve, then the curve.
        for w in line.windows(2) {
            if let [a, b] = w {
                stage.rect(
                    [a[0], a[1].min(b[1])],
                    [b[0], y1 + 0.02],
                    0.,
                    ink::VIOLET,
                    0.12,
                    0.,
                );
            }
        }
        stage.line(
            [x0, y1 + 0.02],
            [x1, y1 + 0.02],
            pen::FINE,
            ink::DIM,
            0.8,
            0.,
        );
        glow_path(stage, &line, pen::BOLD, ink::VIOLET, 1.);
        // The least: where Q = K.
        if let Some(least) = pts.iter().min_by(|a, b| a[1].total_cmp(&b[1])) {
            let p = at(*least);
            stage.line(
                [p[0], p[1]],
                [p[0], y1 + 0.02],
                pen::FINE,
                ink::GREEN,
                0.7,
                0.,
            );
            stage.tag([p[0], y1 + 0.055], "Q = K", ink::GREEN, Anchor::Middle);
        }
        // The state now, the tangent there, and the way it runs.
        let slope = self.slope_g() / (crate::phys::R * self.eq.kelvin.value());
        let span = c_max * 0.1;
        let a = at([now[0] - span, now[1] - slope * span * PER_MICROMOLAR]);
        let b = at([now[0] + span, now[1] + slope * span * PER_MICROMOLAR]);
        stage.line(a, b, pen::FINE, ink::GOLD, 0.9, 0.3);
        let p = at(now);
        crate::kit::ball(stage, [p[0], p[1] - 0.022], 0.02, ink::GOLD, 0.8);
        let len = (self.net.value() / 0.3).clamp(-1., 1.) as f32 * 0.12;
        if len.abs() > 0.005 {
            stage.arrow(
                [p[0], p[1] - 0.07],
                [p[0] + len, p[1] - 0.07],
                0.005,
                ink::GOLD,
                1.,
                1.2,
            );
        }
        stage.tag(
            [x0, 0.1],
            format!("slope ΔG {} kJ/mol", crate::signed(self.slope_g())),
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag(
            [x0, 0.06],
            "free energy G against C made",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag([x0, y1 + 0.055], "all A + B", ink::MUTED, Anchor::Start);
        stage.tag([x1, y1 + 0.055], "all C", ink::MUTED, Anchor::End);
        // The flask it describes, small beside the landscape.
        let mut f = Flask::new(Shape::Conical, [1.33, 0.9], 0.36, 0.3);
        f.stopper = true;
        f.tint = ink::GREEN;
        f.strength = self.eq.made() as f32;
        f.draw_liquid(stage);
        let kinds = reacting(&self.eq.m, super::equilibrium::EQ_PER);
        f.draw_molecules(stage, &kinds, 0.0055);
        let flashes = self.eq.flashes();
        f.draw_flashes(
            stage,
            &kinds,
            &flashes,
            self.eq.flash_per(),
            0.0055,
            super::bench::FLASH_FRAMES,
        );
        f.draw_glass(stage);
        stage.tag([1.33, 0.44], "A + B ⇌ C", ink::INK, Anchor::Middle);
        self.eq.legend_at(stage, [1.14, 0.1]);
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.eq.m.e.time.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Second>(),
            y: Axis::new("ΔG", -4., 4.).of::<crate::units::KilojoulePerMole>(),
            series: vec![
                Series::measured("ΔG", Trace::Line, pts, ink::GOLD),
                Series::theory("equilibrium", Trace::Level, vec![[t0, 0.]]),
            ],
        }
    }
    /// One push forward (more A), the next backward (more C).
    fn poke(&mut self) {
        if self.pushes.is_multiple_of(2) {
            self.eq.m.add(0, 600);
        } else {
            self.eq.m.add(2, 600);
        }
        self.pushes += 1;
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.33, 0.78])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("equilibrium", &self.eq)]
    }
    crate::inside!(eq);
}

pub const DIRECTION: crate::Lens = crate::Lens {
    scale: Some(-9),
    formula: Some("free-energy-quotient"),
    switches: &[
        Switch::part("the mixture's entropy", "helmholtz", &[SLOPE]),
        Switch::term("the backward step", &["Q"]).after(40.),
    ],
    params: EQ_PARAMS,
    inside: &[crate::Inside::new("equilibrium", 0, &["Q"]).after(40.)],
    poke: Some("Push it off balance"),
    ..super::spine::lens_of("free-energy", "5E", |seed| Box::new(Direction::new(seed)))
};

#[cfg(test)]
mod direction_tests {
    use super::*;

    #[test]
    fn a_cell_gives_up_n_f_e_a_mole() {
        // The Daniell cell: two electrons a zinc, 1.10 V, about −212 kJ/mol.
        let g = cell_free_energy(2., Q::new(1.10));
        let law = -2. * crate::FARADAY * 1.10 / 1000.;
        assert!((g.value() - law).abs() < 1e-9, "{}", g.value());
        assert!((g.value() + 212.3).abs() < 0.1);
    }

    #[test]
    fn it_runs_the_way_the_sign_of_delta_g_says() {
        let mut d = Direction::new(7);
        for _ in 0..300 {
            d.step(crate::dt!(0.05));
        }
        d.poke();
        assert!(d.delta_g() < -0.5, "{}", d.delta_g());
        let mut forward = 0.;
        for _ in 0..10 {
            d.step(crate::dt!(0.05));
            forward += d.net.value();
        }
        assert!(forward > 0.);
        for _ in 0..300 {
            d.step(crate::dt!(0.05));
        }
        assert!(d.delta_g().abs() < 0.6, "{}", d.delta_g());
        d.poke();
        assert!(d.delta_g() > 0.5);
        let mut back = 0.;
        for _ in 0..10 {
            d.step(crate::dt!(0.05));
            back += d.net.value();
        }
        assert!(back < 0.);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_free_energy_curve_slopes_as_delta_g_at_the_state_now_and_is_least_at_k() {
        let mut d = Direction::new(4);
        d.poke();
        d.step(crate::dt!(0.05));
        let (pts, now) = d.g_curve();
        // The slope a molecule at the state now.
        let c = now[0] * PER_MICROMOLAR;
        let slope = d.g(c + 0.5) - d.g(c - 0.5);
        let law = d.delta_g() / (crate::phys::R * d.eq.kelvin.value());
        assert!((slope - law).abs() < 1e-3, "{slope} {law}");
        // Its least is where Q would be K.
        let least = pts
            .iter()
            .min_by(|x, y| x[1].total_cmp(&y[1]))
            .copied()
            .unwrap_or_default();
        let n = |i: usize| d.eq.m.count(i) as f64 / PER_MICROMOLAR;
        let (ta, tb) = (n(0) + n(2), n(1) + n(2));
        let q = least[0] / ((ta - least[0]) * (tb - least[0]));
        assert!((q / d.eq.constant() - 1.).abs() < 0.1, "{q}");
    }

    #[test]
    fn the_landscape_writes_the_models_delta_g() {
        let mut d = Direction::new(4);
        d.poke();
        d.step(crate::dt!(0.05));
        let mut stage = Stage::default();
        d.draw(&mut stage);
        let want = format!("slope ΔG {} kJ/mol", crate::signed(d.slope_g()));
        assert!(stage.tags.iter().any(|t| t.text == want), "{want}");
    }
}
