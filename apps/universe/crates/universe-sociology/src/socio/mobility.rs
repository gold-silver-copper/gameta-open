//! Three more: families rising and falling between classes, two notes beating, and
//! breathing setting the blood's pH.

use crate::Switch;
use crate::algebra::Algebra;
use crate::kit;
use crate::math::{Coin, Sequence, sequence};
use crate::math::{Walk, Walkers};
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};

/// Families in five classes: each generation a coin says whether a family's children move,
/// and a step of a walk whether up or down, never past the top or the bottom. The shares
/// settle where as many cross each boundary up as down: each class the one below it times
/// the ratio of rising to falling.
#[derive(Clone)]
pub struct Mobility {
    /// Whether each family's children move this generation.
    pub coin: Coin,
    /// Each family a walker on the line of classes.
    pub walk: Walk,
    /// The settled shares, times a ratio.
    pub ratio: Algebra,
    pub up: f64,
    pub down: f64,
    pub start: usize,
    pub moving: bool,
    pub begun: Vec<usize>,
    pub generation: u32,
    pub clock: crate::Carry,
    pub trace: Tape,
}

pub const CLASSES: usize = 5;
pub const FAMILIES: usize = 400;
/// Viewer's seconds a generation.
pub const GENERATION: f64 = 0.4;
pub const MOBILITY_PARAMS: &[Param] = &[
    Param::new("chance of rising", 0.02, 0.4, 0.1).word("a generation"),
    Param::new("chance of falling", 0.02, 0.4, 0.2).word("a generation"),
    Param::new("lines begin in class", 0., 5., 0.)
        .word("0: every class")
        .whole(),
];
pub const CLASS_INK: [crate::Rgb; CLASSES] =
    [ink::HOT, ink::WARM, ink::GOLD, ink::GREEN, ink::COOL];

impl Mobility {
    pub fn new(seed: u64) -> Self {
        let ratio = sequence(1., 0.5);
        let mut m = Self {
            coin: Coin::new(seed ^ 1),
            walk: {
                let mut w = Walk::new(Walkers::new(seed, FAMILIES, false, 1., 0));
                w.free = false;
                w
            },
            ratio,
            up: 0.1,
            down: 0.2,
            start: 0,
            moving: true,
            begun: Vec::new(),
            generation: 0,
            clock: crate::Carry::default(),
            trace: Tape::new(200),
        };
        m.found();
        m
    }
    pub fn found(&mut self) {
        self.clock = crate::Carry::default();
        self.begun = (0..FAMILIES)
            .map(|i| self.start.checked_sub(1).unwrap_or(i * CLASSES / FAMILIES))
            .collect();
        for (p, c) in self.walk.walkers.pos.iter_mut().zip(&self.begun) {
            *p = [*c as f64, 0.];
        }
        self.coin.p = (self.up + self.down).min(1.);
        self.coin.clear();
        self.walk.walkers.right = self.up / (self.up + self.down).max(1e-12);
        self.ratio.set(&[self.up / self.down.max(1e-12), 1.]);
        self.ratio.restart();
        self.generation = 0;
        self.trace.clear();
    }
    pub fn class(&self, i: usize) -> usize {
        self.walk
            .walkers
            .pos
            .get(i)
            .map_or(0, |p| p[0].round().clamp(0., (CLASSES - 1) as f64) as usize)
    }
    pub fn generation(&mut self) {
        if self.moving {
            for i in 0..FAMILIES {
                if self.coin.flip() {
                    let before = self.walk.walkers.pos.get(i).map_or(0., |p| p[0]);
                    self.walk.walkers.step_one(i);
                    if let Some(p) = self.walk.walkers.pos.get_mut(i)
                        && !(0. ..=(CLASSES - 1) as f64).contains(&p[0])
                    {
                        p[0] = before;
                    }
                }
            }
        }
        self.generation += 1;
        let top = self.shares().last().copied().unwrap_or(0.);
        self.trace.push([f64::from(self.generation), top]);
    }
    pub fn shares(&self) -> [f64; CLASSES] {
        let mut s = [0.; CLASSES];
        for i in 0..FAMILIES {
            if let Some(x) = s.get_mut(self.class(i)) {
                *x += 1. / FAMILIES as f64;
            }
        }
        s
    }
    /// Where the lines stand on the mean after the generations so far, worked apart: the
    /// shares they began in carried through the chain one generation at a time.
    fn forgotten(&self) -> [f64; CLASSES] {
        let mut shares = [0.; CLASSES];
        for c in &self.begun {
            if let Some(s) = shares.get_mut(*c) {
                *s += 1. / FAMILIES as f64;
            }
        }
        for _ in 0..self.generation {
            let mut next = [0.; CLASSES];
            for (k, s) in shares.iter().enumerate() {
                let up = if k + 1 < CLASSES { self.up } else { 0. };
                let down = if k > 0 { self.down } else { 0. };
                for (to, share) in [(k + 1, up), (k.wrapping_sub(1), down), (k, 1. - up - down)] {
                    if let Some(n) = next.get_mut(to) {
                        *n += s * share;
                    }
                }
            }
            shares = next;
        }
        shares
    }
    /// The law: each class the one below it times rising over falling, all adding to one.
    pub fn settled(&self) -> [f64; CLASSES] {
        let total = self.ratio.law_sum(CLASSES);
        let mut out = [0.; CLASSES];
        for (k, o) in out.iter_mut().enumerate() {
            *o = self.ratio.law(k + 1) / total;
        }
        out
    }
}

