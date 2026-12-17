//! Bacteria on a plate: each cell splits in two by chance, less often as the food runs
//! short; the colonies that grow are counted against the logistic beside them (the logistic
//! lens's own steps, at the same rate and room).

use crate::Switch;
use crate::algebra::Algebra;
use crate::kit::{self, LawPlot};
use crate::math::{Crowded, crowded};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Stage, Tape, Trace, curve, ink,
};

#[derive(Clone)]
pub struct Plate {
    pub logistic: Algebra,
    /// Each cell's place in the dish (unit disc).
    pub cells: Vec<[f64; 2]>,
    pub doubling: f64,
    pub room: f64,
    pub crowding: bool,
    /// Hours since the plate was seeded.
    pub hours: f64,
    pub dice: Dice,
    pub counts: Tape,
}

pub const PLATE_PARAMS: &[Param] = &[
    Param::new("doubling time", 20., 90., 30.).of::<Minute>(),
    Param::new("room for", 400., 3000., 1500.)
        .word("cells")
        .whole(),
];
pub const SEEDS: usize = 4;
/// Hours a second of the viewer's time; most cells ever drawn (without crowding).
pub(crate) const PACE: f64 = 0.8;
pub(crate) const MOST: usize = 6000;

impl Plate {
    pub fn new(seed: u64) -> Self {
        let mut p = Self {
            logistic: crowded(),
            cells: Vec::new(),
            doubling: 30.,
            room: 1500.,
            crowding: true,
            hours: 0.,
            dice: Dice::new(seed),
            counts: Tape::new(900),
        };
        p.again();
        p
    }
    /// Growth rate, 1/h: ln 2 over the doubling time.
    pub fn rate(&self) -> f64 {
        std::f64::consts::LN_2 / (self.doubling / 60.)
    }
    pub fn again(&mut self) {
        self.cells = (0..SEEDS)
            .map(|k| {
                let a = k as f64 * 1.7 + 0.4;
                [0.5 * a.cos(), 0.5 * a.sin()]
            })
            .collect();
        self.hours = 0.;
        self.counts.clear();
        self.counts.push([0., SEEDS as f64]);
        let (r, k) = (self.rate(), self.room);
        self.logistic
            .set(&[r.clamp(0.2, 2.), k.clamp(50., 1000.), SEEDS as f64]);
        // The logistic lens's sliders have their own ranges: set its numbers directly.
        self.logistic.grows(r, k, SEEDS as f64, self.crowding);
    }
    /// The logistic: K / (1 + (K/N₀ − 1) e^(−rt)), or without crowding N₀ e^(rt).
    pub fn law(&self, t: f64) -> f64 {
        if self.crowding {
            self.logistic.law(t)
        } else {
            SEEDS as f64 * (self.rate() * t).exp()
        }
    }
    pub fn advance(&mut self, hours: crate::Dt) {
        let mut left = crate::bounded(hours, crate::step!(0.01));
        while left.s() > 1e-12 {
            let h = left.at_most(0.01);
            left -= h;
            // Each cell's chance to divide in h: the held logistic's own growth a head at
            // the dish's count (its crowding, when on, the room left).
            let n = self.cells.len() as f64;
            let p = self.logistic.per_head(n).max(0.) * h.s();
            let mut born = Vec::new();
            for c in &self.cells {
                if self.dice.chance(p) && self.cells.len() + born.len() < MOST {
                    // The daughter beside its mother, kept in the dish.
                    let a = self.dice.range(0., std::f64::consts::TAU);
                    let d = 0.035;
                    let mut q = [c[0] + d * a.cos(), c[1] + d * a.sin()];
                    let r = q[0].hypot(q[1]);
                    if r > 0.97 {
                        q = [q[0] * 0.97 / r, q[1] * 0.97 / r];
                    }
                    born.push(q);
                }
            }
            self.cells.extend(born);
            self.logistic.advance(h);
            self.hours += h.s();
        }
        self.counts
            .push_timed([self.hours, self.cells.len() as f64]);
    }
    pub fn end(&self) -> f64 {
        (14. / self.rate()).min(30.)
    }
}

/// Bins across the plate scene's disc.
pub const BINS: usize = 40;

impl Plate {
    /// The cells counted into [`BINS`] × [`BINS`] bins over the dish (unit disc).
    pub fn bins(&self) -> Vec<u32> {
        let mut b = vec![0u32; BINS * BINS];
        let bin = |x: f64| (((x + 1.) / 2. * BINS as f64).floor().max(0.) as usize).min(BINS - 1);
        for c in &self.cells {
            if let Some(n) = b.get_mut(bin(c[1]) * BINS + bin(c[0])) {
                *n += 1;
            }
        }
        b
    }
    /// Food left, a share: the room not yet taken (all of it without crowding).
    pub fn food(&self) -> f64 {
        if self.crowding {
            (1. - self.cells.len() as f64 / self.room).max(0.)
        } else {
            1.
        }
    }
}

