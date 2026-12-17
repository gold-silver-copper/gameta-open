use crate::algebra::Algebra;
use crate::chem::copying::{BODY, Copying, HOLD};
use crate::math::{Sequence, sequence};
use crate::phys::R;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch,
    Trace, ink, value,
};

/// Cells dividing: each generation twice as many, and each division a chance of a miscopy
/// that every later cell of that line carries.
#[derive(Clone)]
pub struct Division {
    /// The count, generation by generation: times two.
    pub doubling: Algebra,
    /// The copying of each strand: its counted error rate sets the chance of a miscopy.
    pub copy: Copying,
    /// Each cell of the latest generations: whether its line carries a miscopy.
    pub rows: Vec<Vec<bool>>,
    pub clock: f64,
    pub dice: Dice,
    /// Whether each cell divides in two; without it, one daughter of each division stays.
    pub doubles: bool,
}

pub const DIV_PARAMS: &[Param] =
    &[Param::new("how much better the right base holds", 10., 16., 15.).of::<KilojoulePerMole>()];
/// Bases copied at each division; generations before it starts again.
pub const GENOME: i32 = 40;
pub const GENERATIONS: usize = 8;
/// Seconds of the viewer's between divisions.
pub const DIVIDE_EVERY: f64 = 1.1;

impl Division {
    pub fn new(seed: u64) -> Self {
        let doubling = sequence(1., 2.);
        let mut copy = Copying::new(seed);
        copy.set(&[15.]);
        Self {
            doubling,
            copy,
            rows: vec![vec![false]],
            clock: 0.,
            dice: Dice::new(seed ^ 91),
            doubles: true,
        }
    }
    /// The copying's law, a wrong base of the bases copied, with the right base holding
    /// better by the gap set (Boltzmann's factor at body heat, by physics' own law): from the gap alone, so it
    /// does not read the copying's switch.
    pub fn error_law(&self) -> f64 {
        let held = |k: f64| k / (1. + k);
        let w = boltzmann(self.copy.gap.value(), R * BODY);
        let (r, w) = (held(HOLD), held(HOLD * w));
        3. * w / (r + 3. * w)
    }
    /// The chance a division miscopies somewhere, from an error rate a base.
    pub fn miscopy(rate: f64) -> f64 {
        1. - (1. - rate).powi(GENOME)
    }
    /// The chance in use: from the errors counted in the copying beneath, once enough
    /// bases have been copied to count on.
    pub fn chance(&self) -> f64 {
        if self.copy.copied >= 3000 {
            Self::miscopy(self.copy.errors as f64 / self.copy.copied as f64)
        } else {
            Self::miscopy(self.copy.law())
        }
    }
    /// The law: the share of cells still without a miscopy after g generations.
    pub fn law(&self, g: usize) -> f64 {
        (1. - Self::miscopy(self.error_law())).powi(g as i32)
    }
    /// The spread chance gives the share still without a miscopy after g generations. The
    /// cells of a clone share their mothers, so a miscopy early on is carried by a whole
    /// branch: with q the chance a daughter is copied clean and the share S of a clean cell's
    /// line k generations on, S = ½(X₁S′ + X₂S″) for two daughters (S = X S′ for one), so
    /// E[S²] = (q E[S′²] + q² E[S′]²) / 2 (or q E[S′²]); the variance is E[S²] − q^(2g).
    pub fn law_spread(&self, g: usize) -> f64 {
        let q = 1. - Self::miscopy(self.error_law());
        let (mut mean, mut square) = (1f64, 1f64);
        for _ in 0..g {
            square = if self.doubles {
                0.5 * (q * square + q * q * mean * mean)
            } else {
                q * square
            };
            mean *= q;
        }
        (square - mean * mean).max(0.).sqrt()
    }
    /// How far the clone is toward its next division, 0 to 1: every cell divides at once
    /// when its clock reaches [`DIVIDE_EVERY`].
    pub fn toward_division(&self) -> f64 {
        (self.clock / DIVIDE_EVERY).clamp(0., 1.)
    }
    pub fn generation(&self) -> usize {
        self.rows.len() - 1
    }
    pub fn clean(&self) -> f64 {
        let last = self.rows.last().map_or(&[][..], Vec::as_slice);
        last.iter().filter(|m| !**m).count() as f64 / last.len().max(1) as f64
    }
    /// Every cell divides.
    pub fn divide(&mut self) {
        if self.generation() >= GENERATIONS {
            self.rows = vec![vec![false]];
            self.doubling.restart();
            return;
        }
        let u = self.chance();
        let next: Vec<bool> = self
            .rows
            .last()
            .map_or(Vec::new(), |row| {
                let daughters = if self.doubles { 2 } else { 1 };
                row.iter()
                    .flat_map(|m| std::iter::repeat_n(*m, daughters))
                    .collect::<Vec<bool>>()
            })
            .into_iter()
            .map(|m| m || self.dice.chance(u))
            .collect();
        self.rows.push(next);
        if self.doubles {
            self.doubling.grow();
        }
    }
}

