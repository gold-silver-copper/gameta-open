//! Why cells are small: particles kicked about by the water (the diffusion lens's very
//! specks, Stokes-Einstein's D) start at a cell's middle and are timed to its membrane. The
//! mean time grows as the square of the radius, R² / 4D across a flat cell: twice as wide,
//! four times as long.

use crate::Switch;
use crate::kit;
use crate::phys::Brownian;
use crate::units::*;
use crate::{Axis, Lens, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

#[derive(Clone)]
pub struct Reach {
    pub specks: Brownian,
    pub cell: f64,
    /// Each speck's steps since it left the middle; the times to the membrane, s.
    pub age: Vec<u64>,
    pub times: Vec<f64>,
    pub ticks: u64,
    pub tried: Vec<[f64; 2]>,
    /// For the chance that a particle touched the membrane between two steps.
    pub dice: crate::Dice,
    /// The part of a tick owed to the next frame.
    pub owed: crate::Carry,
}

pub const REACH_PARAMS: &[Param] = &[
    Param::new("cell's radius", 1., 8., 3.).of::<Micrometre>(),
    Param::new("particle's radius", 50., 1000., 100.)
        .of::<Nanometre>()
        .log(),
];

impl Reach {
    pub fn new(seed: u64) -> Self {
        let mut specks = Brownian::new(seed);
        specks.set(&[300., 100., 0.89]);
        specks.walk.limit = u64::MAX;
        specks.walk.free = false;
        specks.held = true;
        specks.walk.rate = crate::rate!(600.);
        let n = specks.walk.walkers.pos.len();
        Self {
            specks,
            cell: 3.,
            age: vec![0; n],
            times: Vec::new(),
            ticks: 0,
            tried: Vec::new(),
            dice: crate::Dice::new(seed ^ 0xb21d),
            owed: crate::Carry::default(),
        }
    }
    /// D, µm²/s.
    pub fn d(&self) -> f64 {
        self.specks.diffusivity() * 1e12
    }
    /// The law: the mean time from the middle to the edge of a flat cell, R² / 4D, s.
    pub fn law(&self, r: f64) -> f64 {
        r * r / (4. * self.d())
    }
    /// The mean time over the latest arrivals, once each particle has made several trips
    /// (the first arrivals are the quick ones). If by then the particles have not made a
    /// trip each, the time they have all spent travelling over the arrivals (at least one),
    /// which counts the trips still under way.
    pub fn mean(&self) -> Option<f64> {
        let trips = self.times.len() as f64 / self.age.len().max(1) as f64;
        if self.ticks as f64 * self.specks.tau.value() <= 4. * self.law(self.cell) {
            None
        } else if trips >= 1. {
            Some(self.times.iter().sum::<f64>() / self.times.len() as f64)
        } else {
            let travelling: f64 = self
                .age
                .iter()
                .map(|a| *a as f64 * self.specks.tau.value())
                .sum();
            Some((self.times.iter().sum::<f64>() + travelling) / self.times.len().max(1) as f64)
        }
    }
    pub fn clear(&mut self) {
        self.owed = crate::Carry::default();
        self.specks.walk.home();
        self.age.iter_mut().for_each(|a| *a = 0);
        self.times.clear();
        self.ticks = 0;
    }
    /// One step for every speck; those that reach the membrane are timed and start again.
    /// A speck that ends a step inside may still have touched the membrane during it: the
    /// path between two steps is a Brownian bridge, which crosses a wall d₀ and d₁ away
    /// with chance exp(−2 d₀ d₁ / σ²), σ² = 2 D τ the step's spread along the wall's normal.
    pub fn tick(&mut self) {
        self.ticks += 1;
        let before: Vec<f64> = self
            .specks
            .walk
            .walkers
            .pos
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .collect();
        self.specks.walk.walkers.step_all();
        let tau = self.specks.tau.value();
        let r = self.cell;
        let spread = if self.specks.kicks {
            2. * self.d() * tau
        } else {
            0.
        };
        for ((p, a), r0) in self
            .specks
            .walk
            .walkers
            .pos
            .iter_mut()
            .zip(&mut self.age)
            .zip(before)
        {
            *a += 1;
            let r1 = p[0].hypot(p[1]);
            let touched = r1 >= r
                || (spread > 0.
                    && self.dice.range(0., 1.) < (-2. * (r - r0) * (r - r1) / spread).exp());
            if touched {
                self.times.push(*a as f64 * tau);
                *p = [0., 0.];
                *a = 0;
            }
        }
        let over = self.times.len().saturating_sub(4000);
        self.times.drain(..over);
    }
}

impl Model for Reach {
    fn set(&mut self, values: &[f64]) {
        let [r, a] = crate::kit::read(values, REACH_PARAMS);
        if a != self.specks.radius.value() {
            self.specks.set(&[300., a, 0.89]);
            self.tried.clear();
            self.clear();
        }
        if r != self.cell {
            self.cell = r;
            self.clear();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.specks.kicks {
            self.specks.switch(0, on);
            self.clear();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.owed, dt, self.specks.walk.rate) {
            self.tick();
        }
        if let Some(m) = self.mean() {
            let r = self.cell;
            self.tried.retain(|q| (q[0] - r).abs() > 0.1);
            self.tried.push([r, m]);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = Vec::new();
        if let Some(m) = self.mean() {
            out.push(
                Observable::new("time to the membrane, mean", m)
                    .of::<Second>()
                    .against(self.law(self.cell)),
            );
        }
        out.push(Observable::new("particles timed", self.times.len() as f64));
        out.push(
            Observable::new("D (Stokes-Einstein)", self.d()).of::<SquareMicrometrePerSecond>(),
        );
        out
    }
    fn draw(&self, stage: &mut Stage) {
        let c = [0.8f32, 0.5f32];
        let k = 0.42 / self.cell as f32;
        stage.disc(c, 0.42, ink::WARM, 0.08, 0.);
        stage.ring(c, 0.42, 0.006, ink::WARM, 0.8, 0.3);
        stage.disc(c, 0.008, ink::INK, 0.8, 0.3);
        for p in &self.specks.walk.walkers.pos {
            stage.disc(
                [c[0] + p[0] as f32 * k, c[1] + p[1] as f32 * k],
                0.004,
                ink::COOL,
                0.85,
                0.4,
            );
        }
        kit::note(
            stage,
            format!("a cell {} µm from middle to edge", crate::short(self.cell)),
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("cell's radius", 0., 8.5).of::<crate::units::Micrometre>(),
            y: Axis::new("time to the membrane", 0., self.law(8.) * 1.1)
                .of::<crate::units::Second>(),
            series: vec![
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::COOL),
                Series::law("the law", 0., 8.5, 60, |r| self.law(r)),
            ],
        }
    }
    fn poke(&mut self) {
        self.tried.clear();
        self.clear();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("diffusion", &self.specks)]
    }
    crate::inside!(specks);
    /// The flat cell to scale with every particle at its place, as large as it is. `D(0)`
    /// the particles, `D(1)` the cell's radius, µm, `D(2)` a particle's, µm, `D(16 + 2i)`,
    /// `D(17 + 2i)` particle i's place, µm from the middle.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        // Close enough that the cell and its 1 µm bar fill the view (0.25 world units a µm).
        let r = (self.cell * 0.25) as f32;
        let mut s = Solid::new(
            "flatcell",
            View {
                at: [0., 0., 0.15 + 0.15 * r],
                distance: 1.0 + 2.6 * r,
                yaw: 0.,
                pitch: 0.95,
            },
        );
        let pos = &self.specks.walk.walkers.pos;
        s.put(0, pos.len() as f32);
        s.put(1, self.cell as f32);
        s.put(2, (self.specks.radius.value() / 1000.) as f32);
        for (i, p) in pos.iter().enumerate() {
            s.put(16 + 2 * i, p[0] as f32);
            s.put(17 + 2 * i, p[1] as f32);
        }
        s.key(&[
            (
                format!("a cell {} µm from middle to edge", crate::short(self.cell)),
                ink::WARM,
            ),
            (
                format!(
                    "{} particles of {} nm, each from the middle",
                    pos.len(),
                    crate::short(self.specks.radius.value())
                ),
                ink::COOL,
            ),
        ]);
        s.label(
            [0., 0.05, (self.cell * 0.25) as f32 + 0.3],
            "1 µm",
            ink::MUTED,
        );
        s.spots = vec![Some([0., 0.05, 0.])];
        Some(s)
    }
}

