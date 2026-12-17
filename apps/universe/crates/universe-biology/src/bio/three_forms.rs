use crate::Switch;
use crate::math::Coin;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value,
};

/// A gene with three forms, two of which both show when together: a parent with A and o,
/// a parent with B and o, and each child takes one form from each by a coin.
#[derive(Clone)]
pub struct BloodTypes {
    pub hers: Coin,
    pub his: Coin,
    pub rate: crate::Rate,
    pub hidden: bool,
    /// Children counted by what they show: A, B, both, neither.
    pub counts: [u64; 4],
    /// The latest children, each whether it took A from her and whether B from him.
    pub recent: crate::Tape<(bool, bool)>,
    pub clock: crate::Carry,
}

/// Children the family scene shows (its 12 × 10 places).
pub const CELLS_SHOWN: usize = 120;

pub const BLOOD_PARAMS: &[Param] =
    &[Param::new("children a second", 1., 60., 12.).of::<PerSecond>()];

impl BloodTypes {
    pub fn new(seed: u64) -> Self {
        Self {
            hers: Coin::new(seed),
            his: Coin::new(seed + 1),
            rate: crate::rate!(12.),
            hidden: true,
            counts: [0; 4],
            recent: crate::Tape::new(200),
            clock: crate::Carry::default(),
        }
    }
    /// One child: A or o from her, B or o from him.
    pub fn child(&mut self) {
        let took = (self.hers.flip(), self.his.flip());
        if let Some(c) = self.counts.get_mut(look(took)) {
            *c += 1;
        }
        self.recent.push(took);
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.counts = [0; 4];
        self.recent.clear();
        self.hers.clear();
        self.his.clear();
    }
}

