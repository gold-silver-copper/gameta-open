use crate::Switch;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::units::*;
use crate::{Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};
use std::f64::consts::TAU;

/// Hunters and hunted: the hunted breed, hunters breed when they catch one, hunters die.
/// By chance meetings their numbers chase each other round and round.
#[derive(Clone)]
pub struct Chase {
    pub m: MassAction,
    pub births: f64,
    pub deaths: f64,
    pub hunted: bool,
    /// When the hunted last climbed through their balance, and the gaps between such times.
    pub crossed: Option<f64>,
    pub low: bool,
    pub gaps: Vec<f64>,
    pub orbit: Tape,
    /// The hunted summed over time since the start, and that sum and the time at the first
    /// and the latest climb through their balance.
    pub sum: f64,
    pub since: f64,
    pub first: Option<[f64; 2]>,
    pub latest: Option<[f64; 2]>,
}

pub const CHASE_PARAMS: &[Param] = &[
    Param::new("the hunted breed", 0.5, 2., 1.).of::<PerYear>(),
    Param::new("the hunters die", 0.5, 2., 1.).of::<PerYear>(),
];
/// Where both stand still, of each.
pub const BALANCE: f64 = 300.;

impl Chase {
    pub fn new(seed: u64) -> Self {
        let m = MassAction::new(
            seed,
            &[("hunted", ink::GREEN), ("hunters", ink::WARM)],
            &[450, 300],
            vec![
                Reaction::new(&[0], &[0, 0], 1.),
                Reaction::new(&[0, 1], &[1, 1], 1. / BALANCE),
                Reaction::new(&[1], &[], 1.),
            ],
        );
        let mut c = Self {
            m,
            births: 1.,
            deaths: 1.,
            hunted: true,
            crossed: None,
            low: false,
            gaps: Vec::new(),
            orbit: Tape::new(900),
            sum: 0.,
            since: 0.,
            first: None,
            latest: None,
        };
        c.again();
        c
    }
    pub fn again(&mut self) {
        // The catching rate is set so that both stand still at the same number.
        let rates = [
            self.births,
            if self.hunted {
                self.births / BALANCE
            } else {
                0.
            },
            self.deaths,
        ];
        for (r, k) in self.m.e.reactions.iter_mut().zip(rates) {
            r.k = crate::Rate::or_none(k);
        }
        if let Some(r) = self.m.e.reactions.get_mut(1) {
            // Hunters gained for each caught: so that they stand still at the balance too.
            r.makes = vec![1, 1];
        }
        self.m
            .refill(&[(self.hunted_balance() * 1.5) as u64, BALANCE as u64]);
        (self.crossed, self.low) = (None, false);
        self.gaps.clear();
        (self.sum, self.since, self.first, self.latest) = (0., self.m.e.time, None, None);
        self.orbit.clear();
    }
    /// Where the hunted stand still: where hunters' deaths meet their catches.
    pub fn hunted_balance(&self) -> f64 {
        BALANCE * self.deaths / self.births
    }
    /// The law for small swings: once round in 2π / √(births × deaths).
    pub fn law(&self) -> f64 {
        TAU / (self.births * self.deaths).sqrt()
    }
    /// The hunted's mean over their whole cycles, between the first and the latest climb
    /// through their balance; over the run while they have not cycled.
    pub fn mean_hunted(&self) -> f64 {
        match (self.first, self.latest) {
            (Some([s0, t0]), Some([s1, t1])) if t1 - t0 > 1e-9 => (s1 - s0) / (t1 - t0),
            _ => self.sum / (self.m.e.time - self.since).max(1e-9),
        }
    }
    pub fn period(&self) -> Option<f64> {
        (!self.gaps.is_empty()).then(|| self.gaps.iter().sum::<f64>() / self.gaps.len() as f64)
    }
    pub fn advance(&mut self, years: crate::Dt) {
        let ran = crate::bounded(years, crate::step!(0.01));
        let mut left = ran;
        while left.s() > 1e-12 {
            let h = left.at_most(0.01);
            left -= h;
            self.m.advance(h);
            let (x, t) = (self.m.count(0) as f64, self.m.e.time);
            self.sum += x * h.s();
            let mid = self.hunted_balance();
            if x < 0.85 * mid {
                self.low = true;
            }
            if self.low && x >= mid {
                self.low = false;
                if let Some(before) = self.crossed {
                    self.gaps.push(t - before);
                }
                self.first.get_or_insert([self.sum, t]);
                self.latest = Some([self.sum, t]);
                self.crossed = Some(t);
            }
        }
        // A run of no time keeps nothing more.
        if ran.s() > 1e-12 {
            self.orbit
                .push([self.m.count(0) as f64, self.m.count(1) as f64]);
        }
    }
}

