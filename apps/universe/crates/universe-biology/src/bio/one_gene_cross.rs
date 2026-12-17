use crate::Switch;
use crate::math::Galton;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink,
    value,
};

/// One gene, two forms: each offspring's two copies fall through two pegs.
#[derive(Clone)]
pub struct Monohybrid {
    /// Each ball an offspring: a step right at a peg is a copy of A.
    pub pegs: Galton,
    pub share: f64,
    pub dominant: bool,
    /// Whether each parent's copy is drawn on its own (two pegs, the binomial); without it
    /// one draw gives both copies, A from both parents or from neither.
    pub apart: bool,
    pub dice: Dice,
    /// Offspring by their copies of A: none, one, two.
    pub counts: [u64; 3],
    pub recent: Vec<usize>,
}

pub const MONO_PARAMS: &[Param] = &[Param::new("A among each parent's gametes", 0.1, 0.9, 0.5)];

impl Monohybrid {
    pub fn new(seed: u64) -> Self {
        Self {
            pegs: Galton::with(seed, 48, 2, 0.5),
            share: 0.5,
            dominant: true,
            apart: true,
            dice: Dice::new(seed ^ 0x6e6e),
            counts: [0; 3],
            recent: Vec::new(),
        }
    }
    pub fn clear(&mut self) {
        self.pegs.walk.walkers.right = self.share;
        self.pegs.empty();
        self.counts = [0; 3];
        self.recent.clear();
    }
    /// The law: the shares with none, one and two copies of A.
    pub fn law(&self) -> [f64; 3] {
        let p = self.share;
        [(1. - p) * (1. - p), 2. * p * (1. - p), p * p]
    }
    pub fn shares(&self) -> [f64; 3] {
        let n = self.counts.iter().sum::<u64>().max(1) as f64;
        self.counts.map(|c| c as f64 / n)
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        if self.pegs.fall(dt) {
            for k in self.pegs.rights() {
                let copies = if self.apart {
                    k.clamp(0., 2.) as usize
                } else if self.dice.range(0., 1.) < self.share {
                    2
                } else {
                    0
                };
                if let Some(c) = self.counts.get_mut(copies) {
                    *c += 1;
                }
                self.recent.push(copies);
            }
            let over = self.recent.len().saturating_sub(240);
            self.recent.drain(..over);
        }
    }
}

