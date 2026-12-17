//! The Hill plot: the same haemoglobin counted in six wells at six oxygen pressures. The
//! log of filled over empty sites against the log of the pressure falls near a line; its
//! slope is the Hill coefficient, above one when the sites help each other fill, and where
//! it crosses zero is the pressure that half fills them.

use crate::bio::haemoglobin::{C, Haemoglobin, K_R, mwc};
use crate::bio::lineweaver_burk::{Line, fit};
use crate::kit;
use crate::units::*;
use crate::{
    Anchor, Axis, Inside, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, curve,
    ink,
};

/// The oxygen in each well, mmHg.
pub const PRESSURES: [f64; 6] = [8., 13., 19., 27., 38., 55.];
/// Seconds after a change before the counting starts, and the length of a block of it.
const SETTLE: f64 = 4.;
const BLOCK: f64 = 2.;

/// The haemoglobin's own: its two shapes' balance when empty, and how much less tightly the
/// tense shape holds oxygen (at 1 the shapes hold it alike and the sites cannot help each other).
pub const HILL_PARAMS: &[Param] = &[
    Param::new("tense over relaxed, empty", 1000., 100_000., 9000.)
        .log()
        .sym("L"),
    Param::new("tense site's hold over relaxed", 0.002, 1., C)
        .log()
        .sym("c"),
];

/// One well: its haemoglobin and the share of sites filled, a block at a time.
#[derive(Clone)]
pub struct Well {
    pub hb: Haemoglobin,
    pub sum: f64,
    pub span: f64,
    pub blocks: Vec<f64>,
}

impl Well {
    /// The share filled, the mean of the blocks, and its standard error.
    fn share(&self) -> Option<(f64, f64)> {
        let n = self.blocks.len();
        if n < 3 {
            return None;
        }
        let m = self.blocks.iter().sum::<f64>() / n as f64;
        let var = self.blocks.iter().map(|b| (b - m).powi(2)).sum::<f64>() / (n - 1) as f64;
        Some((m, (var / n as f64).sqrt()))
    }
}

#[derive(Clone)]
pub struct HillPlot {
    pub wells: Vec<Well>,
    pub l: f64,
    pub c: f64,
    pub t: f64,
}

/// A fitted Hill line, its slope and its half-filling pressure, each with its spread.
pub type HillLine = (Line, (f64, f64), (f64, f64));

/// A line through (log10 p, log10 (Y / (1 − Y))) and its two readings: the slope, and the
/// pressure where the line crosses zero, each with its spread.
pub fn hill(points: &[[f64; 3]]) -> Option<HillLine> {
    let l = fit(points)?;
    let n = (l.b, l.var_b.sqrt());
    // log10 p50 = −a / b.
    let x = -l.a / l.b;
    let var_x = (l.var_a + x * x * l.var_b + 2. * x * l.cov) / (l.b * l.b);
    let p50 = 10f64.powf(x);
    Some((
        l,
        n,
        (p50, p50 * std::f64::consts::LN_10 * var_x.max(0.).sqrt()),
    ))
}

impl HillPlot {
    pub fn new(seed: u64) -> Self {
        let wells = PRESSURES
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let mut hb = Haemoglobin::new(seed ^ (k as u64 * 6151 + 3));
                hb.set(&[*p, 9000., C]);
                Well {
                    hb,
                    sum: 0.,
                    span: 0.,
                    blocks: Vec::new(),
                }
            })
            .collect();
        Self {
            wells,
            l: 9000.,
            c: C,
            t: 0.,
        }
    }
    fn restart(&mut self) {
        self.t = 0.;
        for w in &mut self.wells {
            w.sum = 0.;
            w.span = 0.;
            w.blocks.clear();
        }
    }
    /// The counted line.
    pub fn counted(&self) -> Option<HillLine> {
        let pts: Vec<[f64; 3]> = self
            .wells
            .iter()
            .filter_map(|w| {
                let (y, sd) = w.share()?;
                let ok = y > 0.01 && y < 0.99;
                let s = sd.max(1e-4) / (y * (1. - y) * std::f64::consts::LN_10);
                ok.then(|| [w.hb.p.log10(), (y / (1. - y)).log10(), 1. / (s * s)])
            })
            .collect();
        hill(&pts)
    }
    /// The same line through the MWC law's own values at the same pressures: what the
    /// counting should give, from the closed form alone.
    pub fn law(&self) -> Option<HillLine> {
        let pts: Vec<[f64; 3]> = PRESSURES
            .iter()
            .map(|p| {
                let y = mwc(*p, self.l, self.c);
                [p.log10(), (y / (1. - y)).log10(), 1.]
            })
            .collect();
        hill(&pts)
    }
}

