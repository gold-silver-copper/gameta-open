//! Two atoms joined by a bond: both move, and together they ring as one body of the reduced
//! mass on the same spring, at simple harmonic motion's own rate √(k/μ).

use crate::Switch;
use crate::kit;
use crate::math::{Method, Oscillator, Stepper};
use crate::phys::constants::LIGHT;
use crate::phys::energy::reduced_mass;
use crate::phys::swing_rate;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape,
    Trace, ink,
};
use std::f64::consts::TAU;

/// Two atoms joined by a bond: both move, and together they ring as one body of the
/// reduced mass on the same spring. That one body is the oscillator: its place is the
/// bond's stretch, and the atoms stand about their middle of mass (or, the second held, the
/// first alone moves).
#[derive(Clone)]
pub struct BondVibration {
    /// The two atoms: place, pm, and speed, pm/fs, of each.
    pub s: Stepper,
    /// One body of the reduced mass on the same spring, stepped in femtoseconds.
    pub one: Oscillator,
    m1: Q<Dalton>,
    m2: Q<Dalton>,
    stiff: Q<NewtonPerMetre>,
    both: bool,
    /// When the stretch crossed zero, fs.
    crossings: Vec<f64>,
    last: Q<Picometre>,
    stretch: Tape,
}

const FIRST: Slider<Dalton> = Slider::new(0, Range::new("first atom", 1., 40., 12.));
const SECOND: Slider<Dalton> = Slider::new(1, Range::new("second atom", 1., 40., 16.));
const STIFFNESS: Slider<NewtonPerMetre> = Slider::new(
    2,
    Range::new("bond's stiffness", 100., 2000., 1860.).sym("k"),
);
pub const BOND_PARAMS: &[Param] = &[FIRST.param, SECOND.param, STIFFNESS.param];
/// The bond's length at rest and its stretch at the start, pm.
pub const BOND_LENGTH: f64 = 113.;
pub const PULL: f64 = 6.;
const PM: Q<Picometre> = Q::new(1.);
const FS: Q<Femtosecond> = Q::new(1.);
const HZ: Q<Hertz> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const PER_SECOND: Q<RadianPerSecond> = Q::new(1.);
const PER_METRE: Q<PerMetre> = Q::new(1.);
/// Femtoseconds a second: the oscillator is stepped in femtoseconds.
const FS_A_SECOND: f64 = 1e15;

