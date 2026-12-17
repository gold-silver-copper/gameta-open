//! Cells going round the cycle: G1, S, G2 and M, each left by chance at its own rate (a
//! first-order reaction a phase, the cells its molecules), each cell leaving M as two in G1.
//! The population grows, and by the share in each phase it settles into a steady mix; a few
//! are taken away at random now and then, which leaves the mix as it is.

use crate::chem::first_order::{Clock, FirstOrder};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch,
    Tape, Trace, ink,
};

/// The phases' names and inks.
const PHASES: [(&str, crate::Rgb); 4] = [
    ("G1", ink::COOL),
    ("S", ink::GREEN),
    ("G2", ink::GOLD),
    ("M", ink::HOT),
];
/// Hours a second of the viewer's; the step, h; cells kept between these.
const PACE: f64 = 3.;
const STEP: f64 = 0.02;
const KEEP: usize = 1200;

/// The dish's places for cells (the scene's 16 × 12).
pub const DISH_PLACES: usize = 192;

/// How many of each phase the dish shows: all of them while they fit, else each phase's
/// share of its places.
pub fn shown(counts: [usize; 4]) -> [usize; 4] {
    let total = counts.iter().sum::<usize>();
    if total <= DISH_PLACES {
        return counts;
    }
    counts.map(|n| n * DISH_PLACES / total)
}

pub(crate) const CYCLE_PARAMS: &[Param] = &[
    Param::new("G1, mean time", 2., 20., 10.).of::<Hour>(),
    Param::new("S, mean time", 2., 12., 8.).of::<Hour>(),
    Param::new("G2, mean time", 1., 8., 4.).of::<Hour>(),
    Param::new("M, mean time", 0.5, 3., 1.).of::<Hour>(),
];

#[derive(Clone)]
pub struct CellCycle {
    pub phases: Vec<FirstOrder>,
    pub hours: [f64; 4],
    pub dividing: bool,
    pub t: f64,
    /// Divisions and cell-hours since the counting began; shares time-summed.
    pub divisions: f64,
    pub cell_hours: f64,
    pub share_sum: [f64; 4],
    pub span: f64,
    pub dice: Dice,
    /// The part of a tick owed to the next frame.
    pub owed: crate::Carry,
    pub trace: Tape,
}

