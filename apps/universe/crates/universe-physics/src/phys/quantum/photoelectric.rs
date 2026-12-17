//! Light freeing electrons: photons arrive one by one at random (a steady chance, counted in
//! windows as the Poisson lens counts them); each gives all its energy, hf, to one electron,
//! which escapes only if that is more than the metal's hold on it. The most energetic come
//! out with hf − φ, however bright the light; below the threshold, none at all.

use super::kernel::electronvolts;
use crate::algebra::{Build, Form, N};
use crate::kit::{self, Graph};
use crate::math::Counts;
use crate::math::functions::along_line;
use crate::math::number::power_of;
use crate::phys::constants::{LIGHT, PLANCK};
use crate::phys::quantum::quantum;
use crate::phys::wavelength_color;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Tape,
    Trace, ink,
};

/// The sliders, each in its unit.
const FREQUENCY: Slider<TenFourteenHertz> = Slider::new(
    0,
    Range::new("frequency of the light", 4., 15., 9.).sym("f"),
);
const BRIGHTNESS: Slider<PhotonsPerSecond> = Slider::new(1, Range::new("brightness", 5., 80., 30.));
const WORK_FUNCTION: Slider<ElectronVolt> = Slider::new(
    2,
    Range::new("metal's work function", 1.5, 5., 2.3).sym("ϕ"),
);

const SECOND: Q<Second> = Q::new(1.);
/// The most an electron loses getting out from below the surface, eV (its loss is this times
/// the square of a draw uniform in 0..1).
const LOSS: f64 = 1.5;
const ONE: Q<Pure> = Q::new(1.);

/// A photon's energy, E = hf: one of Planck's quanta.
pub fn photon_energy(f: Q<TenFourteenHertz>) -> Q<ElectronVolt> {
    quantum(f.to()).to()
}

/// The photoelectric effect's own law, as a part of another lens's form: light of wavelength
/// `lambda` comes as photons, each of energy hc/λ, marked there as this lens.
pub fn photon<'b, T: Unit>(b: &'b Build<T>, lambda: N<'b, Length>) -> N<'b, Energy> {
    b.entry("photoelectric", || {
        let h = b.constant::<JouleSecond>(PLANCK.value(), "h");
        let c = b.constant::<MetrePerSecond>(LIGHT.value(), "c");
        let e = b.mul(h, c) / lambda;
        b.mark(e, "a photon's energy, hc/λ", 0., Some("photoelectric"));
        e
    })
}

/// [`photon`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Second>::new();
    photon(&b, b.constant::<Metre>(5e-7, "λ"));
    b.finish()
}

/// Einstein's law, apart: the fastest electron leaves with hf − φ, none below the threshold.
pub fn k_max_law(f: Q<TenFourteenHertz>, phi: Q<ElectronVolt>) -> Q<ElectronVolt> {
    ((PLANCK * f).to::<ElectronVolt>() - phi).max(Q::new(0.))
}

#[derive(Clone)]
pub struct Photo {
    /// Photons arriving, counted.
    pub photons: Counts,
    /// Light's frequency, its brightness and the metal's work function.
    pub freq: Q<TenFourteenHertz>,
    pub bright: Q<PhotonsPerSecond>,
    pub phi: Q<ElectronVolt>,
    /// Electrons freed: their energies, eV (the newest last), and how many.
    pub energies: Tape,
    pub freed: u64,
    pub arrived: u64,
    /// What the electrons lost getting out, added up, over `arrived`.
    pub lost: Q<ElectronVolt>,
    flights: Vec<(f64, f64)>,
    /// The time run, and the wait until the next photon.
    pub time: Q<Second>,
    pub next: Q<Second>,
    /// Each photon's arrival by a steady chance (off: evenly spaced, one every 1/brightness).
    pub chance: bool,
    pub dice: Dice,
}

pub const PHOTO_PARAMS: &[Param] = &[FREQUENCY.param, BRIGHTNESS.param, WORK_FUNCTION.param];

