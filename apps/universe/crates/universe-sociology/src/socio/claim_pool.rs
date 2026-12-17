use crate::kit;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, ink,
    value,
};
const P: &[Param] = &[Param::new("members sharing each bill", 4., 16., 8.).word("people")];
const ROW: &str = "member payment spread";
use crate::math::Galton;
// Independent annual claims, one fixed cost per claimant, settled by equal assessment.
struct Study {
    claims: Galton,
    setting: f64,
    on: bool,
    /// How many members claimed in the latest year settled.
    latest: Option<usize>,
}
const BILL: f64 = 100.;
const RISK: f64 = 0.25;
impl Study {
    fn new(seed: u64) -> Self {
        Self {
            claims: Galton::with(seed, 160, 8, RISK),
            setting: 8.,
            on: true,
            latest: None,
        }
    }
    fn payment(&self, k: usize) -> f64 {
        k as f64 * BILL / self.setting
    }
    fn spread(&self) -> f64 {
        let mean = self
            .claims
            .bins
            .iter()
            .enumerate()
            .map(|(k, &n)| n as f64 * self.payment(k))
            .sum::<f64>()
            / self.claims.balls.max(1) as f64;
        (self
            .claims
            .bins
            .iter()
            .enumerate()
            .map(|(k, &n)| n as f64 * (self.payment(k) - mean).powi(2))
            .sum::<f64>()
            / self.claims.balls.max(1) as f64)
            .sqrt()
    }
    /// Whether member `i` of `n` is drawn as one of the `k` who claimed (spread through the
    /// row by a fixed stride, so one claim more lights one member more).
    fn claimed(i: usize, k: usize, n: usize) -> bool {
        let n = n.max(1);
        let coprime = |a: usize| {
            let (mut x, mut y) = (a, n);
            while y > 0 {
                (x, y) = (y, x % y);
            }
            x == 1
        };
        let stride = [3, 5, 7, 11].into_iter().find(|&a| coprime(a)).unwrap_or(1);
        (i * stride) % n < k
    }
    fn law(n: f64) -> f64 {
        BILL * (RISK * (1. - RISK) / n).sqrt()
    }
}
/// The slider drawn under the picture.
const RAIL: crate::kit::Rail = crate::kit::Rail::new(0, [0.13, 1.47], 0.93, 0.86, (4., 16.));

