use crate::Switch;
use crate::algebra::Algebra;
use crate::math::Counts;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace,
    ink, value,
};

/// A sensory neuron: spikes at moments of steady chance, at a rate that climbs by the same
/// amount each time the stimulus is made so many times stronger.
#[derive(Clone)]
pub struct Receptor {
    /// Its spikes, counted in half seconds.
    pub spikes: Counts,
    /// The logarithm its rate follows, to the base e.
    pub log: Algebra,
    pub intensity: f64,
    pub chance: bool,
    /// Whether the rate follows the logarithm; without it, the logarithm's tangent at 1
    /// (the rate in proportion to I − 1).
    pub logarithmic: bool,
    /// Spike moments in the last windows, newest last, as fractions of the window.
    pub raster: Tape<Vec<f64>>,
    pub now: Vec<f64>,
    pub into: f64,
    pub next: f64,
    pub tried: Vec<[f64; 2]>,
    pub dice: Dice,
}

pub(crate) const RECEPTOR_PARAMS: &[Param] = &[Param::new("intensity", 1., 1000., 30.).log()];
/// Spikes a second at intensity 1, the climb for each factor e, the counting window (s).
pub const BASE: f64 = 5.;
pub const GAIN: f64 = 8.;
pub const WINDOW: f64 = 0.5;
pub const ROWS: usize = 12;

impl Receptor {
    pub fn new(seed: u64) -> Self {
        let mut log = crate::math::logarithm();
        log.set(&[std::f64::consts::E, 30.]);
        let mut r = Self {
            spikes: Counts::new(seed ^ 5, crate::rate!(0.), crate::step!(WINDOW), false),
            log,
            intensity: 30.,
            chance: true,
            logarithmic: true,
            raster: Tape::new(ROWS),
            now: Vec::new(),
            into: 0.,
            next: 0.,
            tried: Vec::new(),
            dice: Dice::new(seed),
        };
        r.spikes.set_rate(crate::Rate::or_none(r.rate()));
        r.next = r.gap();
        r
    }
    /// The rate the neuron fires at, spikes a second: the law's, or without the logarithm
    /// a + b (I − 1).
    pub fn rate(&self) -> f64 {
        if self.logarithmic {
            BASE + GAIN * crate::math::log_of(&self.log, self.intensity.max(1.))
        } else {
            BASE + GAIN * (self.intensity.max(1.) - 1.)
        }
    }
    /// The rate the code sets, spikes a second: a + b ln I, worked apart from the logarithm
    /// the neuron holds.
    pub fn law(&self) -> f64 {
        BASE + GAIN * self.intensity.max(1.).ln()
    }
    pub fn gap(&mut self) -> f64 {
        let rate = self.rate();
        if self.chance {
            self.dice.wait(crate::Rate::or_none(rate))
        } else {
            1. / rate
        }
    }
    /// A new stimulus strength: the counting starts afresh.
    pub fn stimulus(&mut self, intensity: f64) {
        if intensity != self.intensity {
            if self.spikes.windows() >= 4 {
                let i = self.intensity;
                self.tried.retain(|p| (p[0] / i).ln().abs() > 0.1);
                self.tried.push([i, self.measured()]);
            }
            self.intensity = intensity;
            self.restart();
        }
    }
    pub fn restart(&mut self) {
        self.spikes.set_rate(crate::Rate::or_none(self.rate()));
        self.spikes.clear();
        self.next = self.gap();
    }
    /// Spikes a second, counted.
    pub fn measured(&self) -> f64 {
        self.spikes.mean() / WINDOW
    }
    /// Run `dt` seconds of the neuron's own time.
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(WINDOW));
        while left.s() > 0. {
            let h = left.at_most(self.next).at_most(WINDOW - self.into);
            left -= h;
            self.next -= h.s();
            self.into += h.s();
            let mut fired = 0;
            if self.next <= 1e-12 {
                fired = 1;
                self.now.push(self.into / WINDOW);
                self.next = self.gap();
            }
            self.spikes.feed(fired, h);
            if self.into >= WINDOW - 1e-12 {
                self.into = 0.;
                self.raster.push(std::mem::take(&mut self.now));
            }
        }
    }
}