impl BondVibration {
    pub fn new() -> Self {
        let mut b = Self {
            s: Stepper::new(vec![0.; 4], crate::step!(0.02), Method::Symplectic),
            one: Oscillator::new(PULL, 0.06, crate::step!(0.02)),
            m1: FIRST.start(),
            m2: SECOND.start(),
            stiff: STIFFNESS.start(),
            both: true,
            crossings: Vec::new(),
            last: PM * PULL,
            stretch: Tape::new(500),
        };
        b.again();
        b
    }
    /// The two atoms' masses.
    pub fn masses(&self) -> (Q<Dalton>, Q<Dalton>) {
        (self.m1, self.m2)
    }
    /// The two atoms as one body: their reduced mass, by the centre of mass's own law.
    pub fn reduced(&self) -> Q<Dalton> {
        reduced_mass(self.m1.to(), self.m2.to()).to()
    }
    /// The law, apart: f = (1/2π) √(k/μ), μ = m₁m₂/(m₁ + m₂).
    pub fn law(&self) -> Q<Hertz> {
        let mu: Q<Dalton> = (self.m1 * self.m2 / (self.m1 + self.m2)).to();
        let per = self.stiff.value() / mu.to::<Kilogram>().value();
        HZ * (per.sqrt() / TAU)
    }
    /// The mass that rings as one body: the reduced mass, or the first atom's alone when
    /// the second is held.
    pub fn ringing_mass(&self) -> Q<Dalton> {
        if self.both { self.reduced() } else { self.m1 }
    }
    /// The rate the bond rings at by itself, as the oscillator runs it.
    pub fn own_rate(&self) -> Q<RadianPerSecond> {
        PER_SECOND * (self.one.omega * FS_A_SECOND)
    }
    pub fn again(&mut self) {
        // The bond's rate by simple harmonic motion's own law, √(k/m) of the mass that rings,
        // in turns of a radian a femtosecond.
        let per = self.stiff.value() / self.ringing_mass().to::<Kilogram>().value();
        self.one.omega = swing_rate(per) / FS_A_SECOND;
        // The law's own turning: one body of the reduced mass.
        self.one.rotor.frequency = self.law().value() / FS_A_SECOND;
        self.one.driven = false;
        self.one.restart(PULL);
        self.s.restart(vec![0.; 4]);
        self.s.what = (
            "first atom at",
            crate::units::measure::<crate::units::Picometre>(),
        );
        self.place_atoms();
        self.crossings.clear();
        self.last = PM * PULL;
        self.stretch.clear();
    }
    /// The atoms where the oscillator's stretch puts them: about their middle of mass, or
    /// the first alone moving when the second is held.
    pub fn place_atoms(&mut self) {
        let (x, v) = (self.one.place(), self.one.speed());
        let total = self.m1 + self.m2;
        let (fa, fb) = if self.both {
            ((self.m2 / total).value(), (self.m1 / total).value())
        } else {
            (1., 0.)
        };
        self.s.y = vec![-x * fa, -v * fa, BOND_LENGTH + x * fb, v * fb];
        self.s.t = self.one.s.t;
    }
    pub fn stretched(&self) -> f64 {
        match *self.s.y.as_slice() {
            [a, _, b, _] => b - a - BOND_LENGTH,
            _ => 0.,
        }
    }
    /// Run `dt` femtoseconds.
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, self.one.s.h);
        while left.s() > 1e-12 {
            let h = left.at_most(self.one.s.h.s());
            left -= h;
            let before = self.one.s.t;
            self.one.advance(h);
            self.place_atoms();
            let now = self.stretched();
            let last = self.last.value();
            let t = self.one.s.t;
            if (now > 0.) != (last > 0.) && now != last && t > before {
                let f = last / (last - now);
                self.crossings.push(before + f * (t - before));
            }
            self.last = PM * now;
        }
        self.stretch.push_timed([self.s.t, self.stretched()]);
    }
    /// How fast the stretch turns, from the times it crossed zero.
    pub fn measured(&self) -> Option<Q<Hertz>> {
        let (a, b) = (self.crossings.first()?, self.crossings.last()?);
        let n = self.crossings.len();
        (n >= 3 && b > a).then(|| HZ * ((n - 1) as f64 / (2. * (b - a)) * FS_A_SECOND))
    }
}

/// A frequency as waves a centimetre of light of it, f/c.
fn waves(f: Q<Hertz>) -> Q<Wavenumber> {
    (PER_METRE * (f.value() / LIGHT.value())).to()
}

