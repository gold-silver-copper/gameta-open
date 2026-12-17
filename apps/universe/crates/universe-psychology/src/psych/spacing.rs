use crate::psych::forgetting::Forgetting;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
};
const P: &[Param] = &[
    Param::new("reviews", 0., 4., 3.).whole(),
    Param::new("crammed: review every", 0.25, 1., 0.5).of::<Day>(),
    Param::new("spread: review every", 1., 4., 3.).of::<Day>(),
    Param::new("test on day", 8., 16., 12.).of::<Day>(),
];
const CRAM: &str = "crammed: remembered at the test";
const SPREAD: &str = "spread: remembered at the test";
const ITEMS: usize = 240;
// Two cohorts learn the same list (two forgetting parts) and get the same number of
// reviews, crammed early or spread out, then sit one test on the same day.
struct Spacing {
    groups: [Forgetting; 2],
    settings: [f64; 4],
    on: bool,
    kept: [u64; 2],
    shown: u64,
    clock: crate::Carry,
}
impl Spacing {
    fn new(seed: u64) -> Self {
        let mut m = Self {
            groups: [Forgetting::new(seed), Forgetting::new(seed ^ 0x5bac)],
            settings: [3., 0.5, 3., 12.],
            on: true,
            kept: [0; 2],
            shown: 0,
            clock: crate::Carry::default(),
        };
        m.poke();
        m
    }
    fn every(&self, g: usize) -> f64 {
        if g == 0 {
            self.settings[1]
        } else {
            self.settings[2]
        }
    }
    // Reviews that fall on or before the test day.
    fn done(&self, g: usize) -> f64 {
        let [k, _, _, t] = self.settings;
        k.min((t / self.every(g) + 1e-9).floor())
    }
    fn share(&self, g: usize) -> f64 {
        self.kept.get(g).copied().unwrap_or(0) as f64 / self.shown.max(1) as f64
    }
    fn session(&mut self) {
        let t = self.settings[3];
        for g in 0..2 {
            let reviewed = self.done(g) * self.every(g);
            let Some(m) = self.groups.get_mut(g) else {
                continue;
            };
            m.again();
            if self.on {
                m.reviews = true;
                m.advance(crate::Dt::new(reviewed).unwrap_or_default());
                m.reviews = false;
                m.advance(crate::Dt::new(t - reviewed).unwrap_or_default());
            }
            if let Some(k) = self.kept.get_mut(g) {
                *k += m.items.left() as u64;
            }
        }
        self.shown += ITEMS as u64;
    }
}
/// The share kept at the test: after j reviews every e days the hold is S·g^j, and the
/// items have faded since the last review, e^(−(T − j·e)/(S·g^j)).
fn kept_at(test: f64, every: f64, reviews: f64, hold: f64, gain: f64) -> f64 {
    let j = reviews.min((test / every + 1e-9).floor());
    (-(test - j * every) / (hold * gain.powf(j))).exp()
}
impl Model for Spacing {
    fn set(&mut self, v: &[f64]) {
        let s = crate::kit::read(v, P);
        if s != self.settings {
            self.settings = s;
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.clock = crate::Carry::default();
        for g in 0..2 {
            let e = self.every(g);
            if let Some(m) = self.groups.get_mut(g) {
                m.every = e;
                m.reviews = false;
                m.again();
            }
        }
        self.kept = [0; 2];
        self.shown = 0;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(3.)) {
            self.session();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let n = self.shown.max(1) as f64;
        let [cram, spread] = &self.groups;
        let row = |g: usize, m: &Forgetting, name: &'static str| {
            let p = kept_at(
                self.settings[3],
                self.every(g),
                self.settings[0],
                m.strength,
                m.gain,
            );
            let o = Observable::new(name, self.share(g))
                .word("share")
                .against(p)
                .spread((p * (1. - p) / n).sqrt().max(1e-3));
            // None remembered yet, within chance: none measured.
            let kept = self.kept.get(g).copied().unwrap_or(0) as f64;
            o.waiting_if(crate::none_yet(kept, p, self.shown as f64))
        };
        vec![
            row(0, cram, CRAM),
            row(1, spread, SPREAD),
            Observable::new("items tested per cohort", self.shown as f64).word("items"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        let [cram, spread] = &self.groups;
        vec![("forgetting", cram), ("forgetting", spread)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.4, 0.3]), Some([1.15, 0.3])]
    }
    fn draw(&self, s: &mut Stage) {
        // Two learners. Each one's calendar: a square a day, a card in it for each review that
        // day, the test day ringed. Each one's card box after the latest test: a slip for each
        // of the items, written (and tabbed in its colour) if still known, blank if forgotten.
        let [_, _, _, t] = self.settings;
        for (g, group) in self.groups.iter().enumerate() {
            let y0 = 0.08 + 0.45 * g as f32;
            let color = if g == 0 { ink::COOL } else { ink::GOLD };
            s.tag(
                [0.1, y0],
                format!(
                    "{}: {} reviews, every {} d",
                    if g == 0 { "Crammed" } else { "Spread" },
                    self.done(g),
                    crate::short(self.every(g))
                ),
                color,
                Anchor::Start,
            );
            let days = t.ceil() as usize;
            let cell = 0.5 / (days + 1) as f32;
            for d in 0..=days {
                let x = 0.1 + cell * d as f32;
                let y = y0 + 0.05;
                let is_test = d == t.round() as usize;
                s.rect(
                    [x, y],
                    [x + cell * 0.9, y + 0.06],
                    0.004,
                    [0.85, 0.85, 0.82],
                    1.,
                    0.,
                );
                if is_test {
                    s.ring(
                        [x + cell * 0.45, y + 0.03],
                        cell * 0.55,
                        0.003,
                        ink::PINK,
                        1.,
                        0.5,
                    );
                }
                let here = (1..=self.done(g) as usize)
                    .filter(|r| (*r as f64 * self.every(g)).floor() as usize == d)
                    .count();
                for c in 0..here {
                    let cx = x + cell * 0.12 + 0.008 * c as f32;
                    s.rect(
                        [cx, y + 0.012],
                        [cx + cell * 0.4, y + 0.048],
                        0.002,
                        color,
                        1.,
                        0.,
                    );
                }
            }
            s.tag([0.1, y0 + 0.15], "day 0", ink::DIM, Anchor::Start);
            s.tag(
                [0.1 + cell * t.round() as f32 + cell * 0.45, y0 + 0.15],
                "test",
                ink::PINK,
                Anchor::Middle,
            );
            // The card box, seen from above: 8 rows of slips.
            let (bx, by) = (0.68f32, y0 - 0.01);
            s.rect(
                [bx, by],
                [bx + 0.8, by + 0.36],
                0.01,
                [0.42, 0.29, 0.18],
                1.,
                0.,
            );
            let per = ITEMS / 8;
            for i in 0..ITEMS {
                let (row, col) = (i / per, i % per);
                let x = bx + 0.02 + 0.0253 * col as f32;
                let y = by + 0.02 + 0.042 * row as f32;
                let known = group.items.is_left(i);
                s.rect(
                    [x, y],
                    [x + 0.018, y + 0.034],
                    0.002,
                    if known {
                        [0.95, 0.95, 0.9]
                    } else {
                        [0.36, 0.36, 0.38]
                    },
                    1.,
                    0.,
                );
                if known {
                    s.rect([x, y], [x + 0.018, y + 0.007], 0.002, color, 1., 0.);
                }
            }
            s.tag(
                [bx + 0.4, by + 0.41],
                format!("{} kept at the test", crate::short(self.share(g))),
                color,
                Anchor::Middle,
            );
        }
    }
    fn plot(&self) -> Plot {
        let [k, _, _, t] = self.settings;
        let [m, _] = &self.groups;
        let (hold, gain) = (m.strength, m.gain);
        Plot {
            x: Axis::new("review every", 0.25, 4.).of::<crate::units::Day>(),
            y: Axis::new("remembered at the test", 0., 1.).word("share"),
            series: vec![
                Series::law("same reviews, same test day", 0.25, 4., 200, |e| {
                    kept_at(t, e, k, hold, gain)
                }),
                Series::measured(
                    "crammed",
                    Trace::Dots,
                    vec![[self.every(0), self.share(0)]],
                    ink::COOL,
                ),
                Series::measured(
                    "spread",
                    Trace::Dots,
                    vec![[self.every(1), self.share(1)]],
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["forgetting"],
    switches: &[Switch::part("traces fading", "forgetting", &[CRAM, SPREAD])],
    poke: Some("Test again"),
    ..Lens::new(
        "spacing",
        "Crammed and spread reviews before a test",
        Level::Psychology,
        "6B",
        |seed| Box::new(Spacing::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tabbed_slip_for_every_item_still_known_and_a_card_a_review() {
        let mut m = Spacing::new(3);
        for _ in 0..30 {
            m.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        for (g, color) in [(0, ink::COOL), (1, ink::GOLD)] {
            let marks = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Box && p.color == color)
                .count();
            assert_eq!(marks, m.groups[g].items.left() + m.done(g) as usize);
        }
    }
    fn run(m: &mut Spacing, v: [f64; 4], n: usize) -> [f64; 2] {
        m.set(&v);
        for _ in 0..n {
            m.session();
        }
        [m.share(0), m.share(1)]
    }
    #[test]
    fn the_same_reviews_spread_out_leave_more_at_the_test() {
        let mut m = Spacing::new(7);
        // No reviews: both cohorts fade alone for the whole wait, e^(−T/S).
        let [a, b] = run(&mut m, [0., 0.5, 3., 12.], 60);
        assert!((a - b).abs() < 0.01 && a < 0.01, "{a} {b}");
        // The last spread review on the test day: nothing has faded yet.
        let [_, b] = run(&mut m, [4., 0.5, 3., 12.], 20);
        assert!(b > 0.999, "{b}");
        // Three reviews, crammed in the first day and a half or spread to day 9: the
        // hold is 1.5·2.5³ days for both, the fade since the last review differs.
        let hold = 1.5 * 2.5f64.powi(3);
        let [a, b] = run(&mut m, [3., 0.5, 3., 12.], 60);
        assert!((a - (-10.5 / hold).exp()).abs() < 0.02, "{a}");
        assert!((b - (-3. / hold).exp()).abs() < 0.02, "{b}");
        assert!(b > a + 0.2);
    }
}
