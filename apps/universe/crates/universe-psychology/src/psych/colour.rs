use crate::Switch;
use crate::bio::receptor::{BASE, GAIN, Receptor, WINDOW};
use crate::kit;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// Light of one wavelength on three kinds of cone, each a sensory neuron with its own bell
/// of sensitivity; the wavelength is read back from the three counted rates together.
#[derive(Clone)]
pub struct Eye {
    pub cones: [Receptor; 3],
    pub nm: f64,
    pub intensity: f64,
    /// Whether the short and middle cones are there.
    pub three: bool,
    /// The chance spread of the three cones' reading, and the cones' counted windows it was
    /// worked out for.
    pub spread: (f64, usize),
}

pub const EYE_PARAMS: &[Param] = &[
    Param::new("wavelength", 420., 680., 580.).of::<Nanometre>(),
    Param::new("intensity", 50., 1000., 400.).log(),
];
/// Where each cone is most sensitive, nm, and its bell's width.
pub const PEAKS: [f64; 3] = [440., 535., 565.];
pub const BELL: f64 = 40.;
/// The most spikes a fibre shows in three dimensions.
pub const RETINA_SPIKES: usize = 40;
pub const CONE_INK: [crate::Rgb; 3] = [[0.45, 0.5, 1.0], [0.35, 1.0, 0.45], [1.0, 0.35, 0.3]];

impl Eye {
    pub fn new(seed: u64) -> Self {
        let mut e = Self {
            cones: std::array::from_fn(|k| Receptor::new(seed + k as u64)),
            nm: 580.,
            intensity: 400.,
            three: true,
            spread: (f64::INFINITY, 0),
        };
        e.light();
        e
    }
    /// A cone's share of the light at `nm`: its bell, 1 at its peak.
    pub fn catch(cone: usize, nm: f64) -> f64 {
        let peak = PEAKS.get(cone).copied().unwrap_or(500.);
        (-0.5 * ((nm - peak) / BELL).powi(2)).exp()
    }
    pub fn light(&mut self) {
        let (nm, i) = (self.nm, self.intensity);
        for (k, c) in self.cones.iter_mut().enumerate() {
            c.stimulus(i * Self::catch(k, nm));
        }
    }
    /// The rate cone `k` would have at `nm`, by its own code.
    pub fn expected(&self, k: usize, nm: f64) -> f64 {
        self.cones.get(k).map_or(0., |c| {
            BASE + GAIN * crate::math::log_of(&c.log, (self.intensity * Self::catch(k, nm)).max(1.))
        })
    }
    pub fn present(&self) -> std::ops::Range<usize> {
        if self.three { 0..3 } else { 2..3 }
    }
    /// Each cone's expected rate at every wavelength the reading tries (420 to 680 nm, a
    /// tenth of a nanometre apart).
    fn table(&self) -> Vec<(f64, [f64; 3])> {
        (0..=2600)
            .map(|i| {
                let nm = 420. + 0.1 * f64::from(i);
                (nm, [0, 1, 2].map(|k| self.expected(k, nm)))
            })
            .collect()
    }
    /// The tried wavelength whose rates best match `rates`, from the cones in `cones`.
    fn best(table: &[(f64, [f64; 3])], rates: [f64; 3], cones: std::ops::Range<usize>) -> f64 {
        let miss = |e: &[f64; 3]| -> f64 {
            cones
                .clone()
                .filter_map(|k| Some((rates.get(k)? - e.get(k)?).powi(2) / e.get(k)?.max(1.)))
                .sum()
        };
        // The first of equal misses, as the reading runs up the wavelengths.
        table
            .iter()
            .map(|(nm, e)| (miss(e), *nm))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0., |(_, nm)| nm)
    }
    /// The wavelength whose rates best match those counted, from the cones that are there.
    pub fn read(&self) -> f64 {
        let rates = [0, 1, 2].map(|k| self.cones.get(k).map_or(0., Receptor::measured));
        Self::best(&self.table(), rates, self.present())
    }
    /// The chance spread of the wavelength three cones read from their counts (the root mean
    /// square of the reading's miss, nm): each cone's counted rate scatters about its law by
    /// counting chance (variance rate / counting time); the reading is taken at every
    /// combination of five Gauss–Hermite points of each cone's scatter and weighed by their
    /// weights.
    pub fn read_spread(&self) -> f64 {
        const Z: [f64; 5] = [
            0.,
            1.355_626_179_974_266,
            -1.355_626_179_974_266,
            2.856_970_013_872_806,
            -2.856_970_013_872_806,
        ];
        const W: [f64; 5] = [
            0.533_333_333_333_333_3,
            0.222_075_922_005_612_6,
            0.222_075_922_005_612_6,
            0.011_257_411_327_720_69,
            0.011_257_411_327_720_69,
        ];
        let table = self.table();
        let law = self.cones.each_ref().map(Receptor::law);
        let sd = self
            .cones
            .each_ref()
            .map(|c| (c.law() / (c.spikes.windows() as f64 * WINDOW).max(WINDOW)).sqrt());
        let mut square = 0.;
        for (a, wa) in Z.iter().zip(W) {
            for (b, wb) in Z.iter().zip(W) {
                for (c, wc) in Z.iter().zip(W) {
                    let rates = [law[0] + a * sd[0], law[1] + b * sd[1], law[2] + c * sd[2]];
                    let miss = Self::best(&table, rates, 0..3) - self.nm;
                    square += wa * wb * wc * miss * miss;
                }
            }
        }
        square.sqrt()
    }
    /// The light's strength for the picture: its intensity on a log scale, 0 to 1.
    pub fn strength(&self) -> f32 {
        ((self.intensity.ln() - 50f64.ln()) / (1000f64.ln() - 50f64.ln())).clamp(0., 1.) as f32
    }
    pub fn counted(&self) -> bool {
        self.cones.iter().all(|c| c.spikes.windows() >= 4)
    }
}

