//! A bond's energy from its well. The two atoms sit at the bottom of a well (Morse's shape,
//! as deep as the bond holds and as stiff at the bottom as the bond rings): pulled apart, the
//! energy put in against the bond's pull is potential energy's own law, summed stretch by
//! stretch until the atoms are free. They never sat still at the bottom: the bond rings (its
//! own model, held), and even at its lowest it keeps half a photon of its ringing (line
//! spectra's own law), so the energy that breaks it, D₀, is the well's depth less that.

use super::bond_vibration::BondVibration;
use crate::kit;
use crate::math::functions::exp;
use crate::math::number::square_root_of;
use crate::phys::atoms::line_photon;
use crate::phys::constants::{LIGHT, PLANCK};
use crate::phys::energy::kept_along;
use crate::units::*;
use crate::{
    AVOGADRO, Anchor, Axis, Inside, Lens, Model, Observable, Param, Plot, Range, Row, Series,
    Slider, Stage, Trace, ink,
};
use std::f64::consts::TAU;

const DEPTH: Slider<KilojoulePerMole> =
    Slider::new(0, Range::new("the well's depth", 200., 1000., 445.));
const STIFFNESS: Slider<NewtonPerMetre> =
    Slider::new(1, Range::new("stiffness at the bottom", 100., 2000., 516.));
const FIRST: Slider<Dalton> = Slider::new(2, Range::new("first atom", 1., 40., 35.));
const SECOND: Slider<Dalton> = Slider::new(3, Range::new("second atom", 1., 40., 1.));
const PARAMS: &[Param] = &[DEPTH.param, STIFFNESS.param, FIRST.param, SECOND.param];
/// The bond's length at rest.
const REST: Q<Picometre> = Q::new(127.);
/// How far the pull goes past the bottom, in the well's own lengths 1/a: the well has risen
/// to within e^(−9) of its top.
const REACH: f64 = 9.;
/// How long the pull takes, and the stretches it is summed over.
const PULL_TIME: Q<Second> = Q::new(4.);
const STRETCHES: usize = 400;
const PUT_IN: &str = "energy put in to pull them apart";
const ZERO_POINT: &str = "energy kept at the bottom, ½hν";
const BREAKS: &str = "energy that breaks the bond, D₀";
const KJ_MOL: Q<KilojoulePerMole> = Q::new(1.);
const NM: Q<Nanometre> = Q::new(1.);
const PM: Q<Picometre> = Q::new(1.);

/// An energy a molecule has, as a mole of them has it.
fn molar(e: Q<Joule>) -> Q<KilojoulePerMole> {
    KJ_MOL * (e.value() * AVOGADRO / 1e3)
}
/// A mole's energy, as one molecule has it.
fn each(e: Q<KilojoulePerMole>) -> f64 {
    e.value() * 1e3 / AVOGADRO
}

struct Bond {
    depth: Q<KilojoulePerMole>,
    stiff: Q<NewtonPerMetre>,
    ring: BondVibration,
    /// How far the pull has gone, as a share of it, and the energy put in so far, J.
    pulled: usize,
    owed: Q<Second>,
    put_in: Q<Joule>,
}

impl Bond {
    fn new() -> Self {
        let mut m = Self {
            depth: DEPTH.start(),
            stiff: STIFFNESS.start(),
            ring: BondVibration::new(),
            pulled: 0,
            owed: Q::new(0.),
            put_in: Q::new(0.),
        };
        m.ring.set(&[
            FIRST.start().value(),
            SECOND.start().value(),
            STIFFNESS.start().value(),
        ]);
        m
    }

    /// The well's width: Morse's a, from its depth and its stiffness at the bottom,
    /// k = 2a²D, per metre.
    fn a(&self) -> f64 {
        square_root_of(self.stiff.value() / (2. * each(self.depth)))
    }

    /// The bond's pull back at `x` metres past the bottom, newtons: Morse's well's slope.
    fn pull(&self, x: f64) -> f64 {
        let (d, a) = (each(self.depth), self.a());
        let e = exp(-a * x);
        -2. * a * d * (1. - e) * e
    }

    /// How far past the bottom the pull has gone, metres.
    fn stretch(&self, pulled: usize) -> f64 {
        REACH / self.a() * pulled as f64 / STRETCHES as f64
    }

