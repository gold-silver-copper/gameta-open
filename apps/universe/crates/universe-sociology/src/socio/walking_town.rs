//! An epidemic among people who walk: each person a walker in a town, a sickness passed on
//! by chance when a sick and a well person come close, and given up by chance. Beside it,
//! the same town if everyone met everyone alike: chance meetings at the rate the walkers'
//! closeness would give, with their rate equations. Walking fast mixes the town and the two
//! agree; walking slowly, the sickness burns where it is and the mixed law runs ahead.

use crate::Switch;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::math::{Walk, Walkers};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink,
};
use std::f64::consts::PI;

#[derive(Clone)]
pub struct WalkingTown {
    pub people: Walk,
    pub mixed: MassAction,
    /// 0 well, 1 sick, 2 recovered.
    pub state: Vec<u8>,
    pub stride: f64,
    pub pass: f64,
    pub days: f64,
    pub walking: bool,
    pub hours: u64,
    pub clock: crate::Carry,
    pub dice: Dice,
    pub sick: Tape,
    pub mixed_sick: Tape,
    pub peak: f64,
    pub law_top: f64,
    /// The sick expected from the meetings and recoveries so far, worked apart from the
    /// coins: each hour, a well person near n sick catches it with chance 1 − (1 − p)ⁿ, a
    /// sick one gets better with chance 1/(hours sick); its highest so far, and the spread
    /// the coins give it (a variance, in people²).
    pub expected: f64,
    pub expected_top: f64,
    pub coins: f64,
    /// Where each has walked from where the outbreak began, not wrapped round the town.
    pub went: Vec<[f64; 2]>,
}

pub const TOWN_PARAMS: &[Param] = &[
    Param::new("a stride", 0.002, 0.05, 0.03)
        .word("share of the town")
        .log(),
    Param::new("passed on at a meeting", 0.005, 0.05, 0.02).word("chance an hour"),
    Param::new("sick for", 3., 14., 7.).of::<Day>(),
];
pub(crate) const PEOPLE: usize = 600;
const FIRST: usize = 6;
/// Close enough to pass it on, a share of the town's side.
pub const NEAR: f64 = 0.02;
/// Hours a second of the viewer's time.
pub(crate) const PACE: f64 = 36.;