/// A colour for the picture, roughly that of light of `nm`.
pub fn spectral(nm: f64) -> crate::Rgb {
    let t = ((nm - 420.) / 260.).clamp(0., 1.) as f32;
    if t < 0.33 {
        ink::mix([0.5, 0.35, 1.], [0.3, 0.8, 1.], t / 0.33)
    } else if t < 0.66 {
        ink::mix([0.3, 0.8, 1.], [0.5, 1., 0.35], (t - 0.33) / 0.33)
    } else {
        ink::mix([1., 0.85, 0.3], [1., 0.3, 0.25], (t - 0.66) / 0.34)
    }
}

impl Model for Eye {
    fn set(&mut self, values: &[f64]) {
        let [nm, i] = kit::read(values, EYE_PARAMS);
        if (nm, i) != (self.nm, self.intensity) {
            (self.nm, self.intensity) = (nm, i);
            self.spread = (f64::INFINITY, 0);
            self.light();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.three = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for c in &mut self.cones {
            c.step(dt);
        }
        // The reading's spread shrinks as the counts grow: worked out again each new window.
        let windows: usize = self.cones.iter().map(|c| c.spikes.windows()).sum();
        if self.counted() && windows != self.spread.1 {
            self.spread = (self.read_spread(), windows);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let names = ["short cone", "middle cone", "long cone"];
        let mut out = Vec::new();
        for k in self.present() {
            if let (Some(c), Some(name)) = (self.cones.get(k), names.get(k)) {
                let law = c.law();
                let windows = c.spikes.windows();
                let n = windows.max(1) as f64;
                let rate = Observable::new(name, c.measured())
                    .of::<PerSecond>()
                    .against(law)
                    .spread((law * WINDOW / n).sqrt() / WINDOW);
                // No window counted yet: no rate measured.
                out.push(rate.waiting_if(windows == 0));
            }
        }
        if self.counted() {
            out.push(
                Observable::new("wavelength read from the rates", self.read())
                    .of::<Nanometre>()
                    .against(self.nm)
                    .spread(self.spread.0),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The eye in section, the light of the chosen wavelength focused on the back of it;
        // beside it, that spot of retina magnified: the three cones, each lit as strongly as
        // its pigment catches the light, its spikes along its fibre, its counted rate.
        let light = spectral(self.nm);
        let strength = self.strength();
        let (c, r) = ([0.36f32, 0.42f32], 0.25f32);
        let circle = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<[f32; 2]> {
            (0..=64)
                .map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / 64.;
                    [cx + rx * a.cos(), cy + ry * a.sin()]
                })
                .collect()
        };
        use std::f32::consts::PI;
        // The globe: vitreous, the white of the eye, the retina lining the back.
        stage.disc(c, r, kit::shade(ink::COOL, 0.8), 0.9, 0.);
        stage.path(
            &circle(c[0], c[1], r, r, 0.62, 2. * PI - 0.62),
            0.006,
            ink::INK,
            0.75,
            0.,
        );
        stage.path(
            &circle(c[0], c[1], r * 0.95, r * 0.95, -1.0, 1.0),
            0.008,
            ink::PINK,
            0.55,
            0.2,
        );
        // The cornea's bulge, the iris either side of the pupil, the lens behind it.
        let front = c[0] - r * 0.82;
        stage.path(
            &circle(front, c[1], r * 0.32, r * 0.58, PI * 0.5, PI * 1.5),
            0.004,
            ink::INK,
            0.6,
            0.,
        );
        for s in [-1f32, 1.] {
            stage.line(
                [front + 0.01, c[1] + s * r * 0.55],
                [front + 0.01, c[1] + s * r * 0.17],
                0.006,
                kit::shade(ink::GOLD, 0.3),
                0.9,
                0.,
            );
        }
        let lens: Vec<[f32; 2]> = circle(front + 0.045, c[1], 0.03, r * 0.26, 0., 2. * PI);
        for w in lens.windows(2) {
            if let [a, b] = w {
                stage.line(*a, *b, 0.004, kit::light(ink::COOL, 0.5), 0.6, 0.);
            }
        }
        // The light: a beam into the pupil, bent by cornea and lens to the back.
        let fovea = [c[0] + r * 0.95, c[1]];
        for s in [-1f32, 0., 1.] {
            let enter = [front + 0.045, c[1] + s * r * 0.15];
            kit::Beam {
                from: [0.02, enter[1]],
                to: enter,
                width: 0.006,
                strength,
                color: light,
            }
            .draw(stage);
            kit::Beam {
                from: enter,
                to: fovea,
                width: 0.004,
                strength,
                color: light,
            }
            .draw(stage);
        }
        stage.tag(
            [0.04, c[1] - r * 0.3],
            format!("{} nm", crate::short(self.nm)),
            light,
            Anchor::Start,
        );
        // The magnifier from the spot to the cones.
        let (x0, x1, top, foot) = (0.86f32, 1.54f32, 0.14f32, 0.86f32);
        stage.line(fovea, [x0, top], 0.0012, ink::DIM, 0.8, 0.);
        stage.line(fovea, [x0, foot], 0.0012, ink::DIM, 0.8, 0.);
        stage.disc(fovea, 0.012, light, 0.9 * strength, 0.8);
        kit::frame(stage, [x0, top], [x1, foot]);
        // The light falling on the cones from above.
        kit::wash(
            stage,
            [x0 + 0.01, top + 0.01],
            [x1 - 0.01, 0.23],
            light,
            0.2 * strength,
        );
        for k in 0..3 {
            let Some(cone) = self.cones.get(k) else {
                continue;
            };
            let here = self.three || k == 2;
            let col = CONE_INK.get(k).copied().unwrap_or(ink::INK);
            let cx = x0 + (x1 - x0) * (0.2 + 0.3 * k as f32);
            let caught = Self::catch(k, self.nm) as f32;
            // The outer segment: a tapering stack of disc membranes, lit by what it catches.
            for j in 0..10 {
                let f = j as f32 / 10.;
                let w = 0.014 + 0.032 * f;
                let y = 0.22 + 0.027 * j as f32;
                let (fill, alpha, glow) = if here {
                    (
                        ink::mix(kit::shade(col, 0.7), col, caught * strength),
                        0.95,
                        caught * strength,
                    )
                } else {
                    (ink::WALL, 0.4, 0.)
                };
                stage.rect([cx - w, y], [cx + w, y + 0.02], 0.005, fill, alpha, glow);
            }
            // The inner segment and the cell body.
            stage.rect(
                [cx - 0.045, 0.5],
                [cx + 0.045, 0.62],
                0.02,
                kit::shade(col, if here { 0.5 } else { 0.85 }),
                1.,
                0.,
            );
            if !here {
                stage.tag([cx, 0.66], "gone", ink::MUTED, Anchor::Middle);
                continue;
            }
            // Its fibre, with this half second's spikes where they fell along it.
            let (fy0, fy1) = (0.63f32, 0.79f32);
            stage.line([cx, fy0], [cx, fy1], 0.002, kit::shade(col, 0.3), 0.9, 0.);
            for t in &cone.now {
                let y = fy0 + (fy1 - fy0) * *t as f32;
                stage.line([cx - 0.014, y], [cx + 0.014, y], 0.0025, col, 1., 0.9);
            }
            stage.tag(
                [cx, 0.83],
                format!("{} /s", crate::short(cone.measured())),
                col,
                Anchor::Middle,
            );
        }
        // Below the eye: the spectrum, the three bells, the light and the wavelength read back.
        let (sx0, sx1, base) = (0.08f32, 0.7f32, 0.9f32);
        let x = |nm: f64| sx0 + (sx1 - sx0) * ((nm - 420.) / 260.) as f32;
        for i in 0..52 {
            let nm = 420. + 5. * f64::from(i);
            stage.rect(
                [x(nm), base],
                [x(nm + 5.), base + 0.02],
                0.,
                spectral(nm),
                0.9,
                0.1,
            );
        }
        // The bells: just over the spectrum (`base`), along its width.
        let bells = kit::Frame::in_box([0.08, 0.788], [0.7, 0.888], (420., 680.), (0., 1.));
        for k in 0..3 {
            let on = self.three || k == 2;
            let col = CONE_INK.get(k).copied().unwrap_or(ink::INK);
            let bell = kit::sample(420., 680., 104, |nm| Self::catch(k, nm));
            bells.curve(stage, &bell, 0.0018, col, if on { 0.85 } else { 0.15 });
        }
        stage.line(
            [x(self.nm), base - 0.12],
            [x(self.nm), base + 0.025],
            0.003,
            light,
            1.,
            0.6,
        );
        if self.counted() {
            let read = self.read();
            stage.line(
                [x(read), base + 0.025],
                [x(read), base + 0.05],
                0.003,
                ink::INK,
                1.,
                0.3,
            );
            stage.tag(
                [x(read) + 0.01, base + 0.065],
                format!("read: {} nm", crate::short(read)),
                ink::INK,
                Anchor::Start,
            );
        }
    }
    fn plot(&self) -> Plot {
        let mut series = Vec::new();
        for k in self.present() {
            let c = CONE_INK.get(k).copied().unwrap_or(ink::INK);
            let pts: Vec<[f64; 2]> = (0..=130)
                .map(|i| {
                    let nm = 420. + 2. * f64::from(i);
                    [nm, self.expected(k, nm)]
                })
                .collect();
            series.push(Series::theory("each cone's code", Trace::Line, pts).tinted(c));
            if let Some(cone) = self.cones.get(k) {
                series.push(Series::measured(
                    "counted",
                    Trace::Dots,
                    vec![[self.nm, cone.measured()]],
                    c,
                ));
            }
        }
        Plot {
            x: Axis::new("wavelength", 420., 680.).of::<crate::units::Nanometre>(),
            y: Axis::new("spikes a second", 0., BASE + GAIN * 1000f64.ln() * 1.1)
                .of::<crate::units::PerSecond>(),
            series,
        }
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        (at[0] > 0.15 && at[0] < 1.05 && at[1] > 0.3)
            .then(|| (0, 420. + 260. * f64::from((at[0] - 0.15) / 0.9)))
    }
    fn poke(&mut self) {
        for c in &mut self.cones {
            c.restart();
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        (0..3)
            .map(|k| Some([0.86 + 0.68 * (0.2 + 0.3 * k as f32), 0.56]))
            .collect()
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        self.cones
            .iter()
            .map(|c| ("receptor", c as &dyn Model))
            .collect()
    }
    /// That spot of retina in three dimensions (`solid/retina.wgsl`): the three cones under
    /// the pigment layer, their discs lit as each pigment catches the light, this half
    /// second's spikes along each fibre where they fell, the light rising through them.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "retina",
            View {
                at: [0.0, 0.0, 0.0],
                distance: 4.9,
                yaw: 0.35,
                pitch: 0.12,
            },
        );
        let light = spectral(self.nm);
        for (i, v) in light.iter().enumerate() {
            s.put(i, *v);
        }
        let strength = self.strength();
        s.put(3, strength);
        for (k, cone) in self.cones.iter().enumerate() {
            let here = self.three || k == 2;
            let caught = if here {
                Self::catch(k, self.nm) as f32 * strength
            } else {
                0.
            };
            s.put(4 + k, caught);
            s.put(7 + k, f32::from(u8::from(here)));
            let spikes: &[f64] = if here { &cone.now } else { &[] };
            let n = spikes.len().min(RETINA_SPIKES);
            s.put(10 + k, n as f32);
            for (i, t) in spikes.iter().take(n).enumerate() {
                s.put(16 + RETINA_SPIKES * k + i, *t as f32);
            }
            for (j, c) in CONE_INK
                .get(k)
                .copied()
                .unwrap_or(ink::INK)
                .iter()
                .enumerate()
            {
                s.put(16 + 3 * RETINA_SPIKES + 3 * k + j, *c);
            }
            let x = (k as f32 - 1.) * 0.95;
            let col = CONE_INK.get(k).copied().unwrap_or(ink::INK);
            if here {
                s.label(
                    [x, -1.42, 0.],
                    format!("{} /s", crate::short(cone.measured())),
                    col,
                );
            } else {
                s.label([x, -0.3, 0.], "gone", ink::MUTED);
            }
        }
        s.flat.tag(
            [0.05, 0.94],
            format!("light: {} nm", crate::short(self.nm)),
            light,
            Anchor::Start,
        );
        if self.counted() {
            s.flat.tag(
                [1.55, 0.94],
                format!("read: {} nm", crate::short(self.read())),
                ink::INK,
                Anchor::End,
            );
        }
        s.spots = (0..3)
            .map(|k| Some([(k as f32 - 1.) * 0.95, 0.9, 0.]))
            .collect();
        Some(s)
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        self.cones.get_mut(at).map(|c| c as &mut dyn Model)
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < self.cones.len()).then_some(crate::Hand::Switch)
    }
}