impl Photo {
    pub fn new(seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let next = SECOND * dice.wait(crate::rate!(30.));
        Self {
            photons: Counts::new(seed ^ 3, crate::rate!(30.), crate::step!(1.), false),
            freq: FREQUENCY.start(),
            bright: BRIGHTNESS.start(),
            phi: WORK_FUNCTION.start(),
            energies: Tape::new(400),
            freed: 0,
            arrived: 0,
            lost: Q::new(0.),
            flights: Vec::new(),
            time: Q::new(0.),
            next,
            chance: true,
            dice,
        }
    }
    pub fn photon_energy(&self) -> Q<ElectronVolt> {
        photon_energy(self.freq)
    }
    /// The law: Einstein's K_max = hf − φ (none below the threshold).
    pub fn law(&self) -> Q<ElectronVolt> {
        k_max_law(self.freq, self.phi)
    }
    /// How many electrons must be freed before the fastest is scored against the law: enough
    /// that the chance none lost less than a twentieth of hf − φ is under one in a thousand
    /// (one loses less than δ with chance √(δ/1.5 eV)). None below the threshold.
    pub fn enough(&self) -> u64 {
        let law = self.law().value();
        if law <= 0. {
            return 0;
        }
        let near = (0.05 * law / LOSS).min(1.).sqrt();
        (1000f64.ln() / near).ceil() as u64
    }
    /// The fastest electron freed so far.
    pub fn k_max(&self) -> Q<ElectronVolt> {
        electronvolts(
            self.energies
                .to_vec()
                .iter()
                .map(|p| p[1])
                .fold(0., f64::max),
        )
    }
    /// The light's wavelength.
    pub fn wavelength(&self) -> Q<Nanometre> {
        (LIGHT / self.freq).to()
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = SECOND * dt.s();
        while left.value() > 0. {
            let h = left.min(self.next);
            left = left - h;
            self.next = self.next - h;
            self.time = self.time + h;
            let mut n = 0;
            if self.next.value() <= 0. {
                n = 1;
                self.next = if self.chance {
                    SECOND * self.dice.wait(crate::Rate::or_none(self.bright.value()))
                } else {
                    (ONE / self.bright.max(Q::new(1e-9))).to()
                };
                self.arrived += 1;
                // An electron somewhere below the surface: held by φ plus what it loses getting out.
                let lost = power_of(self.dice.unit(), 2) * LOSS;
                self.lost = self.lost + electronvolts(lost);
                // Einstein's line in the frequency: −φ where f is 0, rising by h.
                let slope = (PLANCK * Q::<TenFourteenHertz>::new(1.)).to::<ElectronVolt>();
                let k = along_line(-self.phi.value(), slope.value(), self.freq.value()) - lost;
                if k > 0. {
                    self.freed += 1;
                    self.energies.push([self.time.value(), k]);
                    self.flights.push((self.time.value(), k));
                }
            }
            self.photons
                .feed(n, crate::Dt::new(h.value()).unwrap_or_default());
        }
        let t = self.time.value();
        self.flights.retain(|f| t - f.0 < 1.5);
    }
    pub fn clear(&mut self) {
        self.energies.clear();
        self.freed = 0;
        self.arrived = 0;
        self.lost = Q::new(0.);
        self.photons.clear();
    }
}

