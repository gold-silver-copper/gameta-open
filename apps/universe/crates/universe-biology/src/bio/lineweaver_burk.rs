//! Lineweaver and Burk's double reciprocal: the same enzymes counted in ten wells at five
//! substrate concentrations, five with a competitive inhibitor about and five with a share
//! of the enzymes put out of work. One over each counted rate against one over [S] falls on
//! a straight line; where it meets the axes reads Vmax and Km. The competitive inhibitor's
//! line keeps the crossing on the rate axis and moves the other; the noncompetitive's the
//! reverse.

use crate::bio::enzyme::{Enzyme, KI_OFF, KI_ON};
use crate::bio::inhibition::Inhibited;
use crate::bio::noncompetitive::Noncompetitive;
use crate::chem::first_order::PER_MICROMOLAR;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace, curve,
    ink,
};

/// The substrate in each well, µM.
pub const WELLS: [f64; 5] = [4., 8., 16., 32., 64.];
/// Seconds after a change before the counting starts.
const SETTLE: f64 = 2.;
/// Seconds in each block of the counting, whose counts tell how far chance spreads them.
const BLOCK: f64 = 1.;

pub const LB_PARAMS: &[Param] = &[
    Param::new("competitive inhibitor [I]", 0., 20., 10.).of::<Micromolar>(),
    Param::new("enzymes put out of work", 0., 0.8, 0.5).word("share"),
];

/// A straight line fitted by weighted least squares: intercept, slope, their variances and
/// covariance.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub a: f64,
    pub b: f64,
    pub var_a: f64,
    pub var_b: f64,
    pub cov: f64,
}

/// The product, in units of Vmax times this many seconds, that turns a well fully yellow.
pub const PLATE_SECONDS: f64 = 40.;

/// Fit y = a + b x through points `[x, y, weight]`.
pub fn fit(points: &[[f64; 3]]) -> Option<Line> {
    let (mut s0, mut sx, mut sy, mut sxx, mut sxy) = (0., 0., 0., 0., 0.);
    for [x, y, w] in points.iter().copied() {
        s0 += w;
        sx += w * x;
        sy += w * y;
        sxx += w * x * x;
        sxy += w * x * y;
    }
    let d = s0 * sxx - sx * sx;
    (points.len() >= 3 && d > 0.).then_some(Line {
        a: (sxx * sy - sx * sxy) / d,
        b: (s0 * sxy - sx * sy) / d,
        var_a: sxx / d,
        var_b: s0 / d,
        cov: -sx / d,
    })
}

impl Line {
    /// Vmax = 1/a, with its spread.
    pub fn vmax(&self) -> (f64, f64) {
        (1. / self.a, self.var_a.sqrt() / (self.a * self.a))
    }
    /// Km = b/a, with its spread.
    pub fn km(&self) -> (f64, f64) {
        let (a, b) = (self.a, self.b);
        let rel = self.var_b / (b * b) + self.var_a / (a * a) - 2. * self.cov / (a * b);
        (b / a, (b / a).abs() * rel.max(0.).sqrt())
    }
}

#[derive(Clone)]
pub struct DoubleReciprocal {
    pub comp: Vec<Inhibited>,
    pub non: Vec<Noncompetitive>,
    pub i: f64,
    pub out: f64,
    /// Seconds since the counting was last begun again, and each well's product then.
    pub t: f64,
    pub base: Vec<u64>,
    /// Each well's product at each block's end since the counting began, the first the base.
    pub blocks: Vec<Vec<u64>>,
    pub counting: bool,
    /// The competitive inhibitor and the enzymes put out of work, each there or taken away.
    pub on: (bool, bool),
}

