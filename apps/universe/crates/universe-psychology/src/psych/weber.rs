use crate::Switch;
use crate::kit;
use crate::math::Gaussian;
use crate::math::{share_below, z_of_share};
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink, value,
};

/// Telling a heavier weight from a standard one through a sense whose noise is a Gaussian;
/// the difference noticed three times in four, at several standards.
#[derive(Clone)]
pub struct Weber {
    /// What the sense adds to a weight, in spreads (its histogram, against the normal law).
    pub sense: Gaussian,
    /// The sense's spread as a share of the weight.
    pub fraction: f64,
    /// Without it, the spread is the same at every weight (that of 300 g).
    pub grows: bool,
    /// Whether the noise is the bell's, the sum of many small errors; without it, a single
    /// error of the same spread, up or down by a coin.
    pub bell: bool,
    /// Right answers and trials, by standard and by difference.
    pub right: Vec<Vec<[f64; 2]>>,
    pub trials: u64,
    pub clock: crate::Carry,
    pub dice: Dice,
    pub last: Option<(usize, usize, bool)>,
}

pub const WEBER_PARAMS: &[Param] =
    &[Param::new("noise of the sense", 0.04, 0.3, 0.1).word("share of the weight")];
/// The standards, g.
pub const STANDARDS: [f64; 5] = [100., 200., 300., 400., 500.];
/// The differences tried, g (log spaced, 1 to 300).
pub const DIFFS: usize = 16;
/// The share right at which a difference counts as noticed.
pub const NOTICED: f64 = 0.75;
/// The standard normal's value below which three quarters lie.
pub const Z75: f64 = 0.674_489_750_196_081_7;

pub fn diff(j: usize) -> f64 {
    300f64.powf(j as f64 / (DIFFS - 1) as f64)
}

