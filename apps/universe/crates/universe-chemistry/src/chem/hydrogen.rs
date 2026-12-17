//! Hydrogen: the same wave of matter, now held by a proton's pull. Its allowed
//! energies are found one by one; a fall from one to another sends out light
//! whose wavelength is hc over the gap, by line spectra's own law.

use crate::phys::atoms::line_of_gap;
use crate::phys::wavelength_color;
use crate::phys::{Schrodinger, Well};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

/// hc, eV nm.
pub const HC: f64 = 1_239.841_98;
pub const LEVELS: usize = 6;

#[derive(Clone)]
pub struct Hydrogen {
    pub atom: Schrodinger,
    pub upper: usize,
    pub lower: usize,
    /// Whether the electron is a wave; without it, it falls onto the proton and has one
    /// lowest energy and no ladder.
    pub waving: bool,
}

const UPPER: Slider<Pure> = Slider::new(0, Range::new("from level", 2., 6., 3.).whole().sym("n₂"));
const LOWER: Slider<Pure> =
    Slider::new(1, Range::new("down to level", 1., 5., 2.).whole().sym("n₁"));

pub const H_PARAMS: &[Param] = &[UPPER.param, LOWER.param];

/// A nanometre and an electron volt: the rows' units.
const NM: Q<Nanometre> = Q::new(1.);
const EV: Q<ElectronVolt> = Q::new(1.);

impl Hydrogen {
    pub fn new() -> Self {
        let mut atom = Schrodinger::new(Well::Coulomb { reach: 6. }, LEVELS);
        atom.cycle = false;
        Self {
            atom,
            upper: 3,
            lower: 2,
            waving: true,
        }
    }
    /// The levels the atom has: those found for its wave, or, with no wave, only the fallen
    /// electron's.
    pub fn levels(&self) -> Vec<(usize, f64)> {
        if self.waving {
            self.atom.found().to_vec()
        } else {
            vec![(1, super::orbital::fallen())]
        }
    }
    pub fn level(&self, n: usize) -> Option<f64> {
        self.levels().iter().find(|f| f.0 == n).map(|f| f.1)
    }
    /// The light of a fall between two levels found, nm: line spectra's own law of the gap.
    pub fn line(&self, upper: usize, lower: usize) -> Option<f64> {
        let gap = EV * (self.level(upper)? - self.level(lower)?);
        (gap.value() > 0.).then(|| line_of_gap(gap.to()).value())
    }
    /// Rydberg's formula: 1/λ = R (1/n₁² − 1/n₂²), with R from 13.6 eV over hc.
    pub fn rydberg(upper: usize, lower: usize) -> f64 {
        let r = 13.605_693 / HC;
        let (u, l) = (upper as f64, lower as f64);
        1. / (r * (1. / (l * l) - 1. / (u * u)))
    }
}