impl Model for Mobility {
    fn set(&mut self, values: &[f64]) {
        let [up, down, start] = kit::read(values, MOBILITY_PARAMS);
        let start = start as usize;
        if (up, down, start) != (self.up, self.down, self.start) {
            (self.up, self.down, self.start) = (up, down, start.min(CLASSES));
            self.found();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.moving = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(1. / GENERATION)) {
            self.generation();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let names = CLASS_NAMES;
        let n = FAMILIES as f64;
        // Until the lines have forgotten where they began, the shares measure their start, not
        // where they settle: scored once the chain worked apart from the start (each
        // generation a family rises by its chance and falls by its, kept in at the ends) is
        // within its chance spread of the settled shares in every class.
        let settled = self.settled();
        let crossed = self
            .forgotten()
            .iter()
            .zip(settled)
            .all(|(d, l)| (d - l).abs() < (l * (1. - l) / n).sqrt());
        let mut out: Vec<Observable> = names
            .iter()
            .zip(self.shares().iter().zip(self.settled()))
            .map(|(name, (s, l))| {
                let o = Observable::new(name, *s)
                    .word("share")
                    .against(l)
                    .spread((l * (1. - l) / n).sqrt());
                o.waiting_if(!crossed)
            })
            .collect();
        let moved = (0..FAMILIES)
            .filter(|i| Some(&self.class(*i)) != self.begun.get(*i))
            .count();
        out.push(
            Observable::new("not in the class their line began in", moved as f64 / n).word("share"),
        );
        out.push(Observable::new("generation", f64::from(self.generation)));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A building of five floors, the highest class on top: each family a lit window on
        // its floor, in the colour of the class its line began in.
        let (x0, x1) = (0.16f32, 1.2f32);
        let floor_h = 0.16f32;
        let ground = 0.9f32;
        let wall = [0.2, 0.2, 0.26];
        stage.rect(
            [x0 - 0.02, ground - floor_h * CLASSES as f32 - 0.03],
            [x1 + 0.02, ground],
            0.01,
            wall,
            1.,
            0.,
        );
        // The roof's edge and each floor's slab.
        for c in 0..=CLASSES {
            let y = ground - floor_h * c as f32;
            stage.rect(
                [x0 - 0.03, y - 0.006],
                [x1 + 0.03, y + 0.006],
                0.003,
                kit::shade(ink::MUTED, 0.4),
                1.,
                0.,
            );
        }
        let mut on_floor = [0usize; CLASSES];
        let per_row = 90usize;
        let w = (x1 - x0 - 0.02) / per_row as f32;
        for i in 0..FAMILIES {
            let c = self.class(i);
            let k = on_floor.get(c).copied().unwrap_or(0);
            if let Some(n) = on_floor.get_mut(c) {
                *n += 1;
            }
            let (row, col) = (k / per_row, k % per_row);
            let y = ground - floor_h * c as f32 - 0.03 - 0.028 * row as f32;
            let x = x0 + 0.01 + w * col as f32;
            let began = self.begun.get(i).copied().unwrap_or(0);
            let lit = CLASS_INK.get(began).copied().unwrap_or(ink::INK);
            stage.rect(
                [x + w * 0.15, y - 0.018],
                [x + w * 0.85, y],
                0.002,
                lit,
                0.95,
                0.4,
            );
        }
        for (c, law) in self.settled().iter().enumerate() {
            let y = 0.9 - 0.16 * c as f32 - 0.02;
            // The law's share as a mark on the floor: where its windows would reach.
            let reach = (law * FAMILIES as f64) as f32;
            let x = 0.17 + (1.2 - 0.16 - 0.02) / 90. * reach.min(90.);
            stage.line([x, y - 0.1], [x, y + 0.012], 0.002, ink::INK, 0.7, 0.);
            stage.tag(
                [1.26, y],
                format!("{}%", crate::short(100. * law)),
                ink::MUTED,
                Anchor::Start,
            );
        }
        stage.tag([1.26, 0.1], "the law's share", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.06, 0.06],
            format!("generation {}", self.generation),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let law = self.settled().last().copied().unwrap_or(0.);
        let end = f64::from(self.generation).max(40.);
        Plot {
            x: Axis::new("generation", 0., end),
            y: Axis::new("highest class's share", 0., 1.),
            series: vec![
                Series::measured("families", Trace::Line, self.trace.to_vec(), ink::COOL),
                Series::theory("where it settles", Trace::Level, vec![[0., law]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.found();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.52]), Some([0.4, 0.36])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.coin), ("random-walk", &self.walk)]
    }
    /// The building in three dimensions: a storey for each class, the highest on top, each
    /// family a figure standing on its class's storey and glowing in the colour of the class
    /// its line began in; a gold post on each storey where the law's share of the families
    /// would end.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let law = self.settled();
        let marks: Vec<usize> = law
            .iter()
            .map(|l| (l * FAMILIES as f64).round() as usize)
            .collect();
        let notes: Vec<String> = law
            .iter()
            .map(|l| format!("(the law: {})", crate::short(l * FAMILIES as f64)))
            .collect();
        let mut s = crate::socio::town::storeys(
            &self.on_storeys(),
            &marks,
            &CLASS_INK,
            &CLASS_NAMES,
            &notes,
        );
        s.flat.tag(
            [0.06, 0.07],
            format!("generation {}", self.generation),
            ink::INK,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.93],
            "colour: the class a line began in",
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.3, 0.]), Some([0., 1.4, 0.])];
        Some(s)
    }
}