impl CellCycle {
    pub fn new(seed: u64) -> Self {
        let hours = [10., 8., 4., 1.];
        let start = [300, 250, 120, 30];
        let phases = (0..4)
            .map(|i| {
                let h = hours.get(i).copied().unwrap_or(1.);
                let n = start.get(i).copied().unwrap_or(0);
                let mut f = FirstOrder::of(
                    seed ^ (i as u64 * 977 + 5),
                    0,
                    1. / h,
                    1.,
                    (
                        crate::units::Given::of::<crate::units::count::Cells>(),
                        Clock::Hour,
                    ),
                );
                f.sample.nuclei.add(n);
                f
            })
            .collect();
        Self {
            phases,
            hours,
            dividing: true,
            t: 0.,
            divisions: 0.,
            cell_hours: 0.,
            share_sum: [0.; 4],
            span: 0.,
            dice: Dice::new(seed ^ 0xce11),
            owed: crate::Carry::default(),
            trace: Tape::new(600),
        }
    }
    fn counts(&self) -> [usize; 4] {
        std::array::from_fn(|i| self.phases.get(i).map_or(0, |p| p.sample.nuclei.left()))
    }
    fn total(&self) -> usize {
        self.counts().iter().sum()
    }
    fn restart(&mut self) {
        self.t = 0.;
        self.owed = crate::Carry::default();
        self.divisions = 0.;
        self.cell_hours = 0.;
        self.share_sum = [0.; 4];
        self.span = 0.;
        self.trace.clear();
    }
    /// Balanced growth, independent of the stepping: the growth rate λ solves
    /// 2 ∏ k / (k + λ) = 1 (Euler and Lotka, for phases left by steady chance), and the
    /// shares follow n_i (λ + k_i) = k_(i−1) n_(i−1).
    pub fn law(&self) -> (f64, [f64; 4]) {
        let k: [f64; 4] = self.hours.map(|h| 1. / h);
        let f = |l: f64| 2. * k.iter().map(|k| k / (k + l)).product::<f64>() - 1.;
        let (mut lo, mut hi) = (0., 10.);
        for _ in 0..80 {
            let m = (lo + hi) / 2.;
            if f(m) > 0. {
                lo = m;
            } else {
                hi = m;
            }
        }
        let l = (lo + hi) / 2.;
        let mut n = [1.; 4];
        for i in 1..4 {
            let prev = n.get(i - 1).copied().unwrap_or(0.) * k.get(i - 1).copied().unwrap_or(0.);
            if let Some(x) = n.get_mut(i) {
                *x = prev / (l + k.get(i).copied().unwrap_or(1.));
            }
        }
        let sum: f64 = n.iter().sum();
        (l, n.map(|x| x / sum))
    }
    /// Take `n` cells away at random, from whichever phase they are in.
    fn thin(&mut self, n: usize) {
        for _ in 0..n {
            let counts = self.counts();
            let total: usize = counts.iter().sum();
            let mut pick = self.dice.below(total);
            for (i, c) in counts.iter().enumerate() {
                if pick < *c {
                    if let Some(p) = self.phases.get_mut(i) {
                        let d = &mut p.sample.nuclei;
                        let live: Vec<usize> =
                            (0..d.units().len()).filter(|u| d.is_left(*u)).collect();
                        if let Some(u) = live.get(pick) {
                            d.end(*u);
                        }
                    }
                    break;
                }
                pick -= c;
            }
        }
        // Those thinned leave the count, not their phase for the next.
        for p in &mut self.phases {
            p.sample.nuclei.take();
        }
    }
    fn tick(&mut self, h: crate::Dt) {
        let n = self.total() as f64;
        let mut left = [0usize; 4];
        for (i, p) in self.phases.iter_mut().enumerate() {
            p.sample.advance(h);
            if let Some(l) = left.get_mut(i) {
                *l = p.sample.nuclei.take();
            }
        }
        // Each leaving a phase enters the next; leaving M, as two.
        for (i, out) in left.iter().enumerate() {
            let (next, many) = if i == 3 {
                (0, if self.dividing { 2 * out } else { *out })
            } else {
                (i + 1, *out)
            };
            if many > 0
                && let Some(p) = self.phases.get_mut(next)
            {
                p.sample.nuclei.add(many);
            }
        }
        self.t += h.s();
        if self.t > 30. {
            self.divisions += left.get(3).copied().unwrap_or(0) as f64;
            self.cell_hours += n * h.s();
            let c = self.counts();
            let total = c.iter().sum::<usize>().max(1) as f64;
            for (s, c) in self.share_sum.iter_mut().zip(c) {
                *s += c as f64 / total * h.s();
            }
            self.span += h.s();
        }
        let total = self.total();
        if total > KEEP {
            self.thin(total - KEEP * 2 / 3);
        }
    }
}

