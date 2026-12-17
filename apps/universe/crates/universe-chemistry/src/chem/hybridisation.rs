//! Hybrid orbitals: N equal mixtures of one 2s and N − 1 of the 2p orbitals, each pointing
//! along one of N electron domains (the domains settle by pushing one another, as the
//! electron-geometry lens has them). Each takes a share 1/N of the s, the rest p along its
//! domain. Hybrids along domains that have settled do not overlap: sp at 180°, sp² at 120°,
//! sp³ at 109.5°. The overlaps are the orbitals' own integrals, taken once by the double
//! integral, combined by the dot product.

use super::electron_geometry::Geometry;
use crate::chem::orbitals::orbital_at;
use crate::kit::{self, pen};
use crate::math::calculus::area_of;
use crate::math::linear::{cross_of, dot_of};
use crate::math::number::square_root_of;
use crate::math::trigonometry::{cos, sin};
use crate::math::vector_calculus::double_integral;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Switch,
    Tape, Trace, ink,
};

const HYBRIDS: Slider<Pure> = Slider::new(0, Range::new("hybrids made", 2., 4., 4.).whole());

pub const HYBRID_PARAMS: &[Param] = &[HYBRIDS.param];

const ONE: Q<Pure> = Q::new(1.);
const SECOND: Q<Second> = Q::new(1.);

/// The basis: 2s, then 2p along x, y and z (n, l, m).
const BASIS: [(usize, usize, i64); 4] = [(2, 0, 0), (2, 1, 1), (2, 1, -1), (2, 1, 0)];
/// How far out, and with how many strips, the orbitals' integrals are taken.
const FAR: f64 = 24.;
const STRIPS: usize = 40;
const TURNS: usize = 16;
/// Where along its domain a hybrid's height is read, Bohr radii.
const OUT: f64 = 3.;

/// The basis's values at `p` (Bohr radii), each by the orbitals' own law; the 2s taken with
/// its outer part positive, so a hybrid's large lobe points along its domain.
fn basis_at(p: [f64; 3]) -> [f64; 4] {
    let [s, x, y, z] = BASIS.map(|(n, l, m)| orbital_at(n, l, m, p));
    [-s, x, y, z]
}

/// The basis's integrals ∫φ_a φ_b dV, a ≤ b (and the same the other way): over r and cos θ by
/// the double integral, about the axis by the integral's strips.
fn integrals() -> [[f64; 4]; 4] {
    let mut g = [[0.; 4]; 4];
    for a in 0..4 {
        for b in a..4 {
            let v = double_integral(
                |r, u| {
                    let across = square_root_of(1. - u * u);
                    let turn = |phi: f64| {
                        let p = [r * across * cos(phi), r * across * sin(phi), r * u];
                        let f = basis_at(p);
                        f.get(a).copied().unwrap_or(0.) * f.get(b).copied().unwrap_or(0.)
                    };
                    area_of(turn, 0., std::f64::consts::TAU, TURNS) * r * r
                },
                [0., FAR],
                [-1., 1.],
                STRIPS,
            );
            if let Some(row) = g.get_mut(a)
                && let Some(c) = row.get_mut(b)
            {
                *c = v;
            }
            if let Some(row) = g.get_mut(b)
                && let Some(c) = row.get_mut(a)
            {
                *c = v;
            }
        }
    }
    g
}

/// N hybrids along N electron domains.
pub struct Hybridisation {
    /// The domains, pushing one another on a sphere (the electron-geometry lens).
    domains: Geometry,
    pub hybrids: Q<Pure>,
    /// ∫φ_a φ_b dV of the basis, pure numbers (each wave's square adds up to one).
    pub basis: [[Q<Pure>; 4]; 4],
    /// Whether the 2s is mixed in; without, each hybrid is a 2p along its domain alone.
    pub s_mixed: bool,
    /// The first two hybrids' overlap against time.
    pub trail: Tape,
    pub time: Q<Second>,
}

