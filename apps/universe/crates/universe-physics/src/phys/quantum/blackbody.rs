//! A glowing cavity, its light measured wavelength by wavelength as a spectrometer sweeps.
//! Each wave in the cavity holds whole quanta of hf, as many as the Boltzmann factor allows:
//! its mean energy is a geometric series summed, hf/(e^(hf/kT) − 1), not kT. The light peaks
//! where Wien's law says and carries σT⁴ in all; without the quanta every short wave would
//! hold kT and the light would grow without end toward the violet.

use crate::kit::{self, Graph};
use crate::law::Law;
use crate::math::calculus::{least_on, to_infinity};
use crate::math::number::{power_of, real_power};
use crate::math::series::{geometric_sum, power_sum};
use crate::phys::constants::{
    BOLTZMANN, LIGHT, PERMEABILITY, PERMITTIVITY, PLANCK, STEFAN_BOLTZMANN,
};
use crate::phys::magnetism::light_speed_of;
use crate::phys::thermal::{boltzmann, radiated};
use crate::units::*;
use crate::{
    Anchor, Axis, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Switch, Trace, ink,
};

/// The cavity's temperature.
const TEMPERATURE: Slider<Kelvin> = Slider::new(0, Range::new("temperature", 2000., 8000., 5000.));

pub const BLACKBODY_PARAMS: &[Param] = &[TEMPERATURE.param];

/// The spectrometer's range and its steps.
const SHORTEST: f64 = 50.;
const LONGEST: f64 = 30_000.;
const STEPS: usize = 600;
/// Wien's constant, m·K (CODATA 2018), for the law the peak is measured against.
const WIEN: f64 = 2.897_771_955e-3;

static LAW: Law = Law::new("blackbody");

/// Planck's quantum, as a law called: the energy hf of one quantum of light of frequency `f`.
pub fn quantum(f: Q<Hertz>) -> Q<Joule> {
    LAW.gives((PLANCK * f).to())
}

/// A wave's mean energy at temperature `t`: the quanta 0, hf, 2hf, … each weighed by its
/// Boltzmann factor, each quantum more e^(−hf/kT) times as likely, so the chance of at least n
/// quanta is rⁿ, r = e^(−hf/kT), and the mean count r + r² + … a geometric series summed (or
/// kT, the share of each wave without quanta). The wave's frequency is light's speed, the wave of fields', over its wavelength.
pub fn planck_mean_energy(lambda: Q<Nanometre>, t: Q<Kelvin>, quanta: bool) -> Q<Joule> {
    let kt: Q<Joule> = (BOLTZMANN * t).to();
    if !quanta {
        return kt;
    }
    let c = light_speed_of(PERMEABILITY, PERMITTIVITY);
    let hf = quantum((c / lambda).to::<Hertz>());
    if hf.value() / kt.value().max(1e-300) > 700. {
        return Q::new(0.);
    }
    // A chance, never past one.
    let r = boltzmann(hf.value(), kt.value()).min(1. - 1e-12);
    // On average as many quanta as the chances of holding at least one, two, three, … added:
    // r + r² + r³ + …, the geometric series less its first term.
    hf * (geometric_sum(r) - 1.)
}

/// The quanta a wave of wavelength `lambda` holds on average at `t`, r + r² + … summed term by
/// term to the 40th as a power series in r = e^(−hf/kT) (its own law); and, apart, Planck's
/// 1/(e^(hf/kT) − 1).
fn mean_quanta_by_terms(lambda: Q<Nanometre>, t: Q<Kelvin>) -> (f64, f64) {
    let kt: Q<Joule> = (BOLTZMANN * t).to();
    let c = light_speed_of(PERMEABILITY, PERMITTIVITY);
    let hf = quantum((c / lambda).to::<Hertz>());
    let r = boltzmann(hf.value(), kt.value());
    let ones: Vec<f64> = (0..40).map(|n| if n == 0 { 0. } else { 1. }).collect();
    let x = PLANCK.value() * LIGHT.value()
        / (lambda.to::<Metre>().value() * BOLTZMANN.value() * t.value());
    (power_sum(&ones, r), 1. / x.exp_m1())
}