    /// The energy the bond keeps at the bottom of its well: half a photon of its ringing,
    /// line spectra's own law at the wavelength of light that rings as it does.
    fn zero_point(&self) -> Q<Joule> {
        let turns = self.ring.own_rate().value() / TAU;
        line_photon(NM * (LIGHT.value() / turns * 1e9)) * 0.5
    }

    /// The pull's whole energy, once the atoms are apart.
    fn apart(&self) -> Option<Q<Joule>> {
        (self.pulled >= STRETCHES).then_some(self.put_in)
    }
}

/// The energy the pull puts in, apart: Morse's D(1 − e^(−a·reach))².
fn put_in_law(depth: Q<KilojoulePerMole>) -> Q<KilojoulePerMole> {
    depth * (1. - (-REACH).exp()).powi(2)
}

/// Half a photon of the bond's ringing, apart: ½h·√(k/μ)/2π.
fn zero_point_law(stiff: Q<NewtonPerMetre>, m1: Q<Dalton>, m2: Q<Dalton>) -> Q<KilojoulePerMole> {
    let mu = (m1 * m2 / (m1 + m2))
        .to::<Dalton>()
        .to::<Kilogram>()
        .value();
    let nu = (stiff.value() / mu).sqrt() / TAU;
    molar(Q::<Joule>::new(1.) * (0.5 * PLANCK.value() * nu))
}

