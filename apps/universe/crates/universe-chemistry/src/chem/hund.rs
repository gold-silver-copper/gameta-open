//! Hund's rule: electrons in one subshell's orbitals take every arrangement Pauli allows (no
//! two in the same orbital with the same spin), and the lowest is the one with the most pairs
//! of parallel spins, which keep apart (the exchange): one to an orbital, spins alike, before
//! any orbital takes a second.

use crate::kit::{self, pen};
use crate::phys::atoms::subshell_holds;
use crate::phys::quantum::spin_states;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};

const TURNS: Slider<Pure> = Slider::new(0, Range::new("subshell l (p 1, d 2)", 1., 2., 1.).whole());
const ELECTRONS: Slider<count::Electrons> =
    Slider::new(1, Range::new("electrons in it", 1., 10., 4.).whole());

pub const HUND_PARAMS: &[Param] = &[TURNS.param, ELECTRONS.param];

const STATE: Q<count::States> = Q::new(1.);
const PAIR: Q<count::Pairs> = Q::new(1.);
const ELECTRON: Q<count::Electrons> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const POINT: Q<count::Points> = Q::new(1.);

/// An arrangement: for each place (orbital m, spin), how many electrons are there.
type Arrangement = Vec<u32>;

/// Every way to put `k` electrons in `places` places (orbital by orbital, spin up then down),
/// at most `most` to a place.
fn arrangements(k: u32, places: usize, most: u32) -> Vec<Arrangement> {
    let mut out = Vec::new();
    let mut now = vec![0; places];
    fn go(i: usize, left: u32, most: u32, now: &mut Vec<u32>, out: &mut Vec<Arrangement>) {
        if i == now.len() {
            if left == 0 {
                out.push(now.clone());
            }
            return;
        }
        for c in 0..=left.min(most) {
            if let Some(p) = now.get_mut(i) {
                *p = c;
            }
            go(i + 1, left - c, most, now, out);
        }
        if let Some(p) = now.get_mut(i) {
            *p = 0;
        }
    }
    go(0, k, most, &mut now, &mut out);
    out
}

/// An arrangement's electrons of spin up and of spin down.
fn spins(a: &[u32]) -> (u32, u32) {
    (a.iter().step_by(2).sum(), a.iter().skip(1).step_by(2).sum())
}

/// How many pairs of an arrangement's electrons have parallel spins: of the up ones, and of
/// the down ones.
fn parallel_pairs(a: &[u32]) -> u32 {
    let (up, down) = spins(a);
    up * up.saturating_sub(1) / 2 + down * down.saturating_sub(1) / 2
}

/// Its unpaired electrons: the difference of up and down.
fn unpaired(a: &[u32]) -> u32 {
    let (up, down) = spins(a);
    up.abs_diff(down)
}

/// One subshell's electrons, every arrangement Pauli allows, and the lowest.
pub struct Hund {
    pub l: u32,
    pub k: u32,
    /// Whether no two electrons share an orbital and a spin.
    pub excluded: bool,
    pub all: Vec<Arrangement>,
    pub lowest: Arrangement,
    /// How many arrangements the picture has shown.
    pub shown: Q<count::Points>,
}

impl Hund {
    pub fn new() -> Self {
        let mut h = Self {
            l: 1,
            k: 4,
            excluded: true,
            all: Vec::new(),
            lowest: Vec::new(),
            shown: POINT * 0.,
        };
        h.arrange();
        h
    }
    /// The places: each of the subshell's states (exclusion's own law: 2(2l + 1)), one electron
    /// at most to each; without exclusion, its orbitals' spins only, any number to each.
    fn arrange(&mut self) {
        let places = subshell_holds(self.l).value().round().max(0.) as usize;
        let most = if self.excluded { 1 } else { self.k };
        self.all = arrangements(self.k, places, most);
        self.lowest = self
            .all
            .iter()
            .max_by_key(|a| (parallel_pairs(a), std::cmp::Reverse(first_place(a))))
            .cloned()
            .unwrap_or_default();
        self.shown = POINT * 0.;
    }
    /// The spin of the lowest arrangement, S = unpaired / 2, and its states along an axis,
    /// 2S + 1 (spin's own law).
    pub fn multiplicity(&self) -> f64 {
        spin_states(f64::from(unpaired(&self.lowest)) / 2.)
    }
}

