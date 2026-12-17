//! The infrared band of one polar stretch: the light's field pushes the bond's two charged
//! ends in rhythm, and the bond takes up energy as a driven oscillator does (resonance's own
//! law), most where the light keeps the time the bond rings at by itself (simple harmonic
//! motion's own rate, held in the bond's model). The light's rate is its wavenumber times the
//! speed light runs at (the electromagnetic wave's own law). Not an empirical spectrum.

use super::bond_vibration::{BOND_LENGTH, BondVibration};
use crate::phys::constants::{LIGHT, PERMEABILITY, PERMITTIVITY};
use crate::phys::{light_speed_of, response};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Trace, ink,
};
use std::f64::consts::TAU;

const SCAN: Slider<Wavenumber> = Slider::new(
    0,
    Range::new("probe wavenumber", 450., 3850., 1860.).sym("v"),
);
const MASS: Slider<Dalton> = Slider::new(1, Range::new("second atom mass", 8., 26., 17.));
const PARAMS: &[Param] = &[SCAN.param, MASS.param];
const FIRST_MASS: Q<Dalton> = Q::new(11.);
const STIFFNESS: Q<NewtonPerMetre> = Q::new(1360.);
/// How fast the bond's ringing is damped among its neighbours: the band's width.
const DRAG: Q<PerSecond> = Q::new(2.27e13);
const NEAR: &str = "line response";
const BINS: usize = 241;
/// The bins the spectrometer reads a second, from the highest wavenumber down.
const READ_A_SECOND: f64 = 80.;
/// The share of the light the band takes at its peak, on the chart.
const ABSORB: f64 = 0.85;
const ONE: Q<Pure> = Q::new(1.);
const PER_METRE: Q<PerMetre> = Q::new(1.);

struct Band {
    wave: Q<Wavenumber>,
    /// The power the bond takes up from light of this wave, over what it takes at its own rate.
    response: Q<Pure>,
}

struct Ir {
    bond: BondVibration,
    wave: Q<Wavenumber>,
    mass: Q<Dalton>,
    vibration: bool,
    dipole: bool,
    bands: Vec<Band>,
    /// How many bins are read, and the time owed to the next.
    read: usize,
    owed: Q<Second>,
}

impl Ir {
    fn new() -> Self {
        let mut m = Self {
            bond: BondVibration::new(),
            wave: SCAN.start(),
            mass: MASS.start(),
            vibration: true,
            dipole: true,
            bands: Vec::new(),
            read: 0,
            owed: Q::new(0.),
        };
        m.poke();
        m
    }

    /// The band's centre by the law, apart: √(k/μ)/(2πc).
    fn peak_law(&self) -> Q<Wavenumber> {
        let inv_mass =
            1. / FIRST_MASS.to::<Kilogram>().value() + 1. / self.mass.to::<Kilogram>().value();
        (PER_METRE * ((STIFFNESS.value() * inv_mass).sqrt() / (TAU * LIGHT.value()))).to()
    }

    /// The band by the law, apart: the power a damped spring of the law's own rate takes up,
    /// (γω)²/((ω₀² − ω²)² + (γω)²), at the light's rate ω = 2πc/λ.
    fn band_law(&self, wave: f64) -> f64 {
        let rate = |w: f64| TAU * LIGHT.value() * w * 100.;
        let (w, w0, g) = (rate(wave), rate(self.peak_law().value()), DRAG.value());
        (g * w).powi(2) / ((w0 * w0 - w * w).powi(2) + (g * w).powi(2))
    }

    /// The power the bond takes up from light of wavenumber `wave`, over what it takes at its
    /// own rate: the light's rate by the speed of light, the bond's swing by resonance's own
    /// law (pushed at ω, its own rate ω₀ as its model runs it, damped by the drag), and the
    /// power the drag takes from it, (γωA)². None without a changing dipole for the light to
    /// push, or with no bond ringing.
    fn absorbed(&self, wave: Q<Wavenumber>) -> Q<Pure> {
        if !(self.vibration && self.dipole) {
            return ONE * 0.;
        }
        let c = light_speed_of(PERMEABILITY, PERMITTIVITY);
        let omega = TAU * c.value() * wave.to::<PerMetre>().value();
        let swing = response(omega, self.bond.own_rate().value(), DRAG.value());
        ONE * (DRAG.value() * omega * swing).powi(2)
    }

