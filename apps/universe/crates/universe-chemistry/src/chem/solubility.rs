//! A salt dissolving until it can dissolve no more: ions leave the solid at a steady
//! chance (as long as there is solid), and an A⁺ and a B⁻ meeting in the water fall back
//! onto it, chance meetings and their rate equations. It stops where [A⁺][B⁻] reaches the
//! solubility product; B⁻ already in the water (a common ion) leaves less room for the salt.

use crate::Switch;
use crate::kit;
use crate::math::MassAction;
use crate::math::Reaction;
use crate::units::*;
use crate::{
    Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Tape,
    Trace, ink,
};

#[derive(Clone)]
pub struct Salt {
    pub water: MassAction,
    /// Units of the solid left.
    pub solid: u64,
    pub ksp: Q<MillimolarSquared>,
    pub common: Q<Millimolar>,
    pub falling: bool,
    pub product: Tape,
    pub last: (u64, u64),
    tried: Vec<[f64; 2]>,
    /// [A⁺] and [A⁺][B⁻], running means over about two seconds of the model's.
    pub mean: (Q<Millimolar>, Q<MillimolarSquared>),
}

const KSP: Slider<MillimolarSquared> = Slider::new(
    0,
    Range::new("solubility product", 0.25, 4., 1.).sym("K_sp"),
);
const COMMON: Slider<Millimolar> =
    Slider::new(1, Range::new("B⁻ already in the water", 0., 4., 0.));
pub const SALT_PARAMS: &[Param] = &[KSP.param, COMMON.param];
const MM: Q<Millimolar> = Q::new(1.);
const MM2: Q<MillimolarSquared> = Q::new(1.);
/// Ions a mM; a meeting's chance a second; the solid at the start.
pub const PER: f64 = 200.;
pub const MEET: f64 = 0.01;
pub const SOLID: u64 = 1200;

impl Salt {
    pub fn new(seed: u64) -> Self {
        let water = MassAction::new(
            seed,
            &[("A⁺", ink::COOL), ("B⁻", ink::WARM)],
            &[0, 0],
            vec![
                Reaction::new(&[], &[0, 1], 0.),
                Reaction::new(&[0, 1], &[], MEET),
            ],
        );
        let mut s = Self {
            water,
            solid: SOLID,
            ksp: KSP.start(),
            common: COMMON.start(),
            falling: true,
            product: Tape::new(900),
            last: (0, 0),
            tried: Vec::new(),
            mean: (MM * 0., MM2 * 0.),
        };
        s.again();
        s
    }
    pub fn again(&mut self) {
        let b = (self.common.value() * PER).round() as u64;
        self.water.refill(&[0, b]);
        self.solid = SOLID;
        self.last = (0, 0);
        self.product.clear();
        self.rates();
    }
    pub fn rates(&mut self) {
        // Leaving the solid: Ksp's worth of meetings a second, steady while there is solid.
        let leave = if self.solid > 0 {
            self.ksp.value() * PER * PER * MEET
        } else {
            0.
        };
        self.water.e.set_rate(0, leave);
        self.water
            .e
            .set_rate(1, if self.falling { MEET } else { 0. });
    }
    pub fn conc(&self, i: usize) -> f64 {
        self.water.count(i) as f64 / PER
    }
    /// [A⁺][B⁻], mM².
    pub fn quotient(&self) -> f64 {
        self.conc(0) * self.conc(1)
    }
    /// The salt dissolved, mM, by the law: s (s + c) = Ksp.
    pub fn law(&self, c: f64) -> f64 {
        (-c + (c * c + 4. * self.ksp.value()).sqrt()) / 2.
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let mut left = crate::bounded(dt, crate::step!(0.02));
        while left.s() > 1e-12 {
            let h = left.at_most(0.02);
            left -= h;
            self.rates();
            self.water.advance(h);
            let f = |i: usize| self.water.e.fired.get(i).copied().unwrap_or(0);
            let (out, back) = (f(0), f(1));
            let gone = out.saturating_sub(self.last.0);
            let came = back.saturating_sub(self.last.1);
            self.last = (out, back);
            self.solid = (self.solid + came).saturating_sub(gone);
            let k = (-h.s() / 2.).exp();
            self.mean = (
                self.mean.0 * k + MM * (self.conc(0) * (1. - k)),
                self.mean.1 * k + MM2 * (self.quotient() * (1. - k)),
            );
        }
        self.product
            .push_timed([self.water.e.time, self.quotient()]);
        if self.water.e.time > 20. && self.solid > 0 {
            let (c, s) = (self.common.value(), self.mean.0.value());
            self.tried.retain(|q| (q[0] - c).abs() > 0.05);
            self.tried.push([c, s]);
        }
    }
}

