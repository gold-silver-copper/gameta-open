use crate::Switch;
use crate::math::TwoState;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// An amino acid's two groups, each a crowd of the same group on many molecules hopping
/// between holding a proton and giving it up, at rates set by the pH and the group's pKa.
#[derive(Clone)]
pub struct AminoAcid {
    /// The carboxyl groups (on: given up, charge −1) and the amino groups (on: given up,
    /// charge 0; holding, +1).
    pub carboxyl: TwoState,
    pub amino: TwoState,
    pub pka: [f64; 2],
    pub ph: f64,
    /// The pH sweeps from 1 to 13 and back; off, it stays where the slider puts it.
    pub sweeping: bool,
    pub rising: bool,
    pub on: [bool; 2],
    pub charge: Tape,
    /// The net charge, a running mean; the law's, through the same running mean (so the
    /// sweeping pH's lag is the same in both).
    pub mean: f64,
    pub law_mean: f64,
    pub target: f64,
}

pub const AMINO_PARAMS: &[Param] = &[
    Param::new("pKa of the carboxyl", 1.5, 4.5, 2.34),
    Param::new("pKa of the amino group", 8., 11., 9.6),
    Param::new("pH", 1., 13., 7.),
];
pub(crate) const MOLECULES: u64 = 400;
/// The faster of a group's two hops, a second.
pub const HOPS: f64 = 30.;

impl AminoAcid {
    pub fn new(seed: u64) -> Self {
        let mut carboxyl = TwoState::new(seed);
        let mut amino = TwoState::new(seed ^ 77);
        for g in [&mut carboxyl, &mut amino] {
            g.held = true;
            g.n = MOLECULES;
            g.e.refill(&[MOLECULES, 0]);
        }
        let mut a = Self {
            carboxyl,
            amino,
            pka: [2.34, 9.6],
            ph: 1.,
            sweeping: true,
            rising: true,
            on: [true; 2],
            charge: Tape::new(1200),
            mean: 1.,
            law_mean: 1.,
            target: 7.,
        };
        a.rates();
        a
    }
    /// Each group's hop rates at this pH: giving up over taking back is 10^(pH − pKa).
    pub fn rates(&mut self) {
        for (g, pka) in [
            (&mut self.carboxyl, self.pka[0]),
            (&mut self.amino, self.pka[1]),
        ] {
            let r = 10f64.powf(self.ph - pka);
            let (give, take) = if r >= 1. {
                (HOPS, HOPS / r)
            } else {
                (HOPS * r, HOPS)
            };
            g.e.set_rate(0, give);
            g.e.set_rate(1, take);
        }
    }
    /// Charge a molecule carries on average, now, from the counts.
    pub fn net(&self) -> f64 {
        let n = MOLECULES as f64;
        let minus = if self.on[0] {
            self.carboxyl.e.count(1) as f64 / n
        } else {
            0.
        };
        let plus = if self.on[1] {
            self.amino.e.count(0) as f64 / n
        } else {
            0.
        };
        plus - minus
    }
    /// The law for the whole molecule, both groups: each group's share given up is
    /// 1 / (1 + 10^(pKa − pH)) (Henderson-Hasselbalch).
    pub fn law(&self, ph: f64) -> f64 {
        let [minus, given] = self.pka.map(|pka| 1. / (1. + 10f64.powf(pka - ph)));
        1. - given - minus
    }
    /// The chance spread of the measured charge: each group's count is binomial.
    pub fn spread(&self, ph: f64) -> f64 {
        let n = MOLECULES as f64;
        self.pka
            .map(|pka| {
                let f = 1. / (1. + 10f64.powf(pka - ph));
                f * (1. - f) / n
            })
            .iter()
            .sum::<f64>()
            .sqrt()
    }
    /// Where the law's charge is nothing: halfway between the two pKa.
    pub fn isoelectric(&self) -> f64 {
        (self.pka[0] + self.pka[1]) / 2.
    }
    /// Where the measured charge crossed nothing on the sweep.
    pub fn crossed(&self) -> Option<f64> {
        let pts = self.charge.to_vec();
        pts.windows(2).rev().find_map(|w| match w {
            [a, b] if (a[1] > 0.) != (b[1] > 0.) && (b[0] - a[0]).abs() > 1e-9 => {
                Some(a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]))
            }
            _ => None,
        })
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.sweeping {
            let d = dt.s() * 0.8;
            self.ph += if self.rising { d } else { -d };
            if self.ph >= 13. {
                self.rising = false;
            } else if self.ph <= 1. {
                self.rising = true;
            }
            self.ph = self.ph.clamp(1., 13.);
        } else {
            self.ph += (self.target - self.ph) * (1. - (-dt.s() * 4.).exp());
        }
        self.rates();
        for g in [&mut self.carboxyl, &mut self.amino] {
            g.e.advance(dt, 200_000);
        }
        let k = (-dt.s() / 0.15).exp();
        self.mean = self.mean * k + self.net() * (1. - k);
        self.law_mean = self.law_mean * k + self.law(self.ph) * (1. - k);
        if self.sweeping {
            if self.rising && self.ph <= 1. + 1e-9 {
                self.charge.clear();
            }
            self.charge.push_timed([self.ph, self.mean]);
        }
    }
}