impl Default for BondVibration {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for BondVibration {
    fn set(&mut self, values: &[f64]) {
        let v = (
            FIRST.read(values),
            SECOND.read(values),
            STIFFNESS.read(values),
        );
        if v != (self.m1, self.m2, self.stiff) {
            (self.m1, self.m2, self.stiff) = v;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.both {
            self.both = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // Twenty femtoseconds a second.
        self.advance(dt.at_most(0.1) * 20.);
        if self.crossings.len() > 60 {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let rings = self.measured().into_iter().flat_map(|f| {
            [
                Row::new("rings at", f.to::<TenThirteenHertz>())
                    .against(self.law().to())
                    .row(),
                Row::new("as waves a centimetre of its light", waves(f))
                    .against(waves(self.law()))
                    .row(),
            ]
        });
        rings
            .chain([
                Row::new("stretch", PM * self.stretched())
                    .against(PM * self.one.rotor.law())
                    .sized(PM * PULL)
                    .row(),
                Row::new(
                    "energy of the vibration, over its start",
                    ONE * self.one.energy_ratio(),
                )
                .against(ONE)
                .row(),
                Row::new("mass that rings, as one body", self.reduced()).row(),
                Row::new("time", FS * self.s.t).row(),
            ])
            .collect()
    }
    fn draw(&self, stage: &mut Stage) {
        // The two atoms on a line, the bond a spring; their moves from rest drawn eight
        // times as far. The mark between them is the middle of their mass.
        let k = 0.004f32;
        let (a, b) = match *self.s.y.as_slice() {
            [a, _, b, _] => (a, b),
            _ => (0., BOND_LENGTH),
        };
        let x = |rest: f64, now: f64| 0.57 + (rest + (now - rest) * 8.) as f32 * k;
        let (xa, xb) = (x(0., a), x(BOND_LENGTH, b));
        let y = 0.42;
        let size = |m: f64| 0.03 + 0.012 * (m as f32).cbrt();
        crate::phys::draw_spring(stage, [xa, y], [xb, y], 9, 0.025);
        stage.disc([xa, y], size(self.m1.value()), ink::COOL, 1., 0.6);
        stage.disc([xb, y], size(self.m2.value()), ink::WARM, 1., 0.6);
        let middle = 0.57 + (BOND_LENGTH * (self.m2 / (self.m1 + self.m2)).value()) as f32 * k;
        if self.both {
            stage.line(
                [middle, y + 0.1],
                [middle, y + 0.14],
                0.002,
                ink::INK,
                0.8,
                0.2,
            );
        }
        stage.tag(
            [xa, y - 0.12],
            format!("{} u", crate::short(self.m1.value())),
            ink::COOL,
            Anchor::Middle,
        );
        stage.tag(
            [xb, y - 0.12],
            format!("{} u", crate::short(self.m2.value())),
            ink::WARM,
            Anchor::Middle,
        );
        // Its stretch, traced.
        let pts = self.stretch.to_vec();
        let t1 = self.s.t;
        let trace: Vec<[f32; 2]> = pts
            .iter()
            .map(|p| {
                [
                    1.45 - 1.3 * ((t1 - p[0]) / 60.).min(1.) as f32,
                    0.78 - 0.012 * p[1] as f32,
                ]
            })
            .collect();
        stage.line([0.15, 0.78], [1.45, 0.78], 0.001, ink::WALL, 1., 0.);
        stage.path(&trace, 0.0025, ink::GOLD, 0.9, 0.4);
        stage.tag(
            [0.15, 0.08],
            "moves drawn eight times as far; below, the bond's stretch",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.stretch.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.s.t.max(t0 + 1.);
        let w = TAU * self.law().value() / FS_A_SECOND;
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Femtosecond>(),
            y: Axis::new("stretch", -PULL * 1.3, PULL * 1.3).of::<crate::units::Picometre>(),
            series: vec![
                Series::measured("the two atoms", Trace::Line, pts, ink::GOLD),
                Series::law("one body of the reduced mass", t0, t1, 300, move |t| {
                    PULL * (w * t).cos()
                }),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.42])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("oscillator", &self.one)]
    }
    crate::inside!(switch: one);
    fn changed_inside(&mut self, _: usize, _: &[usize], _: crate::Change<'_>) {
        self.again();
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.molecule().solid(super::mol3d::view(4.2));
        s.view.yaw = 0.15;
        let (xa, xb) = self.places();
        s.label(
            [xa, 0.45, 0.],
            format!("{} u", crate::short(self.m1.value())),
            ink::INK,
        );
        s.label(
            [xb, 0.45, 0.],
            format!("{} u", crate::short(self.m2.value())),
            ink::INK,
        );
        kit::note(
            &mut s.flat,
            "each atom's move from rest drawn 8 times as far",
        );
        s.flat.tag(
            [1.54, 0.93],
            format!("stretch {} pm", crate::signed(self.stretched())),
            ink::INK,
            Anchor::End,
        );
        s.spots = vec![Some([(xa + xb) / 2., 0.3, 0.])];
        Some(s)
    }
}

/// The scene's lengths a picometre, and how many times as far each atom's move from rest is
/// drawn (as in the flat picture).
const SCENE_PM: f32 = 0.018;
const SHOWN: f64 = 8.;

impl BondVibration {
    /// Each atom's place on the scene's x axis: its rest place plus its move from rest,
    /// drawn `SHOWN` times as far, the bond's middle at the origin.
    pub fn places(&self) -> (f32, f32) {
        let (a, b) = match *self.s.y.as_slice() {
            [a, _, b, _] => (a, b),
            _ => (0., BOND_LENGTH),
        };
        let x = |rest: f64, now: f64| {
            ((rest + (now - rest) * SHOWN - BOND_LENGTH / 2.) as f32) * SCENE_PM
        };
        (x(0., a), x(BOND_LENGTH, b))
    }
    /// The two atoms, as large as their masses' cube roots, joined by the bond as the spring
    /// the model makes it.
    pub fn molecule(&self) -> super::mol3d::Mol {
        use super::mol3d::{Atom, Mol, mat};
        let (xa, xb) = self.places();
        let size = |m: f64| 0.16 * (m as f32 / 12.).cbrt();
        Mol {
            atoms: vec![
                Atom {
                    at: [xa, 0., 0.],
                    radius: size(self.m1.value()),
                    material: mat::CARBON,
                    charge: 0.,
                },
                Atom {
                    at: [xb, 0., 0.],
                    radius: size(self.m2.value()),
                    material: mat::RED,
                    charge: 0.,
                },
            ],
            bonds: vec![(0, 1, 0, 0.045)],
            floor: -60.,
            ..Mol::default()
        }
    }
}

pub const BOND: Lens = Lens {
    scale: Some(-10),
    formula: Some("spring-period"),
    params: BOND_PARAMS,
    switches: &[Switch::term(
        "the second atom free to move",
        &["rings at", "as waves a centimetre of its light", "stretch"],
    )],
    inside: &[crate::Inside::new(
        "oscillator",
        0,
        &["energy of the vibration, over its start"],
    )],
    poke: Some("Stretch it again"),
    ..super::spine::lens_of("bond-vibration", "4D", |_| Box::new(BondVibration::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bond_rings_as_one_body_of_the_reduced_mass() {
        let mut b = BondVibration::new();
        b.advance(crate::dt!(120.));
        let f = b.measured().map_or(f64::NAN, |f| (f / b.law()).value());
        assert!((f - 1.).abs() < 0.005, "{f}");
        // Carbon monoxide's stretch, near 2140 waves a centimetre.
        let w = waves(b.law()).value();
        assert!((w - 2143.).abs() < 5., "{w}");
        assert!((b.stretched() - b.one.place()).abs() < 0.1);
        let mut held = BondVibration::new();
        held.switch(0, false);
        held.advance(crate::dt!(120.));
        let slow = held
            .measured()
            .map_or(f64::NAN, |f| (f / held.law()).value());
        let lighter = (b.reduced() / FIRST.start()).value().sqrt();
        assert!((slow - lighter).abs() < 0.01, "{slow}");
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_atoms_the_shader_reads_stand_where_the_model_steps_them() {
        let mut b = BondVibration::new();
        b.advance(crate::dt!(3.));
        let s = b.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        let first = crate::chem::mol3d::ATOMS;
        let (xa, xb) = (d(first), d(first + 6));
        // Apart by the rest length plus the stretch drawn eight times as far.
        let want = ((BOND_LENGTH + SHOWN * b.stretched()) as f32) * SCENE_PM;
        assert!(((xb - xa) - want).abs() < 1e-4, "{} {want}", xb - xa);
        assert_eq!(d(crate::chem::mol3d::BONDS + 2), 0.);
    }
}