/// The power a square metre of the cavity's opening gives out a nanometre of wavelength:
/// (2πc/λ⁴) times the mean energy of a wave, W/m² a nm.
pub fn planck_exitance(lambda: Q<Nanometre>, t: Q<Kelvin>, quanta: bool) -> f64 {
    let l = lambda.to::<Metre>().value();
    2. * std::f64::consts::PI * LIGHT.value() / power_of(l, 4)
        * planck_mean_energy(lambda, t, quanta).value()
        * 1e-9
}

/// The wavelength of the `i`th step of the sweep (evenly in the logarithm).
fn wavelength(i: usize) -> Q<Nanometre> {
    let f = i as f64 / (STEPS - 1) as f64;
    Q::<Nanometre>::new(SHORTEST) * real_power(LONGEST / SHORTEST, f)
}

/// A watt a square metre: what the sweep's sum, in W/m² a nm times nm, is in.
const WATT_M2: Q<WattPerSquareMetre> = Q::new(1.);

pub struct Blackbody {
    pub t: Q<Kelvin>,
    pub quanta: bool,
    /// Measured so far: (wavelength, W/m² a nm).
    measured: Vec<(Q<Nanometre>, f64)>,
    /// The last whole sweep's brightest wavelength and power out.
    pub last: Option<(Q<Nanometre>, Q<WattPerSquareMetre>)>,
    /// Planck's light at this temperature summed over every wavelength (an improper
    /// integral), a share of σT⁴.
    pub summed: Option<Q<Pure>>,
    /// Where Planck's curve at this temperature turns, its brightest wavelength found by the
    /// extrema's own law (the least of its negative).
    pub turns: Option<Q<Nanometre>>,
}

impl Blackbody {
    pub(crate) fn new() -> Self {
        Self {
            t: TEMPERATURE.start(),
            quanta: true,
            measured: Vec::new(),
            last: None,
            summed: None,
            turns: None,
        }
    }
    /// One step of the sweep; at its end the results are kept and it starts again.
    fn sweep(&mut self) {
        if self.done() {
            self.measured.clear();
        }
        let l = wavelength(self.measured.len());
        self.measured
            .push((l, planck_exitance(l, self.t, self.quanta)));
        if self.done() {
            self.last = self.peak().map(|p| (p, self.power()));
        }
    }
    /// Planck's light at this temperature summed over every wavelength, a share of σT⁴: out to
    /// every wavelength in steps of Wien's peak (from a twentieth of it, where the light is a
    /// few parts in 10⁴³), W/m² a nm times nm.
    fn sum_all(&mut self) {
        let (t, quanta) = (self.t, self.quanta);
        let peak = wien_peak(t);
        let all = to_infinity(
            |u| planck_exitance(peak * u, t, quanta) * peak.value(),
            0.05,
        );
        self.summed = Some(Q::<Pure>::new(1.) * (all / radiated(t.value())));
        let nm = least_on(
            |l| -planck_exitance(Q::<Nanometre>::new(1.) * l, t, quanta),
            SHORTEST,
            LONGEST,
            600,
        );
        self.turns = Some(Q::<Nanometre>::new(1.) * nm);
    }
    fn fresh(&mut self) {
        self.measured.clear();
        self.last = None;
        self.summed = None;
        self.turns = None;
    }
    pub fn done(&self) -> bool {
        self.measured.len() >= STEPS
    }
    /// The brightest wavelength measured, refined by the parabola through it and its two
    /// neighbours (in the logarithm of the wavelength: the sweep's steps are even there, so a
    /// shift of a step's share is that power of the sweep's whole stretch).
    pub fn peak(&self) -> Option<Q<Nanometre>> {
        let (i, _) = self
            .measured
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.1.total_cmp(&b.1.1))?;
        let (Some(a), Some(b), Some(c)) = (
            self.measured.get(i.wrapping_sub(1)),
            self.measured.get(i),
            self.measured.get(i + 1),
        ) else {
            return self.measured.get(i).map(|m| m.0);
        };
        let (y0, y1, y2) = (a.1, b.1, c.1);
        let den = y0 - 2. * y1 + y2;
        let shift = if den.abs() > 0. {
            0.5 * (y0 - y2) / den
        } else {
            0.
        };
        Some(b.0 * real_power(LONGEST / SHORTEST, shift / (STEPS - 1) as f64))
    }
    /// The power out, all wavelengths measured: the sum of the planck_exitance over the sweep, by
    /// the trapezium rule.
    pub fn power(&self) -> Q<WattPerSquareMetre> {
        WATT_M2
            * self
                .measured
                .windows(2)
                .map(|w| match w {
                    [a, b] => 0.5 * (a.1 + b.1) * (b.0.value() - a.0.value()),
                    _ => 0.,
                })
                .sum::<f64>()
    }
}