impl Model for Photo {
    fn set(&mut self, values: &[f64]) {
        let (f, b, p) = (
            FREQUENCY.read(values),
            BRIGHTNESS.read(values),
            WORK_FUNCTION.read(values),
        );
        if f != self.freq || p != self.phi {
            self.clear();
        }
        (self.freq, self.bright, self.phi) = (f, b, p);
        self.photons.set_rate(crate::Rate::or_none(b.value()));
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.chance {
            self.chance = on;
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1));
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Row::new("photon energy hf", self.photon_energy())
                .against((PLANCK * self.freq).to())
                .row(),
            Count::new("electrons freed", self.freed, "electrons").row(),
        ];
        let n = self.photons.windows();
        if n >= 2 {
            // Photons by a steady chance arrive by Poisson's law: the count's variance is its
            // mean, the photons a window the light is set to send (a sample variance over n
            // windows wanders by √((m + 2m²) / n)).
            let m = self.bright.value() * self.photons.window().s();
            out.push(
                Row::new(
                    "variance of the photons a second",
                    ONE * self.photons.variance(),
                )
                .against(ONE * m)
                .spread(ONE * ((m + 2. * m * m) / n as f64).sqrt().max(1e-9))
                .row(),
            );
        }
        if self.arrived >= 2 {
            // The loss is 1.5 eV times a uniform draw squared: its mean a third of 1.5 eV, its
            // spread √(1.5²·(1/5 − 1/9)) a draw.
            let n = self.arrived as f64;
            out.push(
                Row::new("mean energy lost getting out", self.lost / n)
                    .against(electronvolts(LOSS) / 3.)
                    .spread(electronvolts(LOSS * (4. / 45. / n).sqrt()))
                    .row(),
            );
        }
        if self.freed > 0 || self.arrived > 20 {
            let row = Row::new("fastest electron's energy", self.k_max());
            out.insert(
                0,
                if self.freed >= self.enough() {
                    row.against(self.law())
                } else {
                    row
                }
                .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // A lamp in the light's colour (violet past what the eye sees), its light as strong as
        // it is bright, through the window of a vacuum tube onto the metal plate; each electron
        // the model frees flying from the plate to the collecting wire at its own speed (from
        // its energy), from a place on the plate of its own; the photons' arrivals below.
        let c = self.light_color();
        let (plate, wire) = (0.62f32, 1.3f32);
        let strength = (self.bright.value() / BRIGHTNESS.max().value()) as f32;
        kit::ball(stage, [0.1, 0.42], 0.035, c, 1.2);
        for k in 0..5 {
            let y = 0.3 + 0.06 * k as f32;
            kit::Beam {
                from: [0.15, 0.42],
                to: [plate - 0.015, y + 0.03],
                width: 0.012,
                strength: 0.25 + 0.75 * strength,
                color: c,
            }
            .draw(stage);
        }
        // The tube: glass, the plate, the wire, the leads out.
        kit::glass(stage, [0.4, 0.14], [1.42, 0.74]);
        kit::block(stage, [plate - 0.03, 0.22], [plate, 0.66], ink::MUTED, 0.);
        stage.line(
            [wire, 0.22],
            [wire, 0.66],
            kit::pen::BOLD,
            kit::light(ink::MUTED, 0.2),
            1.,
            0.,
        );
        stage.tag([plate - 0.015, 0.7], "metal", ink::MUTED, Anchor::Middle);
        for (t0, k) in &self.flights {
            let age = (self.time.value() - t0) as f32;
            // Freed just now: a flash on the plate where it left.
            if age < 0.08 {
                let lot = ((t0 * 7919.3).sin() * 43758.5).fract().abs() as f32;
                let f = 1. - age / 0.08;
                stage.disc(
                    [plate, 0.24 + 0.4 * lot],
                    0.012 * f + 0.004,
                    ink::INK,
                    f,
                    2. * f,
                );
            }
            let speed = (k.max(0.)).sqrt() as f32;
            let x = plate + age * speed * 0.35;
            if x < wire {
                let lot = ((t0 * 7919.3).sin() * 43758.5).fract().abs() as f32;
                let y = 0.24 + 0.4 * lot;
                stage.disc([x, y], 0.007, ink::COOL, 1., 0.8);
            }
        }
        kit::note(
            stage,
            format!(
                "{} eV a photon; {} electrons freed; fastest {} eV",
                crate::short(self.photon_energy().value()),
                self.freed,
                crate::short(self.k_max().value())
            ),
        );
        self.photons.draw_strip(stage, 0.93, 0.1, 0.9);
        stage.tag([0.1, 0.87], "photons arriving", ink::MUTED, Anchor::Start);
        if self.law().value() <= 0. {
            stage.tag(
                [0.95, 0.44],
                "no electron gets out",
                ink::MUTED,
                Anchor::Middle,
            );
        }
    }
    fn plot(&self) -> Plot {
        let phi = self.phi;
        Graph::<TenFourteenHertz, ElectronVolt>::new(
            Axis::new("frequency of the light", 4., 15.),
            Axis::new("fastest electron's energy", 0., 5.),
        )
        .law(|f| k_max_law(f, phi))
        .measured("now", Trace::Dots, [(self.freq, self.k_max())], ink::COOL)
        .done()
    }
    fn poke(&mut self) {
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.5, 0.79])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("poisson", &self.photons)]
    }
    crate::inside!(photons);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

