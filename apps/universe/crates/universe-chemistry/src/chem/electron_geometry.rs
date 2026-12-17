//! Equivalent electron domains on a sphere: each domain pushes every other as
//! like charges do, by Coulomb's law (its own code, called), as a share of their
//! push one radius apart (worked apart: k e²/(1 m)²), and moves along the sphere (kept on it by Pythagoras's
//! law). The angles between them are read by the dot product's and the inverse
//! cosine's own laws.

use crate::math::linear::dot_of;
use crate::math::number::square_root_of;
use crate::math::trigonometry::{arccosine, long_side};
use crate::math::{Method, Stepper};
use crate::phys::constants::{COULOMB, ELEMENTARY};
use crate::phys::electricity::push;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};

const DOMAINS: Slider<Pure> = Slider::new(0, Range::new("equivalent domains", 2., 4., 4.).whole());
const YAW: Slider<Degree> = Slider::new(1, Range::new("view rotation", -180., 180., -5.));
const PARAMS: &[Param] = &[DOMAINS.param, YAW.param];
const ANGLE: &str = "smallest domain angle";
const INITIAL: [[f64; 3]; 4] = [
    [0.9, 0.15, 0.6],
    [-0.7, 0.75, 0.45],
    [0.25, -0.75, 0.7],
    [-0.1, 0.1, -0.9],
];

type Vec3 = [f64; 3];
/// `v` brought to the sphere: over its length, the long side of its right triangles
/// (Pythagoras's own law, twice).
fn unit(v: Vec3) -> Vec3 {
    let [x, y, z] = v;
    let norm = long_side(long_side(x, y), z).max(1e-12);
    v.map(|x| x / norm)
}

const RADIUS: Q<Metre> = Q::new(1.);
const SHARE: Q<Pure> = Q::new(1.);
const DEGREE: Q<Degree> = Q::new(1.);
const RADIAN: Q<Radian> = Q::new(1.);

/// The push on a domain from another `delta` away (in the sphere's radii): Coulomb's law
/// between two like charges, as a share of their push one radius apart, along `delta` (held
/// off at a quarter of a radius, so two domains never meet).
fn pushed(delta: Vec3, share: fn(f64) -> f64) -> Vec3 {
    let r = square_root_of(dot_of(delta, delta).max(0.06));
    let share = share(r);
    delta.map(|d| share * d / r)
}
/// The push the domains move by between two `delta` apart, its size ([`pushed`] by the law
/// the dynamics run, `share`).
fn push_between(delta: Vec3, share: fn(f64) -> f64) -> f64 {
    let p = pushed(delta, share);
    square_root_of(dot_of(p, p))
}
/// The push between two like charges `r` radii apart, by Coulomb's law called, as a share
/// of the push one radius apart worked apart, k e²/(1 m)² (a wrong law is not divided away).
fn push_share(r: f64) -> f64 {
    let at_one = COULOMB.value() * ELEMENTARY.value() * ELEMENTARY.value();
    push(ELEMENTARY, ELEMENTARY, RADIUS * r).value() / at_one
}
/// The push from the nearest domain, read as a share of the push one radius apart.
const NEAREST: &str = "push from the nearest domain, a share of one radius's";
fn vectors(y: &[f64]) -> impl Iterator<Item = Vec3> + '_ {
    y.as_chunks::<3>().0.iter().copied()
}

/// How fast each domain at `y` slides over the sphere (radii a second, into `dy`): the push
/// of every other on it, its part along the sphere (the part along its radius taken off).
fn drift(y: &[f64], dy: &mut [f64], share: fn(f64) -> f64) {
    for ((i, p), change) in vectors(y).enumerate().zip(dy.as_chunks_mut::<3>().0) {
        let [px, py, pz] = p;
        let mut force = [0.; 3];
        for (j, [qx, qy, qz]) in vectors(y).enumerate() {
            if i != j {
                for (f, d) in force
                    .iter_mut()
                    .zip(pushed([px - qx, py - qy, pz - qz], share))
                {
                    *f += d;
                }
            }
        }
        let normal = dot_of(p, force);
        for ((d, f), r) in change.iter_mut().zip(force).zip(p) {
            *d = f - normal * r;
        }
    }
}

/// The time the slowest start of the sliders' range takes to come to rest, s (four domains
/// rest in about eight).
const RESTED_BY: f64 = 12.;