impl Weber {
    pub fn new(seed: u64) -> Self {
        Self {
            sense: Gaussian::fed((
                "what the sense adds",
                crate::units::Given::untyped(crate::units::Measure::word("spreads")),
            )),
            fraction: 0.1,
            grows: true,
            bell: true,
            right: vec![vec![[0.; 2]; DIFFS]; STANDARDS.len()],
            trials: 0,
            clock: crate::Carry::default(),
            dice: Dice::new(seed),
            last: None,
        }
    }
    pub fn clear(&mut self) {
        self.clock = crate::Carry::default();
        self.right = vec![vec![[0.; 2]; DIFFS]; STANDARDS.len()];
        self.trials = 0;
        self.sense.values.clear();
        self.last = None;
    }
    /// The sense's spread at a weight, g.
    pub fn spread(&self, w: f64) -> f64 {
        self.fraction * if self.grows { w } else { 300. }
    }
    /// One trial: a standard and a heavier one, each sensed with its noise; right when the
    /// heavier one feels heavier.
    pub fn trial(&mut self) {
        let i = self.dice.below(STANDARDS.len());
        let j = self.dice.below(DIFFS);
        let s = STANDARDS.get(i).copied().unwrap_or(300.);
        let c = s + diff(j);
        let mut noise = || {
            if self.bell {
                self.dice.normal()
            } else if self.dice.chance(0.5) {
                1.
            } else {
                -1.
            }
        };
        let (zs, zc) = (noise(), noise());
        let felt_s = s + self.spread(s) * zs;
        let felt_c = c + self.spread(c) * zc;
        let ok = felt_c > felt_s;
        if let Some(cell) = self.right.get_mut(i).and_then(|r| r.get_mut(j)) {
            cell[0] += f64::from(u8::from(ok));
            cell[1] += 1.;
        }
        self.sense.values.push(zs);
        self.sense.values.push(zc);
        self.sense.sigma = 1.;
        self.trials += 1;
        self.last = Some((i, j, ok));
    }
    /// The share right at each difference, for a standard.
    pub fn shares(&self, i: usize) -> Vec<[f64; 2]> {
        self.right.get(i).map_or(Vec::new(), |r| {
            r.iter()
                .enumerate()
                .filter(|(_, c)| c[1] > 0.)
                .map(|(j, c)| [diff(j), c[0] / c[1]])
                .collect()
        })
    }
    /// The difference noticed three times in four, from all the counts of a standard: each
    /// share right turned into the normal's z, a curve z = b·Δ + c·Δ² fitted against the
    /// difference (through nothing, as no difference is a coin toss; each share weighted by
    /// how surely its count fixes its z; the square term takes the curve's bend), read where z
    /// reaches the 75 % point, g.
    pub fn noticed(&self, i: usize) -> Option<f64> {
        self.noticed_fit(i).map(|(d, _)| d)
    }
    /// The difference noticed and its chance spread (one standard deviation), g: the fit's
    /// coefficients scatter as the inverse of its weighted sums (each z's weight is one over
    /// its variance from the count), carried to the reading through its slope in each.
    pub fn noticed_fit(&self, i: usize) -> Option<(f64, f64)> {
        let row = self.right.get(i)?;
        if row.iter().map(|c| c[1]).sum::<f64>() < 400. {
            return None;
        }
        let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0., 0., 0., 0., 0.);
        for (j, c) in row.iter().enumerate() {
            let p = c[0] / c[1].max(1.);
            if c[1] >= 8. && p > 0.52 && p < 0.98 {
                let (d, z) = (diff(j), z_of_share(p));
                let density = crate::math::normal(z, 1.);
                let wt = c[1] * density * density / (p * (1. - p));
                a11 += wt * d * d;
                a12 += wt * d * d * d;
                a22 += wt * d * d * d * d;
                b1 += wt * d * z;
                b2 += wt * d * d * z;
            }
        }
        let det = a11 * a22 - a12 * a12;
        if det <= 1e-12 * a11 * a22 {
            return None;
        }
        let b = (b1 * a22 - b2 * a12) / det;
        let c = (a11 * b2 - a12 * b1) / det;
        // The root of c·Δ² + b·Δ − z75 nearest nothing, in the form that holds as c → 0.
        let disc = b * b + 4. * c * Z75;
        if b <= 0. || disc < 0. {
            return None;
        }
        let root = disc.sqrt();
        let d = 2. * Z75 / (b + root);
        // c·d² + b·d = z75: moving b or c moves d by −d/(b + 2cd) or −d²/(b + 2cd).
        let (gb, gc) = (-d / root, -d * d / root);
        let var = (gb * gb * a22 - 2. * gb * gc * a12 + gc * gc * a11) / det;
        (d.is_finite() && d > 0. && var >= 0.).then(|| (d, var.sqrt()))
    }
    /// The law (Weber's sense, its noise a share of the weight, σ(w) = k·w): the difference Δ
    /// at which Δ / √(σ(w)² + σ(w + Δ)²) is the 75 % point.
    pub fn law(&self, w: f64) -> f64 {
        crate::kit::bisect(0., 2000., 60, |d| {
            let s = self.fraction * (w * w + (w + d) * (w + d)).sqrt();
            d / s.max(1e-12) < Z75
        })
    }
    /// The share right the law expects at a difference (noise a share of the weight).
    pub fn law_share(&self, w: f64, d: f64) -> f64 {
        let s = self.fraction * (w * w + (w + d) * (w + d)).sqrt();
        share_below(d / s.max(1e-12))
    }
    /// Noticed difference over the standard, measured and the law's, at the heaviest.
    pub fn weber_fraction(&self) -> Option<(f64, f64)> {
        let i = STANDARDS.len() - 1;
        let w = STANDARDS.get(i).copied().unwrap_or(500.);
        self.noticed(i).map(|d| (d / w, self.law(w) / w))
    }
}