impl DoubleReciprocal {
    pub fn new(seed: u64) -> Self {
        let comp = WELLS
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let mut enzyme = Enzyme::new(seed ^ (k as u64 * 7919 + 1));
                enzyme.s = *s;
                enzyme.i = 10.;
                Inhibited { enzyme }
            })
            .collect();
        let non = WELLS
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let mut n = Noncompetitive::new(seed ^ (k as u64 * 104_729 + 2));
                n.set(&[*s, 0.5]);
                n
            })
            .collect();
        let mut d = Self {
            comp,
            non,
            i: 10.,
            out: 0.5,
            t: 0.,
            base: Vec::new(),
            blocks: Vec::new(),
            counting: false,
            on: (true, true),
        };
        d.restart();
        d
    }
    /// The wells to the parameters and switches, and the counting begun again.
    fn apply(&mut self) {
        let i = if self.on.0 { self.i } else { 0. };
        for c in &mut self.comp {
            c.enzyme.i = i;
        }
        let out = if self.on.1 { self.out } else { 0. };
        for (n, s) in self.non.iter_mut().zip(WELLS) {
            n.set(&[s, out]);
        }
        self.restart();
    }
    fn enzymes(&self) -> impl Iterator<Item = &Enzyme> {
        self.comp
            .iter()
            .map(|c| &c.enzyme)
            .chain(self.non.iter().map(|n| &n.enzyme))
    }
    fn restart(&mut self) {
        self.t = 0.;
        self.counting = false;
        self.base = self.enzymes().map(|e| e.made).collect();
        self.blocks.clear();
    }
    /// How much more the counts spread than a Poisson count's (variance over mean, 1 for
    /// Poisson), from the blocks' counts of one row of wells, pooled; 1 until there are four
    /// blocks. Enzymes held by an inhibitor for a while make the counts come in runs.
    pub fn dispersion(&self, second: bool) -> f64 {
        let first = if second { WELLS.len() } else { 0 };
        let (mut sum, mut wells) = (0., 0.);
        for i in first..first + WELLS.len() {
            let d: Vec<f64> = self
                .blocks
                .windows(2)
                .filter_map(|w| match w {
                    [a, b] => Some(b.get(i)?.saturating_sub(*a.get(i)?) as f64),
                    _ => None,
                })
                .collect();
            let n = d.len() as f64;
            if n < 4. {
                continue;
            }
            let mean = d.iter().sum::<f64>() / n;
            if mean < 5. {
                continue;
            }
            let var = d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.);
            sum += var / mean;
            wells += 1.;
        }
        if wells > 0. { sum / wells } else { 1. }
    }
    /// The plain enzyme's Km and Vmax: the same in every well.
    fn km(&self) -> f64 {
        self.comp.first().map_or(1., |c| c.enzyme.km())
    }
    fn vmax(&self) -> f64 {
        self.comp.first().map_or(1., |c| c.enzyme.vmax())
    }
    fn ki() -> f64 {
        KI_OFF / KI_ON
    }
    /// Each well's counted rate (µM/s) and how many products it is counted from, in order:
    /// the competitive wells, then the noncompetitive.
    pub fn rates(&self) -> Vec<(f64, f64)> {
        let span = (self.t - SETTLE).max(0.);
        self.enzymes()
            .zip(&self.base)
            .map(|(e, b)| {
                let n = e.made.saturating_sub(*b) as f64;
                (n / PER_MICROMOLAR / span.max(1e-9), n)
            })
            .collect()
    }
    /// The double-reciprocal line the law gives through one set of wells: each well's rate
    /// by Michaelis and Menten's law for its own enzyme (its own Km, measured from the
    /// meetings in its own gas) at the [I] and the share out of work set, whatever the
    /// switches; weighed as the counted wells are.
    pub fn law_line(&self, second: bool) -> Option<Line> {
        let ki = Self::ki();
        let rates: Vec<f64> = if second {
            self.non
                .iter()
                .zip(WELLS)
                .map(|(n, s)| (1. - self.out) * n.enzyme.vmax() * s / (n.enzyme.km() + s))
                .collect()
        } else {
            self.comp
                .iter()
                .zip(WELLS)
                .map(|(c, s)| {
                    let e = &c.enzyme;
                    e.vmax() * s / (e.km() * (1. + self.i / ki) + s)
                })
                .collect()
        };
        let pts: Vec<[f64; 3]> = rates
            .iter()
            .zip(WELLS)
            .filter(|(v, _)| **v > 0.)
            .map(|(v, s)| [1. / s, 1. / v, v.powi(3)])
            .collect();
        fit(&pts)
    }
    /// The double-reciprocal line through one set of wells.
    pub fn line(&self, second: bool) -> Option<Line> {
        if !self.counting || self.t < SETTLE + 3. {
            return None;
        }
        let pts: Vec<[f64; 3]> = self
            .rates()
            .iter()
            .skip(if second { WELLS.len() } else { 0 })
            .take(WELLS.len())
            .zip(WELLS)
            .filter(|((_, n), _)| *n > 20.)
            .map(|((v, n), s)| {
                let y = 1. / v;
                [1. / s, y, n / (y * y)]
            })
            .collect();
        // Each count is Poisson, so one over a rate spreads as y³ / (counted per µM/s): weigh
        // each point by that spread on the line fitted, not on its own noisy y, whose weight
        // would follow its own chance.
        let per = PER_MICROMOLAR * (self.t - SETTLE).max(1e-9);
        let mut line = fit(&pts)?;
        for _ in 0..3 {
            let again: Vec<[f64; 3]> = pts
                .iter()
                .map(|[x, y, w]| {
                    let on = line.a + line.b * x;
                    [*x, *y, if on > 0. { per / on.powi(3) } else { *w }]
                })
                .collect();
            line = fit(&again)?;
        }
        // The fit's spreads are for Poisson counts: scaled by how much more they spread.
        let phi = self.dispersion(second);
        line.var_a *= phi;
        line.var_b *= phi;
        line.cov *= phi;
        Some(line)
    }
}