/// An arrangement's places filled first, for one picture among equals: the earliest.
fn first_place(a: &[u32]) -> usize {
    a.iter().position(|c| *c > 0).unwrap_or(0)
}

impl Default for Hund {
    fn default() -> Self {
        Self::new()
    }
}

/// Hund's lowest, worked apart: `k` electrons in 2l + 1 orbitals, one to each with spins alike
/// first; its unpaired electrons and its pairs of parallel spins; and the arrangements Pauli
/// allows, 2(2l + 1) states choose k.
fn by_hand(l: u32, k: u32) -> (u32, u32, u64) {
    let orbitals = 2 * l + 1;
    let up = k.min(orbitals);
    let down = k - up;
    let choose = |n: u64, r: u64| (1..=r).fold(1u64, |c, i| c * (n + 1 - i) / i);
    (
        up - down,
        up * up.saturating_sub(1) / 2 + down * down.saturating_sub(1) / 2,
        choose(u64::from(2 * orbitals), u64::from(k)),
    )
}

impl Model for Hund {
    fn set(&mut self, values: &[f64]) {
        let l = TURNS.read(values).value().round() as u32;
        let k = (ELECTRONS.read(values).value().round() as u32).clamp(1, 2 * (2 * l + 1));
        if (l, k) != (self.l, self.k) {
            (self.l, self.k) = (l, k);
            self.arrange();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.excluded {
            self.excluded = on;
            self.arrange();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.shown = self.shown + POINT * (dt.at_most(0.1).s() * 4.);
    }
    fn observables(&self) -> Vec<Observable> {
        let (u, pairs, ways) = by_hand(self.l, self.k);
        vec![
            Row::new("arrangements Pauli allows", STATE * self.all.len() as f64)
                .against(STATE * ways as f64)
                .row(),
            Row::new(
                "the most pairs of parallel spins",
                PAIR * f64::from(parallel_pairs(&self.lowest)),
            )
            .against(PAIR * f64::from(pairs))
            .sized(PAIR)
            .row(),
            Row::new(
                "unpaired electrons, the lowest",
                ELECTRON * f64::from(unpaired(&self.lowest)),
            )
            .against(ELECTRON * f64::from(u))
            .sized(ELECTRON)
            .row(),
            Row::new("its spin states, 2S + 1", ONE * self.multiplicity())
                .against(ONE * f64::from(u + 1))
                .row(),
            // All the slider sets, up to the 2(2l + 1) the subshell holds.
            Row::new("electrons placed", ELECTRON * f64::from(self.k)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The lowest arrangement as boxes, one to an orbital, arrows up and down; beneath, the
        // arrangement being looked at now among all Pauli allows, and its pairs of parallel
        // spins.
        let orbitals = (2 * self.l + 1) as usize;
        let boxes = |stage: &mut Stage, a: &[u32], y: f32, bright: f32| {
            for m in 0..orbitals {
                let x = 0.4 + 0.14 * m as f32;
                stage.rect(
                    [x - 0.05, y - 0.07],
                    [x + 0.05, y + 0.07],
                    pen::HAIR,
                    ink::DIM,
                    bright,
                    0.,
                );
                let up = a.get(2 * m).copied().unwrap_or(0);
                let down = a.get(2 * m + 1).copied().unwrap_or(0);
                for i in 0..up {
                    let dx = -0.02 + 0.008 * i as f32;
                    stage.arrow(
                        [x + dx, y + 0.05],
                        [x + dx, y - 0.05],
                        pen::LINE,
                        ink::GOLD,
                        bright,
                        0.2,
                    );
                }
                for i in 0..down {
                    let dx = 0.02 + 0.008 * i as f32;
                    stage.arrow(
                        [x + dx, y - 0.05],
                        [x + dx, y + 0.05],
                        pen::LINE,
                        ink::COOL,
                        bright,
                        0.2,
                    );
                }
            }
        };
        boxes(stage, &self.lowest, 0.3, 1.);
        stage.tag(
            [0.3, 0.3],
            format!("lowest: {} parallel pairs", parallel_pairs(&self.lowest)),
            ink::INK,
            Anchor::End,
        );
        let n = self.all.len().max(1);
        let i = (self.shown.value() as usize) % n;
        if let Some(a) = self.all.get(i) {
            boxes(stage, a, 0.7, 0.6);
            stage.tag(
                [0.3, 0.7],
                format!("{} of {n}: {} parallel pairs", i + 1, parallel_pairs(a)),
                ink::MUTED,
                Anchor::End,
            );
        }
        kit::note(
            stage,
            "every arrangement Pauli allows, and the one with the most parallel spins",
        );
    }
    fn plot(&self) -> Plot {
        // How many arrangements have each count of parallel pairs.
        let most = self
            .all
            .iter()
            .map(|a| parallel_pairs(a))
            .max()
            .unwrap_or(0);
        let bars: Vec<[f64; 2]> = (0..=most)
            .map(|p| {
                let c = self.all.iter().filter(|a| parallel_pairs(a) == p).count();
                [f64::from(p), c as f64]
            })
            .collect();
        let top = bars.iter().map(|b| b[1]).fold(1., f64::max);
        let (_, hund, _) = by_hand(self.l, self.k);
        Plot {
            x: Axis::new(
                "pairs of parallel spins",
                -0.5,
                f64::from(most.max(hund)) + 0.5,
            ),
            y: Axis::new("arrangements", 0., top * 1.1),
            series: vec![
                Series::theory("Hund's lowest", Trace::Rule, vec![[f64::from(hund), 0.]]),
                Series::measured("arrangements", Trace::Bars, bars, ink::COOL),
            ],
        }
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    params: HUND_PARAMS,
    switches: &[Switch::part(
        "no two electrons alike",
        "exclusion",
        &[
            "arrangements Pauli allows",
            "the most pairs of parallel spins",
        ],
    )],
    ..super::spine::lens_of("hund", "4E", |_| Box::new(Hund::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A p subshell holds six: the electrons slider set past it places six, and says so.
    #[test]
    fn the_electrons_placed_are_what_the_subshell_holds() {
        let mut h = Hund::new();
        h.set(&[1., 10.]);
        let placed = h
            .observables()
            .into_iter()
            .find(|o| o.name() == "electrons placed")
            .map(|o| o.value());
        assert_eq!(placed, Some(6.));
    }

    #[test]
    fn the_lowest_has_one_to_an_orbital_spins_alike_first() {
        let mut h = Hund::new();
        // Nitrogen's 2p³: three unpaired, 2S + 1 = 4; oxygen's 2p⁴: two; neon's 2p⁶: none.
        for (k, u, ways) in [(3., 3., 20.), (4., 2., 15.), (6., 0., 1.)] {
            h.set(&[1., k]);
            let rows = h.observables();
            let read = |name: &str| rows.iter().find(|o| o.name() == name).map(|o| o.value());
            assert_eq!(read("unpaired electrons, the lowest"), Some(u), "{k}");
            assert_eq!(read("arrangements Pauli allows"), Some(ways), "{k}");
            assert_eq!(read("its spin states, 2S + 1"), Some(u + 1.), "{k}");
        }
        // Iron's 3d⁶: four unpaired.
        h.set(&[2., 6.]);
        assert_eq!(unpaired(&h.lowest), 4);
        // Without exclusion all four of p⁴ crowd one place, spins alike: six pairs, not three.
        h.set(&[1., 4.]);
        h.switch(0, false);
        assert_eq!(parallel_pairs(&h.lowest), 6);
    }
}
