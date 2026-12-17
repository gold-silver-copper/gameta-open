//! A mass spectrometer reading a molecule. Each molecule of the sample becomes an ion with the
//! isotopes chance gives each of its atoms (as often as the pinned appendix finds them in
//! nature), is sped up from rest across the gap between two plates by the even field their
//! voltage makes there (electric potential's own law), and is turned in the magnet by the force
//! on a moving charge (the magnetic force's own law, called each step) until it lands back on
//! the plate as far from the slit as its circle is wide. Counted where they land, the ions draw
//! the molecule's spectrum: a peak at each mass its isotopes make, as tall as that chance.

use crate::kit::{self, Graph};
use crate::math::number::square_root_of;
use crate::math::{Method, Stepper};
use crate::nuclides::{abundance, nuclide};
use crate::phys::constants::{ELECTRON_MASS, ELEMENTARY};
use crate::phys::{field_into_page, field_of_drop, push_on};
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Dice, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace,
    ink,
};

/// The sliders, each in its unit.
const CHLORINES: Slider<count::Atoms> = Slider::new(0, Range::new("chlorine", 1., 4., 1.).whole());
const VOLTAGE: Slider<Volt> = Slider::new(
    1,
    Range::new("accelerating voltage", 500., 4000., 2000.).sym("V"),
);
const FIELD: Slider<Millitesla> = Slider::new(2, Range::new("field B", 150., 600., 300.).sym("B"));

pub const PARAMS: &[Param] = &[CHLORINES.param, VOLTAGE.param, FIELD.param];

/// The gap the ions are sped up across.
const GAP: Q<Centimetre> = Q::new(1.);
/// Ions sent a second of the viewer's time; the most landings kept; the steps of a half turn
/// and of the gap.
const RATE: f64 = 40.;
const KEPT: usize = 6000;
const TURN_STEPS: f64 = 400.;
const GAP_STEPS: f64 = 200.;
const CM: Q<Centimetre> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const PERCENT: Q<Percent> = Q::new(1.);
const ION: Q<count::Particles> = Q::new(1.);
const DALTON: Q<Dalton> = Q::new(1.);

/// The isotopes of the sample's elements met in nature: hydrogen's, carbon's, chlorine's.
pub const ISOTOPES: [(u32, [u32; 2]); 3] = [(1, [1, 2]), (6, [12, 13]), (17, [35, 37])];

/// One ion landed: its mass, its nucleons (its peak), where it landed, and its path (cm, kept
/// for the last few only).
#[derive(Clone, Debug)]
pub struct Ion {
    pub mass: Q<Dalton>,
    pub nucleons: u32,
    pub landed: Q<Centimetre>,
    path: Vec<[f64; 2]>,
}

/// One peak of a molecule's spectrum: its nucleons, its chance, the mass of its likeliest
/// make-up.
#[derive(Clone, Copy, Debug)]
pub struct Peak {
    pub nucleons: u32,
    pub chance: Q<Percent>,
    pub mass: Q<Dalton>,
}

#[derive(Clone)]
pub struct Spectrometer {
    pub chlorines: u32,
    pub volts: Q<Volt>,
    pub field: Q<Millitesla>,
    dice: Dice,
    /// The ions owed since the last one sent.
    clock: Q<count::Particles>,
    /// Every ion landed since the settings changed (the last [`KEPT`]).
    pub ions: Vec<Ion>,
}

/// The mass of a nuclide's neutral atom, from the pinned tables.
fn atom(z: u32, a: u32) -> Q<Dalton> {
    nuclide(z, a).map_or(DALTON * f64::NAN, |n| n.mass())
}

/// What the stepper holds at `i`: place across and up, velocity across and up.
fn held(s: &Stepper, i: usize) -> f64 {
    s.y.get(i).copied().unwrap_or(0.)
}

/// How often an isotope is met in nature, a share.
fn share(z: u32, a: u32) -> f64 {
    abundance(z, a).map_or(0., |p| p.to::<Pure>().value())
}