impl Model for DoubleReciprocal {
    fn set(&mut self, values: &[f64]) {
        let [i, out] = crate::kit::read(values, LB_PARAMS);
        if i != self.i || out != self.out {
            self.i = i;
            self.out = out;
            self.apply();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        let which = match index {
            0 => &mut self.on.0,
            1 => &mut self.on.1,
            _ => return,
        };
        if *which != on {
            *which = on;
            self.apply();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        for c in &mut self.comp {
            c.step(dt);
        }
        for n in &mut self.non {
            n.step(dt);
        }
        self.t += dt.s();
        if !self.counting && self.t >= SETTLE {
            self.counting = true;
            self.base = self.enzymes().map(|e| e.made).collect();
            self.blocks = vec![self.base.clone()];
        }
        while self.counting && self.t - SETTLE >= BLOCK * self.blocks.len() as f64 {
            let now: Vec<u64> = self.enzymes().map(|e| e.made).collect();
            self.blocks.push(now);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (km, vmax, ki) = (self.km(), self.vmax(), Self::ki());
        let mut out = Vec::new();
        // Each row against the same line read through the law's rate in the very wells
        // counted (each its own Km), at the [I] and the share out of work set.
        for (second, names) in [
            (false, ("Vmax read, competitive", "Km read, competitive")),
            (
                true,
                ("Vmax read, noncompetitive", "Km read, noncompetitive"),
            ),
        ] {
            let Some(law) = self.law_line(second) else {
                continue;
            };
            let Some(l) = self.line(second) else {
                // No line to read: none found once the law would have counted three times the
                // twenty a well needs in every well (no rate counted where one is due).
                let (lv, lk) = (law.vmax().0, law.km().0);
                let counted = |s: f64| lv * s / (lk + s) * (self.t - SETTLE) * PER_MICROMOLAR;
                if self.counting
                    && self.t >= SETTLE + 3.
                    && WELLS.iter().all(|&s| counted(s) >= 60.)
                {
                    out.push(
                        Observable::new(names.0, 0.)
                            .of::<MicromolarPerSecond>()
                            .against(lv)
                            .found_none(),
                    );
                    out.push(
                        Observable::new(names.1, 0.)
                            .of::<Micromolar>()
                            .against(lk)
                            .found_none(),
                    );
                }
                continue;
            };
            let ((v, sv), (k, sk)) = (l.vmax(), l.km());
            out.push(
                Observable::new(names.0, v)
                    .of::<MicromolarPerSecond>()
                    .against(law.vmax().0)
                    .spread(sv),
            );
            out.push(
                Observable::new(names.1, k)
                    .of::<Micromolar>()
                    .against(law.km().0)
                    .spread(sk),
            );
        }
        out.push(Observable::new("Km without inhibitor", km).of::<Micromolar>());
        out.push(Observable::new("Vmax without inhibitor", vmax).of::<MicromolarPerSecond>());
        out.push(Observable::new("Ki", ki).of::<Micromolar>());
        out.push(Observable::new("counted for", (self.t - SETTLE).max(0.)).of::<Second>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let rates = self.rates();
        let rows: [(&str, Vec<&Enzyme>, f32); 2] = [
            (
                "competitive inhibitor",
                self.comp.iter().map(|c| &c.enzyme).collect(),
                0.3,
            ),
            (
                "enzymes put out of work",
                self.non.iter().map(|n| &n.enzyme).collect(),
                0.72,
            ),
        ];
        for (r, (name, wells, y)) in rows.iter().enumerate() {
            stage.tag([0.06, y - 0.19], *name, ink::MUTED, Anchor::Start);
            for (k, e) in wells.iter().enumerate() {
                let x = 0.22 + 0.29 * k as f32;
                // The well.
                stage.ring([x, *y], 0.12, 0.004, ink::WALL, 1., 0.);
                let m = &e.eq.m;
                let (free, bound, blocked) = (
                    m.count(0) as usize,
                    m.count(2) as usize,
                    m.count(5) as usize,
                );
                let idle = if r == 1 {
                    self.non.get(k).map_or(0, |n| n.gone.max(0) as usize)
                } else {
                    0
                };
                let n = (free + bound + blocked + idle).max(1);
                for j in 0..n {
                    let a = std::f32::consts::TAU * j as f32 / n as f32;
                    let rad = if j % 2 == 0 { 0.085 } else { 0.06 };
                    let at = [x + rad * a.cos(), y + rad * a.sin()];
                    let (c, alpha, glow) = if j < bound {
                        (ink::GOLD, 1., 1.)
                    } else if j < bound + blocked {
                        (ink::PINK, 1., 0.6)
                    } else if j < bound + blocked + idle {
                        (ink::DIM, 0.8, 0.)
                    } else {
                        (ink::WARM, 0.7, 0.2)
                    };
                    stage.disc(at, 0.008, c, alpha, glow);
                }
                stage.tag(
                    [x, y + 0.155],
                    format!("[S] {} µM", crate::short(e.s)),
                    ink::COOL,
                    Anchor::Middle,
                );
                let v = rates.get(r * WELLS.len() + k).map_or(0., |p| p.0);
                stage.tag(
                    [x, y - 0.14],
                    if self.counting {
                        format!("{v} µM/s", v = crate::short(v))
                    } else {
                        "…".into()
                    },
                    ink::INK,
                    Anchor::Middle,
                );
            }
        }
    }
    fn plot(&self) -> Plot {
        let rates = self.rates();
        let (km, vmax, ki) = (self.km(), self.vmax(), Self::ki());
        let dots = |second: bool| -> Vec<[f64; 2]> {
            if !self.counting {
                return Vec::new();
            }
            rates
                .iter()
                .skip(if second { WELLS.len() } else { 0 })
                .take(WELLS.len())
                .zip(WELLS)
                .filter(|((v, _), _)| *v > 0.)
                .map(|((v, _), s)| [1. / s, 1. / v])
                .collect()
        };
        let (x0, x1) = (-0.06, 0.27);
        let kc = km * (1. + self.i / ki);
        let vn = (1. - self.out) * vmax;
        let mut series = vec![
            Series::law("no inhibitor", x0, x1, 2, |x| (1. + km * x) / vmax).tinted(ink::DIM),
            Series::law("competitive, the law", x0, x1, 2, |x| (1. + kc * x) / vmax)
                .tinted(ink::PINK),
            Series::law("noncompetitive, the law", x0, x1, 2, |x| (1. + km * x) / vn)
                .tinted(ink::VIOLET),
            Series::measured("competitive, counted", Trace::Dots, dots(false), ink::PINK),
            Series::measured(
                "noncompetitive, counted",
                Trace::Dots,
                dots(true),
                ink::VIOLET,
            ),
        ];
        for (second, name, c) in [
            (false, "competitive, fitted", ink::PINK),
            (true, "noncompetitive, fitted", ink::VIOLET),
        ] {
            if let Some(l) = self.line(second) {
                series.push(Series::measured(
                    name,
                    Trace::Line,
                    curve(x0, x1, 2, |x| l.a + l.b * x),
                    ink::mix(c, ink::INK, 0.4),
                ));
            }
        }
        let top = ((1. + kc * x1) / vmax).max((1. + km * x1) / vn) * 1.1;
        Plot {
            x: Axis::new("1 / [S]", x0, x1).of::<crate::units::PerMicromolar>(),
            y: Axis::new("1 / rate", -0.3 / vmax, top).word("s/µM"),
            series,
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        [0.3, 0.72]
            .into_iter()
            .flat_map(|y| (0..WELLS.len()).map(move |k| Some([0.22 + 0.29 * k as f32, y])))
            .collect()
    }
    /// The ten wells as a microplate: the competitive inhibitor's row behind, the enzymes put
    /// out of work in front, [S] rising to the right; each liquid turning yellow as the
    /// product counted since the counting began builds up (over Vmax times
    /// [`PLATE_SECONDS`]). `D(16 + k)` well k's product share, the competitive wells first.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "plate",
            View {
                at: [0., 0.1, 0.1],
                distance: 3.4,
                yaw: 0.,
                pitch: 0.75,
            },
        );
        s.put(1, 1.);
        let full = self.vmax() * PLATE_SECONDS;
        for (k, (e, b)) in self.enzymes().zip(&self.base).enumerate() {
            let made = e.made.saturating_sub(*b) as f64 / PER_MICROMOLAR;
            s.put(16 + k, (made / full).min(1.) as f32);
        }
        for (k, sv) in WELLS.iter().enumerate() {
            s.label(
                [(k as f32 - 2.) * 0.5, 0.26, 0.6],
                format!("{sv} µM", sv = crate::short(*sv)),
                ink::MUTED,
            );
        }
        s.label([-1.3, 0.3, -0.5], "competitive", ink::PINK);
        s.label([-1.3, 0.3, 0.05], "out of work", ink::VIOLET);
        s.spots = (0..2)
            .flat_map(|r| {
                (0..WELLS.len())
                    .map(move |k| Some([(k as f32 - 2.) * 0.5, 0.15, (r as f32 - 0.5) * 0.55]))
            })
            .collect();
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.comp
            .iter()
            .map(|c| ("inhibition", c as &dyn Model))
            .chain(self.non.iter().map(|n| ("noncompetitive", n as &dyn Model)))
            .collect()
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        let n = self.comp.len();
        match at.checked_sub(n) {
            None => self.comp.get_mut(at).map(|c| c as &mut dyn Model),
            Some(k) => self.non.get_mut(k).map(|c| c as &mut dyn Model),
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < self.comp.len() + self.non.len()).then_some(crate::Hand::Switch)
    }
}

pub const LINEWEAVER_BURK: Lens = Lens {
    scale: Some(-8),
    built_from: &["inhibition", "noncompetitive"],
    formula: Some("enzyme-inhibition"),
    params: LB_PARAMS,
    switches: &[
        Switch::part(
            "the competitive inhibitor",
            "inhibition",
            &["Km read, competitive"],
        ),
        Switch::part(
            "the enzymes put out of work",
            "noncompetitive",
            &["Vmax read, noncompetitive"],
        ),
    ],
    poke: Some("Count again"),
    ..Lens::new(
        "lineweaver-burk",
        "One over the rate: inhibitors told apart",
        Level::Biology,
        "1A",
        |seed| Box::new(DoubleReciprocal::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_well_yellows_with_the_product_it_has_made() {
        let mut d = DoubleReciprocal::new(4);
        for _ in 0..40 {
            d.step(crate::dt!(0.1));
        }
        let s = d.solid().unwrap();
        let full = d.vmax() * PLATE_SECONDS;
        for (k, (e, b)) in d.enzymes().zip(&d.base).enumerate() {
            let made = e.made.saturating_sub(*b) as f64 / PER_MICROMOLAR;
            assert_eq!(
                s.data.get(16 + k).copied(),
                Some((made / full).min(1.) as f32)
            );
        }
        assert_eq!(s.spots.len(), d.parts().len());
    }

    fn counted(d: &mut DoubleReciprocal, seconds: f64) {
        for _ in 0..(seconds * 20.) as usize {
            d.step(crate::dt!(0.05));
        }
    }

    #[test]
    fn the_lines_cross_the_axes_where_michaelis_and_menten_put_km_and_vmax() {
        let mut d = DoubleReciprocal::new(3);
        counted(&mut d, 30.);
        let (km, vmax) = (d.km(), d.vmax());
        // Independent of the counting: Km and Vmax from the rate constants, the inhibitor's
        // Ki from its own binding, and the factor (1 + [I]/Ki) on Km alone.
        let kc = km * (1. + 10. / (KI_OFF / KI_ON));
        let (Some(c), Some(n)) = (d.line(false), d.line(true)) else {
            panic!("no lines after 30 s");
        };
        let close = |got: (f64, f64), want: f64| (got.0 - want).abs() < 3. * got.1 + 0.05 * want;
        assert!(close(c.vmax(), vmax), "{:?} {vmax}", c.vmax());
        assert!(close(c.km(), kc), "{:?} {kc}", c.km());
        assert!(close(n.vmax(), 0.5 * vmax), "{:?} {vmax}", n.vmax());
        assert!(close(n.km(), km), "{:?} {km}", n.km());
        // The two inhibitors move different crossings: the competitive the Km, by a lot.
        assert!(c.km().0 > 2. * n.km().0);
        assert!(n.vmax().0 < 0.7 * c.vmax().0);
    }

    #[test]
    fn each_row_reads_the_km_of_its_own_wells_enzymes() {
        // Each well's forward k is measured in its own gas, so the wells' Km differ a little;
        // a row's line reads the Km the law's line through its own enzymes reads, within its
        // counting spread.
        for seed in 1..5u64 {
            let mut d = DoubleReciprocal::new(seed);
            counted(&mut d, 25.);
            let (Some(c), Some(n), Some(lc), Some(ln)) = (
                d.line(false),
                d.line(true),
                d.law_line(false),
                d.law_line(true),
            ) else {
                panic!("no lines after 25 s");
            };
            let ((gc, sc), (gn, sn)) = (c.km(), n.km());
            let (kc, kn) = (lc.km().0, ln.km().0);
            assert!((gc - kc).abs() < 3. * sc, "{seed}: {gc} ± {sc} vs {kc}");
            assert!((gn - kn).abs() < 3. * sn, "{seed}: {gn} ± {sn} vs {kn}");
        }
    }

    #[test]
    fn a_straight_line_is_fitted_exactly() {
        let pts: Vec<[f64; 3]> = (0..5).map(|k| [k as f64, 2. + 3. * k as f64, 1.]).collect();
        let l = fit(&pts).unwrap_or(Line {
            a: 0.,
            b: 0.,
            var_a: 0.,
            var_b: 0.,
            cov: 0.,
        });
        assert!((l.a - 2.).abs() < 1e-12 && (l.b - 3.).abs() < 1e-12);
    }
}
