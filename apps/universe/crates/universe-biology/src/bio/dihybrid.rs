//! Biology from lower lenses: two genes crossed (each a row of pegs: the binomial), an
//! amino acid's charge (two groups, each hopping between holding and giving up a proton:
//! the two-state kernel), and the kidney giving glucose back (its carriers are enzymes,
//! saturating).

use crate::Switch;
use crate::kit;
use crate::math::Galton;
use crate::{Anchor, Axis, Lens, Model, Observable, Plot, Series, Stage, Trace, ink};

/// Offspring of two parents each carrying one dominant and one recessive allele of two genes.
/// For each gene, an offspring's count of dominant alleles is two pegs' worth of chance: a
/// ball through two rows of the gene's own pegs.
#[derive(Clone)]
pub struct Dihybrid {
    pub a: Galton,
    pub b: Galton,
    /// The genes sorted into gametes on their own; off, gene B goes with gene A (linked).
    pub independent: bool,
    /// Offspring counted by look: both dominant, A only, B only, neither.
    pub counts: [u64; 4],
    /// The latest offspring's looks.
    pub recent: Vec<usize>,
}

pub const LITTER: usize = 48;

impl Dihybrid {
    pub fn new(seed: u64) -> Self {
        let mut a = Galton::with(seed, LITTER, 2, 0.5);
        let mut b = Galton::with(seed ^ 0x9e37, LITTER, 2, 0.5);
        a.walk.rate = crate::rate!(10.);
        b.walk.rate = crate::rate!(10.);
        Self {
            a,
            b,
            independent: true,
            counts: [0; 4],
            recent: Vec::new(),
        }
    }
    pub fn clear(&mut self) {
        self.counts = [0; 4];
        self.recent.clear();
    }
    /// Dominant alleles of the gene each offspring of the litter just born got (0, 1 or 2).
    pub fn doses(g: &Galton) -> Vec<i64> {
        g.rights().into_iter().map(|k| k as i64).collect()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        self.b.step(dt);
        if self.a.fall(dt) {
            let da = Self::doses(&self.a);
            let db = if self.independent {
                Self::doses(&self.b)
            } else {
                da.clone()
            };
            for (x, y) in da.iter().zip(&db) {
                let look = match (*x > 0, *y > 0) {
                    (true, true) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                };
                if let Some(c) = self.counts.get_mut(look) {
                    *c += 1;
                }
                self.recent.push(look);
            }
            let over = self.recent.len().saturating_sub(360);
            self.recent.drain(..over);
        }
    }
    pub fn shares(&self) -> [f64; 4] {
        let n = self.counts.iter().sum::<u64>().max(1) as f64;
        self.counts.map(|c| c as f64 / n)
    }
}

/// Mendel's 9 : 3 : 3 : 1, as shares.
pub const NINE_THREE_THREE_ONE: [f64; 4] = [9. / 16., 3. / 16., 3. / 16., 1. / 16.];
pub const LOOKS: [&str; 4] = [
    "yellow, round",
    "yellow, wrinkled",
    "green, round",
    "green, wrinkled",
];

