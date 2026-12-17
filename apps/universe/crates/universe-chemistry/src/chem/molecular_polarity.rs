//! Tetrahedral bond dipoles, along the live, relaxing 3D domain directions: each bond's
//! moment its charge times its length, added by two planar vector sums that keep all three
//! components, the net moment's size by Pythagoras's own law.

use super::electron_geometry::Geometry;
use crate::algebra::Algebra;
use crate::math::linear::cross_of;
use crate::math::trigonometry::long_side;
use crate::math::{Arrows, arrows};
use crate::phys::electricity::dipole_moment;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};

const TAG: Slider<ElementaryCharge> = Slider::new(
    0,
    Range::new("tagged bond charge", 0.05, 0.50, 0.34).sym("Q"),
);
const ROTATION: Slider<Degree> = Slider::new(1, Range::new("view rotation", -180., 180., 54.));
const PARAMS: &[Param] = &[TAG.param, ROTATION.param];
/// Each other bond's charge, and every bond's length.
const OTHER: Q<ElementaryCharge> = Q::new(0.15);
const LENGTH: Q<Picometre> = Q::new(115.);
const MOMENT: &str = "net moment";
const DEBYE: Q<Debye> = Q::new(1.);

struct Polarity {
    geometry: Geometry,
    xy: Algebra,
    z: Algebra,
    charge: Q<ElementaryCharge>,
    yaw: Q<Degree>,
    geometry_on: bool,
    add_all: bool,
    time: Q<Second>,
    history: Tape,
}

impl Polarity {
    fn new() -> Self {
        let mut m = Self {
            geometry: Geometry::new(),
            xy: arrows(crate::units::measure::<crate::units::Debye>()),
            z: arrows(crate::units::measure::<crate::units::Debye>()),
            charge: TAG.start(),
            yaw: ROTATION.start(),
            geometry_on: true,
            add_all: true,
            time: Q::new(0.),
            history: Tape::new(600),
        };
        m.update();
        m
    }

    /// A bond's moment: its charge times its length, the dipole's own law.
    fn moment(charge: Q<ElementaryCharge>) -> Q<Debye> {
        dipole_moment(charge.to(), LENGTH.to()).to()
    }

    /// Each bond's direction and its moment's size, debye.
    fn bonds(&self) -> impl Iterator<Item = ([f64; 3], f64)> + '_ {
        self.geometry.directions().enumerate().map(|(i, vector)| {
            let q = if i == 3 { self.charge } else { OTHER };
            (vector, Self::moment(q).value())
        })
    }

    fn update(&mut self) {
        if self.add_all {
            let xy = self.bonds().map(|([x, y, _], d)| [d * x, d * y]).collect();
            let z = self.bonds().map(|([_, _, z], d)| [d * z, 0.]).collect();
            self.xy.show(xy, None);
            self.z.show(z, None);
        }
    }

    fn net(&self) -> [f64; 3] {
        if self.add_all {
            let [x, y] = self.xy.sum();
            let [z, _] = self.z.sum();
            [x, y, z]
        } else {
            self.bonds()
                .last()
                .map_or([0.; 3], |(v, d)| v.map(|p| p * d))
        }
    }

    /// The net moment's size: the long side of its right triangles (Pythagoras's own law,
    /// twice).
    fn total(&self) -> f64 {
        let [x, y, z] = self.net();
        long_side(long_side(x, y), z)
    }

    /// The law, apart: four equal tetrahedral moments cancel, and only the tagged bond's
    /// excess, (Q − Q_other)·d, remains.
    fn law(&self) -> Q<Debye> {
        let excess = (self.charge.value() - OTHER.value()).abs();
        (Q::<CoulombMetre>::new(1.) * (excess * crate::CHARGE * LENGTH.to::<Metre>().value())).to()
    }

    fn rotate(&self, [x, y, z]: [f64; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.to::<Radian>().value().sin_cos();
        let (u, v) = 0.30_f64.sin_cos();
        let depth = c * z - s * x;
        [
            (c * x + s * z) as f32,
            (v * y - u * depth) as f32,
            (u * y + v * depth) as f32,
        ]
    }
}