impl Model for Monohybrid {
    fn set(&mut self, values: &[f64]) {
        let p = value(values, MONO_PARAMS, 0);
        if p != self.share {
            self.share = p;
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.dominant {
            self.dominant = on;
        }
        if index == 1 && on != self.apart {
            self.apart = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let born = self.counts.iter().sum::<u64>() as f64;
        let law = self.law();
        // With dominance, one copy of A looks like two; without it only two copies do.
        let [_, c1, c2] = self.counts.map(|c| c as f64);
        let looking = if self.dominant { c1 + c2 } else { c2 };
        vec![
            Observable::share(
                "with the look of A",
                "share",
                looking,
                born,
                law[1] + law[2],
            ),
            Observable::share("carrying one copy of each", "share", c1, born, law[1]),
            Observable::new("offspring", born),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The offspring as peas: yellow with A's look, green without; a carrier is ringed.
        // Without dominance, a carrier is in between.
        let n = self.recent.len();
        stage.grid([0.15, 0.16], [1.45, 0.78], 240, |i| {
            let copies = *self.recent.get(i)?;
            let newest = i + 48 >= n;
            let c = match (copies, self.dominant) {
                (0, _) => ink::GREEN,
                (1, false) => ink::mix(ink::GREEN, ink::GOLD, 0.5),
                _ => ink::GOLD,
            };
            Some((
                c,
                if copies == 1 { 0.7 } else { 1. },
                if newest { 0.7 } else { 0.2 },
            ))
        });
        let s = self.shares();
        stage.tag(
            [0.15, 0.09],
            "each pea an offspring; paler: one copy of each form",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [0.15, 0.88],
            format!(
                "two A: {} %   one of each: {} %   no A: {} %",
                crate::short(s[2] * 100.),
                crate::short(s[1] * 100.),
                crate::short(s[0] * 100.)
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (s, law) = (self.shares(), self.law());
        let bars: Vec<[f64; 2]> = s.iter().enumerate().map(|(i, v)| [i as f64, *v]).collect();
        let dots: Vec<[f64; 2]> = law
            .iter()
            .enumerate()
            .map(|(i, v)| [i as f64, *v])
            .collect();
        Plot {
            x: Axis::new("copies of A", -0.5, 2.5),
            y: Axis::new("share of offspring", 0., 1.),
            series: vec![
                Series::measured("counted", Trace::Bars, bars, ink::GOLD),
                Series::theory("the law", Trace::Dots, dots),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.pegs)]
    }
    /// The latest offspring as peas in open pods, eight a pod, oldest first: aa green, AA
    /// yellow, Aa yellow where one A is enough and in between where it is not (`D(2)`).
    /// `D(PEA_SLOTS + i)` 0 none, 1 aa, 2 Aa, 3 AA.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "peas",
            View {
                at: [0., 0., 0.2],
                distance: 5.0,
                yaw: 0.2,
                pitch: 0.8,
            },
        );
        s.put(1, 0.);
        s.put(2, if self.dominant { 1. } else { 0. });
        let start = self.recent.len().saturating_sub(PODS * 8);
        for i in 0..PODS * 8 {
            let kind = self.recent.get(start + i).map_or(0., |c| *c as f32 + 1.);
            s.put(PEA_SLOTS + i, kind);
        }
        let shown = self.recent.get(start..).unwrap_or(&[]);
        let of = |c: usize| shown.iter().filter(|x| **x == c).count();
        s.key(&[
            (format!("{} AA", of(2)), ink::GOLD),
            (format!("{} Aa", of(1)), ink::INK),
            (format!("{} aa", of(0)), ink::GREEN),
        ]);
        s.spots = vec![Some([0., 0.05, 0.])];
        Some(s)
    }
    crate::inside!(pegs);
}

/// Pods in the scene, eight peas each, and where it reads the peas.
pub const PODS: usize = 30;
pub const PEA_SLOTS: usize = 16;

pub const MONOHYBRID: Lens = Lens {
    scale: Some(-2),
    built_from: &["binomial"],
    params: MONO_PARAMS,
    switches: &[
        Switch::term("one copy enough for the look", &["with the look of A"]),
        Switch::part(
            "each parent's copy drawn on its own",
            "binomial",
            &["carrying one copy of each"],
        ),
    ],
    poke: Some("Count afresh"),
    ..Lens::new(
        "one-gene-cross",
        "One gene, crossed",
        Level::Biology,
        "1C",
        |seed| Box::new(Monohybrid::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pods_hold_the_latest_offspring_as_counted() {
        let mut m = Monohybrid::new(2);
        for _ in 0..60 {
            m.step(crate::dt!(0.1));
            let s = m.solid().unwrap();
            let peas = s.data.get(PEA_SLOTS..PEA_SLOTS + PODS * 8).unwrap_or(&[]);
            let start = m.recent.len().saturating_sub(PODS * 8);
            for c in 0..3 {
                let shown = peas.iter().filter(|v| **v == c as f32 + 1.).count();
                let held = m.recent.iter().skip(start).filter(|x| **x == c).count();
                assert_eq!(shown, held);
            }
        }
        assert!(!m.recent.is_empty());
    }
    #[test]
    fn one_gene_sorts_three_to_one_and_without_dominance_one_two_one() {
        let mut m = Monohybrid::new(5);
        for _ in 0..6000 {
            m.advance(crate::dt!(1. / 60.));
        }
        let s = m.shares();
        let n = m.counts.iter().sum::<u64>() as f64;
        assert!(n > 2000.);
        assert!(
            (s[1] + s[2] - 0.75).abs() < 0.03 && (s[1] - 0.5).abs() < 0.035,
            "{s:?}"
        );
        assert!((s[2] - 0.25).abs() < 0.03);
    }

    #[test]
    fn one_draw_for_both_copies_leaves_no_carriers() {
        let mut m = Monohybrid::new(5);
        m.switch(1, false);
        for _ in 0..1200 {
            m.advance(crate::dt!(1. / 60.));
        }
        let s = m.shares();
        assert!(m.counts.iter().sum::<u64>() > 300);
        // No Aa at all, against the binomial's 2p(1 − p); AA as often as A is drawn.
        assert_eq!(m.counts[1], 0);
        assert!((s[2] - 0.5).abs() < 0.08, "{s:?}");
    }
}
