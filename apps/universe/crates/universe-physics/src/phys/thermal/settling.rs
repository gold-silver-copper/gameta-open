use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::{Walk, Walkers};
use crate::phys::constants::BOLTZMANN;
use crate::phys::dynamics::weighs;
use crate::phys::fluids::lift;
use crate::phys::thermal::{boltzmann, depths};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace,
    ink,
};

/// Grains in water, kicked about and pulled down: they thin out upward, by e for every
/// kT/mg of height.
#[derive(Clone)]
pub struct Settle {
    /// The grains' heights, as walkers on a line: each kick a step up or down, down a
    /// little likelier.
    pub walk: Walk,
    pub kelvin: Q<Kelvin>,
    /// A grain's density.
    pub density: Q<KilogramPerCubicMetre>,
    pub kicks: bool,
    pub weight: bool,
    /// The grains' mean height (steps) at each step of the viewer's time since stirred: they
    /// have settled once it no longer moves.
    means: crate::Tape<f64>,
    /// The part of a kick owed to the next frame.
    clock: crate::Carry,
}

/// Steps of the viewer's time the mean height is watched over (about a second).
const WATCHED: usize = 60;

/// The sliders, each in its unit.
const WARMTH: Slider<Kelvin> = Slider::new(0, Range::new("warmth", 250., 400., 293.).sym("T"));
const DENSITY: Slider<KilogramPerCubicMetre> = Slider::new(
    1,
    Range::new("grain's density", 1500., 6000., 2000.).sym("ρ"),
);

pub const SETTLE_PARAMS: &[Param] = &[WARMTH.param, DENSITY.param];

/// A grain's volume (one about a quarter of a micrometre across) and the water's density.
const GRAIN: Q<CubicMetre> = Q::new(1e-20);
const WATER: Q<KilogramPerCubicMetre> = Q::new(1000.);

/// The gravity the grains sink in.
const GRAVITY: Q<MetrePerSecondSquared> = crate::phys::constants::STANDARD_GRAVITY;

/// The height over which grains of mass `m` at `t` thin by e: kT/(mg).
pub fn thinning_height(t: Q<Kelvin>, m: Q<TenMinusSeventeenKilogram>) -> Q<Micrometre> {
    (BOLTZMANN * t / (m * GRAVITY)).to()
}
/// A grain's weight in water, as a mass, worked apart: (ρ − ρ_water)·V.
pub fn mass_in_water(density: Q<KilogramPerCubicMetre>) -> Q<TenMinusSeventeenKilogram> {
    ((density - WATER) * GRAIN).to()
}

/// A step of the walk, µm; the water's depth, in steps; how many grains.
pub const KICK: f64 = 2.;
const STEP: Q<Micrometre> = Q::new(KICK);
pub const DEEP: f64 = 110.;
pub const GRAINS: usize = 700;