impl Model for Receptor {
    fn set(&mut self, values: &[f64]) {
        self.stimulus(value(values, RECEPTOR_PARAMS, 0));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.chance {
            self.chance = on;
            self.restart();
        }
        if index == 1 && on != self.logarithmic {
            self.logarithmic = on;
            self.tried.clear();
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
        self.log.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let law = self.law();
        let n = self.spikes.windows();
        let mut out = vec![Observable::new("intensity", self.intensity)];
        if n >= 4 {
            let mean = law * WINDOW;
            out.push(
                Observable::new("spikes a second", self.measured())
                    .of::<PerSecond>()
                    .against(law)
                    .spread((mean / n as f64).sqrt() / WINDOW),
            );
            out.push(
                Observable::new("variance of a half second's count", self.spikes.variance())
                    .against(mean)
                    .spread(mean * (2. / n as f64).sqrt()),
            );
        }
        out.push(Observable::new("half seconds counted", n as f64));
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let glow = (self.intensity.ln() / 1000f64.ln()) as f32;
        stage.disc(
            [0.14, 0.5],
            0.05 + 0.03 * glow,
            ink::GOLD,
            0.9,
            0.5 + 2. * glow,
        );
        stage.line([0.22, 0.5], [0.34, 0.5], 0.01, ink::PINK, 1., 0.3);
        stage.disc([0.36, 0.5], 0.03, ink::PINK, 1., 0.6);
        let (x0, x1, top, pitch) = (0.45, 1.45, 0.16, 0.058);
        for (r, row) in self.raster.iter().enumerate() {
            let y = top + pitch * r as f32;
            stage.line([x0, y], [x1, y], 0.0012, ink::WALL, 1., 0.);
            for t in row {
                let x = x0 + (x1 - x0) * *t as f32;
                stage.line([x, y - 0.018], [x, y + 0.018], 0.003, ink::PINK, 1., 0.5);
            }
            stage.tag(
                [x1 + 0.03, y],
                format!("{}", row.len()),
                ink::MUTED,
                Anchor::Start,
            );
        }
        stage.tag(
            [0.06, 0.06],
            format!("intensity {}", crate::short(self.intensity)),
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag(
            [x0, 0.09],
            "a row each half second; its count at the end",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let mut measured = self.tried.clone();
        if self.spikes.windows() >= 4 {
            measured.push([self.intensity, self.measured()]);
        }
        let top = BASE + GAIN * 1000f64.ln();
        Plot {
            x: Axis::new("intensity", 0., 1000.),
            y: Axis::new("spikes a second", 0., top * 1.2).of::<crate::units::PerSecond>(),
            series: vec![
                Series::law("a + b ln I", 1., 1000., 200, |i| BASE + GAIN * i.ln()),
                Series::measured("counted", Trace::Dots, measured, ink::PINK),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.9, 0.4]), Some([0.14, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("poisson", &self.spikes), ("logarithm", &self.log)]
    }
    /// The ending pressed by a probe glowing with the stimulus, each spike of this half second
    /// a ring on the axon as far along as the time since it fired, and the last half seconds
    /// as rows of ticks behind. `D(1)` ln(intensity) / ln(1000), `D(2)` spikes now, `D(3)`
    /// the share of the window gone, `D(16 + j)` their moments, `D(48 + r)` row r's count,
    /// `D(64 + 40 r + j)` its moments.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "receptor",
            View {
                at: [0.4, 0.8, 0.],
                distance: 4.4,
                yaw: 0.25,
                pitch: 0.2,
            },
        );
        s.put(1, (self.intensity.ln() / 1000f64.ln()) as f32);
        let now: Vec<f64> = self.now.iter().copied().take(RC_MOST).collect();
        s.put(2, now.len() as f32);
        s.put(3, (self.into / WINDOW) as f32);
        for (j, t) in now.iter().enumerate() {
            s.put(16 + j, *t as f32);
        }
        for r in 0..ROWS {
            let row = self.raster.iter().nth(r).map_or(&[][..], Vec::as_slice);
            s.put(48 + r, row.len().min(RC_MOST) as f32);
            for (j, t) in row.iter().take(RC_MOST).enumerate() {
                s.put(64 + 40 * r + j, *t as f32);
            }
        }
        s.key(&[
            (
                format!("intensity {}", crate::short(self.intensity)),
                ink::GOLD,
            ),
            (
                format!("{} spikes this half second", self.now.len()),
                ink::PINK,
            ),
        ]);
        s.spots = vec![Some([0.5, 1.15, -0.9]), Some([-1.75, 1.2, 0.])];
        Some(s)
    }
    crate::inside!(spikes, log);
}

/// Spikes a row the scene draws at most.
pub const RC_MOST: usize = 40;

pub const RECEPTOR: Lens = Lens {
    scale: Some(-5),
    built_from: &["poisson", "logarithm"],
    params: RECEPTOR_PARAMS,
    switches: &[
        Switch::part(
            "chance in when it fires",
            "poisson",
            &["variance of a half second's count"],
        ),
        Switch::part("the logarithm", "logarithm", &["spikes a second"]),
    ],
    poke: Some("Count afresh"),
    ..Lens::new(
        "receptor",
        "A sensory neuron codes intensity in its rate",
        Level::Biology,
        "6A",
        |seed| Box::new(Receptor::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rings_and_ticks_are_the_spikes_the_model_counted() {
        let mut r = Receptor::new(3);
        for _ in 0..30 {
            r.step(crate::dt!(0.05));
            let s = r.solid().unwrap();
            assert_eq!(
                s.data.get(2).copied(),
                Some(r.now.len().min(RC_MOST) as f32)
            );
            for (j, t) in r.now.iter().take(RC_MOST).enumerate() {
                assert_eq!(s.data.get(16 + j).copied(), Some(*t as f32));
            }
            for (k, row) in r.raster.iter().enumerate().take(ROWS) {
                assert_eq!(
                    s.data.get(48 + k).copied(),
                    Some(row.len().min(RC_MOST) as f32)
                );
            }
        }
    }
    #[test]
    fn the_rate_climbs_with_the_log_of_intensity_and_counts_are_poisson_unless_regular() {
        let mut r = Receptor::new(3);
        r.stimulus(10.);
        let a = r.law();
        r.stimulus(100.);
        let b = r.law();
        r.stimulus(1000.);
        assert!((r.law() - b - (b - a)).abs() < 1e-9);
        assert!((b - a - GAIN * 10f64.ln()).abs() < 1e-9);
        r.stimulus(200.);
        r.advance(crate::dt!(1500.));
        let law = r.law() * WINDOW;
        assert!(
            (r.spikes.mean() - law).abs() < 0.03 * law,
            "{}",
            r.spikes.mean()
        );
        assert!(
            (r.spikes.variance() - law).abs() < 0.12 * law,
            "{}",
            r.spikes.variance()
        );
        r.switch(0, false);
        r.advance(crate::dt!(300.));
        assert!(r.spikes.variance() < 0.3 * law, "{}", r.spikes.variance());
        // Without the logarithm the rate follows the intensity itself, far off a + b ln I.
        let mut lin = Receptor::new(4);
        lin.switch(1, false);
        lin.advance(crate::dt!(20.));
        assert!((lin.measured() / lin.rate() - 1.).abs() < 0.1);
        assert!(lin.measured() > 4. * lin.law(), "{}", lin.measured());
    }
}