impl Model for AminoAcid {
    fn set(&mut self, values: &[f64]) {
        let [pka @ .., ph]: [f64; 3] = crate::kit::read(values, AMINO_PARAMS);
        if pka != self.pka {
            self.pka = pka;
            self.charge.clear();
        }
        if ph != self.target {
            self.target = ph;
            self.sweeping = false;
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if let Some(s) = self.on.get_mut(index).filter(|s| **s != on) {
            *s = on;
            self.charge.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Observable::new("pH", self.ph),
            Observable::new("charge a molecule", self.mean)
                .of::<ElementaryCharge>()
                .against(self.law_mean)
                .spread(self.spread(self.ph)),
        ];
        if let Some(x) = self.crossed() {
            out.push(Observable::new("no charge at pH", x).against(self.isoelectric()));
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Molecules in a grid: each a short backbone, its carboxyl end (right) ringed red
        // when given up (−), its amino end (left) lit blue when holding a proton (+).
        let n = 120usize;
        let (cols, x0, y0) = (12usize, 0.12f32, 0.14f32);
        let (dx, dy) = (0.115f32, 0.072f32);
        let given = |g: &TwoState, i: usize| {
            let on = g.e.count(1) as usize * n / MOLECULES as usize;
            (i * 7919 + 13) % n < on
        };
        for i in 0..n {
            let at = [x0 + (i % cols) as f32 * dx, y0 + (i / cols) as f32 * dy];
            stage.line(
                [at[0], at[1]],
                [at[0] + 0.06, at[1]],
                0.003,
                ink::MUTED,
                0.8,
                0.,
            );
            if self.on[1] && !given(&self.amino, (i * 31) % n) {
                stage.disc([at[0] - 0.006, at[1]], 0.011, ink::COOL, 1., 0.7);
            } else {
                stage.disc([at[0] - 0.006, at[1]], 0.007, ink::DIM, 0.8, 0.);
            }
            if self.on[0] && given(&self.carboxyl, i) {
                stage.disc([at[0] + 0.066, at[1]], 0.011, ink::HOT, 1., 0.7);
            } else {
                stage.disc([at[0] + 0.066, at[1]], 0.007, ink::DIM, 0.8, 0.);
            }
        }
        // The pH, as a bar across the bottom from 1 to 13.
        let x = |ph: f64| 0.12 + 1.36 * ((ph - 1.) / 12.) as f32;
        stage.line([x(1.), 0.92], [x(13.), 0.92], 0.004, ink::DIM, 1., 0.);
        for (pka, c) in [(self.pka[0], ink::HOT), (self.pka[1], ink::COOL)] {
            stage.line([x(pka), 0.9], [x(pka), 0.94], 0.002, c, 1., 0.3);
        }
        stage.disc([x(self.ph), 0.92], 0.014, ink::INK, 1., 0.8);
        stage.tag(
            [x(self.ph), 0.86],
            format!("pH {}", crate::short(self.ph)),
            ink::INK,
            Anchor::Middle,
        );
        stage.tag(
            [0.12, 0.07],
            "blue: amino end holding H⁺ (+) · red: carboxyl end given up (−)",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("pH", 1., 13.),
            y: Axis::new("charge a molecule", -1.1, 1.1).of::<crate::units::ElementaryCharge>(),
            series: vec![
                Series::measured("counted", Trace::Line, self.charge.to_vec(), ink::GREEN),
                Series::law("from each pKa", 1., 13., 120, |p| self.law(p)),
                Series::theory("no charge", Trace::Level, vec![[1., 0.]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.sweeping = true;
        self.rising = true;
        self.ph = 1.;
        self.charge.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.25, 0.15]), Some([0.12, 0.15])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("two-state", &self.carboxyl), ("two-state", &self.amino)]
    }
    /// Every molecule in three dimensions, its carboxyl given up (COO⁻) and its amino group
    /// holding a proton (NH₃⁺) as many times as each group's crowd counts, the two groups
    /// drawn in two different fixed orders; the pH scale with the pH and both pKa.
    /// `D(16 + i)`: 1 for COO⁻, plus 2 for NH₃⁺.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "amino",
            View {
                at: [0., 0., 1.45],
                distance: 3.0,
                yaw: 0.1,
                pitch: 0.62,
            },
        );
        let n = MOLECULES as usize;
        s.put(0, n as f32);
        s.put(1, self.ph as f32);
        s.put(2, self.pka[0] as f32);
        s.put(3, self.pka[1] as f32);
        s.put(4, if self.on[0] { 1. } else { 0. });
        s.put(5, if self.on[1] { 1. } else { 0. });
        let mut state = vec![0u8; n];
        let given = self.carboxyl.e.count(1) as usize;
        let holding = n - (self.amino.e.count(1) as usize).min(n);
        for k in 0..given.min(n) {
            if let Some(x) = state.get_mut(crate::solid::scattered(k, n)) {
                *x |= 1;
            }
        }
        for k in 0..holding {
            if let Some(x) = state.get_mut(n - 1 - crate::solid::scattered(k, n)) {
                *x |= 2;
            }
        }
        for (i, v) in state.iter().enumerate() {
            s.put(AM_SLOTS + i, f32::from(*v));
        }
        s.key(&[
            (format!("{given} COO⁻"), ink::COOL),
            (format!("{holding} NH₃⁺"), ink::HOT),
            (format!("pH {}", crate::short(self.ph)), ink::INK),
        ]);
        s.spots = vec![Some([0.6, 0.06, 1.2]), Some([-0.4, 0.06, 1.2])];
        Some(s)
    }
}

/// Where the amino acid scene reads each molecule.
pub const AM_SLOTS: usize = 16;

pub const AMINO: Lens = Lens {
    scale: Some(-9),
    built_from: &["two-state"],
    formula: Some("henderson-hasselbalch"),
    params: AMINO_PARAMS,
    switches: &[
        Switch::part("the carboxyl group", "two-state", &["charge a molecule"]),
        Switch::part("the amino group", "two-state", &["no charge at pH"]),
    ],
    poke: Some("Sweep the pH"),
    ..Lens::new(
        "amino-acid",
        "An amino acid's charge",
        crate::Level::Biology,
        "1A",
        |seed| Box::new(AminoAcid::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_molecules_carry_the_charges_the_two_groups_count() {
        let mut a = AminoAcid::new(5);
        for _ in 0..100 {
            a.step(crate::dt!(0.05));
            let s = a.solid().unwrap();
            let st = s.data.get(AM_SLOTS..).unwrap_or(&[]);
            assert_eq!(st.len(), MOLECULES as usize);
            let coo = st.iter().filter(|v| (**v as u8) & 1 == 1).count() as u64;
            let nh3 = st.iter().filter(|v| (**v as u8) & 2 == 2).count() as u64;
            assert_eq!(coo, a.carboxyl.e.count(1));
            assert_eq!(nh3, MOLECULES - a.amino.e.count(1));
            assert_eq!(s.data.get(1).copied(), Some(a.ph as f32));
        }
    }
    #[test]
    fn while_the_ph_sweeps_the_charge_keeps_to_the_law_seen_through_the_same_mean() {
        let mut a = AminoAcid::new(4);
        let mut worst: f64 = 0.;
        for k in 0..800 {
            a.step(crate::dt!(0.05));
            if k > 40 {
                worst = worst.max((a.mean - a.law_mean).abs() / a.spread(a.ph).max(0.01));
            }
        }
        assert!(worst < 3., "{worst}");
        // Without the carboxyl the molecule is never negative: the law of the whole one misses.
        let mut b = AminoAcid::new(4);
        b.switch(0, false);
        for _ in 0..400 {
            b.step(crate::dt!(0.05));
        }
        assert!(
            (b.mean - b.law_mean).abs() > 0.5,
            "{} {}",
            b.mean,
            b.law_mean
        );
    }
    #[test]
    fn the_charge_follows_each_pka_and_vanishes_halfway_between() {
        let mut a = AminoAcid::new(4);
        a.sweeping = false;
        for (ph, want) in [(1., 0.96), (6., 0.), (12., -1.)] {
            a.target = ph;
            a.ph = ph;
            for _ in 0..200 {
                a.advance(crate::dt!(0.02));
            }
            assert!(
                (a.mean - a.law(ph)).abs() < 0.08,
                "pH {ph}: {} {}",
                a.mean,
                a.law(ph)
            );
            assert!((a.law(ph) - want).abs() < 0.05);
        }
        assert!(a.law(a.isoelectric()).abs() < 1e-9);
        let mut s = AminoAcid::new(5);
        s.poke();
        for _ in 0..800 {
            s.advance(crate::dt!(0.02));
        }
        let x = s.crossed().unwrap_or(0.);
        assert!((x - s.isoelectric()).abs() < 0.6, "{x}");
    }
}