impl Model for Division {
    fn set(&mut self, values: &[f64]) {
        let g = value(values, DIV_PARAMS, 0);
        if g != self.copy.gap.value() {
            self.copy.set(&[g]);
            self.rows = vec![vec![false]];
            self.doubling.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        for _ in 0..8 {
            self.copy.advance(dt);
        }
        self.clock += dt.s();
        if self.clock >= DIVIDE_EVERY {
            self.clock = 0.;
            self.divide();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let g = self.generation();
        let cells = self.rows.last().map_or(1, Vec::len) as f64;
        let law = self.law(g);
        vec![
            Observable::new("cells", cells).against(2f64.powi(g as i32)),
            Observable::new("still without a miscopy", self.clean())
                .word("share")
                .against(law)
                .spread(self.law_spread(g)),
            Observable::new("a division miscopies with chance", self.chance())
                .against(Self::miscopy(self.error_law()))
                .spread(0.3 * Self::miscopy(self.error_law())),
            Observable::new("generation", g as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A row a generation, each cell under its mother: green clean, red carrying a miscopy.
        for (g, row) in self.rows.iter().enumerate() {
            let y = 0.14 + 0.78 * g as f32 / GENERATIONS as f32;
            let n = row.len() as f32;
            let r = (0.6 / n).clamp(0.0022, 0.02);
            for (i, m) in row.iter().enumerate() {
                let x = 0.12 + 1.36 * (i as f32 + 0.5) / n;
                stage.disc(
                    [x, y],
                    r,
                    if *m { ink::HOT } else { ink::GREEN },
                    0.95,
                    if g + 1 == self.rows.len() { 0.6 } else { 0.15 },
                );
            }
        }
        stage.tag(
            [0.12, 0.07],
            "each row a generation; red: its line carries a miscopy",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts: Vec<[f64; 2]> = self
            .rows
            .iter()
            .enumerate()
            .map(|(g, row)| {
                [
                    g as f64,
                    row.iter().filter(|m| !**m).count() as f64 / row.len().max(1) as f64,
                ]
            })
            .collect();
        let law: Vec<[f64; 2]> = (0..=GENERATIONS).map(|g| [g as f64, self.law(g)]).collect();
        Plot {
            x: Axis::new("generation", 0., GENERATIONS as f64 + 0.5),
            y: Axis::new("still without a miscopy", 0., 1.05).word("share"),
            series: vec![
                Series::measured("counted", Trace::Dots, pts, ink::GREEN),
                Series::theory("the law", Trace::Line, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.rows = vec![vec![false]];
        self.doubling.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("geometric", &self.doubling), ("copying", &self.copy)]
    }
    /// The latest generation as cells on a dish, each line a block (a cell's place is the
    /// Z-order of its index, so the two daughters of a cell lie side by side, and every
    /// line's cells fill a square or a half), those whose line carries a miscopy red.
    /// `D(1)` 1, `D(2)` cells, `D(16 + i)` 1 where cell i carries a miscopy.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let last = self.rows.last().map_or(&[][..], Vec::as_slice);
        // Close enough that the clone fills the view: as far as its side is long.
        let side = (last.len() as f32 / 256.).sqrt();
        let mut s = Solid::new(
            "culture",
            View {
                at: [0., 0., 0.4 * side],
                distance: (1.5 + 3.9 * side).min(5.4),
                yaw: 0.,
                pitch: 0.85,
            },
        );
        s.put(1, 1.);
        s.put(2, last.len() as f32);
        s.put(3, self.toward_division() as f32);
        for (i, m) in last.iter().enumerate() {
            s.put(16 + i, if *m { 1. } else { 0. });
        }
        let marked = last.iter().filter(|m| **m).count();
        for (j, (text, color)) in [
            (format!("generation {}", self.generation()), ink::INK),
            (format!("{} cells", last.len()), ink::MUTED),
            (format!("{marked} carry a miscopy"), ink::HOT),
        ]
        .into_iter()
        .enumerate()
        {
            s.flat
                .tag([0.06, 0.07 + 0.075 * j as f32], text, color, Anchor::Start);
        }
        s.spots = vec![Some([0., 0.1, 0.]), Some([0.15, 0.1, 0.])];
        Some(s)
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.doubles {
            self.doubles = on;
            self.poke();
        }
    }
    crate::inside!(doubling, copy);
}

pub const DIVISION: Lens = Lens {
    scale: Some(-5),
    built_from: &["geometric", "copying"],
    params: DIV_PARAMS,
    // Judged mid-run (a generation every 1.1 s, eight before it starts again), and once the
    // copying beneath has copied enough bases to count its errors.
    switches: &[Switch::part("each cell divides in two", "geometric", &["cells"]).after(25.)],
    inside: &[Inside::new("copying", 0, &["a division miscopies with chance"]).after(40.)],
    poke: Some("From one cell"),
    ..Lens::new(
        "cell-division",
        "Cells divide, with miscopies",
        Level::Biology,
        "2C",
        |seed| Box::new(Division::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dish_holds_the_latest_generation_and_its_miscopies() {
        let mut d = Division::new(7);
        for _ in 0..GENERATIONS {
            d.divide();
            d.step(crate::dt!(0.05));
            let s = d.solid().unwrap();
            let last = d.rows.last().cloned().unwrap_or_default();
            assert_eq!(s.data.get(2).copied(), Some(last.len() as f32));
            assert_eq!(s.data.get(3).copied(), Some(d.toward_division() as f32));
            assert!((d.toward_division() - d.clock / DIVIDE_EVERY).abs() < 1e-12);
            for (i, m) in last.iter().enumerate() {
                assert_eq!(s.data.get(16 + i).copied(), Some(if *m { 1. } else { 0. }));
            }
        }
    }
    #[test]
    fn cells_double_and_clean_lines_thin_out_generation_by_generation() {
        let mut d = Division::new(9);
        let mut clean = [0.; GENERATIONS + 1];
        let rounds = 60;
        for _ in 0..rounds {
            d.rows = vec![vec![false]];
            d.doubling.restart();
            for g in 1..=GENERATIONS {
                d.divide();
                assert_eq!(d.rows.last().map(Vec::len), Some(1 << g));
                if let Some(c) = clean.get_mut(g) {
                    *c += d.clean() / f64::from(rounds);
                }
            }
            assert!((d.doubling.last() - 256.).abs() < 1e-9);
        }
        for g in [2, 4, 8] {
            let (got, law) = (clean.get(g).copied().unwrap_or(0.), d.law(g));
            assert!((got - law).abs() < 0.08, "{g}: {got} {law}");
        }
    }
    #[test]
    fn the_clean_share_spreads_as_the_branching_law_says() {
        // Over many clones the clean share at generation 4 has the law's variance, far more
        // than a binomial's over 16 independent cells.
        let mut d = Division::new(5);
        let rounds = 400;
        let (mut sum, mut sq) = (0., 0.);
        for _ in 0..rounds {
            d.rows = vec![vec![false]];
            d.doubling.restart();
            for _ in 0..4 {
                d.divide();
            }
            let c = d.clean();
            sum += c;
            sq += c * c;
        }
        let n = f64::from(rounds);
        let var = sq / n - (sum / n).powi(2);
        let law = d.law_spread(4).powi(2);
        assert!((var / law - 1.).abs() < 0.3, "{var} {law}");
        let binomial = d.law(4) * (1. - d.law(4)) / 16.;
        assert!(law > 2. * binomial, "{law} {binomial}");
    }
    #[test]
    fn without_doubling_one_cell_stays_and_without_the_better_hold_most_divisions_miscopy() {
        let mut d = Division::new(9);
        d.switch(0, false);
        for _ in 0..5 {
            d.divide();
        }
        assert_eq!(d.rows.last().map(Vec::len), Some(1));
        // The law's error rate is the copying's own while its better hold is there.
        let mut c = Division::new(9);
        assert!((c.error_law() - c.copy.law()).abs() < 1e-12);
        assert!(crate::change_inside(
            &mut c,
            &[1],
            crate::Change::Switch {
                index: 0,
                on: false
            }
        ));
        for _ in 0..2400 {
            c.step(crate::dt!(1. / 60.));
        }
        assert!(c.copy.copied >= 3000, "{}", c.copy.copied);
        assert!(c.chance() > 0.9 && Division::miscopy(c.error_law()) < 0.5);
    }
}

#[cfg(test)]
mod runs_physics {
    /// The Boltzmann factor of the error law is physics' own, called, not typed again: the
    /// file computes no exponential of its own outside its tests.
    #[test]
    fn the_error_law_calls_the_boltzmann_factor() {
        let text = include_str!("cell_division.rs");
        let code = text.split("#[cfg(test)]").next().unwrap_or(text);
        assert!(code.contains("boltzmann("));
        assert!(!code.contains(concat!(".ex", "p()")));
    }
}