impl Model for HillPlot {
    fn set(&mut self, values: &[f64]) {
        let [l, c] = crate::kit::read(values, HILL_PARAMS);
        if (l, c) != (self.l, self.c) {
            (self.l, self.c) = (l, c);
            for w in &mut self.wells {
                let p = w.hb.p;
                w.hb.set(&[p, l, c]);
            }
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.t += dt.s();
        let counting = self.t > SETTLE;
        for w in &mut self.wells {
            w.hb.step(dt);
            if counting {
                w.sum += w.hb.filled() * dt.s();
                w.span += dt.s();
                if w.span >= BLOCK {
                    w.blocks.push(w.sum / w.span);
                    w.sum = 0.;
                    w.span = 0.;
                }
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        // Judged as shares: the blocks of one run are not independent enough to give a
        // trustworthy spread.
        if let (Some((_, (n, _), (p, _))), Some((_, (ln, _), (lp, _)))) =
            (self.counted(), self.law())
        {
            out.push(Observable::new("Hill coefficient, the line's slope", n).against(ln));
            out.push(
                Observable::new("half filled at", p)
                    .of::<MillimetreMercury>()
                    .against(lp),
            );
        }
        out.push(Observable::new("counted for", (self.t - SETTLE).max(0.)).of::<Second>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        for (k, w) in self.wells.iter().enumerate() {
            let cx = 0.16 + 0.255 * k as f32;
            let (x0, y0) = (cx - 0.1, 0.22);
            stage.rect(
                [x0 - 0.015, y0 - 0.02],
                [x0 + 0.215, y0 + 0.56],
                0.02,
                ink::WALL,
                0.4,
                0.,
            );
            // Every molecule a dot: its shape's ink, brighter the more sites hold oxygen.
            let mut i = 0usize;
            for kind in 0..10usize {
                let relaxed = kind >= 5;
                let sites = (kind % 5) as f32 / 4.;
                for _ in 0..w.hb.m.count(kind) {
                    let (c, r) = (i % 10, i / 10);
                    i += 1;
                    let at = [x0 + 0.01 + 0.02 * c as f32, y0 + 0.01 + 0.027 * r as f32];
                    let body = if relaxed { ink::HOT } else { ink::COOL };
                    stage.disc(
                        at,
                        0.007,
                        ink::mix(ink::mix(body, ink::DIM, 0.5), ink::GOLD, sites),
                        0.95,
                        0.6 * sites,
                    );
                }
            }
            stage.tag(
                [cx, y0 - 0.06],
                format!("{} mmHg", crate::short(w.hb.p)),
                ink::COOL,
                Anchor::Middle,
            );
            let filled = w.share().map_or(w.hb.filled(), |s| s.0);
            stage.tag(
                [cx, y0 + 0.62],
                format!("{}% filled", crate::short(filled * 100.)),
                ink::GOLD,
                Anchor::Middle,
            );
        }
        kit::note(stage, "blue: tense; red: relaxed; gold: oxygen held");
    }
    fn plot(&self) -> Plot {
        // The x axis spans the wells' pressures; the y axis what is drawn, with a margin.
        let logs: Vec<f64> = PRESSURES.iter().map(|p| p.log10()).collect();
        let (x0, x1) = (
            logs.first().copied().unwrap_or(0.8) - 0.08,
            logs.last().copied().unwrap_or(1.8) + 0.08,
        );
        let (l, c) = (self.l, self.c);
        let ratio = |y: f64| (y / (1. - y)).log10();
        let law = curve(x0, x1, 60, |x| ratio(mwc(10f64.powf(x), l, c)));
        // Each well's share now (its running mean), from the first moment; the counted
        // blocks' means once there are enough.
        let now: Vec<[f64; 2]> = self
            .wells
            .iter()
            .filter(|w| w.hb.y > 0. && w.hb.y < 1.)
            .map(|w| [w.hb.p.log10(), ratio(w.hb.y)])
            .collect();
        let pts: Vec<[f64; 2]> = self
            .wells
            .iter()
            .filter_map(|w| {
                let (y, _) = w.share()?;
                (y > 0. && y < 1.).then(|| [w.hb.p.log10(), ratio(y)])
            })
            .collect();
        let one = curve(x0, x1, 2, |x| x - K_R.log10());
        let fitted: Vec<[f64; 2]> = self.counted().map_or(Vec::new(), |(line, _, _)| {
            curve(x0, x1, 2, |x| line.a + line.b * x)
        });
        let ys = law
            .iter()
            .chain(&now)
            .chain(&pts)
            .chain(&fitted)
            .map(|p| p[1])
            .filter(|y| y.is_finite());
        let (lo, hi) = ys.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| {
            (a.min(y), b.max(y))
        });
        let (lo, hi) = if lo < hi { (lo, hi) } else { (-1., 1.) };
        let pad = 0.12 * (hi - lo).max(0.5);
        let mut series = vec![
            Series::theory("MWC", Trace::Line, law),
            Series::theory("slope one", Trace::Line, one).tinted(ink::DIM),
            Series::measured("now", Trace::Dots, now, ink::mix(ink::GOLD, ink::DIM, 0.5)),
            Series::measured("counted", Trace::Dots, pts, ink::GOLD),
        ];
        if !fitted.is_empty() {
            series.push(Series::measured(
                "fitted",
                Trace::Line,
                fitted,
                ink::mix(ink::GOLD, ink::INK, 0.4),
            ));
        }
        Plot {
            x: Axis::new("log₁₀ oxygen", x0, x1).word("log mmHg"),
            y: Axis::new(
                "log₁₀ filled over empty",
                (lo - pad).max(-4.),
                (hi + pad).min(4.),
            ),
            series,
        }
    }
    fn poke(&mut self) {
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        (0..PRESSURES.len())
            .map(|k| Some([0.16 + 0.255 * k as f32, 0.5]))
            .collect()
    }
    /// The six wells as cuvettes of haemoglobin in a row, each liquid from dark purple-red
    /// to bright red by the share of its sites filled now, its oxygen beneath it.
    /// `D(16 + k)` well k's share filled.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "plate",
            View {
                at: [0., 0.55, 0.],
                distance: 3.6,
                yaw: 0.,
                pitch: 0.25,
            },
        );
        s.put(1, 0.);
        for (k, (w, p)) in self.wells.iter().zip(PRESSURES).enumerate() {
            let y = w.hb.filled();
            s.put(16 + k, y as f32);
            let x = (k as f32 - 2.5) * 0.55;
            s.label(
                [x, -0.05, 0.25],
                format!("{p} mmHg", p = crate::short(p)),
                ink::MUTED,
            );
            s.label(
                [x, 1.2, 0.],
                format!("{}%", crate::short(y * 100.)),
                ink::HOT,
            );
        }
        s.spots = (0..PRESSURES.len())
            .map(|k| Some([(k as f32 - 2.5) * 0.55, 0.45, 0.]))
            .collect();
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.wells
            .iter()
            .map(|w| ("haemoglobin", &w.hb as &dyn Model))
            .collect()
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        self.wells.get_mut(at).map(|w| &mut w.hb as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < self.wells.len()).then_some(crate::Hand::Switch)
    }
    /// The wells hold the same molecule: an ingredient taken away inside one is taken away
    /// inside all.
    fn changed_inside(&mut self, _: usize, rest: &[usize], change: crate::Change<'_>) {
        for w in &mut self.wells {
            crate::change_inside(&mut w.hb, rest, change);
        }
        self.restart();
    }
}

pub const HILL_PLOT: Lens = Lens {
    scale: Some(-8),
    built_from: &["haemoglobin"],
    formula: Some("mwc"),
    params: HILL_PARAMS,
    inside: &[Inside::new(
        "haemoglobin",
        0,
        &["Hill coefficient, the line's slope", "half filled at"],
    )
    .after(45.)],
    poke: Some("Count again"),
    ..Lens::new(
        "hill-plot",
        "Sites that help each other: the Hill plot",
        Level::Biology,
        "1A",
        |seed| Box::new(HillPlot::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cuvette_is_as_red_as_its_well_is_filled() {
        let mut h = HillPlot::new(2);
        for _ in 0..30 {
            h.step(crate::dt!(0.1));
        }
        let s = h.solid().unwrap();
        let mut last = -1f32;
        for (k, w) in h.wells.iter().enumerate() {
            let y = s.data.get(16 + k).copied().unwrap_or(-1.);
            assert_eq!(y, w.hb.filled() as f32);
            last = last.max(y);
        }
        // More oxygen, more filled: the last well is the reddest or near it.
        let first = s.data.get(16).copied().unwrap_or(1.);
        assert!(last > first, "{first} {last}");
    }

    #[test]
    fn the_counted_slope_is_the_mwc_laws_and_one_shape_gives_one() {
        let mut h = HillPlot::new(6);
        for _ in 0..600 {
            h.step(crate::dt!(0.1));
        }
        let (Some((_, (n, sn), (p, sp))), Some((_, (ln, _), (lp, _)))) = (h.counted(), h.law())
        else {
            panic!("no line");
        };
        // From the closed form alone: with L = 9000 and c = 0.01 the line is steep, about 2.7,
        // and half fills near 24 mmHg.
        assert!(ln > 2.3 && ln < 3.2, "{ln}");
        assert!(
            (n - ln).abs() < 3. * sn + 0.05 * ln,
            "{n} ± {sn} against {ln}"
        );
        assert!(
            (p - lp).abs() < 3. * sp + 0.05 * lp,
            "{p} ± {sp} against {lp}"
        );
        // Without the tense shape, one shape: a slope of one, half filled at its own K.
        crate::change_inside(
            &mut h,
            &[0],
            crate::Change::Switch {
                index: 0,
                on: false,
            },
        );
        for _ in 0..600 {
            h.step(crate::dt!(0.1));
        }
        let Some((_, (n1, _), (p1, _))) = h.counted() else {
            panic!("no line");
        };
        assert!((n1 - 1.).abs() < 0.15, "{n1}");
        assert!((p1 / K_R - 1.).abs() < 0.2, "{p1}");
    }

    /// Both sliders change how much the sites help each other: from the closed form alone,
    /// the line's slope runs from one (c at 1: the shapes hold oxygen alike) to near three,
    /// and the balance L moves it too.
    #[test]
    fn both_sliders_move_the_slope_a_long_way() {
        let slope = |l: f64, c: f64| {
            let mut h = HillPlot::new(3);
            h.set(&[l, c]);
            h.law().map_or(f64::NAN, |(_, (n, _), _)| n)
        };
        let alike = slope(9000., 1.);
        assert!((alike - 1.).abs() < 0.02, "{alike}");
        let steep = slope(9000., 0.002);
        assert!(steep > 2.5, "{steep}");
        let (few, many) = (slope(1000., 0.01), slope(100_000., 0.01));
        assert!((many - few).abs() > 0.25, "{few} {many}");
    }

    /// The plot's axes hold everything it draws, from the first moment and once counted.
    #[test]
    fn the_axes_hold_what_is_drawn() {
        for (l, c) in [(9000., 0.01), (1000., 1.), (100_000., 0.002)] {
            let mut h = HillPlot::new(5);
            h.set(&[l, c]);
            for k in 0..200 {
                h.step(crate::dt!(0.1));
                if k % 50 != 0 {
                    continue;
                }
                let p = h.plot();
                for s in &p.series {
                    for q in &s.points {
                        assert!(q[0] >= p.x.min - 1e-9 && q[0] <= p.x.max + 1e-9);
                        if s.name != "slope one" {
                            assert!(
                                q[1] >= p.y.min - 1e-9 && q[1] <= p.y.max + 1e-9,
                                "{} {q:?} {:?}",
                                s.name,
                                p.y
                            );
                        }
                    }
                }
            }
        }
    }
}
