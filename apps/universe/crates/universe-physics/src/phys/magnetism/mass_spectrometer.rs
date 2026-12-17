//! Physics and chemistry beyond the first set: ions sorted by mass in a magnet, the energy a
//! capacitor keeps and the resistor wastes, a magnet falling through a coil, light through
//! one slit, light through turned filters, a thing's age from what is left of it, a
//! catalyst, spots climbing a plate, a vapour richer than its liquid.

use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::number::{ratio, square_root_of};
use crate::phys::constants::ELEMENTARY;
use crate::phys::{Magnet, cyclotron_radius};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};

/// Ions of two masses sped up through one voltage and sent through a magnetic field: each
/// makes half a circle, wider as it is heavier, and they land apart.
#[derive(Clone)]
pub struct MassSpec {
    pub light: Magnet,
    pub heavy: Magnet,
    pub masses: (Q<ProtonMass>, Q<ProtonMass>),
    pub field: Q<Millitesla>,
    pub on: bool,
    paths: [Vec<[f64; 2]>; 2],
    /// Where each landed back on the plate, cm from the slit.
    landed: [Option<f64>; 2],
    /// Where the last pair landed, read while the next pair flies.
    last: [Option<f64>; 2],
    pub rest: Q<Second>,
}

/// The sliders, each in its unit.
const LIGHTER: Slider<ProtonMass> = Slider::new(0, Range::new("lighter ion", 1., 40., 12.));
const HEAVIER: Slider<ProtonMass> = Slider::new(1, Range::new("heavier ion", 2., 44., 14.));
const FIELD: Slider<Millitesla> = Slider::new(2, Range::new("field B", 50., 400., 200.).sym("B"));
/// A centimetre: the unit the ions' flight is stepped in.
const CM: Q<Centimetre> = Q::new(1.);

pub const SPEC_PARAMS: &[Param] = &[LIGHTER.param, HEAVIER.param, FIELD.param];
/// The voltage the ions are sped up through before the slit (each carries one charge).
pub const ACCELERATED: Q<Volt> = Q::new(5600.);

/// An ion's speed through the slit: the voltage's work q·V is its energy of motion ½·m·v², so
/// v = √(2·V·q/m), its charge to its mass a ratio by its own law (what the instrument sorts
/// by), the root by its own law.
pub fn ion_speed(mass: Q<ProtonMass>) -> Q<KilometrePerSecond> {
    let per_kilogram = ratio(ELEMENTARY.si(), mass.to::<Kilogram>().si());
    let v2 = 2. * ACCELERATED.si() * per_kilogram;
    Q::<MetrePerSecond>::from_si(square_root_of(v2)).to()
}

/// [`ion_speed`] worked out apart, for the law the rows are held to.
fn speed_apart(mass: Q<ProtonMass>) -> Q<KilometrePerSecond> {
    let v2: Q<JoulePerKilogram> = (ELEMENTARY * ACCELERATED * 2. / mass.to::<Kilogram>()).to();
    Q::<MetrePerSecond>::from_si(v2.si().sqrt()).to()
}

impl MassSpec {
    /// Where each landed back on the plate, cm from the slit.
    pub fn landed(&self) -> [Option<f64>; 2] {
        self.landed
    }
    pub(crate) fn new() -> Self {
        let mut s = Self {
            light: Magnet::new(),
            heavy: Magnet::new(),
            masses: (LIGHTER.start(), HEAVIER.start()),
            field: FIELD.start(),
            on: true,
            paths: [Vec::new(), Vec::new()],
            landed: [None, None],
            last: [None, None],
            rest: Q::new(0.),
        };
        s.again();
        s
    }
    pub fn again(&mut self) {
        for (m, mass) in [
            (&mut self.light, self.masses.0),
            (&mut self.heavy, self.masses.1),
        ] {
            m.mass = mass;
            m.field = self.field;
            m.speed = ion_speed(mass);
            m.on = self.on;
            m.poke();
        }
        self.paths = [Vec::new(), Vec::new()];
        self.landed = [None, None];
        self.rest = Q::new(0.);
    }
    /// The law: an ion lands twice its circle's radius from the slit, 2 m v / (q B).
    pub fn law(&self, mass: Q<ProtonMass>) -> Q<Centimetre> {
        cyclotron_radius(mass, speed_apart(mass), self.field) * 2.
    }
    /// An ion's place from the slit: across the plate's face and into the field, cm.
    pub fn place(m: &Magnet) -> [f64; 2] {
        let radius = m.radius().value();
        let ([x, y], _) = m.flight();
        if m.on {
            [radius - y, x]
        } else {
            [0., x + 1.1 * radius]
        }
    }
    /// Run `micros` µs.
    pub fn advance(&mut self, micros: crate::Dt) {
        let mut left = crate::bounded(micros, crate::step!(0.002));
        while left.s() > 1e-12 {
            let h = left.at_most(0.002);
            left -= h;
            for (i, m) in [&mut self.light, &mut self.heavy].into_iter().enumerate() {
                if self.landed.get(i).copied().flatten().is_some() {
                    continue;
                }
                m.advance(h);
                let p = Self::place(m);
                if let Some(path) = self.paths.get_mut(i) {
                    path.push(p);
                }
                // Back at the plate after half a turn.
                let done = if m.on {
                    p[1] <= 0. && m.s.t > 0.01
                } else {
                    p[1] > 40.
                };
                if done && let Some(slot) = self.landed.get_mut(i) {
                    *slot = Some(p[0]);
                }
            }
        }
    }
}