impl Model for CellCycle {
    fn set(&mut self, values: &[f64]) {
        let v: [f64; 4] = crate::kit::read(values, CYCLE_PARAMS);
        if v != self.hours {
            self.hours = v;
            for (p, h) in self.phases.iter_mut().zip(v) {
                p.k = 1. / h;
                p.sample.nuclei.rate = crate::Rate::or_none(1. / h);
            }
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.dividing {
            self.dividing = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.owed, dt, crate::rate!(PACE / STEP)) {
            self.tick(crate::dt!(STEP));
        }
        for p in &mut self.phases {
            let d = &mut p.sample.nuclei;
            if d.count() > 3 * d.left() + 3000 || d.time() > 5. / d.rate.per().max(1e-9) {
                d.start_over();
            }
        }
        let g1 = self.counts().first().copied().unwrap_or(0) as f64 / self.total().max(1) as f64;
        self.trace.push_timed([self.t, g1]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (l, shares) = self.law();
        let mut out = Vec::new();
        if self.span > 10. {
            out.push(
                Observable::new(
                    "divisions a cell, an hour",
                    self.divisions / self.cell_hours.max(1e-9),
                )
                .of::<PerHour>()
                .against(l),
            );
            for (i, name) in ["share in G1", "share in S", "share in G2", "share in M"]
                .iter()
                .enumerate()
            {
                let m = self.share_sum.get(i).copied().unwrap_or(0.) / self.span;
                let mut o = Observable::new(name, m);
                if i < 3 {
                    o = o.against(shares.get(i).copied().unwrap_or(0.));
                }
                out.push(o);
            }
        }
        out.push(Observable::new("doubling time", std::f64::consts::LN_2 / l).of::<Hour>());
        out.push(Observable::new("cells", self.total() as f64));
        out.push(Observable::new("time", self.t).of::<Hour>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The cycle as a ring, each phase an arc as long as its share; the cells in it as dots.
        let c = [0.8_f32, 0.52];
        let counts = self.counts();
        let total = counts.iter().sum::<usize>().max(1) as f32;
        let mut a0 = -std::f32::consts::FRAC_PI_2;
        for ((name, ink), n) in PHASES.iter().zip(counts) {
            let span = std::f32::consts::TAU * n as f32 / total;
            let arc: Vec<[f32; 2]> = (0..=24)
                .map(|k| {
                    let a = a0 + span * k as f32 / 24.;
                    [c[0] + 0.36 * a.cos(), c[1] + 0.36 * a.sin()]
                })
                .collect();
            stage.path(&arc, 0.012, *ink, 0.9, 0.4);
            // A dot a cell, scattered within the phase's arc.
            for j in 0..n.min(400) {
                let f = (j as f32 * 0.618_034).fract();
                let r = 0.2 + 0.12 * ((j * 7919 % 997) as f32 / 997.);
                let a = a0 + span * f;
                stage.disc(
                    [c[0] + r * a.cos(), c[1] + r * a.sin()],
                    0.004,
                    *ink,
                    0.8,
                    0.2,
                );
            }
            let mid = a0 + span / 2.;
            stage.tag(
                [c[0] + 0.45 * mid.cos(), c[1] + 0.45 * mid.sin()],
                format!("{name} {n}"),
                *ink,
                Anchor::Middle,
            );
            a0 += span;
        }
        stage.tag(
            [0.05, 0.07],
            format!("{} cells; leaving M, one cell becomes two", self.total()),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let (_, shares) = self.law();
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        Plot {
            x: Axis::new("time", t0, self.t.max(t0 + 1.)).of::<crate::units::Hour>(),
            y: Axis::new("share in G1", 0., 1.),
            series: vec![
                Series::measured("share in G1", Trace::Line, pts, ink::COOL),
                Series::theory(
                    "balanced growth",
                    Trace::Level,
                    vec![[t0, shares.first().copied().unwrap_or(0.)]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.2]); self.phases.len()]
    }
    /// The cells on a dish in three dimensions, each in its phase: G1 a small cell with a
    /// blue nucleus, S larger with its nucleus speckled green, G2 larger still with a gold
    /// nucleus, M rounded up and pinching in two with its chromosomes red at the poles; as
    /// many of each as the model counts (or, past [`DISH_PLACES`], each phase's share of
    /// the places).
    /// `D(16 + place)` 0 none, or the phase from 1 to 4.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "culture",
            View {
                at: [0., 0., 0.1],
                distance: 3.4,
                yaw: 0.,
                pitch: 0.85,
            },
        );
        s.put(1, 0.);
        let counts = self.counts();
        let show = shown(counts);
        let n = show.iter().sum::<usize>();
        let runs: Vec<_> = show
            .iter()
            .enumerate()
            .map(|(p, m)| (p as f32 + 1., *m))
            .collect();
        s.put_scattered(16, DISH_PLACES, &runs);
        let mut key: Vec<_> = PHASES
            .iter()
            .zip(counts)
            .map(|((name, color), c)| (format!("{name} {c}"), *color))
            .collect();
        if n < self.total() {
            key.push((format!("{n} of {} shown", self.total()), ink::MUTED));
        }
        s.key(&key);
        s.spots = vec![Some([0., 0.05, 0.]); self.phases.len()];
        Some(s)
    }
    /// Each phase, a first-order law of its own: one part, held four times.
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.phases
            .iter()
            .map(|p| ("first-order", p as &dyn Model))
            .collect()
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        self.phases.get_mut(at).map(|p| p as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < self.phases.len()).then_some(crate::Hand::Switch)
    }
    // What is taken away in one phase is taken away in every phase.
    fn changed_inside(&mut self, _: usize, rest: &[usize], change: crate::Change<'_>) {
        for p in &mut self.phases {
            crate::change_inside(p, rest, change);
        }
        self.restart();
    }
}

pub const CELL_CYCLE: Lens = Lens {
    scale: Some(-5),
    built_from: &["first-order"],
    params: CYCLE_PARAMS,
    switches: &[Switch::term(
        "a cell leaving M as two",
        &["divisions a cell, an hour", "share in G1"],
    )
    .after(40.)],
    inside: &[Inside::new("first-order", 0, &["divisions a cell, an hour"]).after(40.)],
    poke: Some("Count again"),
    ..Lens::new(
        "cell-cycle",
        "Cells round the cycle: G1, S, G2, M",
        Level::Biology,
        "2C",
        |seed| Box::new(CellCycle::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run started again by a change owes nothing of the last run's tick: a little over half
    /// a tick before the change and half a tick after it make no tick under the new setting.
    #[test]
    fn a_run_started_again_owes_no_part_of_a_tick() {
        let mut m = CellCycle::new(3);
        let half = 0.5 * STEP / PACE;
        m.step(crate::Dt::new(1.2 * half).unwrap());
        m.switch(0, false);
        m.step(crate::Dt::new(half).unwrap());
        assert_eq!(m.t, 0.);
    }

    /// A second of a screen of any frame rate runs the model its pace's worth, to a tick.
    #[test]
    fn a_fast_screen_runs_the_model_as_far_as_a_slow_one() {
        let mut m = CellCycle::new(3);
        for _ in 0..300 {
            m.step(crate::dt!(1. / 300.));
        }
        assert!((m.t - PACE).abs() <= STEP + 1e-9, "{}", m.t);
    }

    #[test]
    fn the_dish_holds_each_phase_as_counted() {
        let mut c = CellCycle::new(3);
        for _ in 0..80 {
            c.step(crate::dt!(0.1));
            let s = c.solid().unwrap();
            let k = s.data.get(16..16 + DISH_PLACES).unwrap_or(&[]);
            let show = shown(c.counts());
            for (phase, n) in show.iter().enumerate() {
                assert_eq!(k.iter().filter(|v| **v == phase as f32 + 1.).count(), *n);
            }
        }
        // Past the dish's room each phase keeps its share.
        let s = shown([1200, 900, 450, 150]);
        assert!(s.iter().sum::<usize>() <= DISH_PLACES);
        assert_eq!(s, [85, 64, 32, 10]);
    }

    #[test]
    fn the_cells_grow_and_mix_as_balanced_growth_says() {
        let mut c = CellCycle::new(14);
        for _ in 0..1500 {
            c.step(crate::dt!(0.1));
        }
        let (l, shares) = c.law();
        // From the closed form alone: with 10, 8, 4 and 1 hours, λ is near 0.0339 an hour.
        assert!((l - 0.0339).abs() < 0.0005, "{l}");
        let lm = c.divisions / c.cell_hours;
        assert!((lm / l - 1.).abs() < 0.06, "{lm} {l}");
        for (i, (sum, want)) in c.share_sum.iter().zip(shares).take(3).enumerate() {
            let m = sum / c.span;
            assert!((m / want - 1.).abs() < 0.06, "{i}: {m} {want}");
        }
    }
}