impl Settle {
    pub fn new(seed: u64) -> Self {
        let mut walk = Walk::new(Walkers::new(seed, GRAINS, false, 1., 0));
        walk.free = false;
        walk.rate = crate::rate!(240.);
        walk.limit = u64::MAX;
        let mut s = Self {
            walk,
            kelvin: WARMTH.start(),
            density: DENSITY.start(),
            kicks: true,
            weight: true,
            means: crate::Tape::new(4 * WATCHED),
            clock: crate::Carry::default(),
        };
        s.again();
        s
    }
    /// The law: the height over which the grains thin by e, kT/(mg), µm.
    pub fn law(&self) -> f64 {
        thinning_height(self.kelvin, mass_in_water(self.density)).value()
    }
    pub fn tune(&mut self) {
        // A step up is less likely than a step down by the Boltzmann factor of the work the
        // step takes against the grain's weight, e^(−m·g·step/kT) (that factor's own law).
        let up = if !self.kicks {
            0.
        } else if !self.weight {
            0.5
        } else {
            // The grain's weight in water: its weight (weight's own law) less the water's lift
            // on it (buoyancy's own law, a body of volume V as V/1 m of area a metre tall).
            let mass: Q<Kilogram> = (self.density * GRAIN).to();
            let weight = weighs(mass, GRAVITY).value()
                - lift(WATER.value(), GRAVITY.value(), GRAIN.value(), 1.);
            let step: Q<Metre> = STEP.to();
            let w = boltzmann(weight * step.value(), (BOLTZMANN * self.kelvin).value());
            w / (1. + w)
        };
        self.walk.walkers.right = up;
    }
    pub fn again(&mut self) {
        self.tune();
        // Stirred: every grain somewhere in the lower half.
        let n = self.walk.walkers.pos.len();
        for (i, p) in self.walk.walkers.pos.iter_mut().enumerate() {
            *p = [((i * 53) % n) as f64 / n as f64 * DEEP * 0.5, 0.];
        }
        for p in &mut self.walk.walkers.pos {
            p[0] = p[0].round();
        }
        self.means.clear();
        self.clock = crate::Carry::default();
    }
    /// The grains' mean height, steps.
    fn mean_height(&self) -> f64 {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        self.walk.walkers.pos.iter().map(|p| p[0]).sum::<f64>() / n
    }
    /// Whether the grains still settle: their mean height moved over the last second by more
    /// than twice the chance spread of a mean of their heights (or a second is not yet up).
    pub fn settling(&self) -> bool {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        let mean = self.mean_height();
        let var = self
            .walk
            .walkers
            .pos
            .iter()
            .map(|p| (p[0] - mean).powi(2))
            .sum::<f64>()
            / n;
        (self.means.iter().rev().nth(WATCHED - 1))
            .is_none_or(|then| (mean - then).abs() > 2. * (var / n).sqrt())
    }
    /// One kick each, the floor and the surface turning grains back.
    pub fn kick(&mut self) {
        self.walk
            .advance(crate::Dt::new(1. / self.walk.rate.per()).unwrap_or_default());
        for p in &mut self.walk.walkers.pos {
            p[0] = p[0].clamp(0., DEEP);
        }
    }
    /// The grains at each height (in steps), counted.
    pub fn counts(&self) -> Vec<f64> {
        depths(&self.walk.walkers.pos, DEEP as usize + 1)
    }
    /// The height over which they thin by e, µm, measured from the grains' mean height:
    /// counts falling by one ratio r a step over the column's 0..=N steps have the mean of a
    /// geometric cut at the surface, r/(1 − r) − (N + 1) r^(N+1)/(1 − r^(N+1)), which rises
    /// with r; the r that gives the measured mean is found by halving.
    pub fn measured(&self) -> Option<Q<Micrometre>> {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        let mean = self.walk.walkers.pos.iter().map(|p| p[0]).sum::<f64>() / n;
        let ratio = cut_geometric_ratio(mean, DEEP)?;
        Some(STEP * (-1. / ratio.ln()))
    }
    /// The chance spread of that measure: the grains' heights fall off by the law's ratio r a
    /// step over the column, the mean of n of them wanders by the cut geometric's spread over
    /// √n, and the measure moves with it as the height over the mean's change with the height.
    pub fn spread(&self) -> Q<Micrometre> {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        let h = self.law();
        let ratio = |h: f64| (-KICK / h).exp();
        let r = ratio(h);
        let (mut w, mut m1, mut m2) = (0., 0., 0.);
        for i in 0..=DEEP as usize {
            let p = r.powi(i as i32);
            (w, m1, m2) = (w + p, m1 + p * i as f64, m2 + p * (i * i) as f64);
        }
        let mean = m1 / w;
        let sd_mean = ((m2 / w - mean * mean).max(0.) / n).sqrt();
        let dh = h * 1e-3;
        let slope = (cut_geometric_mean(ratio(h + dh), DEEP)
            - cut_geometric_mean(ratio(h - dh), DEEP))
            / (2. * dh);
        // Steps of the mean over steps a micrometre of the height: micrometres, 1e-6 m each.
        Q::from_si(sd_mean / slope.max(1e-12) * 1e-6)
    }
    /// Where grain `i` is in the scene: its height the model's, its place across the
    /// picture's own (spread evenly over the column, the same for the grain always).
    pub fn grain_at(&self, i: usize, height: f64) -> [f64; 3] {
        let n = self.walk.walkers.pos.len().max(1) as f64;
        let turn = i as f64 * 2.399_963;
        let out = (SETTLE_RADIUS - 0.04) * ((i as f64 + 0.5) / n).sqrt();
        [out * turn.cos(), height * SETTLE_SCALE, out * turn.sin()]
    }
}