impl Model for Study {
    fn set(&mut self, v: &[f64]) {
        self.setting = value(v, P, 0).round();
        self.claims.set(&[self.setting, RISK]);
    }
    fn poke(&mut self) {
        self.claims.clear();
        self.latest = None;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if self.on {
            let before = self.claims.balls;
            self.claims.step(dt);
            if self.claims.balls > before
                && let Some(p) = self.claims.walk.last.last()
            {
                self.latest = Some((p[0] + self.setting / 2.).round().max(0.) as usize);
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let spread = Observable::new(ROW, self.spread())
            .word("credits/year")
            .against(Self::law(self.setting));
        vec![
            // Fewer than two years settled while the pool runs: no spread measured.
            spread.waiting_if(self.on && self.claims.balls < 2),
            Observable::new("settled pool years", self.claims.balls as f64).word("pool-years"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.claims)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.77, 0.43])]
    }
    crate::inside!(claims);
    fn draw(&self, s: &mut Stage) {
        // The pool's members in the latest year: those who claimed hold up their bill (each
        // the same), and every member pays an equal share of the year's bills, a coin for
        // each 5 credits. Under them the ledger: the years settled, by how many claimed.
        let n = self.setting as usize;
        let k = self.latest.unwrap_or(0);
        let pay = self.payment(k);
        let coins = (pay / 5.).round() as usize;
        let gap = 1.2 / n.max(1) as f32;
        s.tag(
            [0.14, 0.08],
            format!(
                "Latest year: {k} of {n} claimed; each pays {pay} credits",
                pay = crate::short(pay)
            ),
            ink::COOL,
            Anchor::Start,
        );
        for i in 0..n {
            let x = 0.2 + gap * (i as f32 + 0.5);
            let claimed = self.latest.is_some() && Self::claimed(i, k, n);
            kit::Figure::new([x, 0.48], 0.13, if claimed { ink::HOT } else { ink::COOL }).draw(s);
            if claimed {
                s.rect(
                    [x + 0.02, 0.31],
                    [x + 0.06, 0.36],
                    0.003,
                    [0.96, 0.94, 0.86],
                    1.,
                    0.2,
                );
                s.line(
                    [x + 0.025, 0.325],
                    [x + 0.055, 0.325],
                    0.002,
                    ink::HOT,
                    1.,
                    0.,
                );
            }
            for c in 0..coins.min(24) {
                let y = 0.5 + 0.009 * c as f32;
                s.rect(
                    [x - 0.022, y],
                    [x + 0.022, y + 0.007],
                    0.003,
                    kit::Weight::BRASS,
                    1.,
                    0.,
                );
            }
        }
        s.tag(
            [0.14, 0.64],
            "Pool ledger, years by claims",
            ink::MUTED,
            Anchor::Start,
        );
        let peak = self.claims.bins.iter().copied().max().unwrap_or(0).max(1) as f32;
        let dx = 1.25 / (self.setting as f32 + 1.);
        for (j, &years) in self.claims.bins.iter().enumerate().take(n + 1) {
            let x = 0.17 + dx * j as f32;
            s.rect(
                [x - dx * 0.35, 0.84 - 0.16 * years as f32 / peak],
                [x + dx * 0.35, 0.84],
                0.004,
                if self.latest == Some(j) {
                    ink::HOT
                } else {
                    ink::GOLD
                },
                1.,
                0.,
            );
            s.tag([x, 0.875], format!("{j}"), ink::DIM, Anchor::Middle);
        }
        RAIL.draw(s, self.setting, 0.022, ink::GOLD);
    }
    fn grab(&self, p: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(p)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("pool size", 4., 16.).word("people"),
            y: Axis::new(ROW, 0., 26.).word("credits/year"),
            series: vec![
                Series::law("independent claims", 4., 16., 12, Self::law),
                Series::measured(
                    "settlements",
                    Trace::Dots,
                    vec![[self.setting, self.spread()]],
                    ink::GOLD,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["binomial"],
    switches: &[Switch::part(
        "independent member claims",
        "binomial",
        &[ROW],
    )],
    poke: Some("New sample"),
    ..Lens::new(
        "claim-pool",
        "Sharing medical claims in an insurance pool",
        Level::Sociology,
        "9A",
        |seed| Box::new(Study::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_many_members_hold_a_bill_as_claimed_and_all_pay_alike() {
        for n in 4..=16 {
            for k in 0..=n {
                assert_eq!((0..n).filter(|&i| Study::claimed(i, k, n)).count(), k);
            }
        }
        let mut m = Study::new(5);
        for _ in 0..400 {
            m.step(crate::dt!(0.05));
            let Some(k) = m.latest else { continue };
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let n = m.setting as usize;
            let bills = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Box && p.color == [0.96, 0.94, 0.86])
                .count();
            assert_eq!(bills, k);
            let coins = stage
                .sprites
                .iter()
                .filter(|p| p.shape == crate::Shape::Box && p.color == kit::Weight::BRASS)
                .count();
            assert_eq!(coins, n * ((m.payment(k) / 5.).round() as usize).min(24));
        }
    }
    #[test]
    fn quadrupling_the_pool_halves_member_payment_spread() {
        let mut m = Study::new(41);
        let mut s = Vec::new();
        for n in [4., 16.] {
            m.set(&[n]);
            for _ in 0..4000 {
                m.step(crate::dt!(0.05));
            }
            s.push(m.spread());
        }
        assert!((s[0] - 21.65).abs() < 1.);
        assert!((s[1] / s[0] - 0.5).abs() < 0.025);
    }
}