impl Model for BloodTypes {
    fn set(&mut self, values: &[f64]) {
        self.rate = crate::Rate::or_none(value(values, BLOOD_PARAMS, 0));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.hidden {
            self.hidden = on;
            // Without the hidden form each parent has only its own: every child shows both.
            (self.hers.p, self.his.p) = if on { (0.5, 0.5) } else { (1., 1.) };
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, self.rate) {
            self.child();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let born = self.counts.iter().sum::<u64>();
        let names = ["show A", "show B", "show both", "show neither"];
        let mut out: Vec<Observable> = names
            .into_iter()
            .zip(self.counts)
            .map(|(name, c)| Observable::share(name, "share", c as f64, born as f64, 0.25))
            .collect();
        out.push(Observable::new("children", born as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The parents above, each a pair of forms; the children below, each a pair.
        let inks = [ink::HOT, ink::COOL, ink::DIM];
        let pair = |stage: &mut Stage, at: [f32; 2], r: f32, one: usize, two: usize| {
            for (dx, kind) in [(-r, one), (r, two)] {
                let c = inks.get(kind).copied().unwrap_or(ink::DIM);
                stage.disc(
                    [at[0] + dx, at[1]],
                    r,
                    c,
                    if kind == 2 { 0.6 } else { 1. },
                    0.3,
                );
            }
        };
        let none = if self.hidden { 2 } else { 0 };
        pair(stage, [0.65, 0.2], 0.03, 0, none);
        let none = if self.hidden { 2 } else { 1 };
        pair(stage, [0.95, 0.2], 0.03, 1, none);
        stage.line([0.72, 0.2], [0.88, 0.2], 0.003, ink::MUTED, 1., 0.);
        stage.line([0.8, 0.2], [0.8, 0.3], 0.003, ink::MUTED, 1., 0.);
        for (i, (a, b)) in self.recent.iter().enumerate() {
            let (c, r) = (i % 25, i / 25);
            let at = [0.2 + 0.05 * c as f32, 0.4 + 0.065 * r as f32];
            let (one, two) = (if *a { 0 } else { 2 }, if *b { 1 } else { 2 });
            pair(stage, at, 0.011, one, two);
        }
        stage.tag(
            [0.1, 0.08],
            "red A, blue B, grey the hidden form o; each child one from each parent",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let n = self.counts.iter().sum::<u64>().max(1) as f64;
        let bars: Vec<[f64; 2]> = self
            .counts
            .iter()
            .enumerate()
            .map(|(i, c)| [i as f64, *c as f64 / n])
            .collect();
        let dots: Vec<[f64; 2]> = (0..4).map(|i| [f64::from(i), 0.25]).collect();
        Plot {
            x: Axis::new("shows A, B, both, neither", -0.5, 3.5),
            y: Axis::new("share of children", 0., 0.6),
            series: vec![
                Series::measured("counted", Trace::Bars, bars, ink::WARM),
                Series::theory("the law", Trace::Dots, dots),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.hers), ("coin", &self.his)]
    }
    /// The latest children as one red cell each, with the A antigens (spikes), the B
    /// antigens (knobs), both or neither on it; the mother's and father's cells larger in
    /// front. `D(1)` 1 (blood types), `D(16 + i)` child i's look (0 A, 1 B, 2 both,
    /// 3 neither; −1 none).
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "family",
            View {
                at: [0., 0.05, 0.4],
                distance: 4.0,
                yaw: 0.15,
                pitch: 0.75,
            },
        );
        s.put(1, 1.);
        let start = self.recent.len().saturating_sub(CELLS_SHOWN);
        let shown: Vec<usize> = self.recent.iter().skip(start).map(|t| look(*t)).collect();
        for i in 0..CELLS_SHOWN {
            s.put(16 + i, shown.get(i).map_or(-1., |k| *k as f32));
        }
        let of = |k: usize| shown.iter().filter(|x| **x == k).count();
        s.flat.tag(
            [0.06, 0.07],
            format!(
                "A {}, B {}, both {}, neither {}",
                of(0),
                of(1),
                of(2),
                of(3)
            ),
            ink::INK,
            Anchor::Start,
        );
        s.spots = vec![Some([-0.35, 0.1, 1.53]), Some([0.35, 0.1, 1.53])];
        Some(s)
    }
}

/// What a child shows (0 A, 1 B, 2 both, 3 neither), from whether it took A and whether B.
pub const fn look(took: (bool, bool)) -> usize {
    match took {
        (true, false) => 0,
        (false, true) => 1,
        (true, true) => 2,
        (false, false) => 3,
    }
}

pub const BLOOD_TYPES: Lens = Lens {
    scale: Some(0),
    built_from: &["coin"],
    params: BLOOD_PARAMS,
    switches: &[Switch::term(
        "the hidden form each parent carries",
        &["show A", "show B", "show both", "show neither"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "three-forms",
        "A gene with three forms",
        Level::Biology,
        "1C",
        |seed| Box::new(BloodTypes::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_cell_is_one_of_the_latest_children() {
        let mut b = BloodTypes::new(7);
        for n in 0..300 {
            b.child();
            if n == 150 {
                b.switch(0, false);
            }
            let p = b.solid().unwrap();
            let start = b.recent.len().saturating_sub(CELLS_SHOWN);
            for i in 0..CELLS_SHOWN {
                let want = b
                    .recent
                    .iter()
                    .nth(start + i)
                    .map_or(-1., |t| look(*t) as f32);
                assert_eq!(p.data.get(16 + i).copied(), Some(want));
            }
        }
    }
    #[test]
    fn a_and_o_crossed_with_b_and_o_gives_four_looks_a_quarter_each() {
        let mut b = BloodTypes::new(4);
        for _ in 0..20_000 {
            b.child();
        }
        for c in b.counts {
            assert!((c as f64 / 20_000. - 0.25).abs() < 0.015, "{:?}", b.counts);
        }
        b.switch(0, false);
        for _ in 0..200 {
            b.child();
        }
        assert_eq!(b.counts, [0, 0, 200, 0]);
    }
}