pub const REACH: Lens = Lens {
    scale: Some(-6),
    built_from: &["diffusion"],
    params: REACH_PARAMS,
    switches: &[Switch::part(
        "thermal kicks",
        "diffusion",
        &["time to the membrane, mean"],
    )],
    poke: Some("Time them again"),
    ..Lens::new(
        "cell-size",
        "Why cells are small",
        crate::Level::Biology,
        "2A",
        |seed| Box::new(Reach::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell made anew owes nothing of the last one's tick: 1.6 ticks, a new radius, then
    /// half a tick: no tick.
    #[test]
    fn a_cell_made_anew_owes_no_part_of_a_tick() {
        let mut r = Reach::new(1);
        let rate = r.specks.walk.rate.per();
        r.step(crate::Dt::new(1.6 / rate).unwrap());
        assert_eq!(r.ticks, 1);
        r.set(&[5., 100.]);
        r.step(crate::Dt::new(0.5 / rate).unwrap());
        assert_eq!(r.ticks, 0);
    }

    /// A second of a screen of any frame rate ticks the walk its rate's worth, to a tick.
    #[test]
    fn a_fast_screen_ticks_the_walk_as_often_as_a_slow_one() {
        let mut r = Reach::new(4);
        for _ in 0..700 {
            r.step(crate::dt!(1. / 700.));
        }
        assert!((599..=601).contains(&r.ticks), "{}", r.ticks);
    }

    #[test]
    fn every_particle_is_drawn_where_it_is_and_inside_the_cell() {
        let mut r = Reach::new(4);
        for _ in 0..50 {
            r.step(crate::dt!(0.05));
            let s = r.solid().unwrap();
            let pos = &r.specks.walk.walkers.pos;
            assert!(16 + 2 * pos.len() <= 4096);
            for (i, p) in pos.iter().enumerate() {
                let x = s.data.get(16 + 2 * i).copied().unwrap_or(f32::NAN);
                let y = s.data.get(17 + 2 * i).copied().unwrap_or(f32::NAN);
                assert_eq!((x, y), (p[0] as f32, p[1] as f32));
                assert!(p[0].hypot(p[1]) < r.cell);
            }
        }
    }

    #[test]
    fn the_time_to_the_edge_grows_as_the_square_of_the_radius() {
        let mut c = Reach::new(2);
        c.set(&[2., 100.]);
        // Long enough that the first, quickest arrivals no longer weigh on the mean.
        for _ in 0..1500 {
            c.tick();
        }
        let t2 = c.mean().unwrap_or(0.);
        assert!((t2 / c.law(2.) - 1.).abs() < 0.12, "{t2} {}", c.law(2.));
        // At the lens's own radius, after long counting, the mean is the law's within 3 %.
        let mut d = Reach::new(5);
        for _ in 0..6000 {
            d.tick();
        }
        let t3 = d.mean().unwrap_or(0.);
        assert!((t3 / d.law(3.) - 1.).abs() < 0.03, "{t3} {}", d.law(3.));
        let mut w = Reach::new(2);
        w.set(&[4., 100.]);
        for _ in 0..4000 {
            w.tick();
        }
        let t4 = w.mean().unwrap_or(0.);
        assert!((t4 / t2 - 4.).abs() < 0.6, "{t2} {t4}");
        // Without thermal kicks nothing arrives: the time counted grows far past the law's.
        let mut still = Reach::new(5);
        still.switch(0, false);
        for _ in 0..6000 {
            still.tick();
        }
        let t = still.mean().unwrap_or(0.);
        assert!(still.times.is_empty() && t > 10. * still.law(3.), "{t}");
    }
}
