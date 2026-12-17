use crate::Switch;
use crate::math::Coin;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value,
};

/// A trait carried on the X: a mother with one changed X and one plain, a father with a
/// plain X and a Y. Each child takes one of hers by a coin and one of his by a coin.
#[derive(Clone)]
pub struct SexLinked {
    pub hers: Coin,
    pub his: Coin,
    pub rate: crate::Rate,
    pub plain_father: bool,
    /// Children counted: daughters plain, carrying, showing; sons plain, showing.
    pub counts: [u64; 5],
    pub recent: crate::Tape<u8>,
    pub clock: crate::Carry,
}

/// Children the family scene shows (its 10 × 8 places).
pub const CHILDREN_SHOWN: usize = 80;

pub const SEX_PARAMS: &[Param] = &[Param::new("children a second", 1., 60., 12.).of::<PerSecond>()];

impl SexLinked {
    pub fn new(seed: u64) -> Self {
        Self {
            hers: Coin::new(seed),
            his: Coin::new(seed + 1),
            rate: crate::rate!(12.),
            plain_father: true,
            counts: [0; 5],
            recent: crate::Tape::new(160),
            clock: crate::Carry::default(),
        }
    }
    /// One child: which of her two, which of his two.
    pub fn child(&mut self) {
        let (changed, y) = (self.hers.flip(), self.his.flip());
        let kind = match (y, changed, self.plain_father) {
            (true, false, _) => 3,
            (true, true, _) => 4,
            (false, false, true) => 0,
            (false, true, true) | (false, false, false) => 1,
            (false, true, false) => 2,
        };
        if let Some(c) = self.counts.get_mut(kind) {
            *c += 1;
        }
        self.recent.push(kind as u8);
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.counts = [0; 5];
        self.recent.clear();
        self.hers.clear();
        self.his.clear();
    }
}