pub const CLASS_NAMES: [&str; CLASSES] = [
    "lowest class",
    "second class",
    "middle class",
    "fourth class",
    "highest class",
];

impl Mobility {
    /// The families on each class's storey, by the class their line began in (the
    /// lowest-born first).
    pub fn on_storeys(&self) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); CLASSES];
        for i in 0..FAMILIES {
            if let Some(f) = out.get_mut(self.class(i)) {
                f.push(self.begun.get(i).copied().unwrap_or(0));
            }
        }
        for f in &mut out {
            f.sort_unstable();
        }
        out
    }
}

pub const MOBILITY: Lens = Lens {
    scale: Some(4),
    built_from: &["coin", "random-walk"],
    params: MOBILITY_PARAMS,
    switches: &[Switch::part(
        "families moving between classes",
        "random-walk",
        &CLASS_NAMES,
    )],
    poke: Some("From the first generation"),
    ..Lens::new(
        "mobility",
        "Families rise and fall between classes",
        Level::Sociology,
        "10A",
        |seed| Box::new(Mobility::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_stands_on_its_class_storey_in_the_colour_it_began_in() {
        use crate::socio::town::{SLOTS, STOREY_PLACES};
        let per = STOREY_PLACES[0] * STOREY_PLACES[1];
        let mut m = Mobility::new(3);
        for _ in 0..20 {
            m.step(crate::dt!(0.4));
            let s = m.solid().unwrap();
            let mut want = [[0usize; CLASSES]; CLASSES];
            for i in 0..FAMILIES {
                want[m.class(i)][m.begun[i]] += 1;
            }
            for (f, kinds) in want.iter().enumerate() {
                let shown = &s.data[SLOTS + f * per..SLOTS + (f + 1) * per];
                for (k, n) in kinds.iter().enumerate() {
                    assert_eq!(shown.iter().filter(|v| **v == k as f32).count(), *n);
                }
                assert_eq!(
                    shown.iter().filter(|v| **v >= 0.).count(),
                    kinds.iter().sum::<usize>()
                );
            }
            let marks = s.data[7] as usize;
            for (f, l) in m.settled().iter().enumerate() {
                assert_eq!(s.data[marks + f], (l * FAMILIES as f64).round() as f32);
            }
        }
    }
    #[test]
    fn every_family_is_a_lit_window_on_its_class_floor() {
        let mut m = Mobility::new(2);
        for _ in 0..20 {
            m.step(crate::dt!(0.1));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            for c in 0..CLASSES {
                let y_top = 0.9 - 0.16 * (c + 1) as f32;
                let y_bottom = 0.9 - 0.16 * c as f32;
                let lit = stage
                    .sprites
                    .iter()
                    .filter(|p| {
                        p.shape == crate::Shape::Box
                            && p.size == 0.002
                            && p.b[1] > y_top
                            && p.b[1] < y_bottom
                    })
                    .count();
                let there = (0..FAMILIES).filter(|i| m.class(*i) == c).count();
                assert_eq!(lit, there, "class {c}");
            }
        }
    }

    #[test]
    fn wherever_the_lines_begin_the_shares_settle_as_a_geometric_sequence() {
        for (up, down, start) in [(0.15, 0.15, 1.), (0.1, 0.3, 5.), (0.3, 0.1, 1.)] {
            let mut m = Mobility::new(2);
            m.set(&[up, down, start]);
            for _ in 0..150 {
                m.generation();
            }
            let mut mean = [0.; CLASSES];
            for _ in 0..400 {
                m.generation();
                for (a, s) in mean.iter_mut().zip(m.shares()) {
                    *a += s / 400.;
                }
            }
            for (a, l) in mean.iter().zip(m.settled()) {
                assert!(
                    (a - l).abs() < 0.02,
                    "{up} {down}: {mean:?} {:?}",
                    m.settled()
                );
            }
        }
        let mut m = Mobility::new(1);
        m.set(&[0.2, 0.2, 0.]);
        assert!(m.settled().iter().all(|s| (s - 0.2).abs() < 1e-12));
        // Without moving, the shares stay where the lines began.
        m.set(&[0.1, 0.3, 5.]);
        m.switch(0, false);
        for _ in 0..50 {
            m.generation();
        }
        assert!((m.shares().last().copied().unwrap_or(0.) - 1.).abs() < 1e-12);
    }
}
