use crate::Switch;
use crate::algebra::Algebra;
use crate::math::{Coin, Sequence, sequence};
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
};

/// A strand copied in cycles: each cycle every strand is copied with some chance, so the
/// count is multiplied by the same ratio again and again.
#[derive(Clone)]
pub struct Cycles {
    /// The law's count, cycle by cycle: times (1 + the chance).
    pub law: Algebra,
    /// Whether one strand is copied this cycle.
    pub copy: Coin,
    pub start: f64,
    pub chance: f64,
    pub copying: bool,
    pub strands: f64,
    pub counts: Vec<f64>,
    pub clock: crate::Carry,
    pub dice: Dice,
}

pub(crate) const CYCLE_PARAMS: &[Param] = &[
    Param::new("strands at the start", 1., 100., 10.)
        .log()
        .whole(),
    Param::new("chance a strand is copied in a cycle", 0.5, 1., 0.9),
];
pub const CYCLES: usize = 20;

impl Cycles {
    pub fn new(seed: u64) -> Self {
        let mut c = Self {
            law: sequence(10., 1.9),
            copy: Coin::new(seed),
            start: 10.,
            chance: 0.9,
            copying: true,
            strands: 10.,
            counts: Vec::new(),
            clock: crate::Carry::default(),
            dice: Dice::new(seed ^ 13),
        };
        c.again();
        c
    }
    /// A run started again by the student: owing nothing of the last run's trial.
    fn restart(&mut self) {
        self.clock = crate::Carry::default();
        self.again();
    }
    pub fn again(&mut self) {
        self.law = sequence(self.start, 1. + self.chance);
        self.copy.p = if self.copying { self.chance } else { 0. };
        self.copy.clear();
        self.strands = self.start;
        self.counts = vec![self.start];
    }
    /// One cycle: every strand copied or not, by the coin (in bulk once there are many).
    pub fn cycle(&mut self) {
        let n = self.strands;
        let p = self.copy.p;
        let by_coin = n.min(400.);
        let mut new = 0.;
        for _ in 0..by_coin as usize {
            new += f64::from(u8::from(self.copy.flip()));
        }
        let rest = n - by_coin;
        if rest > 0. {
            // The rest in one draw: their mean and spread are the coin's, many times over.
            new += (rest * p + (rest * p * (1. - p)).sqrt() * self.dice.normal())
                .round()
                .clamp(0., rest);
        }
        self.strands = n + new;
        self.counts.push(self.strands);
        self.law.grow();
    }
}

/// The tube scene's places, as the shader finds them: cells of its lattice (in half cells,
/// whole numbers only) inside the liquid's back half, each with its fixed lot.
pub fn tube_lots() -> Vec<f32> {
    let mut lots = Vec::new();
    for z in -6i32..0 {
        for y in -10i32..10 {
            for x in -6i32..6 {
                let (a, b, c) = (2 * x + 1, 2 * z + 1, 2 * y + 1);
                let l = (((c + 17) * 9) / 16 - 1).min(8);
                if b < 0 && c < 17 && c > -17 && l > 0 && a * a + b * b < l * l {
                    let i = (x + 8) + 16 * ((y + 12) + 24 * (z + 8));
                    lots.push((i as f32 * 0.618_034).fract());
                }
            }
        }
    }
    lots.sort_by(f32::total_cmp);
    lots
}

/// A threshold between the n-th and the (n+1)-th lot: exactly n lots under it.
fn under(lots: &[f32], n: usize) -> f32 {
    match (n.checked_sub(1).and_then(|i| lots.get(i)), lots.get(n)) {
        (None, _) => 0.,
        (Some(a), Some(b)) => 0.5 * (a + b),
        (Some(_), None) => 1.1,
    }
}

impl Cycles {
    /// One strand drawn for every [`Cycles::per_rod`] of the model's, and of them as many gold
    /// as were made in the last cycle.
    pub fn rods(&self, places: usize) -> (usize, usize, f64) {
        let k = self.per_rod(places);
        let before = self
            .counts
            .len()
            .checked_sub(2)
            .and_then(|i| self.counts.get(i))
            .copied()
            .unwrap_or(self.strands);
        let n = (self.strands / k).round() as usize;
        let new = (((self.strands - before).max(0.)) / k).round() as usize;
        (n.min(places), new.min(n).min(places), k)
    }
    /// The least power of ten of strands a rod that lets the count fit the tube.
    pub fn per_rod(&self, places: usize) -> f64 {
        let mut k = 1.;
        while self.strands / k > places as f64 {
            k *= 10.;
        }
        k
    }
}