    /// The response read at `wave`, between the bins either side (none where not yet read).
    fn response(&self, wave: Q<Wavenumber>) -> f64 {
        let i = SCAN.param.fraction(wave.value()) * (BINS - 1) as f64;
        let k = i.floor() as usize;
        let at = |j: usize| {
            self.bands
                .get(j)
                .filter(|_| j + self.read >= BINS)
                .map_or(0., |b| b.response.value())
        };
        let (lo, hi) = (at(k), at(k + 1));
        lo + i.fract() * (hi - lo)
    }

    /// The share of the probe's light the cell lets through: all of it, less the band's
    /// relative response there (scaled so the peak takes `ABSORB` of it).
    fn transmitted(&self, wave: Q<Wavenumber>) -> f64 {
        1. - ABSORB * self.response(wave).clamp(0., 1.)
    }
    /// Where a wavenumber lies on the chart: the highest on the left.
    fn chart_x(wave: f64, x0: f32, x1: f32) -> f32 {
        x1 - (x1 - x0) * SCAN.param.fraction(wave) as f32
    }
    /// Whether the bin at `wave` has been read, with a few beyond it.
    fn read_past(&self, wave: Q<Wavenumber>) -> bool {
        let i = SCAN.param.fraction(wave.value()) * (BINS - 1) as f64;
        (i as usize).saturating_sub(3) + self.read >= BINS
    }
    /// The band's centre once the whole scan is read: its tallest bin, placed by the parabola
    /// through it and its neighbours.
    fn measured_peak(&self) -> Option<Q<Wavenumber>> {
        if self.read < BINS {
            return None;
        }
        let (k, top) = self
            .bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.response.value().total_cmp(&b.1.response.value()))?;
        let y = |j: usize| self.bands.get(j).map(|b| b.response.value());
        let (Some(a), Some(c)) = (y(k.checked_sub(1)?), y(k + 1)) else {
            return None;
        };
        let b = top.response.value();
        let bend = a - 2. * b + c;
        let d = if bend < 0. { 0.5 * (a - c) / bend } else { 0. };
        let step = (SCAN.max() - SCAN.min()) / (BINS - 1) as f64;
        (b > 0.1).then(|| top.wave + step * d)
    }
}