impl Model for Weber {
    fn set(&mut self, values: &[f64]) {
        let f = value(values, WEBER_PARAMS, 0);
        if f != self.fraction {
            self.fraction = f;
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let flag = match index {
            0 => &mut self.grows,
            1 => &mut self.bell,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.clear();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(2400.)) {
            self.trial();
        }
        if self.trials > 200_000 {
            self.clear();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        for (i, name) in [(0, "noticed at 100 g"), (4, "noticed at 500 g")] {
            let w = STANDARDS.get(i).copied().unwrap_or(100.);
            if let Some((d, sd)) = self.noticed_fit(i) {
                out.push(
                    Observable::new(name, d)
                        .of::<Gram>()
                        .against(self.law(w))
                        .spread(sd),
                );
            }
        }
        if let (Some(a), Some(b)) = (self.noticed(0), self.noticed(4)) {
            out.push(Observable::new(
                "noticed difference over weight, 100 g",
                a / 100.,
            ));
            out.push(Observable::new(
                "noticed difference over weight, 500 g",
                b / 500.,
            ));
        }
        out.push(Observable::new("trials", self.trials as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // Left: the two weights of the last trial on a balance-less pan, sized by their mass.
        let (i, j, ok) = self.last.unwrap_or((2, 8, true));
        let s = STANDARDS.get(i).copied().unwrap_or(300.);
        let c = s + diff(j);
        // Two brass weights on the table, each as large as its mass makes it.
        let floor = 0.8f32;
        stage.rect(
            [0.05, floor],
            [0.57, floor + 0.025],
            0.006,
            kit::shade(ink::WARM, 0.7),
            1.,
            0.,
        );
        for (x, g) in [(0.17f32, s), (0.43f32, c)] {
            kit::Weight::new([x, floor], g, 0.021).draw(stage);
            stage.tag(
                [x, floor + 0.06],
                format!("{g} g", g = crate::short(g)),
                ink::INK,
                Anchor::Middle,
            );
        }
        stage.tag(
            [0.31, 0.2],
            if ok {
                "the heavier felt heavier"
            } else {
                "the heavier felt lighter"
            },
            if ok { ink::GREEN } else { ink::HOT },
            Anchor::Middle,
        );
        // Right: how often the heavier was felt heavier, against the difference (log), one
        // curve a standard; the 75 % line, and where each crosses it.
        let fr = kit::Frame::in_box([0.66, 0.12], [1.52, 0.86], (0., 300f64.ln()), (0.5, 1.));
        let ([x0, _], [x1, y0]) = (fr.min, fr.max);
        let at = |d: f64, p: f64| fr.at([d.max(1.).ln(), p]);
        fr.axes_plain(stage);
        fr.curve(
            stage,
            &[[0., NOTICED], [fr.x.1, NOTICED]],
            0.0015,
            ink::MUTED,
            0.6,
        );
        stage.tag(
            [x1, at(1., NOTICED)[1] - 0.035],
            "3 in 4",
            ink::MUTED,
            Anchor::End,
        );
        for (k, _) in STANDARDS.iter().enumerate() {
            let col = ink::mix(ink::PINK, ink::GOLD, k as f32 / 4.);
            let shares: Vec<[f64; 2]> = self
                .shares(k)
                .into_iter()
                .map(|[d, p]| [d.max(1.).ln(), p])
                .collect();
            fr.curve(stage, &shares, 0.0025, col, 0.9);
            if let Some(d) = self.noticed(k) {
                stage.disc(at(d, NOTICED), 0.009, col, 1., 0.8);
            }
        }
        stage.tag(
            [x0, 0.07],
            "felt heavier, share (from a half)",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [x1, y0 + 0.03],
            "difference, 1 to 300 g",
            ink::MUTED,
            Anchor::End,
        );
        kit::note(stage, "100 g pink … 500 g gold");
    }
    fn plot(&self) -> Plot {
        let mut found = Vec::new();
        for (i, w) in STANDARDS.iter().enumerate() {
            if let Some(d) = self.noticed(i) {
                found.push([*w, d]);
            }
        }
        let top = self.law(500.).max(self.law(100.)) * 1.6;
        Plot {
            x: Axis::new("standard weight", 0., 550.).of::<crate::units::Gram>(),
            y: Axis::new("difference noticed", 0., top.max(1.)).of::<crate::units::Gram>(),
            series: vec![
                Series::measured("measured", Trace::Dots, found, ink::PINK),
                Series::law("the sense's 75 % point", 50., 550., 50, |w| self.law(w)),
            ],
        }
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("gaussian", &self.sense)]
    }
    // Its counted responses only: no hand inside (its sliders would move nothing).
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        (at == 0).then_some(&mut self.sense as &mut dyn Model)
    }
}

pub const WEBER: Lens = Lens {
    scale: Some(0),
    built_from: &["gaussian"],
    params: WEBER_PARAMS,
    // Judged once each standard has had about fifteen hundred trials at each difference.
    switches: &[
        Switch {
            after: 50.,
            ..Switch::term(
                "noise that grows with the weight",
                &["noticed at 100 g", "noticed at 500 g"],
            )
        },
        Switch {
            after: 50.,
            ..Switch::part(
                "noise summed from many small errors",
                "gaussian",
                &["noticed at 100 g", "noticed at 500 g"],
            )
        },
    ],
    poke: Some("Ask again"),
    ..Lens::new(
        "weber",
        "Telling two weights apart",
        crate::Level::Psychology,
        "6A",
        |seed| Box::new(Weber::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_weights_shown_are_the_last_trials_as_large_as_their_mass() {
        let mut w = Weber::new(5);
        for _ in 0..20 {
            w.trial();
            let (i, j, _) = w.last.expect("a trial");
            let (s, c) = (STANDARDS[i], STANDARDS[i] + diff(j));
            let mut stage = Stage::default();
            w.draw(&mut stage);
            for g in [s, c] {
                assert!(
                    stage
                        .tags
                        .iter()
                        .any(|t| t.text == format!("{g} g", g = crate::short(g)))
                );
            }
            let (small, big) = (
                kit::Weight::new([0., 0.], s, 0.021).size(),
                kit::Weight::new([0., 0.], c, 0.021).size(),
            );
            assert!(((big.0 / small.0).powi(3) as f64 - c / s).abs() < 1e-3);
        }
    }
    #[test]
    fn the_noticed_difference_grows_with_the_weight_and_not_without_scalar_noise() {
        let mut w = Weber::new(5);
        for _ in 0..120_000 {
            w.trial();
        }
        let (a, b) = (w.noticed(0).unwrap_or(0.), w.noticed(4).unwrap_or(0.));
        // Weber: five times the weight, about five times the difference.
        assert!((b / a - 5.).abs() < 1.2, "{a} {b}");
        // The law itself: Δ/W the same at every weight, and the 75 % point.
        assert!((w.law(100.) / 100. - w.law(500.) / 500.).abs() < 1e-6);
        assert!((w.law_share(300., w.law(300.)) - NOTICED).abs() < 1e-6);
        let mut flat = Weber::new(5);
        flat.switch(0, false);
        for _ in 0..120_000 {
            flat.trial();
        }
        let (a, b) = (
            flat.noticed(0).unwrap_or(0.),
            flat.noticed(4).unwrap_or(1e9),
        );
        assert!((b / a - 1.).abs() < 0.3, "{a} {b}");
    }
    #[test]
    fn the_noticed_difference_scatters_about_the_law_by_its_stated_spread() {
        for i in [0, 4] {
            let (mut read, mut spread) = (Vec::new(), 0.);
            for seed in 0..30 {
                let mut w = Weber::new(seed);
                for _ in 0..120_000 {
                    w.trial();
                }
                let (d, sd) = w.noticed_fit(i).expect("read");
                read.push(d);
                spread += sd / 30.;
            }
            let law = Weber::new(0).law(STANDARDS[i]);
            let n = read.len() as f64;
            let mean = read.iter().sum::<f64>() / n;
            let sd = (read.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
            // No bias beyond chance: the mean within three of its own standard errors.
            assert!((mean - law).abs() < 3. * sd / n.sqrt(), "{mean} {law} {sd}");
            assert!((sd / spread - 1.).abs() < 0.35, "{sd} against {spread}");
        }
    }
}
