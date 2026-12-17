use crate::kit;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("older residents in district A", 0., 1., 0.8).word("share")];
const ROW: &str = "crude positive-rate gap";
const RAIL: kit::Rail = kit::Rail::new(0, [0.13, 1.47], 0.93, 0.86, (0., 1.));
const CROWD: usize = 40;
use crate::psych::screening::Screening;
// Both districts draw from independent age-specific screening streams; the only
// district difference is age mix. Age standardization uses the same weights.
struct Study {
    groups: [[Screening; 2]; 2],
    setting: f64,
    on: bool,
}
impl Study {
    fn new(seed: u64) -> Self {
        let district = |seed| {
            let mut young = Screening::new(seed);
            young.set(&[0.025, 3., 2.]);
            let mut old = Screening::new(seed ^ 173);
            old.set(&[0.45, 3., 2.]);
            [young, old]
        };
        Self {
            groups: [district(seed), district(seed ^ 691)],
            setting: 0.8,
            on: true,
        }
    }
    /// Each age's share testing positive in one district: younger, older.
    fn rates(&self, district: usize) -> [f64; 2] {
        self.groups.get(district).map_or([0.; 2], |group| {
            group.each_ref().map(|g| {
                let [tp, fn_, fp, tn] = g.counts;
                (tp + fp) as f64 / (tp + fp + fn_ + tn).max(1) as f64
            })
        })
    }
    fn mix(&self, district: usize, w: f64) -> f64 {
        let [a, b] = self.rates(district);
        a * (1. - w) + b * w
    }
    /// One district's residents as drawn, `CROWD` of them: whether each is older, and whether
    /// each tested positive, as many older as the mix gives and as many positive in each age
    /// as that age's rate gives (the older spread through the crowd by a fixed stride).
    fn crowd(&self, district: usize, w: f64) -> [(bool, bool); CROWD] {
        let older = ((CROWD as f64 * w).round() as usize).min(CROWD);
        let mut out = [(false, false); CROWD];
        let [young_rate, old_rate] = self.rates(district);
        let want = [
            ((CROWD - older) as f64 * young_rate).round() as usize,
            (older as f64 * old_rate).round() as usize,
        ];
        let (mut lit_young, mut lit_old) = (0usize, 0usize);
        // Who is lit is spread through the crowd too: people taken in a fixed shuffled order.
        for q in 0..CROWD {
            let j = (q * 23) % CROWD;
            let old = (j * 17) % CROWD < older;
            let (lit, want) = if old {
                (&mut lit_old, want[1])
            } else {
                (&mut lit_young, want[0])
            };
            let positive = *lit < want;
            *lit += usize::from(positive);
            if let Some(person) = out.get_mut(j) {
                *person = (old, positive);
            }
        }
        out
    }
    /// The positive rate of an age whose share sick is `sick`, by the screening's law.
    fn rate_law(sick: f64) -> f64 {
        let (h, f) = (crate::math::share_below(1.), crate::math::share_below(-2.));
        f + sick * (h - f)
    }
    /// Each age group's screened count and its positive rate by the law: district by
    /// district, younger then older, with the weight the crude gap gives it.
    fn screened(&self) -> [(f64, f64, f64); 4] {
        let w = self.setting;
        let weights = [1. - w, w, w, 1. - w];
        let mut out = [(0., 0., 0.); 4];
        for ((o, g), weight) in out
            .iter_mut()
            .zip(self.groups.iter().flatten())
            .zip(weights)
        {
            let n = g.counts.iter().sum::<u64>() as f64;
            *o = (n, Self::rate_law(g.common), weight);
        }
        out
    }
    fn law(w: f64) -> f64 {
        let (h, f) = (crate::math::share_below(1.), crate::math::share_below(-2.));
        (2. * w - 1.) * (0.45 - 0.025) * (h - f)
    }
}
impl Model for Study {
    fn set(&mut self, v: &[f64]) {
        self.setting = value(v, P, 0);
    }
    fn poke(&mut self) {
        for g in self.groups.iter_mut().flatten() {
            g.clear();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if self.on {
            for g in self.groups.iter_mut().flatten() {
                g.step(dt);
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let gap = Observable::new(
            ROW,
            self.mix(0, self.setting) - self.mix(1, 1. - self.setting),
        )
        .word("share")
        .against(Self::law(self.setting));
        // Each age's rate is a share of its screened: the gap scatters by their binomial
        // spreads, weighted, and is scored once every group has n·p(1 − p) ≥ 5, the binomial's
        // usual rule for its bell.
        let groups = self.screened();
        let spread = groups
            .iter()
            .map(|(n, p, w)| w * w * p * (1. - p) / n.max(1.))
            .sum::<f64>()
            .sqrt();
        let few = groups.iter().any(|(n, p, _)| n * p * (1. - p) < 5.);
        vec![
            gap.spread(spread).waiting_if(self.on && few),
            Observable::new("A standardized positive rate", self.mix(0, 0.5)).word("share"),
            Observable::new("B standardized positive rate", self.mix(1, 0.5)).word("share"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.groups
            .iter()
            .flatten()
            .map(|g| ("screening", g as &dyn Model))
            .collect()
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![
            Some([0.35, 0.46]),
            Some([0.35, 0.25]),
            Some([1.1, 0.46]),
            Some([1.1, 0.25]),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // Each district's residents standing together, the older white-haired with a stick, as
        // many older as the district's mix; lit green, in each age, as many as that age has
        // tested positive. Under each: its crude positive rate, and its rate were its ages
        // mixed half and half (the same weights for both).
        for (i, (name, w)) in [
            ("District A", self.setting),
            ("District B", 1. - self.setting),
        ]
        .into_iter()
        .enumerate()
        {
            let x0 = 0.1 + i as f32 * 0.76;
            s.tag([x0, 0.08], name, ink::COOL, Anchor::Start);
            let crowd = self.crowd(i, w);
            for (j, &(old, positive)) in crowd.iter().enumerate() {
                let (row, col) = (j / 10, j % 10);
                let jitter = ((j * 7919) % 13) as f32 / 13. * 0.014;
                let h = 0.07 + 0.008 * row as f32;
                let at = [
                    x0 + 0.04 + 0.06 * col as f32 + 0.03 * (row % 2) as f32 + jitter,
                    0.24 + 0.1 * row as f32 + jitter * 0.5,
                ];
                let color = if positive { ink::GREEN } else { ink::MUTED };
                let mut person = kit::Figure::new(at, h, color);
                person.glow = if positive { 0.5 } else { 0. };
                if old {
                    elder(s, person);
                } else {
                    person.draw(s);
                }
            }
            for (k, (label, rate, col)) in [
                ("crude", self.mix(i, w), ink::GREEN),
                ("standardized", self.mix(i, 0.5), ink::VIOLET),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 0.66 + 0.08 * k as f32;
                s.line([x0, y], [x0 + 0.42, y], 0.018, ink::DIM, 1., 0.);
                s.line(
                    [x0, y],
                    [x0 + 0.42 * rate.clamp(0., 1.) as f32, y],
                    0.018,
                    col,
                    1.,
                    0.2,
                );
                s.tag(
                    [x0 + 0.44, y],
                    format!("{label} {} %", crate::short(100. * rate)),
                    col,
                    Anchor::Start,
                );
            }
        }
        RAIL.draw(s, self.setting, 0.022, ink::GOLD);
        s.tag([0.13, 0.885], "older in A", ink::DIM, Anchor::Start);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("district A older share", 0., 1.).word("share"),
            y: Axis::new(ROW, -0.5, 0.5).word("share"),
            series: vec![
                Series::theory(
                    "common stratum rates",
                    Trace::Line,
                    vec![[0., Self::law(0.)], [1., Self::law(1.)]],
                ),
                Series::measured(
                    "district A minus B",
                    Trace::Dots,
                    vec![[
                        self.setting,
                        self.mix(0, self.setting) - self.mix(1, 1. - self.setting),
                    ]],
                    ink::GOLD,
                ),
            ],
        }
    }
}
/// An older resident: stooped a little over a stick, white-haired.
fn elder(s: &mut Stage, mut person: kit::Figure) {
    let ([x, y], h) = (person.at, person.height);
    person.height = h * 0.94;
    person.draw(s);
    s.line(
        [x + h * 0.24, y - h * 0.42],
        [x + h * 0.32, y],
        h * 0.05,
        [0.55, 0.4, 0.26],
        1.,
        0.,
    );
    s.disc([x, y - h * 0.84], h * 0.14, [0.93, 0.93, 0.9], 1., 0.);
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["screening"],
    switches: &[Switch::part("age-specific screening", "screening", &[ROW])],
    poke: Some("New sample"),
    ..Lens::new(
        "age-standardization",
        "Age mix in two screening districts",
        Level::Sociology,
        "10A",
        |seed| Box::new(Study::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_age_mix_erases_the_crude_gap_and_swapping_it_reverses_the_gap() {
        let mut m = Study::new(83);
        for _ in 0..1800 {
            m.step(crate::dt!(0.05));
        }
        m.set(&[0.5]);
        assert!(m.observables()[0].value().abs() < 0.015);
        m.set(&[1.]);
        let all_old = m.observables()[0].value();
        assert!((0.32..0.38).contains(&all_old));
        m.set(&[0.]);
        assert!((m.observables()[0].value() + all_old).abs() < 0.02);
    }
    #[test]
    fn the_crowds_hold_the_mix_and_each_ages_positive_share() {
        let mut m = Study::new(5);
        for _ in 0..600 {
            m.step(crate::dt!(0.05));
        }
        for w in [0., 0.3, 0.8, 1.] {
            m.set(&[w]);
            for (i, mix) in [w, 1. - w].into_iter().enumerate() {
                let crowd = m.crowd(i, mix);
                let rates = m.rates(i);
                for (age, old) in [false, true].into_iter().enumerate() {
                    let size = crowd.iter().filter(|p| p.0 == old).count();
                    let lit = crowd.iter().filter(|p| p.0 == old && p.1).count();
                    assert_eq!(lit, (size as f64 * rates[age]).round() as usize);
                }
                let older = crowd.iter().filter(|p| p.0).count();
                assert_eq!(older, (CROWD as f64 * mix).round() as usize);
            }
        }
    }
}
