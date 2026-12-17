use crate::Switch;
use crate::phys::Fick;
use crate::units::*;
use crate::{Anchor, Axis, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Trace, ink};

/// A round cell fed through its membrane: what comes in grows as its surface, what it
/// needs as its volume.
#[derive(Clone)]
pub struct SurfaceVolume {
    /// A patch of the membrane: walkers crossing a layer.
    pub membrane: Fick,
    pub radius: f64,
    pub lets_in: f64,
    pub needs: f64,
    pub round: bool,
    /// Whether what it needs crosses the membrane at the layer's measured flow (Fick);
    /// without it, nothing crosses.
    pub crossing: bool,
}

pub const SV_PARAMS: &[Param] = &[
    Param::new("cell's radius", 1., 50., 10.).of::<Micrometre>(),
    Param::new("a µm² of membrane lets in", 1., 10., 3.).of::<AttomolePerSecond>(),
    Param::new("a µm³ of cell needs", 0.2, 3., 1.).of::<AttomolePerSecond>(),
];
/// A flat cell's thickness, µm.
pub const SHEET: f64 = 2.;

impl SurfaceVolume {
    pub fn new(seed: u64) -> Self {
        let mut membrane = Fick::new(seed);
        membrane.set(&[10., 20.]);
        for _ in 0..24_000 {
            membrane.tick();
        }
        Self {
            membrane,
            radius: 10.,
            lets_in: 3.,
            needs: 1.,
            round: true,
            crossing: true,
        }
    }
    /// Surface over volume, 1/µm: a ball's 3/R, a flat sheet's two faces over its thickness.
    pub fn surface_over_volume(&self) -> f64 {
        if self.round {
            3. / self.radius
        } else {
            2. / SHEET
        }
    }
    /// What comes in over what is needed, from the membrane's measured flow.
    pub fn fed(&self) -> f64 {
        let through = if self.crossing {
            self.membrane.flux() / self.membrane.law()
        } else {
            0.
        };
        self.lets_in * through * self.surface_over_volume() / self.needs
    }
    /// The law for a ball: 3 J / (q R).
    pub fn law_at(&self, radius: f64) -> f64 {
        3. * self.lets_in / (self.needs * radius)
    }
}

impl Model for SurfaceVolume {
    fn set(&mut self, values: &[f64]) {
        [self.radius, self.lets_in, self.needs] = crate::kit::read(values, SV_PARAMS);
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.round = on;
        }
        if index == 1 {
            self.crossing = on;
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.membrane.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("comes in, over what is needed", self.fed())
                .against(self.law_at(self.radius)),
            Observable::new("surface over volume", self.surface_over_volume())
                .of::<PerMicrometre>(),
            Observable::new("largest ball that is fed", 3. * self.lets_in / self.needs)
                .of::<Micrometre>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let fed = self.fed();
        let c = if fed >= 1. { ink::GREEN } else { ink::HOT };
        let centre = [0.8f32, 0.52f32];
        let t = self.membrane.walk.walkers.steps as f32 * 0.004;
        if self.round {
            let r = 0.06 + 0.34 * (self.radius / 50.) as f32;
            stage.disc(centre, r, c, 0.25, 0.2);
            stage.ring(centre, r, 0.004, ink::GOLD, 1., 0.5);
            // Arrows in through the membrane, as many as the rim has room for.
            let n = ((r * 60.) as usize).max(6);
            for i in 0..n {
                let a = i as f64 / n as f64 * std::f64::consts::TAU;
                let pulse = 0.02 * (t + i as f32).sin().abs();
                let from = crate::kit::at_angle(centre, r + 0.05 + pulse, a);
                let to = crate::kit::at_angle(centre, r - 0.01, a);
                stage.arrow(from, to, 0.002, ink::GOLD, 0.8, 0.2);
            }
        } else {
            let w = 0.1 + 0.6 * (self.radius / 50.) as f32;
            stage.rect([0.8 - w, 0.49], [0.8 + w, 0.55], 0.02, c, 0.4, 0.2);
            for i in 0..((w * 40.) as usize).max(4) {
                let x = 0.8 - w + 2. * w * (i as f32 + 0.5) / ((w * 40.) as usize).max(4) as f32;
                stage.arrow([x, 0.42], [x, 0.485], 0.002, ink::GOLD, 0.8, 0.2);
                stage.arrow([x, 0.62], [x, 0.555], 0.002, ink::GOLD, 0.8, 0.2);
            }
        }
        stage.tag(
            [0.1, 0.08],
            if fed >= 1. {
                "fed: more comes in than it needs"
            } else {
                "starved: it needs more than comes in"
            },
            c,
            Anchor::Start,
        );
        stage.tag(
            [0.1, 0.95],
            format!("{} µm from middle to edge", crate::short(self.radius)),
            ink::MUTED,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("cell's radius", 0., 50.).of::<crate::units::Micrometre>(),
            y: Axis::new("comes in, over what is needed", 0., 4.),
            series: vec![
                Series::measured(
                    "this cell",
                    Trace::Dots,
                    vec![[self.radius, self.fed().min(4.)]],
                    ink::GOLD,
                ),
                Series::law("the law", 1., 50., 100, |r| self.law_at(r).min(8.)),
                Series::theory("just fed", Trace::Level, vec![[0., 1.]]),
            ],
        }
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let r = 0.06 + 0.34 * (self.radius / 50.) as f32;
        vec![Some([0.8 + r * 0.7, 0.52 - r * 0.7])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("fick", &self.membrane)]
    }
    crate::inside!(membrane);
    /// The cell to scale, its carriers as many as its surface holds and the things that use
    /// what comes in as many as its volume holds (one density each), the largest fed ball
    /// as a ring. `D(0)` the radius, µm, `D(1)` 1 round, `D(2)` the largest fed ball's
    /// radius, µm, `D(3)` what comes in over what is needed.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        // Close enough that the cell, and the fed ring when it is near its size, fill the view.
        let fed_r = 3. * self.lets_in / self.needs;
        let extent = (self.radius.max(fed_r.min(1.5 * self.radius)) * 0.04) as f32;
        let mut s = Solid::new(
            "roundcell",
            View {
                at: [0., 0., 0.],
                distance: 0.5 + 3.2 * extent,
                yaw: 0.35,
                pitch: 0.35,
            },
        );
        let fed = self.fed();
        s.put(0, self.radius as f32);
        s.put(1, if self.round { 1. } else { 0. });
        s.put(2, fed_r as f32);
        s.put(3, fed as f32);
        s.key(&[
            (
                format!(
                    "{} µm; comes in over needed {fed}: {}",
                    crate::short(self.radius),
                    if fed >= 1. { "fed" } else { "starved" },
                    fed = crate::short(fed)
                ),
                if fed >= 1. { ink::GREEN } else { ink::HOT },
            ),
            (
                format!(
                    "green ring: the largest ball fed, {} µm",
                    crate::short(3. * self.lets_in / self.needs)
                ),
                ink::GREEN,
            ),
        ]);
        let r = (self.radius * 0.04) as f32;
        s.spots = vec![Some([-r * 0.7, r * 0.5, -r * 0.5])];
        Some(s)
    }
}