/// The scene's lengths a picometre, and an arrow's length a debye.
const SCENE_PM: f32 = 0.01;
const ARROW_D: f32 = 0.7;

impl Polarity {
    /// The molecule as the model holds it: the central atom, a partner along each domain the
    /// geometry steps (the tagged one picked out), each with a halo as large as its bond's
    /// charge; beside each bond its dipole as the model takes it, and from the centre the net
    /// moment it adds up.
    fn molecule(&self) -> super::mol3d::Mol {
        use super::mol3d::{Atom, Mol, mat};
        let reach = LENGTH.value() as f32 * SCENE_PM;
        let mut m = Mol {
            atoms: vec![Atom {
                at: [0.; 3],
                radius: 0.27,
                material: mat::CARBON,
                charge: 0.,
            }],
            floor: -60.,
            ..Mol::default()
        };
        for (i, (v, d)) in self.bonds().enumerate() {
            let dir = v.map(|x| x as f32);
            let tagged = i == 3;
            let q = if tagged { self.charge } else { OTHER };
            m.atoms.push(Atom {
                at: dir.map(|x| x * reach),
                radius: 0.21,
                material: if tagged { mat::PICKED } else { mat::GREEN },
                charge: (q / TAG.max()).value() as f32,
            });
            m.bonds.push((0, i + 1, 1, 0.05));
            // The bond's dipole beside it: from the centre outward as far as its debyes.
            let up = if dir[1].abs() > 0.9 {
                [0., 0., 1.]
            } else {
                [0., 1., 0.]
            };
            let side = cross(dir, up);
            let off = side.map(|x| x * 0.14);
            let start = [
                off[0] + dir[0] * 0.3,
                off[1] + dir[1] * 0.3,
                off[2] + dir[2] * 0.3,
            ];
            let len = d as f32 * ARROW_D;
            let end = [
                start[0] + dir[0] * len,
                start[1] + dir[1] * len,
                start[2] + dir[2] * len,
            ];
            m.arrows.push((start, end, false));
        }
        let net = self.net().map(|x| x as f32 * ARROW_D);
        m.arrows.push(([0.; 3], net, true));
        m
    }
}

/// The direction square to both `a` and `b`: their cross product (its own law), over its length
/// (Pythagoras's).
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = cross_of(a.map(f64::from), b.map(f64::from));
    let n = long_side(long_side(x, y), z).max(1e-6);
    [x, y, z].map(|v| (v / n) as f32)
}