impl Spectrometer {
    pub fn new(seed: u64) -> Self {
        Self {
            chlorines: 1,
            volts: VOLTAGE.start(),
            field: FIELD.start(),
            dice: Dice::new(seed),
            clock: ION * 0.,
            ions: Vec::new(),
        }
    }
    /// The molecule's atoms: one carbon, its chlorines, and hydrogens to four.
    pub fn atoms(&self) -> Vec<u32> {
        let k = self.chlorines.min(4) as usize;
        let mut out = vec![6];
        out.extend(std::iter::repeat_n(17, k));
        out.extend(std::iter::repeat_n(1, 4 - k));
        out
    }
    /// The molecule's name.
    pub fn name(&self) -> &'static str {
        match self.chlorines {
            1 => "CH₃Cl",
            2 => "CH₂Cl₂",
            3 => "CHCl₃",
            _ => "CCl₄",
        }
    }
    /// One molecule made an ion: each atom's isotope by chance, the molecule less an electron.
    pub fn make(&mut self) -> (Q<Dalton>, u32) {
        let mut mass = ELECTRON_MASS.to::<Dalton>() * -1.;
        let mut nucleons = 0;
        for z in self.atoms() {
            let Some((_, [light, heavy])) = ISOTOPES.iter().find(|(e, _)| *e == z) else {
                continue;
            };
            let a = if self.dice.unit() < share(z, *light) {
                *light
            } else {
                *heavy
            };
            mass = mass + atom(z, a);
            nucleons += a;
        }
        (mass, nucleons)
    }
    /// An ion of `mass` flown: from rest across the gap by the field its voltage makes there
    /// (q E on it, stepped), then through the slit into the magnet, turned by the force on a
    /// moving charge (stepped), until it is back at the plate. Where it lands from the slit,
    /// and its path (cm).
    pub fn fly(&self, mass: Q<Dalton>) -> (Q<Centimetre>, Vec<[f64; 2]>) {
        let kg = mass.to::<Kilogram>().value();
        let gap = GAP.to::<Metre>().value();
        // The gap: the even field of the voltage across it, by electric potential's own law,
        // and its push on one charge.
        let field = field_of_drop(self.volts, GAP.to());
        let push = (ELEMENTARY * field).to::<Newton>().value();
        let mut s = Stepper::new(vec![0.; 4], crate::step!(1.), Method::Rk4);
        let across = square_root_of(2. * gap * kg / push.abs().max(1e-30));
        s.h = crate::Step::new(across / GAP_STEPS).unwrap_or(s.h);
        let mut exit = 0.;
        while s.t < 4. * across {
            let (x0, v0) = (held(&s, 0), held(&s, 2));
            s.once(&|_, y, d| {
                if let ([_, _, vx, vy], [dx, dy, ax, ay]) = (y, d) {
                    *dx = *vx;
                    *dy = *vy;
                    *ax = push / kg;
                    *ay = 0.;
                }
            });
            if held(&s, 0) >= gap {
                // Out through the slit: the speed where the place crossed the far plate.
                let f = (gap - x0) / (held(&s, 0) - x0).max(1e-30);
                exit = v0 + f * (held(&s, 2) - v0);
                break;
            }
        }
        // The magnet: B out of the page, the ion moving in it; the push q v × B.
        let b = QV::<Tesla, 3>::new([0., 0., self.field.to::<Tesla>().value()]);
        let turn = std::f64::consts::PI * kg / (ELEMENTARY.value() * b.values()[2].max(1e-30));
        s.restart(vec![0., 0., exit, 0.]);
        s.h = crate::Step::new(turn / TURN_STEPS).unwrap_or(s.h);
        let rates = |_: f64, y: &[f64], d: &mut [f64]| {
            if let ([_, _, vx, vy], [dx, dy, ax, ay]) = (y, d) {
                *dx = *vx;
                *dy = *vy;
                let [fx, fy, _] = push_on(ELEMENTARY, QV::new([*vx, *vy, 0.]), b).values();
                *ax = fx / kg;
                *ay = fy / kg;
            }
        };
        let (mut landed, mut path) = (f64::NAN, Vec::new());
        while s.t < 3. * turn {
            let (x0, y0) = (held(&s, 0), held(&s, 1));
            s.once(&rates);
            let (x1, y1) = (held(&s, 0), held(&s, 1));
            path.push([x1 * 100., y1 * 100.]);
            // Back at the plate (the slit's line, x = 0), crossing it going back.
            if x0 > 0. && x1 <= 0. && s.t > 0.5 * turn {
                let f = x0 / (x0 - x1);
                landed = (y0 + f * (y1 - y0)).abs() * 100.;
                break;
            }
        }
        (CM * landed, path)
    }
    /// Where an ion of `mass` lands by the law, worked apart: twice its circle's radius, r =
    /// m v / (q B), at the speed ½ m v² = q V gives.
    pub fn law(&self, mass: Q<Dalton>) -> Q<Centimetre> {
        let kg = mass.to::<Kilogram>().value();
        let q = ELEMENTARY.value();
        let v = (2. * q * self.volts.value() / kg).sqrt();
        CM * (2. * kg * v / (q * self.field.to::<Tesla>().value()) * 100.)
    }
    /// The molecule's peaks, worked apart: each count of nucleons its isotopes can make, its
    /// chance (each atom's abundances multiplied out), and the mass of its likeliest make-up.
    pub fn peaks(&self) -> Vec<Peak> {
        // Every make-up, one atom at a time: its nucleons, its chance, its mass (u).
        let mut ways: Vec<(u32, f64, f64)> = vec![(0, 1., -ELECTRON_MASS.to::<Dalton>().value())];
        for z in self.atoms() {
            let Some((_, isotopes)) = ISOTOPES.iter().find(|(e, _)| *e == z) else {
                continue;
            };
            ways = ways
                .iter()
                .flat_map(|(n, p, m)| {
                    isotopes
                        .iter()
                        .map(move |a| (n + a, p * share(z, *a), m + atom(z, *a).value()))
                })
                .collect();
        }
        let mut peaks: Vec<(Peak, f64)> = Vec::new();
        for (n, p, m) in ways {
            match peaks.iter_mut().find(|k| k.0.nucleons == n) {
                Some((k, best)) => {
                    k.chance = k.chance + PERCENT * (100. * p);
                    if p > *best {
                        (k.mass, *best) = (DALTON * m, p);
                    }
                }
                None => peaks.push((
                    Peak {
                        nucleons: n,
                        chance: PERCENT * (100. * p),
                        mass: DALTON * m,
                    },
                    p,
                )),
            }
        }
        peaks.sort_by_key(|k| k.0.nucleons);
        peaks.into_iter().map(|(k, _)| k).collect()
    }
    /// The ions that landed nearer the place of the peak of `n` nucleons, by the law, than
    /// any other peak's.
    pub fn at_peak(&self, n: u32) -> u64 {
        let places: Vec<(u32, f64)> = self
            .peaks()
            .iter()
            .map(|k| (k.nucleons, self.law(k.mass).value()))
            .collect();
        self.ions
            .iter()
            .filter(|ion| {
                let x = ion.landed.value();
                places
                    .iter()
                    .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
                    .is_some_and(|p| p.0 == n)
            })
            .count() as u64
    }
    /// One more ion made, flown and landed; only the last three keep their paths.
    pub fn send(&mut self) {
        let (mass, nucleons) = self.make();
        let (landed, path) = self.fly(mass);
        let n = self.ions.len();
        if let Some(old) = self.ions.get_mut(n.saturating_sub(3)) {
            old.path = Vec::new();
        }
        self.ions.push(Ion {
            mass,
            nucleons,
            landed,
            path,
        });
        if self.ions.len() > KEPT {
            self.ions.remove(0);
        }
    }
}