impl Model for Cycles {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, CYCLE_PARAMS);
        if v != [self.start, self.chance] {
            [self.start, self.chance] = v;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.copying {
            self.copying = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(1.6)) {
            if self.counts.len() > CYCLES {
                self.again();
            } else {
                self.cycle();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.counts.len() - 1;
        let law = self.start * (1. + self.chance).powi(n as i32);
        let before = self.counts.get(n.wrapping_sub(1)).copied();
        // The first cycles' luck is carried along: about this much of the count.
        let spread = law * ((1. - self.chance) / (self.start * (1. + self.chance))).sqrt();
        let mut out = vec![
            Observable::new("strands", self.strands)
                .against(law)
                .spread(spread.max(0.5)),
            Observable::new("cycles", n as f64),
        ];
        if let Some(b) = before.filter(|b| *b > 0.) {
            out.push(
                Observable::new("the last cycle multiplied by", self.strands / b)
                    .against(1. + self.chance)
                    .spread(((1. - self.chance) * self.chance / b).sqrt().max(1e-4)),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A tube of strands, as many dots as there are (each dot more strands once they no
        // longer fit), and a bar a cycle, each as tall as the count's number of digits.
        let each = (self.strands / 600.).ceil().max(1.);
        stage.rect([0.15, 0.14], [0.8, 0.9], 0.03, ink::COOL, 0.14, 0.);
        stage.grid([0.18, 0.18], [0.77, 0.86], 600, |i| {
            ((i as f64) < self.strands / each).then_some((ink::GOLD, 0.95, 0.3))
        });
        let top = (self.start * (1. + self.chance).powi(CYCLES as i32))
            .log10()
            .max(1.);
        let w = 0.6 / (CYCLES + 1) as f32;
        for (i, c) in self.counts.iter().enumerate() {
            let x = 0.9 + i as f32 * w;
            let h = 0.7 * (c.max(1.).log10() / top) as f32;
            stage.rect(
                [x + 0.002, 0.88 - h],
                [x + w - 0.002, 0.88],
                0.003,
                ink::WARM,
                0.9,
                0.3,
            );
        }
        stage.line([0.9, 0.88], [1.5, 0.88], 0.002, ink::WALL, 1., 0.);
        stage.tag(
            [0.15, 0.08],
            format!(
                "{} strands ({} a dot)",
                crate::short(self.strands),
                crate::short(each)
            ),
            ink::INK,
            Anchor::Start,
        );
        stage.tag(
            [0.9, 0.95],
            "each cycle: the count's digits",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts: Vec<[f64; 2]> = self
            .counts
            .iter()
            .enumerate()
            .map(|(i, c)| [i as f64, c.max(1.).log10()])
            .collect();
        let (a, r) = (self.start.log10(), (1. + self.chance).log10());
        let end = CYCLES as f64;
        Plot {
            x: Axis::new("cycle", 0., end + 0.5),
            y: Axis::new("strands, as a power of ten", 0., (a + r * end) * 1.05),
            series: vec![
                Series::measured("counted", Trace::Dots, pts, ink::WARM),
                Series::theory("the law", Trace::Line, vec![[0., a], [end, a + r * end]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("geometric", &self.law), ("coin", &self.copy)]
    }
    /// The tube in its heating block, as many strands in it as the model counts (one for
    /// every so many), those made in the last cycle gold. `D(0)`, `D(1)` the thresholds
    /// on the places' lots that fill exactly that many.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "pcr",
            View {
                at: [0., 0.05, 0.],
                distance: 3.0,
                yaw: 0.3,
                pitch: 0.3,
            },
        );
        let lots = tube_lots();
        let (n, new, k) = self.rods(lots.len());
        s.put(0, under(&lots, n));
        s.put(1, under(&lots, new));
        let cycles = self.counts.len().saturating_sub(1);
        s.key(&[
            (
                format!(
                    "{} strands after {cycles} cycles",
                    crate::short(self.strands)
                ),
                ink::INK,
            ),
            (
                format!(
                    "each drawn: {k} strands; gold: made in the last cycle",
                    k = crate::short(k)
                ),
                ink::GOLD,
            ),
        ]);
        s.spots = vec![Some([0., 0.3, -0.2]), Some([0., -0.2, -0.1])];
        Some(s)
    }
}

pub const CYCLES_LENS: Lens = Lens {
    scale: Some(-8),
    built_from: &["geometric", "coin"],
    params: CYCLE_PARAMS,
    switches: &[Switch::part(
        "copying",
        "geometric",
        &["strands", "the last cycle multiplied by"],
    )],
    poke: Some("From the first strands"),
    ..Lens::new(
        "copying-cycles",
        "A strand copied, cycle after cycle",
        Level::Biology,
        "1B",
        |seed| Box::new(Cycles::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_tube_holds_as_many_strands_as_counted_and_the_new_ones_gold() {
        let lots = tube_lots();
        assert!(lots.len() > 200, "{}", lots.len());
        let mut c = Cycles::new(4);
        for _ in 0..CYCLES {
            c.cycle();
            let s = c.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            let (n, new, k) = c.rods(lots.len());
            assert_eq!(lots.iter().filter(|l| **l < d(0)).count(), n);
            assert_eq!(lots.iter().filter(|l| **l < d(1)).count(), new);
            assert!((n as f64 * k - c.strands).abs() <= k / 2. + 1e-9);
            assert!(n <= lots.len());
        }
    }
    #[test]
    fn copies_multiply_by_one_plus_the_chance_each_cycle() {
        let mut sum = 0.;
        for seed in 0..20 {
            let mut c = Cycles::new(seed);
            for _ in 0..CYCLES {
                c.cycle();
            }
            sum += c.strands / 20.;
            assert!((c.law.last() / (10. * 1.9f64.powi(20)) - 1.).abs() < 1e-9);
        }
        assert!((sum / (10. * 1.9f64.powi(20)) - 1.).abs() < 0.08, "{sum}");
        let mut none = Cycles::new(1);
        none.switch(0, false);
        for _ in 0..CYCLES {
            none.cycle();
        }
        assert!((none.strands - 10.).abs() < 1e-9);
    }
}