pub const COLOUR: Lens = Lens {
    scale: Some(-5),
    built_from: &["receptor"],
    params: EYE_PARAMS,
    // Judged once each cone has counted for about a minute.
    switches: &[Switch {
        after: 60.,
        ..Switch::part(
            "the short and middle cones",
            "receptor",
            &["wavelength read from the rates"],
        )
    }],
    poke: Some("Count afresh"),
    ..Lens::new(
        "colour",
        "Seeing a colour with three cones",
        Level::Psychology,
        "6A",
        |seed| Box::new(Eye::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_cones_fibre_carries_its_spikes_and_a_missing_cone_none() {
        let mut e = Eye::new(3);
        for round in 0..40 {
            if round == 20 {
                e.switch(0, false);
            }
            e.step(crate::dt!(0.05));
            let mut stage = Stage::default();
            e.draw(&mut stage);
            for (k, &col) in CONE_INK.iter().enumerate() {
                let ticks = stage
                    .sprites
                    .iter()
                    .filter(|p| p.shape == crate::Shape::Line && p.color == col && p.size == 0.0025)
                    .count();
                let here = e.three || k == 2;
                assert_eq!(
                    ticks,
                    if here { e.cones[k].now.len() } else { 0 },
                    "cone {k}"
                );
            }
        }
    }
    #[test]
    fn the_retina_holds_each_cones_catch_and_spikes_as_the_model_does() {
        let mut e = Eye::new(4);
        for round in 0..40 {
            if round == 20 {
                e.switch(0, false);
            }
            e.step(crate::dt!(0.05));
            let s = e.solid().expect("a solid");
            for k in 0..3 {
                let here = e.three || k == 2;
                assert_eq!(s.data[7 + k], if here { 1. } else { 0. });
                let caught = if here {
                    Eye::catch(k, e.nm) as f32 * e.strength()
                } else {
                    0.
                };
                assert_eq!(s.data[4 + k], caught);
                let n = s.data[10 + k] as usize;
                let want: Vec<f32> = if here {
                    e.cones[k]
                        .now
                        .iter()
                        .take(RETINA_SPIKES)
                        .map(|t| *t as f32)
                        .collect()
                } else {
                    Vec::new()
                };
                assert_eq!(n, want.len());
                for (i, t) in want.iter().enumerate() {
                    assert_eq!(s.data[16 + RETINA_SPIKES * k + i], *t);
                }
            }
        }
    }
    #[test]
    fn three_cones_tell_the_wavelength_and_one_cone_cannot() {
        let mut e = Eye::new(5);
        e.set(&[580., 400.]);
        for c in &mut e.cones {
            c.advance(crate::dt!(600.));
        }
        assert!((e.read() - 580.).abs() < 6., "{}", e.read());
        // One cone alone gives the same rate on both sides of its peak.
        let one = |nm| e.expected(2, nm);
        assert!((one(550.) - one(580.)).abs() < 1e-9);
        assert!((e.expected(1, 550.) - e.expected(1, 580.)).abs() > 1.);
    }
    #[test]
    fn the_wavelength_read_scatters_by_its_stated_spread() {
        let reads: Vec<f64> = (0..120)
            .map(|seed| {
                let mut e = Eye::new(40 + 3 * seed);
                for c in &mut e.cones {
                    c.advance(crate::dt!(30.));
                }
                e.read()
            })
            .collect();
        let n = reads.len() as f64;
        // The miss's root mean square about the true wavelength.
        let rms = (reads.iter().map(|r| (r - 580.).powi(2)).sum::<f64>() / n).sqrt();
        let mut e = Eye::new(1);
        for c in &mut e.cones {
            c.advance(crate::dt!(30.));
        }
        let want = e.read_spread();
        assert!((rms / want - 1.).abs() < 0.25, "{rms} against {want}");
    }
}