impl Model for Bond {
    fn set(&mut self, values: &[f64]) {
        let (depth, stiff) = (DEPTH.read(values), STIFFNESS.read(values));
        self.ring.set(&[
            FIRST.read(values).value(),
            SECOND.read(values).value(),
            stiff.value(),
        ]);
        if (depth, stiff) != (self.depth, self.stiff) {
            (self.depth, self.stiff) = (depth, stiff);
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.ring.step(dt);
        let per = PULL_TIME / STRETCHES as f64;
        self.owed = self.owed + Q::<Second>::new(1.) * dt.at_most(0.1).s();
        while self.owed >= per && self.pulled < STRETCHES {
            self.owed = self.owed - per;
            let (from, to) = (self.stretch(self.pulled), self.stretch(self.pulled + 1));
            // Against the pull: the energy kept along the stretch.
            self.put_in =
                self.put_in + Q::<Joule>::new(1.) * kept_along(|x| self.pull(x), from, to);
            self.pulled += 1;
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (m1, m2) = (self.masses().0, self.masses().1);
        let zero = molar(self.zero_point());
        let zero_law = zero_point_law(self.stiff, m1, m2);
        let mut out = vec![Row::new(ZERO_POINT, zero).against(zero_law).row()];
        if let Some(put) = self.apart() {
            let put = molar(put);
            let law = put_in_law(self.depth);
            out.insert(0, Row::new(PUT_IN, put).against(law).row());
            out.push(Row::new(BREAKS, put - zero).against(law - zero_law).row());
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The well: its energy across the stretch from the bottom, the floor at −D, the level
        // the bond keeps at the bottom, the pull's place now, the atoms above.
        let (x0, x1, y0, y1) = (0.12_f32, 1.0_f32, 0.12_f32, 0.88_f32);
        let reach = self.stretch(STRETCHES);
        let d = self.depth.value();
        let well = |x: f64| -> f64 {
            let e = exp(-self.a() * x);
            d * ((1. - e).powi(2) - 1.)
        };
        let px = |x: f64| x0 + 0.08 + (x1 - x0 - 0.08) * (x / reach) as f32;
        let py = |u: f64| y0 + (y1 - y0) * (-u / (d * 1.1)) as f32;
        let curve: Vec<[f32; 2]> = (0..=120)
            .map(|i| {
                let x = reach * (f64::from(i) / 120. * 1.05 - 0.05);
                let u = if x < 0. {
                    well(x).min(d * 0.1)
                } else {
                    well(x)
                };
                [px(x), py(u)]
            })
            .collect();
        stage.path(&curve, kit::pen::LINE, ink::INK, 0.9, 0.);
        stage.line(
            [x0, py(0.)],
            [x1, py(0.)],
            kit::pen::HAIR,
            ink::DIM,
            0.8,
            0.,
        );
        let zero = molar(self.zero_point()).value();
        stage.line(
            [px(-0.02 * reach), py(-d + zero)],
            [px(0.1 * reach), py(-d + zero)],
            kit::pen::LINE,
            ink::GOLD,
            0.9,
            0.4,
        );
        stage.tag(
            [px(0.11 * reach), py(-d + zero)],
            format!("½hν {zero} kJ/mol", zero = crate::short(zero)),
            ink::GOLD,
            Anchor::Start,
        );
        let now = self.stretch(self.pulled);
        stage.disc([px(now), py(well(now))], 0.012, ink::HOT, 1., 0.8);
        stage.tag(
            [x0, py(-d) + 0.04],
            format!("−{d} kJ/mol", d = crate::short(d)),
            ink::MUTED,
            Anchor::Start,
        );
        // The two atoms, the second pulled away, the bond ringing between them.
        let ring = self.ring.stretched() as f32 * 0.002;
        let gap = 0.1 + (now / reach) as f32 * 0.4 + ring;
        let (m1, m2) = self.masses();
        let size = |m: Q<Dalton>| 0.02 + 0.01 * (m.value() as f32).cbrt();
        stage.disc([1.12, 0.5], size(m1), ink::COOL, 1., 0.5);
        stage.disc([1.12 + gap.min(0.4), 0.5], size(m2), ink::WARM, 1., 0.5);
        if self.pulled < STRETCHES {
            crate::phys::draw_spring(stage, [1.12, 0.5], [1.12 + gap.min(0.4), 0.5], 6, 0.015);
        }
        stage.tag(
            [1.3, 0.32],
            format!("put in {} kJ/mol", crate::short(molar(self.put_in).value())),
            ink::HOT,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let d = self.depth.value();
        let a = self.a();
        let reach = self.stretch(STRETCHES);
        let to_pm = PM.to::<Metre>().value();
        let done: Vec<[f64; 2]> = (0..=self.pulled.min(STRETCHES))
            .step_by(10)
            .map(|i| {
                let x = self.stretch(i);
                let e = (-a * x).exp();
                [
                    (REST.value() * to_pm + x) / to_pm,
                    d * ((1. - e).powi(2) - 1.),
                ]
            })
            .collect();
        Plot {
            x: Axis::new(
                "distance between the atoms",
                REST.value() * 0.9,
                REST.value() + reach / to_pm,
            )
            .of::<Picometre>(),
            y: Axis::new("energy", -d * 1.1, d * 0.1).of::<KilojoulePerMole>(),
            series: vec![
                Series::law(
                    "Morse's well",
                    REST.value(),
                    REST.value() + reach / to_pm,
                    200,
                    move |r| {
                        let e = (-a * (r - REST.value()) * to_pm).exp();
                        d * ((1. - e).powi(2) - 1.)
                    },
                ),
                Series::measured("pulled so far", Trace::Dots, done, ink::HOT),
            ],
        }
    }
    fn poke(&mut self) {
        (self.pulled, self.owed, self.put_in) = (0, Q::new(0.), Q::new(0.));
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.2, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("bond-vibration", &self.ring)]
    }
    crate::inside!(ring);
}

impl Bond {
    /// The two atoms' masses, as the ringing bond holds them.
    fn masses(&self) -> (Q<Dalton>, Q<Dalton>) {
        self.ring.masses()
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("bond-energy"),
    params: PARAMS,
    inside: &[Inside::new("bond-vibration", 0, &[ZERO_POINT]).after(6.)],
    poke: Some("Pull them apart again"),
    ..super::spine::lens_of("bond-enthalpy", "5E", |_| Box::new(Bond::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Pulled all the way, the energy put in is the well's depth (to e^(−9)); the bond keeps
    /// half a photon of its ringing at the bottom, so what breaks it is less, as hydrogen
    /// chloride's 432 kJ/mol is less than its well's 445.
    #[test]
    fn the_energy_that_breaks_a_bond_is_its_depth_less_half_a_photon() {
        let mut m = Bond::new();
        for _ in 0..100 {
            m.step(crate::dt!(0.05));
        }
        let put = m.apart().map_or(f64::NAN, |e| molar(e).value());
        assert!((put - 445.).abs() < 0.5, "{put}");
        let zero = molar(m.zero_point()).value();
        let (m1, m2) = m.masses();
        let law = zero_point_law(m.stiff, m1, m2).value();
        assert!((zero / law - 1.).abs() < 1e-6, "{zero} {law}");
        assert!((put - zero - 427.).abs() < 3., "{}", put - zero);
    }
}