impl Hybridisation {
    pub fn new() -> Self {
        let mut h = Self {
            domains: Geometry::new(),
            hybrids: HYBRIDS.start(),
            basis: integrals().map(|row| row.map(Q::new)),
            s_mixed: true,
            trail: Tape::new(600),
            time: SECOND * 0.,
        };
        h.domains.set(&[h.hybrids.value(), -5.]);
        h
    }
    /// The shares of s and of p in each hybrid, as amplitudes: √(1/N) and √(1 − 1/N).
    fn shares(&self) -> (f64, f64) {
        let n = self.hybrids.value().max(1.);
        if self.s_mixed {
            (square_root_of(1. / n), square_root_of(1. - 1. / n))
        } else {
            (0., 1.)
        }
    }
    /// [`Hybridisation::height`] worked apart: hydrogen's 2s and 2p along their axis in closed
    /// form, ψ₂ₛ = (2 − r)e^(−r/2)/(4√(2π)) taken with its outer part positive, ψ₂ₚ =
    /// r e^(−r/2)/(4√(2π)), mixed by the shares set.
    fn height_law(&self) -> f64 {
        let n = self.hybrids.value().max(1.);
        let (cs, cp) = if self.s_mixed {
            ((1. / n).sqrt(), (1. - 1. / n).sqrt())
        } else {
            (0., 1.)
        };
        let k = (-OUT / 2.).exp() / (4. * (2. * std::f64::consts::PI).sqrt());
        cs * -(2. - OUT) * k + cp * OUT * k
    }
    /// Each hybrid's amounts of the basis: the s's share, the p's along its domain.
    fn amounts(&self) -> Vec<[f64; 4]> {
        let (cs, cp) = self.shares();
        self.domains
            .directions()
            .map(|[x, y, z]| [cs, cp * x, cp * y, cp * z])
            .collect()
    }
    /// ∫h_i h_j dV of two hybrids' amounts: their dot product through the basis's integrals.
    fn overlap(&self, a: [f64; 4], b: [f64; 4]) -> f64 {
        let through = self.basis.map(|row| dot_of(row.map(Q::value), b));
        dot_of(a, through)
    }
    /// The first hybrid's height `OUT` Bohr radii out along its domain: its amounts of the basis
    /// there, each by the orbitals' own law (each divided by its norm).
    fn height(&self) -> f64 {
        let (Some(a), Some(d)) = (
            self.amounts().first().copied(),
            self.domains.directions().next(),
        ) else {
            return 0.;
        };
        let long = square_root_of(dot_of(d, d)).max(1e-12);
        dot_of(a, basis_at(d.map(|c| OUT * c / long)))
    }
    /// The first hybrid's whole chance, the first two's overlap, and the first's share of s.
    fn measured(&self) -> (f64, f64, f64) {
        let c = self.amounts();
        let (Some(a), b) = (c.first().copied(), c.get(1).copied()) else {
            return (0., 0., 0.);
        };
        let whole = self.overlap(a, a);
        let apart = b.map_or(0., |b| self.overlap(a, b));
        let s = self.overlap(a, [1., 0., 0., 0.]);
        (whole, apart, s * s)
    }
    /// A hybrid of amounts `c` at `p`: the basis's values weighted and added.
    fn value(c: [f64; 4], p: [f64; 3]) -> f64 {
        c.iter().zip(basis_at(p)).map(|(c, f)| c * f).sum()
    }
}

impl Default for Hybridisation {
    fn default() -> Self {
        Self::new()
    }
}