pub(super) struct Geometry {
    lanes: Stepper,
    n: usize,
    yaw: Q<Degree>,
    repulsion: bool,
    angles: Tape,
    /// The push between two domains `r` radii apart, a share of one radius's: Coulomb's law
    /// called ([`push_share`]); the dynamics and the push read both run it.
    share: fn(f64) -> f64,
}

impl Geometry {
    pub(super) fn new() -> Self {
        let mut lanes = Stepper::new(Vec::new(), crate::step!(0.0125), Method::Euler);
        lanes.what = ("first domain x", crate::units::Measure::word("unit radius"));
        let mut m = Self {
            lanes,
            n: DOMAINS.start().value() as usize,
            yaw: YAW.start(),
            repulsion: true,
            angles: Tape::new(600),
            share: push_share,
        };
        m.poke();
        m
    }

    pub(super) fn directions(&self) -> impl Iterator<Item = [f64; 3]> + '_ {
        vectors(&self.lanes.y)
    }

    /// The ideal angle, apart: a line's, a triangle's, a tetrahedron's (cos θ = −1/3).
    fn expected(&self) -> Q<Degree> {
        match self.n {
            2 => DEGREE * 180.,
            3 => DEGREE * 120.,
            _ => (RADIAN * (-1f64 / 3.).acos()).to(),
        }
    }

    /// Whether the domains have come to rest: none sliding more than a thousandth of a radius
    /// a second, or they have had [`RESTED_BY`] (with a part taken away they may never rest).
    /// With nothing pushing them apart, they stay where they began: read at once.
    pub(super) fn rests(&self) -> bool {
        let mut dy = vec![0.; self.lanes.y.len()];
        drift(&self.lanes.y, &mut dy, self.share);
        let fastest = dy.iter().fold(0., |m: f64, d| m.max(d.abs()));
        !self.repulsion || fastest < 1e-3 || self.lanes.t >= RESTED_BY
    }

    /// The smallest and the largest angle between two domains.
    fn bounds(&self) -> (Q<Degree>, Q<Degree>) {
        let mut low = DEGREE * 180.;
        let mut high = DEGREE * 0.;
        for (i, a) in vectors(&self.lanes.y).enumerate() {
            for b in vectors(&self.lanes.y).skip(i + 1) {
                let theta: Q<Degree> = (RADIAN * arccosine(dot_of(a, b).clamp(-1., 1.))).to();
                low = low.min(theta);
                high = high.max(theta);
            }
        }
        (low, high)
    }
}