/// The beaker in three dimensions (`solid/crystal.wgsl`): the crystal's ions an edge and
/// apart; the water's lattice of places (from `CR_LO`, `CR_GAP` apart, `CR_N` of them a
/// side), and where in the buffer they start.
pub const CR_EDGE: usize = 16;
pub const CR_SPACING: f64 = 0.11;
pub const CR_FLOOR: f64 = -1.0;
pub const CR_LO: [f64; 3] = [-1.7, -1.0, -1.3];
pub const CR_GAP: f64 = 0.2;
pub const CR_N: [usize; 3] = [17, 12, 13];
pub const CR_CELLS: usize = 16;

impl Salt {
    /// The places in the water an ion may stand at: inside the beaker (radius 1.85) and clear
    /// of the crystal, in a fixed shuffled order, so a place keeps its ion as the counts move.
    pub fn water_places(&self) -> Vec<usize> {
        let layers = (2 * self.solid as usize).div_ceil(CR_EDGE * CR_EDGE);
        let top = CR_FLOOR + CR_SPACING * layers as f64 + 0.05;
        let side = CR_SPACING * CR_EDGE as f64 / 2. + 0.05;
        let [nx, ny, nz] = CR_N;
        let mut out: Vec<usize> = (0..nx * ny * nz)
            .filter(|k| {
                let (x, y, z) = (k % nx, (k / nx) % ny, k / (nx * ny));
                let [lx, ly, lz] = CR_LO;
                let mid = |i: usize, lo: f64| lo + (i as f64 + 0.5) * CR_GAP;
                let (px, py, pz) = (mid(x, lx), mid(y, ly), mid(z, lz));
                let clear = |c: f64, edge: f64| (c.abs() - CR_GAP / 2.) > edge;
                px.hypot(pz) < 1.85
                    && (py - CR_GAP / 2. > top || clear(px, side) || clear(pz, side))
            })
            .collect();
        out.sort_by_key(|k| (*k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32);
        out
    }
    /// Ions in the water each drawn ion stands for: one, unless there are more ions than
    /// nine in ten of the places.
    pub fn ions_per_drawn(&self) -> u64 {
        let total = self.water.count(0) + self.water.count(1);
        let room = (self.water_places().len() as f64 * 0.9).max(1.);
        (total as f64 / room).ceil().max(1.) as u64
    }
}

impl Model for Salt {
    fn set(&mut self, values: &[f64]) {
        let (k, c) = (KSP.read(values), COMMON.read(values));
        if (k, c) != (self.ksp, self.common) {
            if k != self.ksp {
                self.tried.clear();
            }
            (self.ksp, self.common) = (k, c);
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.falling {
            self.falling = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 4.);
        if self.water.e.time > 60. {
            self.again();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let product = Row::new("[A⁺][B⁻], over 2 s", self.mean.1);
        let dissolved = Row::new("salt dissolved, [A⁺]", self.mean.0);
        let solid = Count::new("solid left", self.solid, "units").row();
        // The law holds once there was salt enough to saturate the water: so much was put in,
        // whatever has become of it since.
        let c = self.common.value();
        if self.water.e.time > 15. && SOLID as f64 / PER > self.law(c) {
            vec![
                product.against(self.ksp).row(),
                dissolved.against(MM * self.law(c)).row(),
                solid,
            ]
        } else {
            vec![product.row(), dissolved.row(), solid]
        }
    }
    /// A beaker on the bench: the salt's crystal on its floor, A⁺ and B⁻ in their checker
    /// lattice, as many formula units as the model has left solid; the ions in the water
    /// above it as counted; their product against Ksp.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Flask, Glyph, Shape, bench};
        use crate::kit::{light, shade};
        bench(stage, 0.04, 1.0, 0.92);
        let mut f = Flask::new(Shape::Beaker, [0.47, 0.92], 0.74, 0.76);
        f.level = 0.88;
        f.tint = ink::COOL;
        f.strength = 0.12;
        f.draw_liquid(stage);
        // The crystal: a checker of A⁺ and B⁻ heaped from the floor, two to a formula unit.
        let cols = 56usize;
        let cell = 0.0105f32;
        let x0 = f.foot[0] - cols as f32 * cell / 2.;
        let cubes = (self.solid as usize) * 2;
        for k in 0..cubes.min(4000) {
            let (c, r) = (k % cols, k / cols);
            let at = [
                x0 + (c as f32 + 0.5) * cell,
                f.foot[1] - 0.008 - (r as f32 + 0.5) * cell,
            ];
            let k_ink = if (c + r) % 2 == 0 {
                ink::COOL
            } else {
                ink::WARM
            };
            stage.rect(
                [at[0] - cell * 0.46, at[1] - cell * 0.46],
                [at[0] + cell * 0.46, at[1] + cell * 0.46],
                0.001,
                shade(k_ink, 0.35),
                1.,
                0.,
            );
            stage.rect(
                [at[0] - cell * 0.3, at[1] - cell * 0.38],
                [at[0] + cell * 0.2, at[1] - cell * 0.05],
                0.001,
                light(k_ink, 0.2),
                0.8,
                0.,
            );
        }
        let rows = cubes.div_ceil(cols) as f32;
        let mut water = f;
        // The ions: in the water above the crystal.
        water.foot[1] = f.foot[1] - rows * cell - 0.02;
        water.tall = (water.foot[1] - f.surface()).max(0.05);
        water.level = 1.;
        let n = |k: usize| self.water.count(k) as usize;
        water.draw_molecules(
            stage,
            &[
                (n(0), Glyph::Ball(ink::COOL)),
                (n(1), Glyph::Ball(ink::WARM)),
            ],
            0.0055,
        );
        f.draw_glass(stage);
        let c = |k: usize| self.water.count(k) as f64 / PER;
        kit::legend(
            stage,
            [1.02, 0.14],
            &[
                (format!("A⁺ {} mM", crate::short(c(0))), ink::COOL),
                (format!("B⁻ {} mM", crate::short(c(1))), ink::WARM),
                (
                    format!("[A⁺][B⁻] {} mM²", crate::short(c(0) * c(1))),
                    ink::INK,
                ),
                (
                    format!("Ksp {} mM²", crate::short(self.ksp.value())),
                    ink::MUTED,
                ),
                (format!("solid left {}", self.solid), ink::MUTED),
                (format!("{} s", crate::short(self.water.e.time)), ink::MUTED),
            ],
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("B⁻ already in the water", 0., 4.).of::<crate::units::Millimolar>(),
            y: Axis::new("salt dissolved", 0., self.law(0.) * 1.3).of::<crate::units::Millimolar>(),
            series: vec![
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::COOL),
                Series::law("the law", 0., 4., 60, |c| self.law(c)),
            ],
        }
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.47, 0.5])]
    }
    /// The state the crystal scene reads: the solid's ions (two a formula unit), and each
    /// place in the water holding nothing (0), an A⁺ (1) or a B⁻ (2), as many as counted.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "crystal",
            View {
                at: [0., -0.15, 0.],
                distance: 6.,
                yaw: 0.55,
                pitch: 0.42,
            },
        );
        s.put(0, (2 * self.solid) as f32);
        s.put(1, CR_EDGE as f32);
        s.put(2, CR_SPACING as f32);
        let [nx, ny, nz] = CR_N;
        s.put(CR_CELLS + nx * ny * nz - 1, 0.);
        let per = self.ions_per_drawn();
        let (a, b) = (
            (self.water.count(0) / per) as usize,
            (self.water.count(1) / per) as usize,
        );
        for (i, k) in self.water_places().into_iter().enumerate() {
            let held = if i < a {
                1.
            } else if i < a + b {
                2.
            } else {
                0.
            };
            s.put(CR_CELLS + k, held);
        }
        let c = |k: usize| self.water.count(k) as f64 / PER;
        let lines = [
            (format!("A⁺ {} mM", crate::short(c(0))), ink::COOL),
            (format!("B⁻ {} mM", crate::short(c(1))), ink::HOT),
            (
                format!("[A⁺][B⁻] {} mM²", crate::short(c(0) * c(1))),
                ink::INK,
            ),
            (
                format!("Ksp {} mM²", crate::short(self.ksp.value())),
                ink::MUTED,
            ),
            (format!("solid left {} units", self.solid), ink::MUTED),
        ];
        for (i, (t, col)) in lines.into_iter().enumerate() {
            s.flat
                .tag([0.06, 0.08 + 0.06 * i as f32], t, col, crate::Anchor::Start);
        }
        if per > 1 {
            s.flat.tag(
                [1.54, 0.93],
                format!("one ion drawn in the water for {per}"),
                ink::MUTED,
                crate::Anchor::End,
            );
        }
        let layers = (2 * self.solid as usize).div_ceil(CR_EDGE * CR_EDGE);
        let top = CR_FLOOR + CR_SPACING * layers as f64;
        if self.solid > 0 {
            s.label([0., top as f32 + 0.15, 0.], "the crystal", ink::GOLD);
        }
        s.spots = vec![Some([0., (top + 0.4) as f32, 0.])];
        Some(s)
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("mass-action", &self.water)]
    }
}