/// The photocell's scene: the plate's face and the rod, x; scene units an electron flies a
/// second for each √eV of its energy.
pub const PHOTO_PLATE: f64 = -0.45;
pub const PHOTO_ROD: f64 = 0.62;
pub const PHOTO_FLIGHT: f64 = 0.5;

impl Photo {
    /// The light's colour: its own where the eye sees it, violet past that.
    pub fn light_color(&self) -> crate::Rgb {
        let nm = self.wavelength().value();
        if (380. ..=750.).contains(&nm) {
            wavelength_color(nm)
        } else {
            ink::VIOLET
        }
    }
    /// Where each electron in flight is now, and how bright the flash where it left: from the
    /// plate (a place of its own, from when it was freed) straight toward the rod, as fast as
    /// its energy makes it (√K); none past the rod.
    pub fn electrons(&self) -> Vec<[f64; 4]> {
        let lot = |t: f64, k: f64| ((t * k).sin() * 43758.5).fract().abs();
        self.flights
            .iter()
            .filter_map(|(t0, k)| {
                let age = self.time.value() - t0;
                let (y, z) = (0.7 * lot(*t0, 7919.3) - 0.35, 0.6 * lot(*t0, 3571.1) - 0.3);
                let face = PHOTO_PLATE + 0.55 - (0.55f64 * 0.55 - z * z).sqrt();
                let x = face + age * k.max(0.).sqrt() * PHOTO_FLIGHT;
                let flash = (1. - age / 0.08).max(0.);
                (x < PHOTO_ROD).then_some([x, y, z, flash])
            })
            .collect()
    }
    /// The photocell in three dimensions: the lamp's light in its colour as strong as it is
    /// bright onto the plate in an evacuated bulb; each electron the model frees flying from
    /// the plate to the rod at its own speed, a flash where each leaves.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "photo",
            View {
                at: [0.3, -0.05, 0.2],
                distance: 3.9,
                yaw: 0.45,
                pitch: 0.2,
            },
        );
        let c = self.light_color();
        s.put(0, c[0]);
        s.put(1, c[1]);
        s.put(2, c[2]);
        s.put(3, (self.bright.value() / BRIGHTNESS.max().value()) as f32);
        let flying = self.electrons();
        let shown: Vec<&[f64; 4]> = flying.iter().rev().take(32).collect();
        s.put(4, shown.len() as f32);
        s.put(6, PHOTO_PLATE as f32);
        s.put(7, PHOTO_ROD as f32);
        for (i, e) in shown.iter().enumerate() {
            for (j, v) in e.iter().enumerate() {
                s.put(16 + 4 * i + j, *v as f32);
            }
        }
        s.label([PHOTO_PLATE as f32, 0.55, 0.], "metal", ink::MUTED);
        s.label(
            [1.75, 0.85, 1.45],
            format!("{} eV a photon", crate::short(self.photon_energy().value())),
            c,
        );
        if self.law().value() <= 0. {
            s.label([0.1, 0.1, 0.], "no electron gets out", ink::MUTED);
        }
        kit::note(
            &mut s.flat,
            format!(
                "{} electrons freed; fastest {} eV",
                self.freed,
                crate::short(self.k_max().value())
            ),
        );
        s.spots = vec![Some([PHOTO_PLATE as f32, 0., 0.])];
        s
    }
}