impl Model for Geometry {
    fn set(&mut self, values: &[f64]) {
        let n = DOMAINS.read(values).value() as usize;
        if self.n != n {
            self.n = n;
            self.poke();
        }
        self.yaw = YAW.read(values);
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && self.repulsion != on {
            self.repulsion = on;
            self.poke();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        let (repel, share) = (self.repulsion, self.share);
        let h = self.lanes.h.s();
        self.lanes.owed += dt.at_most(0.1).s();
        while self.lanes.owed >= h {
            self.lanes.owed -= h;
            self.lanes.once(&|_, y, dy| {
                if repel {
                    drift(y, dy, share);
                }
            });
            for v in self.lanes.y.as_chunks_mut::<3>().0 {
                *v = unit(*v);
            }
        }
        self.angles
            .push_timed([self.lanes.t, self.bounds().0.value()]);
    }

    fn observables(&self) -> Vec<Observable> {
        let (low, high) = self.bounds();
        let law = self.expected();
        // The nearest two domains: their distance, a chord of the unit sphere, and the push
        // between them against the inverse square worked apart.
        let all: Vec<Vec3> = vectors(&self.lanes.y).collect();
        let nearest = all
            .iter()
            .enumerate()
            .flat_map(|(i, a)| all.iter().skip(i + 1).map(move |b| (*a, *b)))
            .map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]])
            .min_by(|d, e| dot_of(*d, *d).total_cmp(&dot_of(*e, *e)));
        let moving = !self.rests();
        let mut out = vec![
            Row::new(ANGLE, low).against(law).row().waiting_if(moving),
            Row::new("largest domain angle", high)
                .against(law)
                .row()
                .waiting_if(moving),
        ];
        // Settled, the nearest two sit at the angle the law expects: their chord 2 sin(θ/2) of
        // the unit sphere, and the push between them the inverse square of it.
        let chord = 2. * (law.to::<Radian>().value() / 2.).sin();
        // The push read is the one the domains move by (not Coulomb's law called again beside
        // them), so a wrong law moves the row only through what the dynamics ran.
        if let Some(d) = nearest {
            out.push(
                Row::new(NEAREST, SHARE * push_between(d, self.share))
                    .against(SHARE * (1. / (chord * chord)))
                    .row()
                    .waiting_if(moving),
            );
        }
        out
    }

    fn draw(&self, stage: &mut Stage) {
        let label = match self.n {
            2 => "Linear",
            3 => "Trigonal planar",
            _ => "Tetrahedral",
        };
        let (s, c) = self.yaw.to::<Radian>().value().sin_cos();
        let (si, ci) = 0.30_f64.sin_cos();
        let origin = [0.80, 0.53];
        let mut ends: Vec<_> = vectors(&self.lanes.y)
            .map(|[x, y, z]| {
                let u = c * x + s * z;
                let depth = c * z - s * x;
                let v = ci * y - si * depth;
                let w = si * y + ci * depth;
                (
                    [origin[0] + 0.37 * u as f32, origin[1] - 0.37 * v as f32],
                    w as f32,
                )
            })
            .collect();
        ends.sort_by(|a, b| a.1.total_cmp(&b.1));
        stage.ring(origin, 0.37, 0.0015, ink::MUTED, 0.28, 0.);
        let arm = |stage: &mut Stage, p, z: f32| {
            let depth = (z + 1.) / 2.;
            stage.line(
                origin,
                p,
                0.005 + 0.007 * depth,
                ink::GREEN,
                0.5 + 0.45 * depth,
                0.22,
            );
            stage.disc(p, 0.030 + 0.015 * depth, ink::GREEN, 0.8 + 0.2 * depth, 0.4);
        };
        for &(p, z) in &ends {
            if z < 0. {
                arm(stage, p, z);
            }
        }
        stage.disc(origin, 0.065, ink::COOL, 1., 0.34);
        for &(p, z) in &ends {
            if z >= 0. {
                arm(stage, p, z);
            }
        }
        stage.disc(origin, 0.020, ink::INK, 0.92, 0.);
        stage.tag(
            [1.5, 0.08],
            format!("{} domains", self.n),
            ink::GREEN,
            Anchor::End,
        );
        stage.tag(
            [0.08, 0.91],
            format!("Ideal: {label}"),
            ink::MUTED,
            Anchor::Start,
        );
        stage.tag(
            [1.48, 0.91],
            format!("{}° min", crate::short(self.bounds().0.value())),
            ink::INK,
            Anchor::End,
        );
    }

    fn plot(&self) -> Plot {
        let points = self.angles.to_vec();
        let t = points.first().map_or(0., |p| p[0]);
        Plot {
            x: Axis::new("model time", t, self.lanes.t.max(t + 4.)).of::<crate::units::Second>(),
            y: Axis::new("smallest domain angle", 0., 184.).of::<crate::units::Degree>(),
            series: vec![
                Series::theory("ideal", Trace::Level, vec![[0., self.expected().value()]]),
                Series::measured("minimum", Trace::Line, points, ink::GREEN),
            ],
        }
    }

    fn grab(&self, [x, y]: [f32; 2]) -> Option<(usize, f64)> {
        ((0.42..=1.18).contains(&x) && (0.16..=0.90).contains(&y))
            .then(|| (1, YAW.param.at(((x - 0.42) / 0.76) as f64)))
    }

    fn poke(&mut self) {
        self.lanes
            .restart(INITIAL.iter().take(self.n).flat_map(|p| unit(*p)).collect());
        self.angles.clear();
        self.angles.push([0., self.bounds().0.value()]);
    }

    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.lanes)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.53])]
    }
    /// In three dimensions: the domains round the atom, the smallest angle between two of
    /// them written where they part; the view turned by the view slider.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let mut s = self.molecule().solid(super::mol3d::view(4.6));
        s.view.yaw = self.yaw.to::<Radian>().value() as f32;
        s.view.pitch = 0.62;
        let dirs: Vec<[f64; 3]> = self.directions().collect();
        let mut least: Option<(f64, [f64; 3])> = None;
        for (i, a) in dirs.iter().enumerate() {
            for b in dirs.iter().skip(i + 1) {
                let theta = arccosine(dot_of(*a, *b).clamp(-1., 1.)).to_degrees();
                if least.is_none_or(|l| theta < l.0) {
                    least = Some((theta, unit([a[0] + b[0], a[1] + b[1], a[2] + b[2]])));
                }
            }
        }
        if let Some((theta, mid)) = least {
            s.label(
                mid.map(|x| x as f32 * LOBE * 0.8),
                format!("{theta}°", theta = crate::short(theta)),
                ink::INK,
            );
        }
        let label = match self.n {
            2 => "Linear",
            3 => "Trigonal planar",
            _ => "Tetrahedral",
        };
        s.flat.tag(
            [1.54, 0.07],
            format!("{} domains", self.n),
            ink::GREEN,
            Anchor::End,
        );
        s.flat.tag(
            [0.06, 0.93],
            format!("Ideal: {label}"),
            ink::MUTED,
            Anchor::Start,
        );
        s.flat.tag(
            [1.54, 0.93],
            format!("{}° min", crate::short(self.bounds().0.value())),
            ink::INK,
            Anchor::End,
        );
        s.spots = vec![Some([0., 0., 0.])];
        Some(s)
    }
}