impl WalkingTown {
    pub fn new(seed: u64) -> Self {
        let mut walkers = Walkers::new(seed, PEOPLE, true, 0.03, 0);
        let mut dice = Dice::new(seed ^ 0x51);
        for p in &mut walkers.pos {
            *p = [dice.unit(), dice.unit()];
        }
        let mut people = Walk::new(walkers);
        people.free = false;
        let mixed = MassAction::new(
            seed ^ 3,
            &[
                ("well", ink::COOL),
                ("sick", ink::HOT),
                ("recovered", ink::DIM),
            ],
            &[(PEOPLE - FIRST) as u64, FIRST as u64, 0],
            vec![
                Reaction::new(&[0, 1], &[1, 1], 0.),
                Reaction::new(&[1], &[2], 0.),
            ],
        );
        let mut t = Self {
            people,
            mixed,
            state: Vec::new(),
            stride: 0.03,
            pass: 0.02,
            days: 7.,
            walking: true,
            hours: 0,
            clock: crate::Carry::default(),
            dice,
            sick: Tape::new(1200),
            mixed_sick: Tape::new(1200),
            peak: 0.,
            law_top: 0.,
            expected: 0.,
            expected_top: 0.,
            coins: 0.,
            went: Vec::new(),
        };
        t.again();
        t
    }
    /// The mixed town's rate constants, an hour: a pair meets as often as two walkers spread
    /// evenly would be near (π NEAR² of the town), and passes it on at the walkers' chance.
    pub fn rates(&mut self) {
        let beta = self.pass * PI * NEAR * NEAR;
        let gamma = 1. / (self.days * 24.);
        self.mixed.e.set_rate(0, beta);
        self.mixed.e.set_rate(1, gamma);
    }
    pub fn again(&mut self) {
        self.clock = crate::Carry::default();
        self.state = vec![0; PEOPLE];
        for s in self.state.iter_mut().take(FIRST) {
            *s = 1;
        }
        self.hours = 0;
        self.sick.clear();
        self.mixed_sick.clear();
        self.peak = FIRST as f64 / PEOPLE as f64;
        self.law_top = self.peak;
        self.expected = FIRST as f64;
        self.expected_top = self.expected;
        self.coins = 0.;
        self.went = vec![[0.; 2]; PEOPLE];
        self.rates();
        self.mixed
            .refill(&[(PEOPLE - FIRST) as u64, FIRST as u64, 0]);
        self.sick.push([0., self.peak]);
        self.mixed_sick.push([0., self.peak]);
    }
    /// R0 of the mixed town: meetings an hour with everyone, times the hours sick.
    pub fn r0(&self) -> f64 {
        self.pass * PI * NEAR * NEAR * PEOPLE as f64 * self.days * 24.
    }
    pub fn share_sick(&self) -> f64 {
        self.state.iter().filter(|s| **s == 1).count() as f64 / PEOPLE as f64
    }
    /// One hour: everyone a stride (wrapping round the town), then the sickness passed (a
    /// well person near n sick catches it with chance 1 − (1 − p)ⁿ, as one coin for each of
    /// them would give) and
    /// given up by chance.
    pub fn hour(&mut self) {
        let w = &mut self.people.walkers;
        w.step = if self.walking { self.stride } else { 0. };
        let before = w.pos.clone();
        w.step_all();
        for ((p, b), g) in w.pos.iter_mut().zip(&before).zip(&mut self.went) {
            g[0] += p[0] - b[0];
            g[1] += p[1] - b[1];
            p[0] = p[0].rem_euclid(1.);
            p[1] = p[1].rem_euclid(1.);
        }
        let pos = &self.people.walkers.pos;
        let sick: Vec<usize> = (0..PEOPLE)
            .filter(|i| self.state.get(*i) == Some(&1))
            .collect();
        let gamma = 1. / (self.days * 24.);
        let gets_better = sick.len() as f64 * gamma;
        self.expected -= gets_better;
        self.coins += gets_better * (1. - gamma);
        let mut caught = Vec::new();
        for (i, s) in self.state.iter().enumerate() {
            if *s != 0 {
                continue;
            }
            let Some(a) = pos.get(i) else { continue };
            let near = sick
                .iter()
                .filter_map(|j| pos.get(*j))
                .filter(|b| {
                    let dx = (a[0] - b[0]).abs().min(1. - (a[0] - b[0]).abs());
                    let dy = (a[1] - b[1]).abs().min(1. - (a[1] - b[1]).abs());
                    dx * dx + dy * dy < NEAR * NEAR
                })
                .count();
            let chance = 1. - (1. - self.pass).powi(near as i32);
            self.expected += chance;
            self.coins += chance * (1. - chance);
            if near > 0 && self.dice.chance(chance) {
                caught.push(i);
            }
        }
        for j in sick {
            if self.dice.chance(gamma)
                && let Some(s) = self.state.get_mut(j)
            {
                *s = 2;
            }
        }
        for i in caught {
            if let Some(s) = self.state.get_mut(i) {
                *s = 1;
            }
        }
        self.mixed.advance(crate::dt!(1.));
        self.hours += 1;
        let now = self.share_sick();
        let law = self.mixed.smooth(1) / PEOPLE as f64;
        self.peak = self.peak.max(now);
        self.law_top = self.law_top.max(law);
        self.expected_top = self.expected_top.max(self.expected);
        if self.hours.is_multiple_of(2) {
            let day = self.hours as f64 / 24.;
            self.sick.push([day, now]);
            self.mixed_sick.push([day, law]);
        }
    }
    /// The mixed town's rate equations: their highest share sick so far.
    pub fn law_peak(&self) -> f64 {
        self.law_top
    }
    /// The highest share sick the meetings and recoveries so far lead to, and the spread the
    /// coins give it.
    pub fn expected_peak(&self) -> (f64, f64) {
        let n = PEOPLE as f64;
        (self.expected_top / n, self.coins.sqrt() / n)
    }
    /// The mean square of how far each has walked from where the outbreak began.
    pub fn mean_square_walked(&self) -> f64 {
        let n = self.went.len().max(1) as f64;
        self.went
            .iter()
            .map(|g| g[0] * g[0] + g[1] * g[1])
            .sum::<f64>()
            / n
    }
    /// The random walk's law for it, worked apart: n strides of a, n·a²; and the spread
    /// the walkers' chance gives their mean, a²·√((n² − n)/N).
    pub fn walk_law(&self) -> (f64, f64) {
        let (n, a2) = (self.hours as f64, self.stride * self.stride);
        (n * a2, a2 * ((n * n - n).max(0.) / PEOPLE as f64).sqrt())
    }
}