impl Model for Spectrometer {
    fn set(&mut self, values: &[f64]) {
        let k = CHLORINES.read(values).value() as u32;
        let (v, b) = (VOLTAGE.read(values), FIELD.read(values));
        if (k, v, b) != (self.chlorines, self.volts, self.field) {
            (self.chlorines, self.volts, self.field) = (k, v, b);
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.clock = self.clock + ION * (dt.at_most(0.1).s() * RATE);
        while self.clock >= ION {
            self.clock = self.clock - ION;
            self.send();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let peaks = self.peaks();
        let first = peaks.first().map_or(0, |p| p.nucleons);
        let m0 = peaks.first().map_or(DALTON, |p| p.mass);
        // The molecular ion of the lightest isotopes: where its ions landed.
        let lightest: Vec<Q<Centimetre>> = self
            .ions
            .iter()
            .filter(|i| i.nucleons == first)
            .map(|i| i.landed)
            .collect();
        let chance = |n: u32| {
            peaks
                .iter()
                .find(|k| k.nucleons == n)
                .map_or(0., |k| k.chance.value())
        };
        let (a, b) = (self.at_peak(first), self.at_peak(first + 2));
        let ratio = ONE * (b as f64 / a.max(1) as f64);
        let spread = ratio * square_root_of(1. / a.max(1) as f64 + 1. / b.max(1) as f64);
        // Ions of one mass land at one place (no chance in their flight): their mean, judged
        // as a share.
        let n = lightest.len().max(1) as f64;
        let mean = lightest.iter().fold(CM * 0., |s, x| s + *x) / n;
        vec![
            Row::new("molecular ion lands at", mean)
                .against(self.law(m0))
                .row()
                .waiting_if(lightest.is_empty()),
            // A peak with none landed at its place: waiting while the ions landed would put
            // under ten in the smaller one by chance, then none found.
            {
                let row = Row::new("M+2 peak over M peak", ratio)
                    .against(ONE * (chance(first + 2) / chance(first)))
                    .spread(spread)
                    .row();
                let due = self.ions.len() as f64 * chance(first + 2).min(chance(first)) >= 10.;
                match (a == 0 || b == 0, due) {
                    (false, _) => row,
                    (true, false) => row.waiting(),
                    (true, true) => row.found_none(),
                }
            },
            Count::new("ions landed", self.ions.len() as u64, "ions").row(),
        ]
    }
    fn conditions(&self) -> Vec<Observable> {
        let m0 = self.peaks().first().map_or(DALTON, |p| p.mass);
        vec![Row::new("molecular ion's mass", m0).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        // The plate down the left, its slit at the top; the source and the gap beyond it; the
        // magnet's field to the right; the last ions' paths; where the ions landed, counted
        // along the plate.
        let far = self
            .law(self.peaks().last().map_or(DALTON, |p| p.mass))
            .value()
            * 1.08;
        let (x0, y0, tall) = (0.5f32, 0.12f32, 0.8f32);
        let k = tall / far.max(1e-9) as f32;
        let place = |p: [f64; 2]| [x0 + p[0] as f32 * k, y0 - p[1] as f32 * k];
        field_into_page(stage, [x0 + 0.01, 0.06], [1.55, 0.96], 0.12);
        kit::block(stage, [x0 - 0.015, y0 + 0.012], [x0, 0.96], ink::DIM, 0.);
        kit::block(stage, [x0 - 0.015, 0.06], [x0, y0 - 0.012], ink::DIM, 0.);
        // The source and the gap's two plates, the ions sped up toward the slit.
        kit::block(stage, [0.08, y0 - 0.04], [0.16, y0 + 0.04], ink::MUTED, 0.);
        for x in [0.22f32, 0.4] {
            kit::block(
                stage,
                [x, y0 - 0.06],
                [x + 0.012, y0 - 0.012],
                ink::WARM,
                0.,
            );
            kit::block(
                stage,
                [x, y0 + 0.012],
                [x + 0.012, y0 + 0.06],
                ink::WARM,
                0.,
            );
        }
        stage.arrow([0.16, y0], [x0 - 0.02, y0], 0.003, ink::INK, 0.8, 0.2);
        stage.tag(
            [0.31, y0 + 0.1],
            format!("{} V", crate::short(self.volts.value())),
            ink::WARM,
            Anchor::Middle,
        );
        for ion in self.ions.iter().rev().take(3) {
            let pts: Vec<[f32; 2]> = ion.path.iter().step_by(4).map(|p| place(*p)).collect();
            stage.path(&pts, 0.0025, ink::WARM, 0.8, 0.4);
        }
        // Where they landed: a bar left of the plate for each bin of it, as long as its count.
        let bins = 240usize;
        let mut counts = vec![0u32; bins];
        for ion in &self.ions {
            let i = (ion.landed.value() / far * bins as f64).floor();
            if (0. ..bins as f64).contains(&i)
                && let Some(c) = counts.get_mut(i as usize)
            {
                *c += 1;
            }
        }
        let most = counts.iter().copied().max().unwrap_or(1).max(1) as f32;
        for (i, c) in counts.iter().enumerate().filter(|(_, c)| **c > 0) {
            let y = y0 + (i as f32 + 0.5) / bins as f32 * tall;
            let reach = 0.3 * *c as f32 / most;
            stage.line(
                [x0 - 0.02, y],
                [x0 - 0.02 - reach, y],
                0.003,
                ink::WARM,
                0.9,
                0.3,
            );
        }
        stage.tag(
            [x0 + 0.03, 0.04],
            format!(
                "{}; ⊗ B {} mT",
                self.name(),
                crate::short(self.field.value())
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The spectrum: the share of the ions counted at each peak's place on the plate, and
        // each peak's chance by the abundances.
        let peaks = self.peaks();
        let n = self.ions.len().max(1) as f64;
        let lo = peaks.first().map_or(0., |p| f64::from(p.nucleons)) - 2.;
        let hi = peaks.last().map_or(1., |p| f64::from(p.nucleons)) + 2.;
        let at = |k: &Peak| DALTON * f64::from(k.nucleons);
        let counted: Vec<(Q<Dalton>, Q<Percent>)> = peaks
            .iter()
            .map(|k| {
                (
                    at(k),
                    PERCENT * (100. * self.at_peak(k.nucleons) as f64 / n),
                )
            })
            .collect();
        Graph::<Dalton, Percent>::new(
            Axis::new("mass over charge", lo, hi),
            Axis::new("ions", 0., 100.),
        )
        .law_dots("by the abundances", peaks.iter().map(|k| (at(k), k.chance)))
        .measured("counted", Trace::Bars, counted, ink::WARM)
        .done()
    }
    fn poke(&mut self) {
        self.clock = ION * 0.;
        self.ions.clear();
    }
}

pub const LENS: crate::Lens = crate::Lens {
    scale: Some(-1),
    formula: Some("cyclotron-radius"),
    params: PARAMS,
    poke: Some("Count again"),
    ..super::spine::lens_of("mass-spec", "4E", |seed| Box::new(Spectrometer::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ion_flown_lands_where_the_law_puts_it() {
        let s = Spectrometer::new(1);
        let peaks = s.peaks();
        let m0 = peaks.first().map_or(DALTON, |p| p.mass);
        // ¹²C ¹H₃ ³⁵Cl less an electron: 49.99 u.
        assert!((m0.value() - 49.992).abs() < 0.001, "{m0:?}");
        // 2 m v / (q B), v = √(2 q V / m): 2 kV, 300 mT.
        let (q, kg) = (1.602_176_634e-19, m0.value() * 1.660_539_07e-27);
        let v = (2. * q * 2000. / kg).sqrt();
        let closed = 2. * kg * v / (q * 0.3) * 100.;
        assert!((s.law(m0).value() / closed - 1.).abs() < 1e-6);
        let (landed, path) = s.fly(m0);
        assert!(
            (landed.value() / closed - 1.).abs() < 1e-3,
            "{landed:?} {closed}"
        );
        // Half a turn: out into the field as far as the radius, back to the plate.
        let reach = path.iter().map(|p| p[0]).fold(0., f64::max);
        assert!((reach / (closed / 2.) - 1.).abs() < 0.01, "{reach}");
    }

    #[test]
    fn the_peaks_are_the_isotopes_multiplied_out() {
        let mut s = Spectrometer::new(1);
        for k in 1..=4 {
            s.chlorines = k;
            let peaks = s.peaks();
            let total: f64 = peaks.iter().map(|p| p.chance.value()).sum();
            assert!((total - 100.).abs() < 1e-7);
            // M+2 over M: k chlorines, one of them ³⁷Cl (carbon-13 and deuterium add to M+1
            // and, both at once, a millionth to M+2).
            let p = |n: u32| {
                peaks
                    .iter()
                    .find(|x| x.nucleons == n)
                    .map_or(0., |x| x.chance.value())
            };
            let first = peaks.first().map_or(0, |x| x.nucleons);
            let law = f64::from(k) * 24.23 / 75.77;
            assert!((p(first + 2) / p(first) / law - 1.).abs() < 0.01, "{k}");
        }
    }

    #[test]
    fn counted_where_they_land_the_ions_draw_the_peaks() {
        let mut s = Spectrometer::new(5);
        s.set(&[2., 2000., 300.]);
        for _ in 0..1500 {
            s.send();
        }
        let first = s.peaks().first().map_or(0, |p| p.nucleons);
        // Every ion lands at its own peak's place.
        for ion in &s.ions {
            let law = s.law(ion.mass).value();
            assert!((ion.landed.value() / law - 1.).abs() < 1e-3);
        }
        let (a, b) = (s.at_peak(first) as f64, s.at_peak(first + 2) as f64);
        let law = 2. * 24.23 / 75.77;
        let sd = b / a * (1. / a + 1. / b).sqrt();
        assert!((b / a - law).abs() < 3. * sd, "{} {law}", b / a);
    }
}