impl Model for Polarity {
    fn set(&mut self, values: &[f64]) {
        let charge = TAG.read(values);
        if charge != self.charge {
            self.charge = charge;
            self.history.clear();
        }
        self.yaw = ROTATION.read(values);
        self.geometry.set(&[4., self.yaw.value()]);
        self.update();
    }

    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 if on != self.geometry_on => {
                self.geometry_on = on;
                self.poke();
            }
            1 if on != self.add_all => {
                self.add_all = on;
                self.update();
                self.history.clear();
            }
            _ => {}
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if self.geometry_on {
            self.geometry.step(dt);
        }
        self.update();
        if self.add_all {
            self.xy.step(dt);
            self.z.step(dt);
        }
        self.time = self.time + Q::<Second>::new(1.) * dt.s();
        self.history.push_timed([self.time.value(), self.total()]);
    }

    fn observables(&self) -> Vec<Observable> {
        let quantize = |x: f64| (x * 1000.).round() / 1000.;
        vec![
            // The domains still sliding apart (when they are let slide): not yet the shape.
            Row::new(MOMENT, DEBYE * quantize(self.total()))
                .against(DEBYE * quantize(self.law().value()))
                .row()
                .waiting_if(self.geometry_on && !self.geometry.rests()),
            Row::new("tagged bond", Self::moment(self.charge)).row(),
            Row::new("each other bond", Self::moment(OTHER)).row(),
        ]
    }

    /// The bonds' length: what each moment reads beside its charge.
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("bond length", LENGTH).row()]
    }

    fn draw(&self, stage: &mut Stage) {
        stage.tag([0.58, 0.18], "Bond moments", ink::INK, Anchor::Middle);
        stage.tag([1.26, 0.18], "Net moment", ink::INK, Anchor::Middle);
        let at = [0.56, 0.54];
        let mut lobes: Vec<_> = self
            .bonds()
            .enumerate()
            .map(|(i, (v, d))| (i, self.rotate(v), d))
            .collect();
        lobes.sort_by(|a, b| {
            let (_, [_, _, da], _) = a;
            let (_, [_, _, db], _) = b;
            da.total_cmp(db)
        });
        let arm = |stage: &mut Stage, (i, [x, y, z], d): (usize, [f32; 3], f64)| {
            let p = [at[0] + 0.28 * x, at[1] - 0.28 * y];
            let f = 0.46 + 0.12 * d as f32;
            let tip = [at[0] + (p[0] - at[0]) * f, at[1] + (p[1] - at[1]) * f];
            let color = if i == 3 { ink::GOLD } else { ink::COOL };
            stage.line(at, p, 0.008, ink::MUTED, 0.65, 0.);
            stage.disc(p, 0.031 + 0.009 * z, color, 0.95, 0.24);
            stage.arrow(at, tip, 0.003, color, 0.95, 0.2);
        };
        for &lobe @ (_, [_, _, z], _) in &lobes {
            if z < 0. {
                arm(stage, lobe);
            }
        }
        stage.disc(at, 0.052, ink::INK, 0.96, 0.15);
        for &lobe @ (_, [_, _, z], _) in &lobes {
            if z >= 0. {
                arm(stage, lobe);
            }
        }
        let centre = [1.26, 0.54];
        stage.ring(centre, 0.20, 0.002, ink::MUTED, 0.35, 0.);
        stage.line([1.06, 0.54], [1.46, 0.54], 0.001, ink::MUTED, 0.65, 0.);
        stage.line([1.26, 0.34], [1.26, 0.74], 0.001, ink::MUTED, 0.65, 0.);
        let [x, y, _] = self.rotate(self.net());
        if x.hypot(y) > 0.002 {
            let scale = 0.18 / Self::moment(TAG.max()).value() as f32;
            stage.arrow(
                centre,
                [centre[0] + scale * x, centre[1] - scale * y],
                0.005,
                ink::GREEN,
                1.,
                0.4,
            );
        }
        stage.tag(
            [1.26, 0.82],
            format!("{} D", crate::short(self.total())),
            ink::GREEN,
            Anchor::Middle,
        );
        stage.tag(
            [0.56, 0.92],
            format!(
                "Tagged bond  {} D",
                crate::short(Self::moment(self.charge).value())
            ),
            ink::GOLD,
            Anchor::Middle,
        );
    }

    fn plot(&self) -> Plot {
        let points = self.history.to_vec();
        let left = points.first().map_or(0., |p| p[0]);
        let top = points
            .iter()
            .map(|p| p[1])
            .fold(self.law().value().max(self.total()), f64::max);
        Plot {
            x: Axis::new("model time", left, self.time.value().max(left + 4.))
                .of::<crate::units::Second>(),
            y: Axis::new("net moment", 0., (1.18 * top).max(0.12)).of::<crate::units::Debye>(),
            series: vec![
                Series::theory("ideal", Trace::Level, vec![[0., self.law().value()]]),
                Series::measured("net", Trace::Line, points, ink::GREEN),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.23..=0.91).contains(&x) && (0.21..=0.84).contains(&y))
            .then(|| (1, ROTATION.param.at(((x - 0.23) / 0.68) as f64)))
    }

    fn poke(&mut self) {
        self.geometry.poke();
        self.time = Q::new(0.);
        self.history.clear();
        self.update();
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![
            ("electron-geometry", &self.geometry),
            ("vector-sum", &self.xy),
            ("vector-sum", &self.z),
        ]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.56, 0.54]), Some([1.26, 0.54]), None]
    }

    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.molecule().solid(super::mol3d::view(4.4));
        s.view.yaw = self.yaw.to::<Radian>().value() as f32;
        s.view.pitch = 0.62;
        let net = self.net().map(|x| x as f32 * ARROW_D);
        s.label(
            net,
            format!("net {} D", crate::short(self.total())),
            ink::GREEN,
        );
        if let Some((v, _)) = self.bonds().nth(3) {
            let reach = LENGTH.value() as f32 * SCENE_PM * 1.25;
            s.label(
                v.map(|x| x as f32 * reach),
                format!("tagged δ {} e", crate::short(self.charge.value())),
                ink::COOL,
            );
        }
        s.flat.tag(
            [1.54, 0.07],
            format!(
                "tagged bond {} D, each other {} D",
                crate::short(Self::moment(self.charge).value()),
                crate::short(Self::moment(OTHER).value())
            ),
            ink::INK,
            Anchor::End,
        );
        s.flat
            .tag([0.06, 0.93], "bond dipoles", ink::GOLD, Anchor::Start);
        s.flat
            .tag([0.34, 0.93], "net moment", ink::GOLD, Anchor::Start);
        s.flat.tag(
            [0.6, 0.93],
            "halo: partial charge",
            ink::MUTED,
            Anchor::Start,
        );
        s.spots = vec![Some([0., 0., 0.]), Some(net), None];
        Some(s)
    }

    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        match at {
            0 => Some(&mut self.geometry),
            1 => Some(&mut self.xy),
            2 => Some(&mut self.z),
            _ => None,
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at == 0).then_some(crate::Hand::Switch)
    }
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    formula: Some("bond-dipole"),
    params: PARAMS,
    switches: &[
        Switch::part("tetrahedral relaxation", "electron-geometry", &[MOMENT]).after(16.),
        Switch::part("adding all four dipoles", "vector-sum", &[MOMENT]).after(16.),
    ],
    poke: Some("Crowd the domains"),
    ..super::spine::lens_of("molecular-polarity", "5B", |_| Box::new(Polarity::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_equal_dipoles_cancel_and_only_the_excess_survives() {
        let mut m = Polarity::new();
        m.set(&[0.15, 0.]);
        for _ in 0..200 {
            m.step(crate::dt!(0.1));
        }
        assert!(m.total() < 0.001);
        m.set(&[0.35, 70.]);
        let expected = 1.1048; // 0.20 e separation over 115 pm, in debye.
        assert!((m.total() - expected).abs() < 0.002);
        m.set(&[0.35, -100.]);
        assert!((m.total() - expected).abs() < 0.002);
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_arrows_the_shader_reads_are_the_bond_dipoles_and_their_sum() {
        let mut m = Polarity::new();
        for _ in 0..30 {
            m.step(crate::dt!(0.05));
        }
        let mol = m.molecule();
        let arrow =
            |a: &([f32; 3], [f32; 3], bool)| [a.1[0] - a.0[0], a.1[1] - a.0[1], a.1[2] - a.0[2]];
        for ((v, d), a) in m.bonds().zip(&mol.arrows) {
            let w = arrow(a);
            for k in 0..3 {
                assert!((f64::from(w[k]) - v[k] * d * f64::from(ARROW_D)).abs() < 1e-4);
            }
        }
        let net = mol.arrows.last().map(arrow).unwrap_or_default();
        for (k, x) in m.net().iter().enumerate() {
            assert!((f64::from(net[k]) - x * f64::from(ARROW_D)).abs() < 1e-5);
        }
        assert_eq!(mol.atoms.len(), 5);
        assert!((f64::from(mol.atoms[4].charge) - (m.charge / TAG.max()).value()).abs() < 1e-6);
        let s = m.solid().unwrap();
        assert_eq!(s.data.get(7).copied(), Some(5.));
    }
}