impl Model for WalkingTown {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, TOWN_PARAMS);
        if v != [self.stride, self.pass, self.days] {
            [self.stride, self.pass, self.days] = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.walking {
            self.walking = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(PACE)) {
            self.hour();
        }
        if self.hours > 24 * 90 || (self.share_sick() == 0. && self.hours > 24 * 10) {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (expected, spread) = self.expected_peak();
        let (walk, walk_spread) = self.walk_law();
        let started = self.hours == 0;
        vec![
            Observable::new("sick now", self.share_sick()).word("share"),
            // Against the meetings the walkers had, worked apart: true at every time, however
            // well they mix (perfect mixing is the row below, and the plot's law).
            Observable::new("highest so far", self.peak)
                .word("share")
                .against(expected)
                .spread(spread)
                .waiting_if(started),
            Observable::new("highest if all mixed", self.law_peak()).word("share"),
            Observable::new("mean square walked", self.mean_square_walked())
                .word("town sides²")
                .against(walk)
                .spread(walk_spread)
                .waiting_if(started),
            Observable::new("R0 if all mixed", self.r0()),
            Observable::new("day", self.hours as f64 / 24.),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // The town from above: everyone where they are.
        let (x0, y0, side) = (0.42f32, 0.06f32, 0.88f32);
        stage.rect([x0, y0], [x0 + side, y0 + side], 0.01, ink::WALL, 0.35, 0.);
        for (p, s) in self.people.walkers.pos.iter().zip(&self.state) {
            let at = [x0 + p[0] as f32 * side, y0 + p[1] as f32 * side];
            match s {
                1 => {
                    stage.ring(at, NEAR as f32 * side, 0.002, ink::HOT, 0.35, 0.);
                    stage.disc(at, 0.007, ink::HOT, 1., 0.8);
                }
                2 => stage.disc(at, 0.005, ink::DIM, 0.8, 0.),
                _ => stage.disc(at, 0.005, ink::COOL, 0.9, 0.3),
            }
        }
        stage.tag(
            [0.06, 0.07],
            format!("day {}", crate::short(self.hours as f64 / 24.)),
            ink::INK,
            Anchor::Start,
        );
        stage.tag([0.06, 0.14], "blue well", ink::COOL, Anchor::Start);
        stage.tag(
            [0.06, 0.2],
            "red sick (ring: near)",
            ink::HOT,
            Anchor::Start,
        );
        stage.tag([0.06, 0.26], "grey recovered", ink::MUTED, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let mixed = self.mixed_sick.to_vec();
        let top = self
            .sick
            .to_vec()
            .iter()
            .chain(&mixed)
            .map(|p| p[1])
            .fold(0.05, f64::max);
        Plot {
            x: Axis::new("day", 0., 90.),
            y: Axis::new("sick", 0., top * 1.2).word("share"),
            series: vec![
                Series::measured("walkers", Trace::Line, self.sick.to_vec(), ink::HOT),
                Series::theory("all mixed: rate equations", Trace::Line, mixed),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.people), ("mass-action", &self.mixed)]
    }
    crate::inside!(people, mixed);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state().0)
    }
}

impl WalkingTown {
    /// The town in three dimensions: every walker a figure where the model has it, well
    /// (blue), sick (glowing red, a ring as wide as the meeting distance round it) or
    /// recovered (dim); and how many it holds.
    pub fn solid_state(&self) -> (crate::solid::Solid, usize) {
        let (mut s, held) =
            crate::socio::town::walkers(&self.people.walkers.pos, &self.state, NEAR);
        let count = |k: u8| self.state.iter().filter(|s| **s == k).count();
        for (j, (text, color)) in [
            (format!("{} well", count(0)), ink::COOL),
            (format!("{} sick (ring: near enough)", count(1)), ink::HOT),
            (format!("{} recovered", count(2)), [0.75, 0.68, 0.52]),
        ]
        .into_iter()
        .enumerate()
        {
            s.flat
                .tag([0.06, 0.07 + 0.065 * j as f32], text, color, Anchor::Start);
        }
        s.flat.tag(
            [0.06, 0.93],
            format!("day {}", crate::short(self.hours as f64 / 24.)),
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0.1, 0.]), Some([2.4, 0.1, -2.4])];
        (s, held)
    }
}