impl Default for Hydrogen {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Hydrogen {
    fn set(&mut self, values: &[f64]) {
        let [u, l] = [UPPER.read(values), LOWER.read(values)].map(|v| v.value() as usize);
        self.upper = u;
        self.lower = l.min(u.saturating_sub(1)).max(1);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.waving = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.atom.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(l) = self.line(self.upper, self.lower) {
            out.push(
                Row::new("light of the fall", NM * l)
                    .against(NM * Self::rydberg(self.upper, self.lower))
                    .row(),
            );
        }
        if let Some(e) = self.level(1) {
            out.push(
                Row::new("lowest level", EV * e)
                    .against(EV * self.atom.law(1))
                    .row(),
            );
        }
        out.push(Count::new("levels found", self.levels().len() as u64, "levels").row());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The ladder of levels found, the fall chosen as an arrow in its light's colour.
        let lo = self.atom.law(1) * 1.08;
        let y = |e: f64| (0.12 + 0.8 * (e / lo)) as f32;
        let (x0, x1) = (0.48, 0.98);
        stage.line([x0, y(0.)], [x1, y(0.)], 0.0012, ink::DIM, 0.8, 0.);
        for (n, e) in self.levels() {
            let w = if n == self.upper || n == self.lower {
                0.004
            } else {
                0.0025
            };
            // A level far below the ladder (the fallen electron's) at its foot, its energy
            // written.
            let at = y(e).min(0.95);
            stage.line([x0, at], [x1, at], w, ink::COOL, 1., 0.5);
            stage.tag(
                [x0 - 0.02, at - 0.012],
                format!("{n}"),
                ink::MUTED,
                Anchor::End,
            );
            if y(e) > 0.95 {
                stage.tag(
                    [x1, at - 0.02],
                    format!(
                        "{} MeV: no wave, fallen onto the proton",
                        crate::short(e / 1e6)
                    ),
                    ink::HOT,
                    Anchor::End,
                );
            }
        }
        if let (Some(a), Some(b), Some(l)) = (
            self.level(self.upper),
            self.level(self.lower),
            self.line(self.upper, self.lower),
        ) {
            let c = if (380. ..=750.).contains(&l) {
                wavelength_color(l)
            } else {
                ink::MUTED
            };
            stage.arrow([0.72, y(a)], [0.72, y(b)], 0.004, c, 1., 1.5);
            // The discharge tube: hydrogen glowing in the colour of the chosen fall (dark
            // when its light is not visible).
            let visible = (380. ..=750.).contains(&l);
            crate::kit::glass(stage, [0.12, 0.2], [0.24, 0.82]);
            if visible {
                for (w, alpha) in [(0.05f32, 0.12f32), (0.035, 0.3), (0.018, 0.8)] {
                    stage.rect([0.18 - w, 0.25], [0.18 + w, 0.77], w, c, alpha, 1.2);
                }
            }
            for (yy, out) in [(0.2f32, -1f32), (0.82, 1.)] {
                stage.rect(
                    [0.15, yy - 0.025],
                    [0.21, yy + 0.025],
                    0.006,
                    crate::kit::shade(ink::MUTED, 0.3),
                    1.,
                    0.,
                );
                stage.line(
                    [0.18, yy + out * 0.025],
                    [0.18, yy + out * 0.07],
                    0.003,
                    ink::MUTED,
                    1.,
                    0.,
                );
            }
            stage.tag([0.18, 0.92], "hydrogen tube", ink::MUTED, Anchor::Middle);
            stage.tag(
                [0.75, (y(a) + y(b)) / 2.],
                format!("{l} nm", l = crate::short(l)),
                c,
                Anchor::Start,
            );
        }
        // A spectrum: every fall to the chosen lower level, where its light lands.
        let (s0, s1) = (1.05, 1.55);
        stage.rect([s0, 0.15], [s1, 0.85], 0.01, [0.02, 0.02, 0.03], 1., 0.);
        for u in (self.lower + 1)..=LEVELS {
            if let Some(l) = self.line(u, self.lower) {
                let f = ((l - 380.) / (750. - 380.)) as f32;
                if (0. ..=1.).contains(&f) {
                    let x = s0 + (s1 - s0) * f;
                    stage.line([x, 0.17], [x, 0.83], 0.004, wavelength_color(l), 1., 1.5);
                }
            }
        }
        stage.tag([s0, 0.92], "380 to 750 nm", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.48, 0.06],
            "levels found, eV below zero",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let found: Vec<[f64; 2]> = self.levels().iter().map(|(n, e)| [*n as f64, *e]).collect();
        let law: Vec<[f64; 2]> = (1..=LEVELS).map(|n| [n as f64, self.atom.law(n)]).collect();
        Plot {
            x: Axis::new("level n", 0.5, LEVELS as f64 + 0.5),
            y: Axis::new("energy", -15., 1.).of::<crate::units::ElectronVolt>(),
            series: vec![
                Series::theory("the law", Trace::Dots, law),
                Series::measured("found", Trace::Dots, found, ink::COOL),
            ],
        }
    }
    fn poke(&mut self) {
        self.atom.poke();
        self.atom.cycle = false;
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.72, 0.25])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("matter-wave", &self.atom)]
    }
    crate::inside!(atom);
}

pub const HYDROGEN: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("rydberg"),
    params: H_PARAMS,
    switches: &[Switch::part(
        "the electron's wave",
        "matter-wave",
        &["lowest level"],
    )],
    poke: Some("Find them again"),
    ..super::spine::lens_of("hydrogen", "4E", |_| Box::new(Hydrogen::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_levels_found_give_balmers_red_line() {
        let mut h = Hydrogen::new();
        h.atom.solve_all(3);
        let l = h.line(3, 2).unwrap_or(0.);
        // The red line of hydrogen, 656 nm.
        assert!((l - 656.3).abs() < 8., "{l}");
        assert!((Hydrogen::rydberg(3, 2) - 656.1).abs() < 1.);
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_tube_and_the_fall_show_the_models_line() {
        let mut h = Hydrogen::new();
        for _ in 0..200 {
            h.step(crate::dt!(0.05));
        }
        let mut stage = Stage::default();
        h.draw(&mut stage);
        if let Some(l) = h.line(h.upper, h.lower) {
            let nm = format!("{l} nm", l = crate::short(l));
            assert!(stage.tags.iter().any(|t| t.text == nm), "{nm}");
            assert!(stage.tags.iter().any(|t| t.text == "hydrogen tube"));
        }
    }
}