impl Model for Hybridisation {
    fn set(&mut self, values: &[f64]) {
        let n = HYBRIDS.read(values);
        if n != self.hybrids {
            self.hybrids = n;
            self.domains.set(&[n.value(), -5.]);
            self.trail.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        match index {
            0 => self.s_mixed = on,
            1 => self.domains.switch(0, on),
            _ => {}
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.domains.step(dt);
        self.time = self.time + SECOND * dt.s();
        let (_, apart, _) = self.measured();
        self.trail.push_timed([self.time.value(), apart]);
    }
    fn observables(&self) -> Vec<Observable> {
        let (whole, apart, s) = self.measured();
        let n = self.hybrids.value().max(1.);
        vec![
            Row::new("a hybrid's whole chance", ONE * whole)
                .against(ONE)
                .row(),
            Row::new("two hybrids' overlap", ONE * apart)
                .against(ONE * 0.)
                .sized(ONE)
                .row(),
            Row::new("a hybrid's share of s", ONE * s)
                .against(ONE / n)
                .row(),
            Row::new("a hybrid's height 3 Bohr radii out", ONE * self.height())
                .against(ONE * self.height_law())
                .row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Each hybrid as the outline of its square about its domain, in the plane of the domain
        // and the view's up, seen from a little above: blue where it is positive, gold where
        // negative; the nucleus in the middle.
        let (sy, cy) = (-0.087f64).sin_cos();
        let (si, ci) = 0.30_f64.sin_cos();
        let origin = [0.72f32, 0.52];
        let seen = |[x, y, z]: [f64; 3]| {
            let u = cy * x + sy * z;
            let depth = cy * z - sy * x;
            let v = ci * y - si * depth;
            [u, v]
        };
        // The line of sight: the direction `seen` flattens away.
        let sight = [-ci * sy, si, ci * cy];
        let r0 = 4.;
        let c = self.amounts();
        for (amounts, d) in c.iter().zip(self.domains.directions()) {
            // A direction across the domain facing the viewer: across both the domain and the
            // line of sight, so each lobe shows its profile (end on, foreshortened, not a line).
            let across = cross_of(sight, d);
            let size = square_root_of(dot_of(across, across)).max(1e-9);
            let e = across.map(|v| v / size);
            let pts: Vec<(f64, [f64; 3])> = (0..=72)
                .map(|i| {
                    let t = std::f64::consts::TAU * f64::from(i) / 72.;
                    let w = [0, 1, 2].map(|k| {
                        t.cos() * d.get(k).copied().unwrap_or(0.)
                            + t.sin() * e.get(k).copied().unwrap_or(0.)
                    });
                    (Self::value(*amounts, w.map(|v| v * r0)), w)
                })
                .collect();
            let top = pts.iter().map(|p| p.0 * p.0).fold(1e-300, f64::max);
            for (sign, color) in [(1., ink::COOL), (-1., ink::GOLD)] {
                let outline: Vec<[f32; 2]> = pts
                    .iter()
                    .map(|(h, w)| {
                        let k = if h * sign > 0. { h * h / top } else { 0. };
                        let [u, v] = seen(*w);
                        [
                            origin[0] + (0.34 * k * u) as f32,
                            origin[1] - (0.34 * k * v) as f32,
                        ]
                    })
                    .collect();
                stage.path(&outline, pen::LINE, color, 0.9, 0.4);
            }
        }
        kit::ball(stage, origin, 0.014, ink::HOT, 0.8);
        let name = match self.hybrids.value().round() as i64 {
            2 => "sp",
            3 => "sp²",
            _ => "sp³",
        };
        stage.tag(
            [0.08, 0.91],
            format!("{name}: s share {} each", crate::short(self.measured().2)),
            ink::INK,
            Anchor::Start,
        );
        kit::note(stage, "each hybrid's square, along its domain");
    }
    fn plot(&self) -> Plot {
        let t = self.time.value();
        Plot {
            x: Axis::new("time", (t - 10.).max(0.), t.max(4.)).of::<Second>(),
            y: Axis::new("two hybrids' overlap", -1.05, 1.05),
            series: vec![
                Series::theory("none", Trace::Level, vec![[0., 0.]]),
                Series::measured("overlap", Trace::Line, self.trail.to_vec(), ink::COOL),
            ],
        }
    }
    fn poke(&mut self) {
        self.domains.poke();
        self.trail.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.72, 0.52])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("electron-geometry", &self.domains)]
    }
    crate::inside!(domains);
}

pub const LENS: Lens = Lens {
    scale: Some(-10),
    params: HYBRID_PARAMS,
    switches: &[
        Switch::term(
            "the 2s mixed in",
            &["a hybrid's share of s", "two hybrids' overlap"],
        ),
        Switch::part(
            "the domains' push",
            "electron-geometry",
            &["two hybrids' overlap"],
        ),
    ],
    poke: Some("Start the domains again"),
    ..super::spine::lens_of("hybridisation", "5B", |_| Box::new(Hybridisation::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A hybrid's height is its basis's waves, each divided by its norm: it meets hydrogen's
    /// closed forms at every count of hybrids, with the s and without, and an integral asked
    /// wrong (which the ratios of the other rows divide away) moves it.
    #[test]
    fn a_hybrid_s_height_reads_the_normed_waves() {
        for n in [2., 3., 4.] {
            for s in [true, false] {
                let mut h = Hybridisation::new();
                h.set(&[n]);
                h.switch(0, s);
                let (got, law) = (h.height(), h.height_law());
                assert!((got / law - 1.).abs() < 0.02, "{n} {s}: {got} {law}");
            }
        }
        let right = Hybridisation::new().height();
        let wrong = crate::law::wrong("accumulation", || Hybridisation::new().height());
        assert!((wrong / right - 1.).abs() > 0.1, "{wrong} {right}");
    }

    #[test]
    fn the_basis_is_orthonormal() {
        let g = integrals();
        for (a, row) in g.iter().enumerate() {
            for (b, v) in row.iter().enumerate() {
                let want = if a == b { 1. } else { 0. };
                assert!((v - want).abs() < 0.03, "{a} {b}: {v}");
            }
        }
    }

    #[test]
    fn settled_hybrids_do_not_overlap_and_share_the_s_equally() {
        for n in [2., 3., 4.] {
            let mut h = Hybridisation::new();
            h.set(&[n]);
            for _ in 0..1200 {
                h.step(crate::dt!(1. / 60.));
            }
            let (whole, apart, s) = h.measured();
            assert!((whole - 1.).abs() < 0.03, "{n}: {whole}");
            assert!(apart.abs() < 0.03, "{n}: {apart}");
            assert!((s - 1. / n).abs() < 0.03, "{n}: {s}");
            // Without the s, p's along the same domains overlap: cos 180°, 120° and 109.5°.
            h.switch(0, false);
            assert!(h.measured().1.abs() > 0.3, "{n}");
        }
    }
}