impl Model for Dihybrid {
    fn set(&mut self, _: &[f64]) {}
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.independent {
            self.independent = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        if self.counts.iter().sum::<u64>() > 40_000 {
            self.clear();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // Each look's count is binomial: its share's spread is √(p (1 − p) / n).
        let born = self.counts.iter().sum::<u64>();
        let mut out: Vec<Observable> = LOOKS
            .iter()
            .zip(self.counts.iter().zip(NINE_THREE_THREE_ONE))
            .map(|(name, (count, law))| {
                Observable::share(name, "share", *count as f64, born as f64, law)
            })
            .collect();
        out.push(Observable::new("offspring", born as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The offspring as peas, newest last: yellow or green, round (a full disc) or
        // wrinkled (a ring).
        let (cols, rows) = (30usize, 12usize);
        let (x0, y0, w, h) = (0.1f32, 0.12f32, 1.4f32, 0.7f32);
        let cell = (w / cols as f32).min(h / rows as f32);
        let start = self.recent.len().saturating_sub(cols * rows);
        for (k, look) in self.recent.iter().skip(start).enumerate() {
            let at = [
                x0 + ((k % cols) as f32 + 0.5) * cell,
                y0 + ((k / cols) as f32 + 0.5) * cell,
            ];
            let c = if *look < 2 { ink::GOLD } else { ink::GREEN };
            if look % 2 == 0 {
                stage.disc(at, cell * 0.36, c, 0.95, 0.4);
            } else {
                stage.ring(at, cell * 0.3, cell * 0.1, c, 0.95, 0.3);
            }
        }
        stage.tag(
            [0.1, 0.07],
            "each pea: one offspring of Aa Bb × Aa Bb",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.9],
            "yellow / green: gene A · disc / ring: gene B",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let s = self.shares();
        let measured = s.iter().enumerate().map(|(i, v)| [i as f64, *v]).collect();
        let law = NINE_THREE_THREE_ONE
            .iter()
            .enumerate()
            .map(|(i, v)| [i as f64, *v])
            .collect();
        Plot {
            x: Axis::new(
                "yellow round · yellow wrinkled · green round · green wrinkled",
                -0.5,
                3.5,
            ),
            y: Axis::new("share of offspring", 0., 0.8),
            series: vec![
                Series::measured("counted", Trace::Bars, measured, ink::GOLD),
                Series::theory("9 : 3 : 3 : 1", Trace::Dots, law),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.a), ("binomial", &self.b)]
    }
    crate::inside!(a, b);
    /// The latest offspring as peas sorted into four dishes by look (yellow round, yellow
    /// wrinkled, green round, green wrinkled), each dish filled from the middle out with as
    /// many as there are of that look. `D(DISH_SLOTS + dish * 361 + place)` 1 where a pea lies.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "peas",
            View {
                at: [0., 0., 0.3],
                distance: 6.2,
                yaw: 0.,
                pitch: 0.9,
            },
        );
        s.put(1, 1.);
        let cells = DISH_SIDE * DISH_SIDE;
        let mid = (DISH_SIDE as f32 - 1.) / 2.;
        // The places of a dish from the middle out (a fixed order), within its rim.
        let mut order: Vec<usize> = (0..cells)
            .filter(|k| {
                let (x, z) = ((k % DISH_SIDE) as f32 - mid, (k / DISH_SIDE) as f32 - mid);
                (x * x + z * z).sqrt() * 0.064 < 0.6
            })
            .collect();
        order.sort_by(|a, b| {
            let r = |k: &usize| {
                let (x, z) = ((k % DISH_SIDE) as f32 - mid, (k / DISH_SIDE) as f32 - mid);
                x * x + z * z + 0.001 * (x + 0.5 * z)
            };
            r(a).total_cmp(&r(b))
        });
        let mut n = [0usize; 4];
        for look in &self.recent {
            if let Some(c) = n.get_mut(*look) {
                *c += 1;
            }
        }
        for dish in 0..4 {
            for k in 0..cells {
                s.put(DISH_SLOTS + dish * cells + k, 0.);
            }
            for k in order.iter().take(n.get(dish).copied().unwrap_or(0)) {
                s.put(DISH_SLOTS + dish * cells + k, 1.);
            }
        }
        for (dish, (name, count)) in LOOKS.iter().zip(n).enumerate() {
            s.label(
                [-2.1 + 1.4 * dish as f32, 0.1, 0.75],
                format!("{name}: {count}"),
                if dish < 2 { ink::GOLD } else { ink::GREEN },
            );
        }
        kit::note(
            &mut s.flat,
            format!(
                "the latest {} offspring of Aa Bb × Aa Bb",
                self.recent.len()
            ),
        );
        s.spots = vec![Some([-2.1, 0.05, 0.]), Some([-0.7, 0.05, 0.])];
        Some(s)
    }
}

/// Each dish's grid, a side, and where the scene reads it.
pub const DISH_SIDE: usize = 19;
pub const DISH_SLOTS: usize = 16;

pub const DIHYBRID: Lens = Lens {
    scale: Some(-2),
    built_from: &["binomial"],
    switches: &[Switch::part(
        "independent assortment",
        "binomial",
        &["yellow, round", "yellow, wrinkled", "green, round"],
    )],
    poke: Some("Count again"),
    ..Lens::new(
        "dihybrid",
        "Two genes, crossed",
        crate::Level::Biology,
        "1C",
        |seed| Box::new(Dihybrid::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dish_holds_as_many_peas_as_the_latest_offspring_of_its_look() {
        let mut d = Dihybrid::new(3);
        for _ in 0..80 {
            d.step(crate::dt!(0.1));
        }
        let s = d.solid().unwrap();
        let cells = DISH_SIDE * DISH_SIDE;
        for look in 0..4 {
            let dish = s
                .data
                .get(DISH_SLOTS + look * cells..DISH_SLOTS + (look + 1) * cells)
                .unwrap_or(&[]);
            let shown = dish.iter().filter(|v| **v == 1.).count();
            assert_eq!(shown, d.recent.iter().filter(|x| **x == look).count());
        }
        // The largest dish has room for the most the model keeps (9/16 of 360, and chance).
        let room = (0..cells)
            .filter(|k| {
                let (x, z) = ((k % DISH_SIDE) as f32 - 9., (k / DISH_SIDE) as f32 - 9.);
                (x * x + z * z).sqrt() * 0.064 < 0.6
            })
            .count();
        assert!(room >= 250, "{room}");
    }

    #[test]
    fn two_genes_sort_nine_three_three_one_and_linked_they_do_not() {
        let mut d = Dihybrid::new(2);
        while d.counts.iter().sum::<u64>() < 8000 {
            d.advance(crate::dt!(0.05));
        }
        for (got, law) in d.shares().iter().zip(NINE_THREE_THREE_ONE) {
            assert!((got - law).abs() < 0.02, "{:?}", d.shares());
        }
        let mut l = Dihybrid::new(2);
        l.switch(0, false);
        while l.counts.iter().sum::<u64>() < 4000 {
            l.advance(crate::dt!(0.05));
        }
        let s = l.shares();
        assert!(
            s[1] == 0. && s[2] == 0. && (s[0] - 0.75).abs() < 0.03,
            "{s:?}"
        );
    }
}