pub const SALT: Lens = Lens {
    scale: Some(-2),
    formula: Some("solubility-product"),
    params: SALT_PARAMS,
    switches: &[Switch::term(
        "ions falling back onto the solid",
        &["[A⁺][B⁻], over 2 s", "salt dissolved, [A⁺]"],
    )],
    poke: Some("Fresh water"),
    ..super::spine::lens_of("solubility", "5A", |seed| Box::new(Salt::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of no time keeps no more of the ion product.
    #[test]
    fn a_run_of_no_time_keeps_no_more_of_the_product() {
        let mut s = Salt::new(1);
        s.advance(crate::dt!(0.1));
        let n = s.product.len();
        s.advance(crate::dt!(0.));
        assert_eq!(s.product.len(), n);
    }

    fn saturate(s: &mut Salt) -> (f64, f64) {
        s.advance(crate::dt!(30.));
        let (mut q, mut a) = (0., 0.);
        for _ in 0..100 {
            s.advance(crate::dt!(0.2));
            q += s.quotient();
            a += s.conc(0);
        }
        (q / 100., a / 100.)
    }

    #[test]
    fn it_stops_at_the_solubility_product_and_a_common_ion_holds_it_back() {
        let mut s = Salt::new(1);
        let (q, a) = saturate(&mut s);
        assert!((q - 1.).abs() < 0.08, "{q}");
        assert!((a - 1.).abs() < 0.06, "{a}");
        s.set(&[1., 2.]);
        let (q, a) = saturate(&mut s);
        assert!((q - 1.).abs() < 0.08, "{q}");
        assert!((a / s.law(2.) - 1.).abs() < 0.1, "{a} {}", s.law(2.));
        let mut all = Salt::new(1);
        all.switch(0, false);
        all.advance(crate::dt!(30.));
        assert_eq!(all.solid, 0);
        assert!(all.quotient() > 20., "{}", all.quotient());
    }
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn the_legend_writes_the_models_ions_and_solid() {
        let mut s = Salt::new(2);
        for _ in 0..40 {
            s.step(crate::dt!(0.1));
        }
        let mut stage = Stage::default();
        s.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        let c = |k: usize| s.water.count(k) as f64 / PER;
        assert!(has(format!("A⁺ {} mM", crate::short(c(0)))));
        assert!(has(format!("solid left {}", s.solid)));
    }
}

#[cfg(test)]
mod solid_tests {
    use super::*;

    #[test]
    fn the_beaker_holds_the_models_crystal_and_its_ions_in_the_water() {
        let mut salt = Salt::new(3);
        for _ in 0..100 {
            salt.step(crate::dt!(0.1));
        }
        let s = salt.solid().unwrap();
        let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        assert_eq!(d(0), (2 * salt.solid) as f32);
        let places = salt.water_places();
        let held = |v: f32| {
            (0..CR_N[0] * CR_N[1] * CR_N[2])
                .filter(|k| d(CR_CELLS + k) == v)
                .collect::<Vec<_>>()
        };
        let per = salt.ions_per_drawn();
        let (a, b) = (held(1.), held(2.));
        assert_eq!(a.len() as u64, salt.water.count(0) / per);
        assert_eq!(b.len() as u64, salt.water.count(1) / per);
        assert!(a.len() + b.len() > 50);
        // Every ion stands at a place in the water above the crystal, inside the beaker.
        assert!(a.iter().chain(&b).all(|k| places.contains(k)));
    }
}