impl Model for Chase {
    fn set(&mut self, values: &[f64]) {
        let v = crate::kit::read(values, CHASE_PARAMS);
        if v != [self.births, self.deaths] {
            [self.births, self.deaths] = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.hunted {
            self.hunted = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 1.5);
        let (x, y) = (self.m.count(0), self.m.count(1));
        if x == 0 || y == 0 || x > 6000 {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        // Volterra's law of averages: over a cycle, the hunted average their balance. No
        // time counted yet, or (hunted) no whole cycle yet: no mean measured.
        let cycled =
            matches!((self.first, self.latest), (Some([_, t0]), Some([_, t1])) if t1 - t0 > 1e-9);
        let mean = Observable::new("the hunted, mean over their cycles", self.mean_hunted())
            .against(self.hunted_balance());
        let mut out = vec![
            Observable::new("hunted", self.m.count(0) as f64),
            Observable::new("hunters", self.m.count(1) as f64),
            Observable::new("years", self.m.e.time),
            mean.waiting_if(self.m.e.time <= self.since || (self.hunted && !cycled)),
        ];
        if let Some(p) = self.period() {
            out.insert(
                0,
                Observable::new("once round in", p)
                    .of::<Year>()
                    .against(self.law())
                    .spread(0.12 * self.law() / (self.gaps.len() as f64).sqrt()),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        self.m.e.draw_things(stage, [0.1, 0.14], [1.5, 0.92]);
    }
    fn plot(&self) -> Plot {
        // Hunters against hunted: the chance world's path, and the rate equations' loop.
        let loop_: Vec<[f64; 2]> = {
            let (a, d) = (self.births, self.deaths);
            let (mut x, mut y) = (BALANCE * d / a * 1.5, BALANCE);
            let b = a / BALANCE;
            let h = 0.002;
            let n = (1.3 * self.law() / h) as usize;
            (0..n)
                .map(|i| {
                    let (dx, dy) = (a * x - b * x * y, b * x * y - d * y);
                    x += dx * h;
                    y += dy * h;
                    (i, [x, y])
                })
                .filter(|(i, _)| i % 20 == 0)
                .map(|(_, p)| p)
                .collect()
        };
        let orbit = self.orbit.to_vec();
        let all = orbit.iter().chain(&loop_);
        Plot {
            x: Axis::fit("hunted", all.clone().map(|p| p[0])),
            y: Axis::fit("hunters", all.map(|p| p[1])),
            series: vec![
                Series::measured("by chance meetings", Trace::Line, orbit, ink::GREEN),
                Series::theory("the rate equations", Trace::Line, loop_),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.53])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.m)]
    }
    crate::inside!(m);
    /// The meadow in three dimensions: every one of the hunted a rabbit and every hunter a
    /// fox, on places of their own, as many of each as the model counts (the meadow holds
    /// 2000; beyond it, the count is told). `D(MD_SLOTS + place)`: 0 empty, 1 hunted, 2 hunter.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "meadow",
            View {
                at: [0., 0., 0.4],
                distance: 4.6,
                yaw: 0.25,
                pitch: 0.55,
            },
        );
        let places = MEADOW[0] * MEADOW[1];
        let (hunted, hunters) = (self.m.count(0) as usize, self.m.count(1) as usize);
        let shown_hunted = hunted.min(places);
        let shown_hunters = hunters.min(places - shown_hunted);
        s.put(0, hunted as f32);
        s.put(1, hunters as f32);
        for k in 0..places {
            s.put(MD_SLOTS + k, 0.);
        }
        // The places in a fixed shuffled order, so the animals lie about without rows.
        let mut order: Vec<usize> = (0..places).collect();
        order.sort_by_key(|k| {
            let mut z = (*k as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        });
        for (k, place) in order.iter().take(shown_hunted + shown_hunters).enumerate() {
            let kind = if k < shown_hunted { 1. } else { 2. };
            s.put(MD_SLOTS + place, kind);
        }
        s.key(&[
            (format!("{hunted} hunted"), ink::INK),
            (format!("{hunters} hunters"), ink::WARM),
        ]);
        s.spots = vec![Some([0., 0.05, 0.])];
        Some(s)
    }
}

/// The meadow's places, columns by rows, and where the scene reads each.
pub const MEADOW: [usize; 2] = [50, 40];
pub const MD_SLOTS: usize = 16;

pub const CHASE: Lens = Lens {
    scale: Some(3),
    built_from: &["mass-action"],
    params: CHASE_PARAMS,
    switches: &[Switch::term(
        "the hunting",
        &["the hunted, mean over their cycles"],
    )],
    poke: Some("Start again"),
    ..Lens::new(
        "hunters-and-hunted",
        "Hunters and hunted",
        Level::Biology,
        "1C",
        |seed| Box::new(Chase::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_their_cycles_the_hunted_average_their_balance_and_unhunted_they_do_not() {
        let mut c = Chase::new(3);
        for _ in 0..1200 {
            c.step(crate::dt!(0.05));
        }
        assert!(c.gaps.len() >= 6, "{}", c.gaps.len());
        assert!(
            (c.mean_hunted() / c.hunted_balance() - 1.).abs() < 0.05,
            "{}",
            c.mean_hunted()
        );
        let mut free = Chase::new(3);
        free.switch(0, false);
        for _ in 0..60 {
            free.step(crate::dt!(0.05));
        }
        assert!(
            free.mean_hunted() > 1.5 * free.hunted_balance(),
            "{}",
            free.mean_hunted()
        );
    }

    #[test]
    fn the_meadow_holds_as_many_of_each_as_the_model_counts() {
        let mut c = Chase::new(4);
        for _ in 0..40 {
            c.step(crate::dt!(0.1));
            let s = c.solid().unwrap();
            let k = s.data.get(MD_SLOTS..).unwrap_or(&[]);
            assert_eq!(k.len(), MEADOW[0] * MEADOW[1]);
            let of = |v: f32| k.iter().filter(|x| **x == v).count() as u64;
            assert_eq!(of(1.), c.m.count(0).min(2000));
            assert_eq!(of(2.), c.m.count(1).min(2000 - of(1.)));
        }
    }
    #[test]
    fn hunters_and_hunted_go_round_in_about_two_pi_over_root_births_deaths() {
        let mut sum = 0.;
        let mut n = 0.;
        for seed in 0..6 {
            let mut c = Chase::new(seed);
            for _ in 0..3000 {
                c.advance(crate::dt!(0.01));
                if c.m.count(0) == 0 || c.m.count(1) == 0 {
                    break;
                }
            }
            if let Some(p) = c.period() {
                sum += p;
                n += 1.;
            }
        }
        let law = Chase::new(0).law();
        assert!(
            n >= 3. && (sum / n / law - 1.).abs() < 0.15,
            "{} {law}",
            sum / n
        );
    }
}