impl Model for Ir {
    fn set(&mut self, values: &[f64]) {
        self.wave = SCAN.read(values);
        let mass = MASS.read(values);
        if self.mass != mass {
            self.mass = mass;
            self.poke();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        let term = match index {
            0 => &mut self.vibration,
            1 => &mut self.dipole,
            _ => return,
        };
        if *term != on {
            *term = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.vibration {
            self.bond.step(dt);
        }
        self.owed = self.owed + Q::<Second>::new(1.) * (dt.s() * READ_A_SECOND);
        while self.owed.value() >= 1. && self.read < BINS {
            self.owed = self.owed - Q::new(1.);
            self.read += 1;
            let k = BINS - self.read;
            let response = self.bands.get(k).map(|b| self.absorbed(b.wave));
            if let (Some(band), Some(r)) = (self.bands.get_mut(k), response) {
                band.response = r;
            }
        }
    }

    fn observables(&self) -> Vec<Observable> {
        let law = self.peak_law();
        let line = Row::new(NEAR, ONE * self.response(law))
            .against(ONE)
            .row()
            // Not read down to the band's centre yet: no response measured there.
            .waiting_if(!self.read_past(law));
        let mut out = vec![
            line,
            Row::new("probe response", ONE * self.response(self.wave)).row(),
        ];
        if let Some(peak) = self.measured_peak() {
            out.push(Row::new("band centre", peak).against(law).row());
        }
        out
    }

    /// The spectrometer: a glowing source, its beam through the sample cell (the stretching
    /// bond inside as the model steps it, each atom's move drawn eight times as far) to the
    /// detector, the beam after the cell as bright as what the band lets through at the
    /// probe; below, the chart: the absorption the model has gathered at every wavenumber,
    /// high wavenumbers on the left as a spectrum is read, the pen at the probe.
    fn draw(&self, stage: &mut Stage) {
        use crate::kit::{Beam, glass, glow_path, light, pen, shade};
        let y = 0.24;
        // The source: a coil glowing hot.
        stage.rect([0.06, y - 0.06], [0.16, y + 0.06], 0.01, ink::WALL, 1., 0.);
        for k in 0..5 {
            let x = 0.08 + 0.015 * k as f32;
            stage.line(
                [x, y - 0.035],
                [x + 0.012, y + 0.035],
                0.003,
                ink::HOT,
                1.,
                0.9,
            );
        }
        let through = self.transmitted(self.wave) as f32;
        Beam {
            from: [0.16, y],
            to: [0.5, y],
            width: 0.012,
            strength: 0.9,
            color: ink::HOT,
        }
        .draw(stage);
        Beam {
            from: [0.82, y],
            to: [1.36, y],
            width: 0.012,
            strength: 0.9 * through,
            color: ink::HOT,
        }
        .draw(stage);
        // The cell, and the bond in it.
        glass(stage, [0.5, y - 0.11], [0.82, y + 0.11]);
        let (a, b) = match self.bond.s.y.as_slice() {
            [a, _, b, _] if self.vibration => (*a, *b - BOND_LENGTH),
            _ => (0., 0.),
        };
        let pa = [0.6 + 0.0035 * 8. * a as f32 * 0.25, y];
        let pb = [0.72 + 0.0035 * 8. * b as f32 * 0.25, y];
        crate::phys::draw_spring(stage, pa, pb, 7, 0.016);
        crate::kit::ball(stage, pa, 0.03, ink::COOL, 0.);
        crate::kit::ball(stage, pb, 0.036, ink::GOLD, 0.);
        // The detector.
        stage.rect(
            [1.36, y - 0.07],
            [1.5, y + 0.07],
            0.012,
            shade(ink::MUTED, 0.6),
            1.,
            0.,
        );
        stage.disc(
            [1.37, y],
            0.018,
            light(ink::HOT, 0.2),
            0.3 + 0.7 * through,
            0.6 * through,
        );
        stage.tag([0.11, y + 0.11], "source", ink::MUTED, Anchor::Middle);
        stage.tag([0.66, y + 0.15], "sample", ink::MUTED, Anchor::Middle);
        stage.tag([1.43, y + 0.11], "detector", ink::MUTED, Anchor::Middle);
        stage.tag(
            [1.43, y - 0.1],
            format!("{} % through", crate::short(through * 100.)),
            ink::INK,
            Anchor::Middle,
        );
        // The chart.
        let (x0, x1, top, bottom) = (0.12f32, 1.5f32, 0.52f32, 0.86f32);
        stage.rect([x0, top], [x1, bottom], 0.006, [0.9, 0.9, 0.86], 0.92, 0.);
        for k in 0..=6 {
            let w = 500. + 500. * f64::from(k);
            let x = Self::chart_x(w, x0, x1);
            stage.line([x, top], [x, bottom], pen::HAIR, [0.6, 0.65, 0.7], 0.6, 0.);
            stage.tag(
                [x, bottom + 0.035],
                crate::short(w),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        let trace: Vec<[f32; 2]> = self
            .bands
            .iter()
            .skip(BINS - self.read.min(BINS))
            .map(|band| {
                let t = (1. - ABSORB * band.response.value().clamp(0., 1.)) as f32;
                [
                    Self::chart_x(band.wave.value(), x0, x1),
                    bottom - (bottom - top) * (0.08 + 0.86 * t),
                ]
            })
            .collect();
        glow_path(stage, &trace, pen::FINE, [0.1, 0.25, 0.65], 1.);
        let px = Self::chart_x(self.wave.value(), x0, x1);
        let py = bottom - (bottom - top) * (0.08 + 0.86 * through);
        stage.line([px, top], [px, bottom], pen::HAIR, ink::HOT, 0.8, 0.);
        stage.disc([px, py], 0.008, ink::HOT, 1., 0.5);
        stage.tag(
            [x1, top - 0.02],
            "wavenumber, cm⁻¹",
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [x0, top - 0.02],
            "light through, relative",
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [1.54, 0.07],
            format!("probe {} cm⁻¹", crate::short(self.wave.value())),
            ink::INK,
            Anchor::End,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("wavenumber", SCAN.param.min(), SCAN.param.max())
                .of::<crate::units::Wavenumber>(),
            y: Axis::new("relative IR response", 0., 1.12),
            series: vec![
                Series::law(
                    "harmonic band",
                    SCAN.param.min(),
                    SCAN.param.max(),
                    BINS,
                    |wave| self.band_law(wave),
                ),
                Series::theory("probe", Trace::Rule, vec![[self.wave.value(), 0.]]),
                Series::measured(
                    "dipole signal",
                    Trace::Line,
                    self.bands
                        .iter()
                        .skip(BINS - self.read.min(BINS))
                        .map(|b| [b.wave.value(), b.response.value()])
                        .collect(),
                    ink::GREEN,
                ),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.12..=1.5).contains(&x) && (0.52..=0.86).contains(&y))
            .then(|| (0, SCAN.param.at(((1.5 - x) / 1.38) as f64)))
    }

    fn poke(&mut self) {
        self.bond
            .set(&[FIRST_MASS.value(), self.mass.value(), STIFFNESS.value()]);
        self.bond.poke();
        (self.read, self.owed) = (0, Q::new(0.));
        self.bands = (0..BINS)
            .map(|i| Band {
                wave: Q::<Wavenumber>::new(1.) * SCAN.param.at(i as f64 / (BINS - 1) as f64),
                response: ONE * 0.,
            })
            .collect();
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("bond-vibration", &self.bond)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.66, 0.24])]
    }
    crate::inside!(switch: bond);
    fn changed_inside(&mut self, _: usize, _: &[usize], _: crate::Change<'_>) {
        self.poke();
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("ir-wavenumber"),
    params: PARAMS,
    switches: &[
        Switch::part("bond vibration", "bond-vibration", &[NEAR]).after(4.),
        Switch::term("changing dipole", &[NEAR]).after(4.),
    ],
    inside: &[crate::Inside::new("bond-vibration", 0, &[NEAR]).after(4.)],
    poke: Some("Sample stretch again"),
    ..super::spine::lens_of("ir-band", "4D", |_| Box::new(Ir::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increased_isotope_mass_shifts_the_measured_peak_down() {
        let mut m = Ir::new();
        let mut frequencies = Vec::new();
        for mass in [13., 17.] {
            m.set(&[1760., mass]);
            for _ in 0..200 {
                m.step(crate::dt!(1. / 60.));
            }
            frequencies.push(m.measured_peak().map_or(f64::NAN, |w| w.value()));
        }
        let [light, heavy] = frequencies[..] else {
            panic!("expected two peaks")
        };
        let ratio = ((1f64 / 11. + 1. / 17.) / (1. / 11. + 1. / 13.)).sqrt();
        assert!((heavy / light - ratio).abs() < 0.003, "{light} {heavy}");
        assert!((light - 1968.).abs() < 10., "{light}");
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_chart_is_the_gathered_band_and_the_beam_what_it_lets_through() {
        let mut m = Ir::new();
        for _ in 0..70 {
            m.step(crate::dt!(0.05));
        }
        m.set(&[m.peak_law().value(), MASS.start().value()]);
        // Through the cell at the band's centre: all but the band's share of the light.
        let through = m.transmitted(m.wave);
        assert!((through - (1. - ABSORB * m.response(m.wave).clamp(0., 1.))).abs() < 1e-12);
        assert!(through < m.transmitted(SCAN.min()) - 0.3, "{through}");
        // High wavenumbers on the left.
        let (lo, hi) = (SCAN.param.min(), SCAN.param.max());
        assert!(Ir::chart_x(hi, 0.1, 1.5) < Ir::chart_x(lo, 0.1, 1.5));
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let pct = format!("{} % through", crate::short(through * 100.));
        assert!(stage.tags.iter().any(|t| t.text == pct), "{pct}");
    }
}