/// The mean of counts falling by `r` a step over the steps 0..=`deep`.
fn cut_geometric_mean(r: f64, deep: f64) -> f64 {
    let rn = r.powf(deep + 1.);
    r / (1. - r) - (deep + 1.) * rn / (1. - rn)
}

/// The ratio a step whose cut geometric has the mean `mean` over 0..=`deep`, if there is one
/// below 1 (a mean under half the column).
fn cut_geometric_ratio(mean: f64, deep: f64) -> Option<f64> {
    if !(mean > 0. && mean < deep / 2.) {
        return None;
    }
    let (mut lo, mut hi) = (1e-9, 1. - 1e-9);
    if cut_geometric_mean(hi, deep) < mean {
        return None;
    }
    for _ in 0..100 {
        let mid = (lo + hi) / 2.;
        if cut_geometric_mean(mid, deep) < mean {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some((lo + hi) / 2.)
}

impl Model for Settle {
    fn set(&mut self, values: &[f64]) {
        let v = (WARMTH.read(values), DENSITY.read(values));
        if v != (self.kelvin, self.density) {
            (self.kelvin, self.density) = v;
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.kicks = on,
            1 => self.weight = on,
            _ => {}
        }
        self.tune();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..crate::kit::trials(&mut self.clock, dt, crate::rate!(480.)) {
            self.kick();
        }
        if dt > crate::Dt::ZERO {
            let mean = self.mean_height();
            self.means.push(mean);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let c = self.counts();
        let low: f64 = c.iter().take(10).sum();
        let law = thinning_height(self.kelvin, mass_in_water(self.density));
        vec![
            Row::new("thin by e every", self.measured().unwrap_or(Q::new(0.)))
                .against(law)
                .spread(self.spread())
                .row()
                .waiting_if(self.settling()),
            Count::new("grains in the lowest 20 µm", low as u64, "grains").row(),
            Count::new("grains", self.walk.walkers.pos.len() as u64, "grains").row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // A glass column of water, every grain at the height its walk has it (across, a
        // place of its own); beside it how many are counted at each height (gold) against the
        // law's thinning (white).
        let (x0, x1, top, bottom) = (0.35f32, 1.05f32, 0.1f32, 0.92f32);
        kit::liquid(stage, [x0, top], [x1, bottom], ink::COOL, 0.35);
        let n = self.walk.walkers.pos.len().max(1);
        let bands = 24usize;
        let mut count = vec![0usize; bands];
        for (i, p) in self.walk.walkers.pos.iter().enumerate() {
            let x = x0 + 0.01 + (x1 - x0 - 0.02) * ((i * 61) % n) as f32 / n as f32;
            let f = (p[0] / DEEP).clamp(0., 1.) as f32;
            let y = bottom - 0.008 - (bottom - top - 0.016) * f;
            kit::ball(stage, [x, y], 0.005, ink::GOLD, 0.1);
            if let Some(c) = count.get_mut(((f * bands as f32) as usize).min(bands - 1)) {
                *c += 1;
            }
        }
        kit::glass(stage, [x0 - 0.01, top - 0.02], [x1 + 0.01, bottom + 0.008]);
        let first = count.first().copied().unwrap_or(1).max(1) as f32;
        let measured: Vec<[f32; 2]> = count
            .iter()
            .enumerate()
            .map(|(i, c)| {
                [
                    1.12 + 0.3 * (*c as f32 / first).min(1.3),
                    bottom - (bottom - top) * (i as f32 + 0.5) / bands as f32,
                ]
            })
            .collect();
        kit::glow_path(stage, &measured, 0.002, ink::GOLD, 0.9);
        // Beside it, the law's thinning as a curve, and its height marked.
        let h = self.law() / KICK / DEEP;
        let pts: Vec<[f32; 2]> = (0..=40)
            .map(|i| {
                let f = i as f32 / 40.;
                [
                    1.12 + 0.3 * (-f64::from(f) / h).exp() as f32,
                    bottom - (bottom - top) * f,
                ]
            })
            .collect();
        stage.path(&pts, 0.002, ink::INK, 0.8, 0.1);
        let mark = bottom - (bottom - top) * h as f32;
        if mark > top {
            stage.line(
                [x0 - 0.03, mark],
                [x1 + 0.03, mark],
                0.0015,
                ink::INK,
                0.6,
                0.,
            );
            stage.tag(
                [x0 - 0.05, mark + 0.012],
                format!("{} µm", crate::short(self.law())),
                ink::INK,
                Anchor::End,
            );
        }
        stage.tag([x0 - 0.05, bottom + 0.012], "0", ink::MUTED, Anchor::End);
        stage.tag(
            [x0 - 0.05, top + 0.012],
            format!("{} µm", crate::short(DEEP * KICK)),
            ink::MUTED,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        let c = self.counts();
        let band = 4usize;
        let grains = Q::<count::Particles>::new(1.);
        let bars: Vec<(Q<Micrometre>, Q<count::Particles>)> = c
            .chunks(band)
            .enumerate()
            .map(|(i, b)| {
                (
                    STEP * ((i * band) as f64 + band as f64 / 2.),
                    grains * b.iter().sum::<f64>(),
                )
            })
            .collect();
        let h = thinning_height(self.kelvin, mass_in_water(self.density));
        let total = grains * self.walk.walkers.pos.len() as f64;
        // The law's count in a band at each height, for this many grains.
        let wide = STEP * band as f64;
        let law = move |z: Q<Micrometre>| {
            let (share, fall): (Q<Pure>, Q<Pure>) = ((wide / h).to(), (z / h).to());
            total * (share.value() * (-fall.value()).exp())
        };
        let top = bars
            .iter()
            .map(|b| b.1.value())
            .fold(law(Q::new(0.)).value(), f64::max);
        Graph::<Micrometre, count::Particles>::new(
            Axis::new("height", 0., DEEP * KICK),
            Axis::new("grains in a band", 0., top * 1.1),
        )
        .measured("counted", Trace::Bars, bars, ink::GOLD)
        .law(law)
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("random-walk", &self.walk)]
    }
    crate::inside!(walk);
    /// The grains in three dimensions: a glass column of water, every grain at the height
    /// its walk has it; a rule beside it (a mark every 20 µm) with the law's height in gold.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = SETTLE_SCALE;
        let top = DEEP * k;
        let mut s = Solid::new(
            "settle",
            View {
                at: [0.25, top as f32 * 0.42, 0.],
                distance: 4.3,
                yaw: 0.25,
                pitch: 0.18,
            },
        );
        let pos = &self.walk.walkers.pos;
        s.put(0, pos.len() as f32);
        s.put(1, 0.016);
        s.put(2, (10. * k) as f32);
        let law = self.law() / KICK * k;
        s.put(3, law.min(top) as f32);
        s.put(4, SETTLE_RADIUS as f32);
        s.put(5, top as f32);
        for (i, p) in pos.iter().enumerate() {
            for (j, v) in self.grain_at(i, p[0]).iter().enumerate() {
                s.put(16 + 3 * i + j, *v as f32);
            }
        }
        let x = (SETTLE_RADIUS + 0.22) as f32;
        for um in (0..=DEEP as usize * 2).step_by(40) {
            let y = um as f64 / KICK * k;
            s.label([x, y as f32, 0.], format!("{um} µm"), ink::DIM);
        }
        if law < top {
            s.label(
                [x + 0.25, law as f32, 0.],
                format!("kT/mg {} µm", crate::short(self.law())),
                ink::GOLD,
            );
        }
        kit::note(
            &mut s.flat,
            "grains in water, each at the height its kicks have taken it",
        );
        s.spots = vec![Some([0., (law.min(top) * 0.5) as f32, 0.])];
        Some(s)
    }
}

/// The column's scene: scene units a step of the walk (2 µm), and the column's radius.
pub const SETTLE_SCALE: f64 = 0.02;
pub const SETTLE_RADIUS: f64 = 0.45;

pub const SETTLE: Lens = Lens {
    scale: Some(-5),
    formula: Some("boltzmann"),
    params: SETTLE_PARAMS,
    switches: &[
        Switch::part("thermal kicks", "random-walk", &["thin by e every"]).after(10.),
        Switch::term("the grains' weight", &["thin by e every"]).after(10.),
    ],
    poke: Some("Stir"),
    ..crate::phys::spine::lens_of("settling", "4B", |seed| Box::new(Settle::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a screen of any frame rate kicks the grains 480 times, to a kick.
    #[test]
    fn a_fast_screen_kicks_the_grains_as_often_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut s = Settle::new(1);
            let before = s.walk.walkers.steps;
            for _ in 0..hz {
                s.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let kicks = s.walk.walkers.steps - before;
            assert!((479..=481).contains(&kicks), "{hz} Hz: {kicks}");
        }
    }
    #[test]
    fn the_column_holds_every_grain_at_its_walks_height() {
        let mut g = Settle::new(4);
        for _ in 0..60 {
            g.step(crate::dt!(1. / 60.));
        }
        let s = g.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert_eq!(d(0) as usize, GRAINS);
        for (i, p) in g.walk.walkers.pos.iter().enumerate() {
            assert!((d(17 + 3 * i) - p[0] * SETTLE_SCALE).abs() < 1e-5);
            assert!(d(16 + 3 * i).hypot(d(18 + 3 * i)) < SETTLE_RADIUS);
        }
        assert!((d(3) - g.law() / KICK * SETTLE_SCALE).abs() < 1e-5);
    }
    #[test]
    fn grains_thin_out_by_e_every_kt_over_mg_and_sink_without_kicks() {
        let mut s = Settle::new(6);
        for _ in 0..12_000 {
            s.kick();
        }
        // Averaged over a while, to smooth the counting.
        let mut sum = 0.;
        let mut n = 0.;
        for _ in 0..40 {
            for _ in 0..200 {
                s.kick();
            }
            if let Some(h) = s.measured() {
                sum += h.value();
                n += 1.;
            }
        }
        let h = sum / n;
        assert!((s.law() - 41.2).abs() < 0.2, "{}", s.law());
        assert!((h / s.law() - 1.).abs() < 0.12, "{h} {}", s.law());
        s.switch(0, false);
        for _ in 0..400 {
            s.kick();
        }
        assert!(s.walk.walkers.pos.iter().all(|p| p[0] == 0.));
    }
    /// Light grains thin slowly, and the column (110 steps of 2 µm) cuts their fall short: at
    /// 0.5×10⁻¹⁷ kg and 293 K, kT/mg = 4.045e-21/4.903e-17 = 82.5 µm, r = e^(−2/82.5) =
    /// 0.9760 a step, and the cut geometric's mean is 40.74 − 111 r¹¹¹/(1 − r¹¹¹) = 32.7 steps,
    /// which read as an uncut one, −2/ln(32.7/33.7), gave 66.3 µm, 20% low.
    #[test]
    fn light_grains_are_measured_against_the_cut_column() {
        let r = (-KICK / 82.5f64).exp();
        let mean = cut_geometric_mean(r, DEEP);
        assert!((mean - 32.7).abs() < 0.1, "{mean}");
        let back = cut_geometric_ratio(mean, DEEP).unwrap_or(0.);
        assert!((-KICK / back.ln() - 82.5).abs() < 1e-6);
        let mut s = Settle::new(5);
        // 1500 kg/m³: 0.5×10⁻¹⁷ kg in water.
        s.set(&[293., 1500.]);
        assert!((s.law() - 82.5).abs() < 0.2, "{}", s.law());
        for _ in 0..40_000 {
            s.kick();
        }
        let (mut sum, mut n) = (0., 0.);
        for _ in 0..40 {
            for _ in 0..2500 {
                s.kick();
            }
            sum += s.measured().map_or(0., Q::value);
            n += 1.;
        }
        let h = sum / n;
        // Forty readings a slowest relaxation (2 N²/π² ≈ 2500 kicks) apart: their mean wanders
        // by the spread over √40.
        let band = 3. * s.spread().value() / 40f64.sqrt();
        assert!(
            (h - s.law()).abs() < band.max(0.03 * s.law()),
            "{h} {} {band}",
            s.law()
        );
    }

    #[test]
    fn the_measure_wanders_by_its_chance_spread() {
        let mut s = Settle::new(3);
        for _ in 0..12_000 {
            s.kick();
        }
        let (mut n, mut sum, mut sum2) = (0., 0., 0.);
        for _ in 0..40 {
            for _ in 0..1500 {
                s.kick();
            }
            let h = s.measured().map_or(0., Q::value);
            (n, sum, sum2) = (n + 1., sum + h, sum2 + h * h);
        }
        let sd = (sum2 / n - (sum / n).powi(2)).max(0.).sqrt();
        let want = s.spread().value();
        assert!(sd > 0.5 * want && sd < 2. * want, "{sd} {want}");
    }
}