impl Model for MassSpec {
    fn set(&mut self, values: &[f64]) {
        let v = (
            LIGHTER.read(values),
            HEAVIER.read(values),
            FIELD.read(values),
        );
        if (v.0, v.1) != self.masses || v.2 != self.field {
            self.masses = (v.0, v.1);
            self.field = v.2;
            self.last = [None, None];
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.on {
            self.on = on;
            self.last = [None, None];
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        // Slowed so the heavier ion's half turn takes about two seconds.
        let pace = self.heavy.period().value() / 4.;
        self.advance(dt * pace);
        if self.landed.iter().all(Option::is_some) {
            self.rest = self.rest + Q::<Second>::from_si(dt.s());
            if self.rest > Q::new(1.5) {
                self.last = self.landed;
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        let rows = [
            ("lighter ion lands at", self.masses.0),
            ("heavier ion lands at", self.masses.1),
        ];
        // The pair in flight once both have landed, the last pair till then.
        let shown = if self.landed.iter().all(Option::is_some) {
            self.landed
        } else {
            self.last
        };
        // An ion not yet landed has its law shown, waiting for its landing.
        for ((name, mass), landed) in rows.into_iter().zip(shown) {
            let row = Row::new(name, CM * landed.unwrap_or(0.)).against(self.law(mass));
            out.push(if landed.is_some() {
                row.row()
            } else {
                row.row().waiting()
            });
        }
        if let [Some(a), Some(b)] = shown {
            out.push(
                Row::new("they land apart by", CM * (b - a))
                    .against(self.law(self.masses.1) - self.law(self.masses.0))
                    .row(),
            );
        }
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The plate down the left with its slit; the field fills the room to its right.
        let far = self.law(self.masses.1).max(self.law(self.masses.0));
        let k = 0.78 / (far.value() * 1.05) as f32;
        let at = |p: &[f64; 2]| [0.2 + p[1] as f32 * k, 0.15 + p[0] as f32 * k];
        if self.on {
            crate::phys::field_into_page(stage, [0.22, 0.08], [1.52, 0.95], 0.14);
        }
        // The plate the ions land on, its slit where they come in.
        kit::block(stage, [0.185, 0.08], [0.205, 0.95], ink::DIM, 0.);
        stage.rect([0.18, 0.138], [0.21, 0.162], 0., [0.02, 0.03, 0.06], 1., 0.);
        let inks = [ink::COOL, ink::WARM];
        let ions = [&self.light, &self.heavy];
        for ((path, c), m) in self.paths.iter().zip(inks).zip(ions) {
            let pts: Vec<[f32; 2]> = path.iter().step_by(6).map(at).collect();
            stage.path(&pts, 0.0025, c, 0.9, 0.4);
            stage.disc(at(&Self::place(m)), 0.01, c, 1., 1.);
        }
        for (landed, c) in self.landed.iter().zip(inks) {
            if let Some(x) = landed {
                let p = at(&[*x, 0.]);
                stage.line([0.17, p[1]], [0.21, p[1]], 0.005, c, 1., 1.2);
                stage.tag(
                    [0.15, p[1] + 0.01],
                    format!("{x} cm", x = crate::short(*x)),
                    c,
                    Anchor::End,
                );
            }
        }
        // The ions' source, firing them through the slit.
        kit::block(stage, [0.02, 0.11], [0.09, 0.19], ink::MUTED, 0.);
        stage.arrow([0.09, 0.15], [0.18, 0.15], 0.003, ink::INK, 0.9, 0.2);
        stage.tag(
            [0.24, 0.07],
            "blue the lighter, orange the heavier; ⊗: the field into the page",
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let top = self.law(HEAVIER.max()).value();
        Graph::<ProtonMass, Centimetre>::new(
            Axis::new("ion's mass", 0., 45.),
            Axis::new("lands from the slit", 0., top * 1.1),
        )
        .law(|m| self.law(m))
        .measured(
            "landed",
            Trace::Dots,
            [self.masses.0, self.masses.1]
                .into_iter()
                .zip(self.landed)
                .filter_map(|(m, x)| Some((m, CM * x?))),
            ink::WARM,
        )
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("magnetic-circle", &self.light),
            ("magnetic-circle", &self.heavy),
        ]
    }
    crate::inside!(light, heavy);
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
}

impl MassSpec {
    /// The spectrometer between the poles in three dimensions: the source and the slit in the
    /// landing plate, the two ions where the model has them with their paths (blue the
    /// lighter, orange the heavier), the velocity and the force on each while it flies, and
    /// where each landed; all to one scale, the heavier's landing place 2.4 scene units out.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::phys::{MagCharge, magnet_solid};
        let k = 2.4 / self.law(self.masses.1.max(self.masses.0)).value().max(1e-9);
        let slit = -1.2f32;
        let mut charges = Vec::new();
        for (i, m) in [&self.light, &self.heavy].into_iter().enumerate() {
            let p = Self::place(m);
            // The model's velocity and force, turned into the plate's frame as its place is.
            let (_, [vx, vy]) = m.flight();
            let w = m.omega();
            let turn = |a: f64, b: f64| if m.on { [-b, a] } else { [b, a] };
            let v = turn(vx, vy);
            let f = turn(w * vy, -w * vx);
            let (lv, lf) = (v[0].hypot(v[1]).max(1e-12), f[0].hypot(f[1]));
            charges.push(MagCharge::new(
                [f64::from(slit) + p[0] * k, p[1] * k],
                [v[0] / lv * 0.45, v[1] / lv * 0.45],
                if lf > 0. {
                    [f[0] / lf * 0.35, f[1] / lf * 0.35]
                } else {
                    [0.; 2]
                },
                if i == 0 { 2. } else { 3. },
                self.landed.get(i).copied().flatten().is_some(),
            ));
        }
        let paths: Vec<Vec<[f64; 2]>> = self
            .paths
            .iter()
            .map(|p| {
                p.iter()
                    .map(|q| [f64::from(slit) + q[0] * k, q[1] * k])
                    .collect()
            })
            .collect();
        let mut s = magnet_solid(2., self.on, [2.2, 0.7], slit, &charges, &paths);
        s.view = crate::solid::View {
            at: [0., -0.1, 0.5],
            distance: 6.,
            yaw: 0.,
            pitch: 0.85,
        };
        for (i, (mass, landed)) in [self.masses.0, self.masses.1]
            .into_iter()
            .zip(self.landed)
            .enumerate()
        {
            if let Some(x) = landed {
                s.label(
                    [slit + (x * k) as f32, 0.2, 0.05],
                    format!(
                        "{} u: {x} cm",
                        crate::short(mass.value()),
                        x = crate::short(x)
                    ),
                    if i == 0 { ink::COOL } else { ink::WARM },
                );
            }
        }
        s.label([slit, 0.25, -0.3], "source", ink::MUTED);
        if self.on {
            s.label(
                [2.2, 1.0, -0.4],
                format!("B {} mT", crate::short(self.field.value())),
                ink::VIOLET,
            );
        }
        s.spots = charges
            .iter()
            .map(|c| Some([c.at()[0] as f32, 0., c.at()[1] as f32]))
            .collect();
        s
    }
}

pub const MASS_SPEC: Lens = Lens {
    scale: Some(-1),
    formula: Some("cyclotron-radius"),
    params: SPEC_PARAMS,
    switches: &[Switch::part(
        "the magnetic field",
        "magnetic-circle",
        &[
            "lighter ion lands at",
            "heavier ion lands at",
            "they land apart by",
        ],
    )],
    poke: Some("Two more ions"),
    ..crate::phys::spine::lens_of("mass-spectrometer", "4C", |_| Box::new(MassSpec::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spectrometer_scene_holds_each_ion_where_the_model_has_it() {
        let mut m = MassSpec::new();
        for _ in 0..200 {
            m.step(crate::dt!(1. / 60.));
        }
        let sc = m.solid_state();
        let d = |i: usize| f64::from(sc.data.get(i).copied().unwrap_or(f32::NAN));
        let k = 2.4 / m.law(m.masses.1).value();
        for (j, ion) in [&m.light, &m.heavy].into_iter().enumerate() {
            let p = MassSpec::place(ion);
            assert!((d(8 + 10 * j) - (-1.2 + p[0] * k)).abs() < 1e-4);
            assert!((d(9 + 10 * j) - p[1] * k).abs() < 1e-4);
            assert_eq!(
                d(16 + 10 * j) > 0.5,
                m.landed.get(j).copied().flatten().is_some()
            );
        }
    }

    #[test]
    fn ions_land_apart_as_the_root_of_their_masses() {
        let mut s = MassSpec::new();
        s.advance(crate::Dt::new(4. * s.heavy.period().value()).unwrap());
        let [a, b] = s.landed.map(|x| x.unwrap_or(f64::NAN));
        // Closed form: 2 m v / (q B) with v = √(2 q V / m), twelve and fourteen proton masses
        // sped up through 5.6 kV, in 200 mT.
        let (q, u) = (1.602_176_634e-19, 1.672_621_923_69e-27);
        let across = |n: f64| 2. * (2. * q * 5600. * n * u).sqrt() / (q * 0.2) * 100.;
        assert!((a / across(12.) - 1.).abs() < 0.01, "{a} {}", across(12.));
        assert!((b / across(14.) - 1.).abs() < 0.01, "{b}");
        assert!((b / a - (14f64 / 12.).sqrt()).abs() < 0.01);
        // Twelve protons' mass through 5.6 kV in 200 mT: a circle 37.5 cm across.
        assert!((s.law(Q::new(12.)).value() - across(12.)).abs() < 1e-9);
        assert!((across(12.) - 37.5).abs() < 0.1);
    }
}
