//! Isoelectric focusing: a gel whose pH rises from one end to the other, cut into slices,
//! each slice running the amino acid lens's very model at its own pH. A molecule in a
//! slice is pushed along the field by the charge counted there (toward the − end when
//! positive), and kicked about at random. Where the charge counted is nothing, the push
//! stops: the molecules gather at the isoelectric point, halfway between the two pKa.
//! Take the field away and they only spread.

use crate::Switch;
use crate::bio::amino_acid::AminoAcid;
use crate::units::*;
use crate::{Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

#[derive(Clone)]
pub struct Focus {
    /// One amino acid model a slice, each at its slice's pH.
    pub slices: Vec<AminoAcid>,
    /// Each molecule's place along the gel, cm.
    pub at: Vec<f64>,
    pub pka: [f64; 2],
    /// Drift at a whole charge, cm/s.
    pub drift: f64,
    pub field: bool,
    /// The molecules' mean pH, a running mean.
    pub mean: f64,
    pub dice: Dice,
}

pub const FOCUS_PARAMS: &[Param] = &[
    Param::new("pKa of the carboxyl", 1.5, 4.5, 2.34),
    Param::new("pKa of the amino group", 8., 11., 9.6),
    Param::new("drift at a whole charge", 1., 100., 40.)
        .of::<CentimetrePerSecond>()
        .log(),
];
/// The gel's length, cm, its pH at each end, and its slices.
pub const GEL: f64 = 10.;
pub const PH: [f64; 2] = [2., 12.];
pub const SLICES: usize = 20;
pub(crate) const MOLECULES: usize = 300;
/// The kicks' spread, cm²/s (a diffusion coefficient, D: a mean square step of 2D a second).
pub const KICKS: f64 = 0.01;

impl Focus {
    pub fn new(seed: u64) -> Self {
        let slices = (0..SLICES)
            .map(|j| {
                let mut a = AminoAcid::new(seed ^ (j as u64 * 0x9e37));
                let ph = Self::ph_of_slice(j);
                a.set(&[2.34, 9.6, ph]);
                a.ph = ph;
                a
            })
            .collect();
        let mut dice = Dice::new(seed ^ 0xf0c5);
        let at = (0..MOLECULES).map(|_| dice.range(0., GEL)).collect();
        Self {
            slices,
            at,
            pka: [2.34, 9.6],
            drift: 40.,
            field: true,
            mean: 7.,
            dice,
        }
    }
    pub fn ph_of_slice(j: usize) -> f64 {
        Self::ph_at((j as f64 + 0.5) * GEL / SLICES as f64)
    }
    /// The gel's pH at a place, cm.
    pub fn ph_at(x: f64) -> f64 {
        PH[0] + (PH[1] - PH[0]) * x / GEL
    }
    pub fn slice(x: f64) -> usize {
        ((x / GEL * SLICES as f64).floor().max(0.) as usize).min(SLICES - 1)
    }
    /// The law: the isoelectric point, halfway between the two pKa.
    pub fn law(&self) -> f64 {
        (self.pka[0] + self.pka[1]) / 2.
    }
    /// The molecules' mean pH, now.
    pub fn mean_now(&self) -> f64 {
        self.at.iter().map(|x| Self::ph_at(*x)).sum::<f64>() / self.at.len().max(1) as f64
    }
    /// How widely they lie, in pH: the standard deviation of their places' pH.
    pub fn spread(&self) -> f64 {
        let m = self.mean_now();
        let n = self.at.len().max(1) as f64;
        (self
            .at
            .iter()
            .map(|x| (Self::ph_at(*x) - m).powi(2))
            .sum::<f64>()
            / n)
            .sqrt()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        // A group taken away in the middle slice (the one the gel's part stands for) is taken
        // away in every slice.
        if let Some(on) = self.slices.get(SLICES / 2).map(|s| s.on) {
            for s in &mut self.slices {
                for (i, &o) in on.iter().enumerate() {
                    if s.on.get(i) != Some(&o) {
                        s.switch(i, o);
                    }
                }
            }
        }
        for s in &mut self.slices {
            s.advance(dt);
        }
        let charge: Vec<f64> = self.slices.iter().map(AminoAcid::net).collect();
        let kick = (2. * KICKS * dt.s()).sqrt();
        for x in &mut self.at {
            // A positive molecule goes toward the − end, here the basic end (larger x).
            let q = charge.get(Self::slice(*x)).copied().unwrap_or(0.);
            let push = if self.field {
                self.drift * q * dt.s()
            } else {
                0.
            };
            let mut y = *x + push + kick * self.dice.normal();
            // The gel's ends hold them: a molecule reaching one is turned back.
            if y < 0. {
                y = -y;
            }
            if y > GEL {
                y = 2. * GEL - y;
            }
            *x = y.clamp(0., GEL);
        }
        let k = (-dt.s() / 2.).exp();
        self.mean = self.mean * k + self.mean_now() * (1. - k);
    }
}

impl Model for Focus {
    fn set(&mut self, values: &[f64]) {
        let [pka @ .., drift]: [f64; 3] = crate::kit::read(values, FOCUS_PARAMS);
        self.drift = drift;
        if pka != self.pka {
            self.pka = pka;
            for (j, s) in self.slices.iter_mut().enumerate() {
                s.set(&[pka[0], pka[1], Self::ph_of_slice(j)]);
            }
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.field = on;
        }
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        if at == 0 {
            self.slices.get_mut(SLICES / 2).map(|s| s as &mut dyn Model)
        } else {
            None
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Switch)
    }
    // A group taken away in one slice is taken away in every slice.
    fn changed_inside(&mut self, _: usize, rest: &[usize], change: crate::Change<'_>) {
        for s in &mut self.slices {
            crate::change_inside(s, rest, change);
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("where they gather (mean pH)", self.mean).against(self.law()),
            Observable::new("their spread (pH)", self.spread()),
            Observable::new("molecules", self.at.len() as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The gel, coloured by its pH; the molecules in it; its two electrodes.
        let (x0, x1, y0, y1) = (0.2f32, 1.4f32, 0.3f32, 0.66f32);
        let w = (x1 - x0) / SLICES as f32;
        for j in 0..SLICES {
            let t = j as f32 / (SLICES - 1) as f32;
            let a = x0 + j as f32 * w;
            stage.rect([a, y0], [a + w, y1], 0., ink::heat(1. - t), 0.18, 0.);
        }
        stage.rect([x0, y0], [x1, y1], 0.01, ink::WALL, 0.25, 0.);
        let gx = |x: f64| x0 + (x1 - x0) * (x / GEL) as f32;
        for (i, x) in self.at.iter().enumerate() {
            let h = ((i * 7919 + 5) % 1000) as f32 / 1000.;
            stage.disc(
                [gx(*x), y0 + 0.02 + (y1 - y0 - 0.04) * h],
                0.007,
                ink::INK,
                0.95,
                0.6,
            );
        }
        stage.rect([x0 - 0.06, y0], [x0 - 0.03, y1], 0.01, ink::HOT, 0.9, 0.4);
        stage.rect([x1 + 0.03, y0], [x1 + 0.06, y1], 0.01, ink::COOL, 0.9, 0.4);
        stage.tag([x0 - 0.045, y0 - 0.05], "+", ink::HOT, Anchor::Middle);
        stage.tag([x1 + 0.045, y0 - 0.05], "−", ink::COOL, Anchor::Middle);
        // The pH along the gel, every two.
        let mut ph = PH[0];
        while ph <= PH[1] + 1e-9 {
            let x = gx((ph - PH[0]) / (PH[1] - PH[0]) * GEL);
            stage.line([x, y1 + 0.01], [x, y1 + 0.03], 0.002, ink::MUTED, 1., 0.);
            stage.tag([x, y1 + 0.07], crate::short(ph), ink::MUTED, Anchor::Middle);
            ph += 2.;
        }
        stage.tag(
            [x0, y1 + 0.13],
            "pH along the gel (10 cm)",
            ink::MUTED,
            Anchor::Start,
        );
        // The law's place, above the gel.
        let lx = gx((self.law() - PH[0]) / (PH[1] - PH[0]) * GEL);
        stage.line([lx, y0 - 0.06], [lx, y0 - 0.01], 0.003, ink::GOLD, 1., 0.4);
        stage.tag(
            [lx, y0 - 0.1],
            format!("halfway between the pKa: {}", crate::short(self.law())),
            ink::GOLD,
            Anchor::Middle,
        );
        stage.tag(
            [0.12, 0.08],
            if self.field {
                "each slice: the amino acid lens at its pH"
            } else {
                "no field: kicks only"
            },
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let mut bins = [0f64; SLICES];
        for x in &self.at {
            if let Some(b) = bins.get_mut(Self::slice(*x)) {
                *b += 1.;
            }
        }
        let n = self.at.len().max(1) as f64;
        let bars: Vec<[f64; 2]> = bins
            .iter()
            .enumerate()
            .map(|(j, c)| [Self::ph_of_slice(j), c / n])
            .collect();
        let top = bars.iter().map(|b| b[1]).fold(0.1, f64::max) * 1.2;
        Plot {
            x: Axis::new("pH", PH[0], PH[1]),
            y: Axis::new("share of the molecules", 0., top),
            series: vec![
                Series::measured("molecules", Trace::Bars, bars, ink::PINK),
                Series::measured("their mean", Trace::Rule, vec![[self.mean, 0.]], ink::PINK),
                Series::theory("the law", Trace::Rule, vec![[self.law(), 0.]]),
            ],
        }
    }
    fn poke(&mut self) {
        for x in &mut self.at {
            *x = self.dice.range(0., GEL);
        }
        self.mean = self.mean_now();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        // Every slice is the same lens at its own pH; the one at the gel's middle stands
        // for them.
        self.slices
            .get(SLICES / 2)
            .map(|s| vec![("amino-acid", s as &dyn Model)])
            .unwrap_or_default()
    }
    /// The gel strip in its tray, coloured by its pH, every molecule at its place along it,
    /// the electrodes lit while the field is on. `D(0)` the molecules, `D(1)` 1 with the
    /// field, `D(16 + i)` molecule i's place over the gel's length.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "gel",
            View {
                at: [0., 0., 0.],
                distance: 4.2,
                yaw: 0.,
                pitch: 0.75,
            },
        );
        s.put(0, self.at.len() as f32);
        s.put(1, if self.field { 1. } else { 0. });
        for (i, x) in self.at.iter().enumerate() {
            s.put(16 + i, (x / GEL) as f32);
        }
        let x = |ph: f64| (((ph - PH[0]) / (PH[1] - PH[0]) - 0.5) * 4.4) as f32;
        s.label(
            [x(PH[0]), 0.1, 0.45],
            format!("pH {}", crate::short(PH[0])),
            ink::MUTED,
        );
        s.label(
            [x(PH[1]), 0.1, 0.45],
            format!("pH {}", crate::short(PH[1])),
            ink::MUTED,
        );
        s.label([-2.38, 0.12, -0.5], "+", ink::HOT);
        s.label([2.38, 0.12, -0.5], "−", ink::COOL);
        s.label(
            [x(self.law()), 0.1, -0.4],
            format!("pI {}", crate::short(self.law())),
            ink::GOLD,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "{} molecules, mean pH {}",
                self.at.len(),
                crate::short(self.mean_now())
            ),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.03, 0.])];
        Some(s)
    }
}