pub const SURFACE_VOLUME: Lens = Lens {
    scale: Some(-5),
    built_from: &["fick"],
    params: SV_PARAMS,
    switches: &[
        Switch::term("the round shape", &["comes in, over what is needed"]),
        Switch::part(
            "what crosses the membrane",
            "fick",
            &["comes in, over what is needed"],
        ),
    ],
    ..Lens::new(
        "surface-volume",
        "A cell's surface falls behind its volume",
        Level::Biology,
        "2A",
        |seed| Box::new(SurfaceVolume::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen of more frames a second than the membrane's ticks still ticks it as often.
    #[test]
    fn a_fast_screen_ticks_the_membrane_as_often_as_a_slow_one() {
        let mut c = SurfaceVolume::new(3);
        let before = c.membrane.walk.walkers.steps;
        for _ in 0..300 {
            c.step(crate::dt!(1. / 300.));
        }
        let ticks = c.membrane.walk.walkers.steps - before;
        assert!((239..=241).contains(&ticks), "{ticks}");
    }

    #[test]
    fn the_scene_is_the_cell_s_size_and_shape_and_the_largest_fed_ball() {
        let mut c = SurfaceVolume::new(2);
        for (r, round) in [(5., true), (40., true), (20., false)] {
            c.set(&[r, 3., 1.]);
            c.switch(0, round);
            c.step(crate::dt!(0.05));
            let s = c.solid().unwrap();
            let d = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
            assert_eq!(d(0), r as f32);
            assert_eq!(d(1), if round { 1. } else { 0. });
            assert_eq!(d(2), 9.);
            assert_eq!(d(3), c.fed() as f32);
        }
    }
    #[test]
    fn a_ball_twice_as_wide_is_half_as_well_fed_and_a_sheet_does_not_care() {
        let mut c = SurfaceVolume::new(8);
        let at = |c: &mut SurfaceVolume, r: f64| {
            c.set(&[r, 3., 1.]);
            c.fed()
        };
        let (small, large) = (at(&mut c, 5.), at(&mut c, 10.));
        assert!((small / large - 2.).abs() < 1e-9);
        assert!((large / c.law_at(10.) - 1.).abs() < 0.05, "{large}");
        c.switch(0, false);
        assert!((at(&mut c, 5.) / at(&mut c, 40.) - 1.).abs() < 1e-9);
        // With nothing crossing the membrane, nothing comes in.
        let mut shut = SurfaceVolume::new(8);
        shut.switch(1, false);
        assert!(shut.fed().abs() < 1e-12 && shut.law_at(10.) > 0.5);
    }
}