impl Geometry {
    /// The central atom and its domains as the model holds them: one glowing lobe along each
    /// direction it steps.
    pub(super) fn molecule(&self) -> super::mol3d::Mol {
        use super::mol3d::{Atom, Mol, mat};
        Mol {
            atoms: vec![Atom {
                at: [0.; 3],
                radius: 0.26,
                material: mat::VIOLET,
                charge: 0.,
            }],
            lobes: self
                .directions()
                .map(|d| (d.map(|x| x as f32), LOBE))
                .collect(),
            floor: -60.,
            ..Mol::default()
        }
    }
}

/// A domain's lobe, in the scene's lengths.
const LOBE: f32 = 1.35;

pub const LENS: Lens = Lens {
    scale: Some(-10),
    params: PARAMS,
    switches: &[Switch::part("domain repulsion", "charges", &[ANGLE]).after(16.)],
    poke: Some("Crowd the domains"),
    ..super::spine::lens_of("electron-geometry", "5B", |_| Box::new(Geometry::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobes_the_shader_reads_are_the_domains_the_model_steps() {
        let mut m = Geometry::new();
        m.set(&[3., 0.]);
        for _ in 0..40 {
            m.step(crate::dt!(0.05));
        }
        let s = m.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!(d(2), 3.);
        for (k, v) in m.directions().enumerate() {
            let b = crate::chem::mol3d::LOBES + 4 * k;
            for (i, x) in v.iter().enumerate() {
                assert!((f64::from(d(b + i)) - x).abs() < 1e-6);
            }
            assert_eq!(d(b + 3), LOBE);
        }
    }

    /// Coulomb's law asked wrong moves the domains as they settle (the angle early on) and the
    /// nearest push read, both through the push the dynamics run.
    #[test]
    fn a_wrong_coulomb_law_moves_the_domains_and_the_push_they_move_by() {
        let run = |share: fn(f64) -> f64| {
            let mut m = Geometry::new();
            m.share = share;
            m.set(&[4., 0.]);
            let mut early = 0.;
            for k in 0..240 {
                m.step(crate::dt!(0.05));
                if k == 10 {
                    early = m.bounds().0.value();
                }
            }
            let nearest = m
                .observables()
                .into_iter()
                .find(|o| o.name() == NEAREST)
                .map_or(f64::NAN, |o| o.value());
            (early, nearest)
        };
        let (early, nearest) = run(push_share);
        let (early_off, nearest_off) = crate::law::wrong("charges", || run(push_share));
        assert!((early - early_off).abs() > 0.5, "{early} {early_off}");
        assert!(
            (nearest - nearest_off).abs() > 0.05 * nearest,
            "{nearest} {nearest_off}"
        );
        // Moved by an inverse square typed in instead, a wrong Coulomb law moves nothing: the
        // push read is the dynamics' own, so a law not run there is not seen run.
        let typed: fn(f64) -> f64 = |r| 1. / (r * r);
        let (early, nearest) = run(typed);
        let (early_off, nearest_off) = crate::law::wrong("charges", || run(typed));
        assert_eq!((early, nearest), (early_off, nearest_off));
    }

    #[test]
    fn every_pair_approaches_the_ideal_dot_product() {
        let mut m = Geometry::new();
        for (n, expected_dot) in [(2, -1.), (3, -0.5), (4, -1. / 3.)] {
            m.set(&[n as f64, 27.]);
            for _ in 0..480 {
                m.step(crate::dt!(0.05));
            }
            for (i, a) in vectors(&m.lanes.y).enumerate() {
                assert!((dot_of(a, a) - 1.).abs() < 1e-12);
                for b in vectors(&m.lanes.y).skip(i + 1) {
                    assert!((dot_of(a, b) - expected_dot).abs() < 0.003);
                }
            }
        }
    }
}