pub const PHOTO: crate::Lens = crate::Lens {
    scale: Some(-10),
    formula: Some("photoelectric"),
    params: PHOTO_PARAMS,
    switches: &[crate::Switch::part(
        "photons at random times",
        "poisson",
        &["variance of the photons a second"],
    )],
    offer: Some(offered),
    poke: Some("Count again"),
    ..crate::phys::spine::lens_of("photoelectric", "4E", |seed| Box::new(Photo::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photocell_scene_holds_the_light_and_the_freed_electrons() {
        let mut p = Photo::new(3);
        for _ in 0..90 {
            p.step(crate::dt!(1. / 60.));
        }
        let s = p.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let flying = p.electrons();
        assert!(!flying.is_empty() && d(4) as usize == flying.len().min(32));
        // Each in flight, newest first, as far from the plate as its energy carries it.
        for (i, e) in flying.iter().rev().take(32).enumerate() {
            assert!((d(16 + 4 * i) - e[0]).abs() < 1e-5 && e[0] < PHOTO_ROD);
        }
        let newest = p.flights.last().copied().unwrap_or((0., 0.));
        if let Some(e) = flying.last() {
            let z = e[2];
            let face = PHOTO_PLATE + 0.55 - (0.55f64 * 0.55 - z * z).sqrt();
            let travel = (p.time.value() - newest.0) * newest.1.sqrt() * PHOTO_FLIGHT;
            assert!((e[0] - face - travel).abs() < 1e-9);
        }
        // Below the threshold nothing is freed, so nothing flies.
        let mut red = Photo::new(3);
        red.set(&[4.5, 30., 2.3]);
        for _ in 0..90 {
            red.step(crate::dt!(1. / 60.));
        }
        assert_eq!(red.solid_state().data.get(4).copied(), Some(0.));
    }

    #[test]
    fn the_fastest_electrons_have_hf_minus_phi_and_below_threshold_none_get_out() {
        // Closed form apart: hf in eV is f·h/e, h/e = 4.135667696e-15 eV s.
        let hf = 10e14 * 4.135_667_696e-15;
        let mut p = Photo::new(1);
        p.set(&[10., 80., 2.3]);
        assert!((p.photon_energy().value() - hf).abs() < 1e-9);
        p.advance(crate::dt!(20.));
        assert!(p.freed > 100);
        let (k, law) = (p.k_max().value(), hf - 2.3);
        assert!((k - law).abs() < 0.05, "{k} {law}");
        // Brighter light frees more, not faster ones.
        let mut dim = Photo::new(2);
        dim.set(&[10., 10., 2.3]);
        dim.advance(crate::dt!(20.));
        assert!(dim.freed * 4 < p.freed);
        assert!((dim.k_max().value() - law).abs() < 0.2);
        let mut red = Photo::new(3);
        red.set(&[4.5, 80., 2.3]);
        red.advance(crate::dt!(20.));
        assert_eq!(red.freed, 0);
        assert_eq!(red.law().value(), 0.);
    }

    /// The fastest electron is scored against hf − φ only once enough have been freed that
    /// one of them lost almost nothing getting out: the first electron alone is short by its
    /// own loss (up to 1.5 eV), which is no miss of the law.
    #[test]
    fn the_fastest_electron_is_scored_only_once_enough_are_freed() {
        for seed in 0..30 {
            for f in [9., 6.] {
                let mut p = Photo::new(seed);
                p.set(&[f, 5., 2.3]);
                let (mut early, mut scored) = (false, false);
                for step in 0..1200 {
                    p.step(crate::dt!(1. / 60.));
                    let rows = p.observables();
                    let Some(o) = rows
                        .iter()
                        .find(|o| o.name() == "fastest electron's energy")
                    else {
                        continue;
                    };
                    // Before enough are freed the row is shown unscored; after, it is scored
                    // against hf − φ itself.
                    if p.freed < p.enough() {
                        assert_eq!(o.predicted(), None, "seed {seed}, f {f}, step {step}");
                        early = true;
                    } else {
                        assert_eq!(o.predicted(), Some(p.law().value()), "seed {seed}, f {f}");
                        scored = true;
                    }
                    assert!(
                        o.off().is_none_or(|off| off <= 0.05),
                        "seed {seed}, f {f}, step {step}: {} against {:?} ({} freed)",
                        o.value(),
                        o.predicted(),
                        p.freed
                    );
                }
                // Well above the threshold both are reached within the run.
                if f == 9. {
                    assert!(
                        early && scored,
                        "seed {seed}: early {early}, scored {scored}"
                    );
                }
            }
        }
    }

    #[test]
    fn photons_evenly_spaced_break_poissons_variance() {
        let variance = |chance: bool| {
            let mut p = Photo::new(9);
            p.switch(0, chance);
            for _ in 0..1200 {
                p.step(crate::dt!(1. / 60.));
            }
            let rows = p.observables();
            let row = rows
                .iter()
                .find(|o| o.name() == "variance of the photons a second")
                .copied();
            row.and_then(|o| o.off()).unwrap_or(f64::NAN)
        };
        assert!(variance(true) <= 0.05, "{}", variance(true));
        assert!(variance(false) > 0.1, "{}", variance(false));
    }
}