pub const WALKING_TOWN: Lens = Lens {
    scale: Some(3),
    built_from: &["random-walk", "mass-action"],
    params: TOWN_PARAMS,
    switches: &[Switch::part(
        "walking",
        "random-walk",
        &["mean square walked"],
    )],
    poke: Some("Six sick again"),
    ..Lens::new(
        "walking-town",
        "An epidemic among walkers",
        crate::Level::Sociology,
        "9B",
        |seed| Box::new(WalkingTown::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_walker_stands_where_the_model_has_it_in_its_state() {
        use crate::socio::town::{SLOTS, WALK_CELLS, WALK_SIDE};
        let mut t = WalkingTown::new(2);
        for _ in 0..30 {
            t.step(crate::dt!(0.1));
            let (s, held) = t.solid_state();
            assert_eq!(held, PEOPLE);
            let base = s.data[4] as usize;
            let mut seen = vec![false; PEOPLE];
            for c in 0..WALK_CELLS * WALK_CELLS {
                let (start, n) = (
                    s.data[SLOTS + 2 * c] as usize,
                    s.data[SLOTS + 2 * c + 1] as usize,
                );
                for i in start..start + n {
                    let (x, z, st) = (
                        s.data[base + 3 * i],
                        s.data[base + 3 * i + 1],
                        s.data[base + 3 * i + 2],
                    );
                    // Find the walker there.
                    let k = (0..PEOPLE)
                        .find(|k| {
                            let p = t.people.walkers.pos[*k];
                            !seen[*k]
                                && ((p[0] as f32 - 0.5) * WALK_SIDE - x).abs() < 1e-5
                                && ((p[1] as f32 - 0.5) * WALK_SIDE - z).abs() < 1e-5
                        })
                        .expect("a walker at each figure");
                    seen[k] = true;
                    assert_eq!(st, f32::from(t.state[k]));
                    // In the cell its place falls in.
                    let cell = (((p_of(&t, k)[1] * WALK_CELLS as f64) as usize)
                        .min(WALK_CELLS - 1))
                        * WALK_CELLS
                        + ((p_of(&t, k)[0] * WALK_CELLS as f64) as usize).min(WALK_CELLS - 1);
                    assert_eq!(cell, c);
                }
            }
            assert!(seen.iter().all(|v| *v));
        }
    }

    fn p_of(t: &WalkingTown, k: usize) -> [f64; 2] {
        t.people.walkers.pos[k]
    }

    fn run(t: &mut WalkingTown, days: u64) {
        for _ in 0..days * 24 {
            t.hour();
        }
    }

    #[test]
    fn walkers_who_mix_follow_the_mixed_law_and_still_ones_do_not() {
        let mut fast = WalkingTown::new(3);
        fast.set(&[0.05, 0.02, 7.]);
        run(&mut fast, 60);
        let (got, law) = (fast.peak, fast.law_peak());
        assert!(law > 0.15, "{law}");
        assert!((got / law - 1.).abs() < 0.3, "{got} {law}");
        let mut still = WalkingTown::new(3);
        still.set(&[0.05, 0.02, 7.]);
        still.switch(0, false);
        run(&mut still, 60);
        assert!(
            still.peak < 0.5 * still.law_peak(),
            "{} {}",
            still.peak,
            still.law_peak()
        );
    }

    /// The walk the town holds walks the town's people: it offers no slider of its own (its
    /// "walkers" would show a count that is not the town's, and set, replace the town).
    #[test]
    fn the_towns_walk_offers_no_slider_of_its_own() {
        let t = WalkingTown::new(1);
        let parts = t.parts();
        let Some((key, walk)) = parts.first() else {
            panic!("no part")
        };
        assert_eq!(*key, "random-walk");
        assert!(!walk.settable());
    }

    /// Every row the town scores is right at every hour, early in the rise as at its peak,
    /// whatever the walkers' stride or the sickness: never red (four standard deviations of
    /// the chance the coins give it, at most).
    #[test]
    fn the_towns_rows_are_never_red_while_the_model_runs() {
        for v in [
            [0.03, 0.02, 7.],
            [0.002, 0.02, 7.],
            [0.05, 0.02, 7.],
            [0.03, 0.05, 14.],
            [0.03, 0.005, 3.],
        ] {
            for seed in 1..4 {
                let mut t = WalkingTown::new(seed);
                t.set(&v);
                for h in 0..24 * 40 {
                    t.hour();
                    for o in t.observables() {
                        let off = o.off().unwrap_or(0.);
                        assert!(
                            off <= 0.2,
                            "{v:?} seed {seed} day {:.1}, {}: {} against {:?} ± {:?}",
                            f64::from(h) / 24.,
                            o.name(),
                            o.value(),
                            o.predicted(),
                            o.sd()
                        );
                    }
                }
            }
        }
    }
}