impl Model for Plate {
    fn set(&mut self, values: &[f64]) {
        let [d, k] = crate::kit::read(values, PLATE_PARAMS);
        if (d, k) != (self.doubling, self.room) {
            (self.doubling, self.room) = (d, k);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.crowding {
            self.crowding = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * PACE);
        if self.hours > self.end() || self.cells.len() >= MOST {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("cells", self.cells.len() as f64).against(self.law(self.hours)),
            Observable::new("hours", self.hours).of::<Hour>(),
            Observable::new("growth rate, ln 2 / doubling", self.rate()).of::<PerHour>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let n = self.cells.len() as f32;
        // The agar dims as the food runs short.
        let food = if self.crowding {
            (1. - n / self.room as f32).max(0.)
        } else {
            1.
        };
        kit::Dish {
            at: [0.8, 0.5],
            radius: 0.44,
            food,
            cells: self
                .cells
                .iter()
                .map(|q| [q[0] as f32, q[1] as f32])
                .collect(),
            cell: ink::GREEN,
        }
        .draw(stage);
        stage.tag(
            [0.06, 0.07],
            format!("{} h: {} cells", crate::short(self.hours), self.cells.len()),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let end = self.end();
        let top = if self.crowding {
            self.room * 1.15
        } else {
            MOST as f64
        };
        let name = if self.crowding {
            "logistic"
        } else {
            "N₀ e^(rt)"
        };
        let law = curve(0., end, 120, |t| self.law(t));
        LawPlot::new(
            Axis::new("time", 0., end).of::<crate::units::Hour>(),
            Axis::new("cells", 0., top),
        )
        .measured("counted", Trace::Line, self.counts.to_vec(), ink::GREEN)
        .law_points(name, law.into_iter().filter(|p| p[1] < top * 1.5).collect())
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("logistic", &self.logistic)]
    }
    crate::inside!(logistic);
    /// The dish with its colonies: every cell counted into its bin, each bin a mound as
    /// high as its count; the agar as bright as the food left. `D(0)` the food, `D(16 + k)`
    /// bin k's cells.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "plate_dish",
            View {
                at: [0., 0., 0.1],
                distance: 4.4,
                yaw: 0.,
                pitch: 0.85,
            },
        );
        s.put(0, self.food() as f32);
        for (k, n) in self.bins().iter().enumerate() {
            s.put(16 + k, *n as f32);
        }
        s.flat.tag(
            [0.06, 0.07],
            format!("{} h: {} cells", crate::short(self.hours), self.cells.len()),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
}

pub const PLATE: Lens = Lens {
    scale: Some(-2),
    built_from: &["logistic"],
    params: PLATE_PARAMS,
    switches: &[Switch::part(
        "the food running short",
        "logistic",
        &["cells"],
    )],
    poke: Some("Seed it again"),
    ..Lens::new(
        "bacteria",
        "Bacteria fill a plate",
        crate::Level::Biology,
        "2B",
        |seed| Box::new(Plate::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bins_hold_every_cell_the_plate_has() {
        let mut p = Plate::new(3);
        for _ in 0..200 {
            p.step(crate::dt!(0.05));
            let s = p.solid().unwrap();
            let shown: f32 = s
                .data
                .get(16..16 + BINS * BINS)
                .map_or(0., |b| b.iter().sum());
            assert_eq!(shown as usize, p.cells.len());
            assert_eq!(s.data.first().copied(), Some(p.food() as f32));
        }
    }

    #[test]
    fn cells_splitting_by_chance_follow_the_logistic_and_without_crowding_grow_on() {
        // One plate wanders early (a few cells, each splitting by chance); many average to it.
        for t in [2., 5.] {
            let mut sum = 0.;
            for seed in 0..40 {
                let mut p = Plate::new(seed);
                while p.hours < t {
                    p.advance(crate::dt!(0.05));
                }
                sum += p.cells.len() as f64 / p.law(p.hours);
            }
            assert!((sum / 40. - 1.).abs() < 0.1, "{t} h: {}", sum / 40.);
        }
        let mut p = Plate::new(5);
        while p.hours < 4. {
            p.advance(crate::dt!(0.05));
        }
        // The logistic beside it is the very curve it is measured against.
        let l = &p.logistic;
        assert!((l.run.get("N") / l.law(l.run.t()) - 1.).abs() < 0.03);
        while p.hours < 14. {
            p.advance(crate::dt!(0.1));
        }
        assert!((p.cells.len() as f64 / 1500. - 1.).abs() < 0.03);
        let mut free = Plate::new(5);
        free.switch(0, false);
        while free.hours < 4. {
            free.advance(crate::dt!(0.05));
        }
        assert!(free.cells.len() > 400, "{}", free.cells.len());
    }
}