/// Wien's law, apart: λ_peak = b/T.
pub fn wien_peak(t: Q<Kelvin>) -> Q<Nanometre> {
    (Q::<Metre>::new(WIEN) / t.value()).to()
}

/// The Stefan–Boltzmann law, apart: σT⁴.
pub fn stefan_power(t: Q<Kelvin>) -> Q<WattPerSquareMetre> {
    (STEFAN_BOLTZMANN * (t * t) * (t * t)).to()
}

impl Model for Blackbody {
    fn set(&mut self, values: &[f64]) {
        let t = TEMPERATURE.read(values);
        if t != self.t {
            self.t = t;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.quanta {
            self.quanta = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if self.summed.is_none() {
            self.sum_all();
        }
        // The whole sweep in about four seconds, then again.
        // A frame of no time sweeps no wavelength.
        let n = (dt.at_most(0.1).s() * STEPS as f64 / 4.).ceil() as usize;
        for _ in 0..n {
            self.sweep();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![Row::new("temperature", self.t).row()];
        if let Some((peak, power)) = self.last {
            out.insert(
                0,
                Row::new("brightest wavelength", peak)
                    .against(wien_peak(self.t))
                    .row(),
            );
            out.insert(
                1,
                Row::new("power out, all wavelengths", power)
                    .against(stefan_power(self.t))
                    .row(),
            );
        }
        if let Some(at) = self.turns.filter(|_| self.quanta) {
            out.push(
                Row::new("where Planck's curve turns", at)
                    .against(wien_peak(self.t))
                    .row(),
            );
        }
        if self.quanta {
            let (held, law) = mean_quanta_by_terms(wien_peak(self.t), self.t);
            out.push(
                Row::new(
                    "quanta a wave holds at the peak, term by term",
                    Q::<Pure>::new(1.) * held,
                )
                .against(Q::<Pure>::new(1.) * law)
                .row(),
            );
        }
        if let Some(share) = self.summed {
            out.push(
                Row::new("Planck's light to every wavelength, a share of σT⁴", share)
                    .against(Q::new(1.))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The spectrum measured so far, on the wavelength's logarithm, each point coloured as
        // the eye sees it (dim past what it sees), to the scale of Planck's peak at the
        // hottest setting; the spectrometer's place; the peak when found.
        let top = planck_exitance(wien_peak(TEMPERATURE.max()), TEMPERATURE.max(), true);
        let x = |l: Q<Nanometre>| {
            0.12 + 1.3 * ((l.value() / SHORTEST).ln() / (LONGEST / SHORTEST).ln()) as f32
        };
        let y = |e: f64| 0.88 - 0.72 * (e / top).min(1.25) as f32;
        stage.line(
            [0.12, 0.88],
            [1.42, 0.88],
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
        for nm in [Q::<Nanometre>::new(100.), Q::new(1000.), Q::new(10_000.)] {
            let at = x(nm);
            stage.line([at, 0.88], [at, 0.9], kit::pen::HAIR, ink::MUTED, 0.8, 0.);
            stage.tag(
                [at, 0.94],
                format!("{} nm", crate::short(nm.value())),
                ink::MUTED,
                Anchor::Middle,
            );
        }
        for w in self.measured.windows(2) {
            if let [a, b] = w {
                let c = if (380. ..=750.).contains(&a.0.value()) {
                    crate::phys::wavelength_color(a.0.value())
                } else {
                    ink::DIM
                };
                stage.line(
                    [x(a.0), y(a.1)],
                    [x(b.0), y(b.1)],
                    kit::pen::LINE,
                    c,
                    1.,
                    0.3,
                );
            }
        }
        if let Some(last) = self.measured.last() {
            stage.line(
                [x(last.0), 0.12],
                [x(last.0), 0.88],
                kit::pen::HAIR,
                ink::GOLD,
                0.6,
                0.,
            );
        }
        if let Some((p, _)) = self.last {
            stage.tag(
                [x(p), 0.1],
                format!("brightest {} nm", crate::short(p.value())),
                ink::GOLD,
                Anchor::Middle,
            );
        }
        stage.tag(
            [0.06, 0.05],
            format!(
                "a cavity at {} K{}",
                crate::short(self.t.value()),
                if self.quanta {
                    ""
                } else {
                    ": every wave holds kT"
                }
            ),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The brightest wavelength against the temperature: Wien's law.
        Graph::<Kelvin, Nanometre>::new(
            Axis::new("temperature", 2000., 8000.),
            Axis::new("brightest wavelength", 0., 1600.),
        )
        .law(wien_peak)
        .measured(
            "measured",
            Trace::Dots,
            self.last.map(|(p, _)| (self.t, p)),
            ink::COOL,
        )
        .done()
    }
    fn poke(&mut self) {
        self.fresh();
    }
}

pub const BLACKBODY: crate::Lens = crate::Lens {
    scale: Some(-6),
    formula: Some("planck"),
    params: BLACKBODY_PARAMS,
    switches: &[Switch::term(
        "energy in quanta",
        &["brightest wavelength", "power out, all wavelengths"],
    )],
    poke: Some("Measure again"),
    ..crate::phys::spine::lens_of("blackbody", "4E", |_| Box::new(Blackbody::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of no time sweeps no wavelength more.
    #[test]
    fn a_frame_of_no_time_sweeps_nothing() {
        let mut b = Blackbody::new();
        b.step(crate::dt!(1. / 60.));
        let n = b.measured.len();
        b.step(crate::dt!(0.));
        assert_eq!(b.measured.len(), n);
    }

    /// What it holds and is made of is read: a part held but never read is no part. Every lens
    /// it holds is in what it is built from, and changing a held lens moves its rows.
    #[test]
    fn what_it_holds_is_read() {
        let mut b = Blackbody::new();
        for _ in 0..600 {
            b.step(crate::dt!(1. / 60.));
        }
        let held: Vec<&str> = b.parts().iter().map(|(k, _)| *k).collect();
        assert!(
            held.iter().all(|k| BLACKBODY.built_from.contains(k)),
            "it holds only what it is built from"
        );
        let mut other = Blackbody::new();
        for _ in 0..600 {
            other.step(crate::dt!(1. / 60.));
        }
        if let Some(p) = other.parts().first().map(|(k, _)| *k) {
            // The held lens set elsewhere: if it is read, the rows move.
            crate::change_inside(&mut other, &[0], crate::Change::Set(&[0.2, 3.]));
            for _ in 0..60 {
                other.step(crate::dt!(1. / 60.));
                b.step(crate::dt!(1. / 60.));
            }
            assert_ne!(other.observables(), b.observables(), "{p} is not read");
        }
    }

    fn swept(t: f64, quanta: bool) -> Blackbody {
        let mut b = Blackbody::new();
        b.set(&[t]);
        b.switch(0, quanta);
        for _ in 0..400 {
            b.step(crate::dt!(1. / 60.));
        }
        b
    }

    #[test]
    fn the_light_peaks_by_wiens_law_and_carries_sigma_t_to_the_fourth() {
        for t in [2000., 5000., 8000.] {
            let b = swept(t, true);
            assert!(b.last.is_some());
            // Closed forms apart: λ = 2.8978e-3/T m; σT⁴, σ = 5.670374e-8.
            let peak = b.last.map_or(0., |l| l.0.value());
            assert!((peak / (2.897_77e6 / t) - 1.).abs() < 0.005, "{t}: {peak}");
            let p = b.last.map_or(0., |l| l.1.value());
            let law = 5.670_374e-8 * t.powi(4);
            assert!((p / law - 1.).abs() < 0.02, "{t}: {p} {law}");
        }
        // The series summed is Planck's x/(eˣ − 1) of kT.
        let (l, t) = (Q::<Nanometre>::new(1000.), Q::<Kelvin>::new(5000.));
        let x: f64 = 6.626_070_15e-34 * 299_792_458. / 1e-6 / (1.380_649e-23 * 5000.);
        let planck = 1.380_649e-23 * 5000. * x / (x.exp() - 1.);
        assert!((planck_mean_energy(l, t, true).value() / planck - 1.).abs() < 1e-9);
    }

    #[test]
    fn without_quanta_the_light_grows_toward_the_violet() {
        let b = swept(5000., false);
        let off = |name: &str| {
            b.observables()
                .iter()
                .find(|o| o.name() == name)
                .and_then(|o| o.off())
                .unwrap_or(0.)
        };
        assert!(off("brightest wavelength") > 0.5);
        assert!(off("power out, all wavelengths") > 0.5);
    }
}