impl Model for SexLinked {
    fn set(&mut self, values: &[f64]) {
        self.rate = crate::Rate::or_none(value(values, SEX_PARAMS, 0));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.plain_father {
            self.plain_father = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, self.rate) {
            self.child();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [plain, carrying, showing, sons_plain, sons_showing] = self.counts.map(|c| c as f64);
        let (born_sons, born_daughters) = (sons_plain + sons_showing, plain + carrying + showing);
        let daughters = born_daughters.max(1.);
        vec![
            Observable::share(
                "sons who show it",
                "share of sons",
                sons_showing,
                born_sons,
                0.5,
            ),
            Observable::share(
                "daughters who carry it unseen",
                "share of daughters",
                carrying,
                born_daughters,
                0.5,
            ),
            Observable::new("daughters who show it", showing / daughters)
                .word("share of daughters")
                .against(0.)
                .spread(1e-6)
                .waiting_if(born_daughters == 0.),
            Observable::new("children", born_sons + born_daughters),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The parents above (a ring a woman, a square a man; half filled: carries it; filled:
        // shows it), their children below.
        let person = |stage: &mut Stage, at: [f32; 2], r: f32, kind: u8| {
            let man = kind >= 3;
            let c = if man { ink::COOL } else { ink::PINK };
            let shows = kind == 2 || kind == 4;
            if man {
                stage.rect(
                    [at[0] - r, at[1] - r],
                    [at[0] + r, at[1] + r],
                    r * 0.2,
                    c,
                    if shows { 1. } else { 0.3 },
                    0.2,
                );
            } else {
                stage.ring(at, r, r * 0.3, c, 1., 0.2);
                if shows {
                    stage.disc(at, r * 0.8, c, 1., 0.3);
                } else if kind == 1 {
                    stage.disc(at, r * 0.4, c, 1., 0.3);
                }
            }
        };
        person(stage, [0.7, 0.2], 0.05, 1);
        person(
            stage,
            [0.9, 0.2],
            0.05,
            if self.plain_father { 3 } else { 4 },
        );
        stage.line([0.75, 0.2], [0.85, 0.2], 0.003, ink::MUTED, 1., 0.);
        stage.line([0.8, 0.2], [0.8, 0.3], 0.003, ink::MUTED, 1., 0.);
        for (i, kind) in self.recent.iter().enumerate() {
            let (c, r) = (i % 20, i / 20);
            person(
                stage,
                [0.2 + 0.063 * c as f32, 0.4 + 0.068 * r as f32],
                0.02,
                *kind,
            );
        }
        stage.tag(
            [0.1, 0.08],
            "rings daughters, squares sons; a dot inside: carries it; filled: shows it",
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
        let law = if self.plain_father {
            [0.25, 0.25, 0., 0.25, 0.25]
        } else {
            [0., 0.25, 0.25, 0.25, 0.25]
        };
        let dots: Vec<[f64; 2]> = law
            .iter()
            .enumerate()
            .map(|(i, v)| [i as f64, *v])
            .collect();
        Plot {
            x: Axis::new(
                "daughters: plain, carrying, showing; sons: plain, showing",
                -0.5,
                4.5,
            ),
            y: Axis::new("share of children", 0., 0.5),
            series: vec![
                Series::measured("counted", Trace::Bars, bars, ink::PINK),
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
    /// The latest children as figures, daughters in dresses and sons in trousers, plain
    /// grey, carrying pink, showing red, the parents larger in front. `D(1)` 0 (the X
    /// trait), `D(2)` 1 when the father shows it, `D(16 + i)` child i's kind (−1 none).
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "family",
            View {
                at: [0., 0.1, 0.4],
                distance: 4.4,
                yaw: 0.15,
                pitch: 0.6,
            },
        );
        s.put(1, 0.);
        s.put(2, if self.plain_father { 0. } else { 1. });
        let start = self.recent.len().saturating_sub(CHILDREN_SHOWN);
        let shown: Vec<u8> = self.recent.iter().skip(start).copied().collect();
        for i in 0..CHILDREN_SHOWN {
            s.put(16 + i, shown.get(i).map_or(-1., |k| f32::from(*k)));
        }
        let of = |k: u8| shown.iter().filter(|x| **x == k).count();
        s.key(&[
            (
                format!(
                    "daughters: {} plain, {} carrying, {} showing",
                    of(0),
                    of(1),
                    of(2)
                ),
                ink::PINK,
            ),
            (
                format!("sons: {} plain, {} showing", of(3), of(4)),
                ink::COOL,
            ),
        ]);
        s.spots = vec![Some([-0.35, 0.3, 1.47]), Some([0.35, 0.3, 1.47])];
        Some(s)
    }
}

pub const SEX_LINKED: Lens = Lens {
    scale: Some(0),
    built_from: &["coin"],
    params: SEX_PARAMS,
    switches: &[Switch::term(
        "the father's plain X",
        &["daughters who show it"],
    )],
    poke: Some("Count afresh"),
    ..Lens::new(
        "x-linked",
        "A trait carried on the X",
        Level::Biology,
        "1C",
        |seed| Box::new(SexLinked::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_figure_is_one_of_the_latest_children() {
        let mut s = SexLinked::new(7);
        for n in 0..300 {
            s.child();
            if n == 150 {
                s.switch(0, false);
            }
            let p = s.solid().unwrap();
            let start = s.recent.len().saturating_sub(CHILDREN_SHOWN);
            for i in 0..CHILDREN_SHOWN {
                let want = s
                    .recent
                    .iter()
                    .nth(start + i)
                    .map_or(-1., |k| f32::from(*k));
                assert_eq!(p.data.get(16 + i).copied(), Some(want));
            }
            assert_eq!(
                p.data.get(2).copied(),
                Some(if s.plain_father { 0. } else { 1. })
            );
        }
    }
    #[test]
    fn half_the_sons_show_it_and_no_daughter_does() {
        let mut s = SexLinked::new(5);
        for _ in 0..8000 {
            s.child();
        }
        let [plain, carrying, showing, sons_plain, sons_showing] = s.counts.map(|c| c as f64);
        assert!(showing == 0.);
        assert!((sons_showing / (sons_plain + sons_showing) - 0.5).abs() < 0.03);
        assert!((carrying / (plain + carrying) - 0.5).abs() < 0.03);
        s.switch(0, false);
        for _ in 0..8000 {
            s.child();
        }
        assert!(s.counts[0] == 0 && s.counts[2] > 1500);
    }
}