pub const FOCUS: Lens = Lens {
    scale: Some(-2),
    built_from: &["amino-acid"],
    params: FOCUS_PARAMS,
    switches: &[Switch::term("the field", &["where they gather (mean pH)"])],
    inside: &[
        crate::Inside::new("amino-acid", 0, &["where they gather (mean pH)"]),
        crate::Inside::new("amino-acid", 1, &["where they gather (mean pH)"]),
    ],
    poke: Some("Spread them again"),
    ..Lens::new(
        "focusing",
        "Amino acids find their pI",
        crate::Level::Biology,
        "5C",
        |seed| Box::new(Focus::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_molecule_sits_where_the_model_has_it() {
        let mut f = Focus::new(3);
        for _ in 0..60 {
            f.step(crate::dt!(0.05));
            let s = f.solid().unwrap();
            assert_eq!(s.data.first().copied(), Some(f.at.len() as f32));
            for (i, x) in f.at.iter().enumerate() {
                let d = s.data.get(16 + i).copied().unwrap_or(f32::NAN);
                assert_eq!(d, (x / GEL) as f32);
                assert!((0. ..=1.).contains(&d));
            }
        }
    }

    #[test]
    fn molecules_gather_at_the_isoelectric_point_and_without_the_field_only_spread() {
        let mut f = Focus::new(4);
        for _ in 0..600 {
            f.advance(crate::dt!(0.05));
        }
        // Each slice runs the amino acid model, its charge as that model's law gives.
        for (j, s) in f.slices.iter().enumerate() {
            let ph = Focus::ph_of_slice(j);
            assert!((s.ph - ph).abs() < 0.05, "{j}: {}", s.ph);
        }
        let (m, spread) = (f.mean_now(), f.spread());
        assert!((m - f.law()).abs() < 0.3, "{m} {}", f.law());
        let mut free = Focus::new(4);
        free.switch(0, false);
        for _ in 0..600 {
            free.advance(crate::dt!(0.05));
        }
        assert!(free.spread() > 3. * spread, "{} {spread}", free.spread());
        assert!((free.mean_now() - 7.).abs() < 0.6, "{}", free.mean_now());
    }
}
