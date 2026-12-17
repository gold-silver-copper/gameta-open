//! A bead sliding on a hilly wire: what it loses in height it has in speed.

use crate::Switch;
use crate::kit;
use crate::kit::Graph;
use crate::math::functions::point_of;
use crate::math::number::{power_of, square_root_of};
use crate::math::trigonometry::cos;
use crate::math::{Method, Stepper};
use crate::phys::constants::STANDARD_GRAVITY;
use crate::phys::energy::kept_of;
use crate::phys::kinematics::measure::{seconds, state};
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

/// Gravity, in m/s², for the wire's own equations of motion.
const G: f64 = STANDARD_GRAVITY.value();

/// A bead sliding on a hilly track: what it loses in height it has in speed.
#[derive(Clone)]
struct Coaster {
    /// How far along (across), m, and how fast that changes.
    pub s: Stepper,
    pub height: Q<Metre>,
    pub smooth: bool,
    pub fastest: Q<MetrePerSecond>,
    /// How long it has stood still, or been past the end.
    pub rest: Q<Second>,
}

const HEIGHT: Slider<Metre> =
    Slider::new(0, Range::new("first hill's height", 1., 5., 3.).sym("h"));

pub const COASTER_PARAMS: &[Param] = &[HEIGHT.param];
/// The track's length across, m; the rubbing, when the track is rough.
const TRACK: f64 = 8.;
pub const ROUGH: f64 = 0.08;
/// Where it is let go across, and how long it stands still before it starts again.
const LET_GO: Q<Metre> = Q::new(0.05);
const AT_REST: Q<Second> = Q::new(1.);

impl Coaster {
    pub fn new() -> Self {
        let mut c = Self {
            s: Stepper::new(vec![0.05, 0.], crate::step!(0.0005), Method::Symplectic),
            height: HEIGHT.start(),
            smooth: true,
            fastest: Q::new(0.),
            rest: Q::new(0.),
        };
        c.s.what = ("across", crate::units::measure::<crate::units::Metre>());
        c
    }
    /// The track's height at `x`: a hill, a valley, a lower hill, and out (the cosine's and
    /// the power's own laws).
    pub fn track(&self, x: f64) -> f64 {
        self.height.value() * power_of(cos(PI * x / 4.), 2) * (1. - 0.09 * x)
    }
    /// The track's height at a place across, worked apart.
    pub fn height_at(&self, x: Q<Metre>) -> Q<Metre> {
        let x = x.value();
        self.height * ((PI * x / 4.).cos().powi(2) * (1. - 0.09 * x))
    }
    /// The track's height under the bead now.
    pub fn here(&self) -> Q<Metre> {
        self.height_at(state(&self.s, 0))
    }
    /// The height it was let go from.
    pub fn let_go_height(&self) -> Q<Metre> {
        self.height_at(LET_GO)
    }
    pub fn slope(&self, x: f64) -> f64 {
        (self.track(x + 1e-5) - self.track(x - 1e-5)) / 2e-5
    }
    pub fn bend(&self, x: f64) -> f64 {
        (self.track(x + 1e-4) - 2. * self.track(x) + self.track(x - 1e-4)) / 1e-8
    }
    pub fn state(&self) -> (f64, f64) {
        (self.s.first(), state::<MetrePerSecond>(&self.s, 1).value())
    }
    /// Its speed along the track: across, and up the slope with it (the roots' and the
    /// power's own laws).
    pub fn speed(&self) -> Q<MetrePerSecond> {
        let across: Q<MetrePerSecond> = state(&self.s, 1);
        across.abs() * square_root_of(1. + power_of(self.slope(self.state().0), 2))
    }
    /// The law: the speed where it is, √(2g × the height lost).
    pub fn law(&self) -> Q<MetrePerSecond> {
        Self::fall_speed((self.let_go_height() - self.here()).max(Q::new(0.)))
    }
    /// The speed of a fall through `h`, √(2 g h).
    fn fall_speed(h: Q<Metre>) -> Q<MetrePerSecond> {
        (STANDARD_GRAVITY * h * 2.).sqrt().to()
    }
    /// A kilogram's energy of motion and of height, and the sum it started with.
    pub fn energies(&self) -> [Q<JoulePerKilogram>; 3] {
        let v = self.speed();
        [
            (v * v).to::<JoulePerKilogram>() * 0.5,
            (STANDARD_GRAVITY * self.here()).to(),
            (STANDARD_GRAVITY * self.let_go_height()).to(),
        ]
    }
    pub fn advance(&mut self, dt: crate::Dt) {
        let me = self.clone();
        let rub = if self.smooth { 0. } else { ROUGH };
        self.s.advance(dt, &|_, y, d| {
            if let ([x, v], [dx, dv]) = (y, d) {
                let (p, q) = (me.slope(*x), me.bend(*x));
                *dx = *v;
                // A bead on a wire: the wire's slope and bend turn gravity into motion along it.
                let along = -(p * q * v * v + G * p) / (1. + p * p);
                let press = (G + q * v * v) / square_root_of(1. + p * p);
                *dv = along - rub * press.abs() * v.signum() / square_root_of(1. + p * p);
            }
        });
        self.fastest = self.fastest.max(self.speed());
    }
    pub fn again(&mut self) {
        self.s.restart(vec![0.05, 0.]);
        (self.fastest, self.rest) = (Q::new(0.), Q::new(0.));
    }
}

impl Model for Coaster {
    fn set(&mut self, values: &[f64]) {
        let h = HEIGHT.read(values);
        if h != self.height {
            self.height = h;
            self.again();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.smooth {
            self.smooth = on;
            self.again();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        let (x, _) = self.state();
        if (0. ..TRACK).contains(&x) && self.s.t < 20. {
            self.advance(dt);
        } else {
            self.rest = self.rest + seconds(dt.s());
            if self.rest > AT_REST {
                self.again();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [motion, height, start] = self.energies();
        let x = self.state().0;
        let metre: Q<Metre> = Q::new(1.);
        let kg: Q<Kilogram> = Q::new(1.);
        // A kilogram's: what the height it was let go from leaves the motion, by energy
        // conserved's own law.
        let left = kept_of(&[(start * kg).to()], &[(height * kg).to()]);
        // At the valley's floor, 4 m across: what the height leaves the motion, and the speed
        // that is, √(2g × the height lost) by the roots' own law.
        let valley = self.height_at(Q::new(4.));
        let lost: Q<Metre> = (self.let_go_height() - valley).max(Q::new(0.));
        let at_valley = kept_of(
            &[(start * kg).to()],
            &[(STANDARD_GRAVITY * valley * kg).to()],
        );
        let mps: Q<MetrePerSecond> = Q::new(1.);
        let valley_speed = mps * square_root_of((STANDARD_GRAVITY * lost * 2.).value());
        vec![
            Row::new("motion at the valley, a kilogram", at_valley)
                .against((STANDARD_GRAVITY * lost * kg).to())
                .row(),
            Row::new("speed at the valley, √(2g·drop)", valley_speed)
                .against(Self::fall_speed(lost))
                .row(),
            // Its height, the track's graph's point under it.
            Row::new(
                "height, the track's point under it",
                metre * point_of(|u| self.track(u), x).1,
            )
            .against(self.here())
            .row(),
            Row::new("motion, what the height leaves, a kilogram", left)
                .against((motion * kg).to())
                .row(),
            Row::new("speed", self.speed()).against(self.law()).row(),
            Row::new("height", self.here()).row(),
            Row::new("motion and height together, a kilogram", motion + height)
                .against(start)
                .row(),
            Row::new("fastest so far", self.fastest).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let at = |x: f64, y: f64| [0.12 + 1.36 * (x / TRACK) as f32, 0.86 - 0.13 * y as f32];
        let line: Vec<[f32; 2]> = (0..=160)
            .map(|i| {
                let x = TRACK * f64::from(i) / 160.;
                at(x, self.track(x))
            })
            .collect();
        // The ground under the track, the rail itself.
        for pair in line.windows(2) {
            if let [a, b] = pair {
                stage.rect(
                    [a[0], a[1].min(b[1])],
                    [b[0] + 0.001, 0.92],
                    0.,
                    kit::shade(ink::WALL, 0.1),
                    0.8,
                    0.,
                );
            }
        }
        stage.path(&line, 0.006, kit::shade(ink::MUTED, 0.2), 1., 0.);
        stage.path(&line, 0.002, kit::light(ink::MUTED, 0.3), 0.9, 0.);
        stage.line(at(0., 0.), at(TRACK, 0.), 0.0015, ink::DIM, 0.8, 0.);
        let (x, v) = self.state();
        let here = at(x, self.track(x));
        let bead = [here[0], here[1] - 0.018];
        kit::ball(stage, bead, 0.018, ink::COOL, 0.3);
        // Its velocity, along the track.
        let p = self.slope(x);
        let k = 0.25f32;
        let by = [1.36 / TRACK as f32, -p as f32 * 0.13].map(|u| u * v as f32 * k * 0.8);
        kit::push(stage, bead, by, ink::GOLD);
        // Two bars: what it has in motion and what it still has in height.
        let [ke, pe, _] = self.energies().map(Q::value);
        let top = G * 5.;
        for (i, (e, c, name)) in [(ke, ink::GOLD, "motion"), (pe, ink::COOL, "height")]
            .into_iter()
            .enumerate()
        {
            let bx = 1.2 + 0.14 * i as f32;
            let h = 0.3 * (e / top) as f32;
            kit::glass(stage, [bx - 0.004, 0.1], [bx + 0.094, 0.4]);
            kit::liquid(stage, [bx, 0.4 - h], [bx + 0.09, 0.4], c, 0.9);
            stage.tag([bx + 0.045, 0.46], name, c, Anchor::Middle);
            stage.tag(
                [bx + 0.045, 0.4 - h - 0.02],
                format!("{e} J/kg", e = crate::short(e)),
                c,
                Anchor::Middle,
            );
        }
        stage.tag([0.12, 0.08], "a bead on a track", ink::MUTED, Anchor::Start);
    }
    fn plot(&self) -> Plot {
        let x: Q<Metre> = state(&self.s, 0);
        let top = Self::fall_speed(self.height).value() * 1.15;
        Graph::<Metre, MetrePerSecond>::new(
            Axis::new("across", 0., TRACK),
            Axis::new("speed", 0., top),
        )
        .measured("the bead", Trace::Dots, [(x, self.speed())], ink::COOL)
        .law(|x| {
            let lost = self.let_go_height() - self.height_at(x);
            Self::fall_speed(lost.max(Q::new(0.)))
        })
        .done()
    }
    fn poke(&mut self) {
        self.again();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        let (x, _) = self.state();
        vec![Some([
            (0.12 + 1.36 * (x / TRACK) as f32).clamp(0.05, 1.55),
            (0.86 - 0.13 * self.track(x) as f32).clamp(0.05, 0.95),
        ])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("small-step", &self.s)]
    }
    /// The bead on its wire in three dimensions: the wire through the model's own track
    /// heights, the bead where the model has it with its velocity (dx/dt and the height's
    /// change with it), and two columns filling with a kilogram's energy of motion and of
    /// height.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let k = COASTER_SCALE;
        let sx = |x: f64| (x - TRACK / 2.) * k;
        let mut s = Solid::new(
            "coaster",
            View {
                at: [0.35, 0.7, 0.],
                distance: 4.1,
                yaw: 0.18,
                pitch: 0.2,
            },
        );
        let (x, v) = self.state();
        let y = self.track(x);
        let p = self.slope(x);
        let a = COASTER_VELOCITY;
        let [ke, pe, _] = self.energies().map(Q::value);
        let per = COASTER_FULL / (G * 5.);
        s.put(0, sx(x) as f32);
        s.put(1, (y * k) as f32);
        s.put(2, (v * a) as f32);
        s.put(3, (v * p * a) as f32);
        s.put(4, (ke * per) as f32);
        s.put(5, (pe * per) as f32);
        s.put(6, COASTER_FULL as f32);
        s.put(7, COASTER_SAMPLES as f32);
        let dx = TRACK / (COASTER_SAMPLES - 1) as f64;
        s.put(8, sx(0.) as f32);
        s.put(9, (dx * k) as f32);
        s.put(10, if self.smooth { 0. } else { 1. });
        // The wire's highest point, for the scene to bound it by.
        let top = (0..COASTER_SAMPLES)
            .map(|i| self.track(i as f64 * dx) * k)
            .fold(0., f64::max);
        s.put(11, top as f32);
        for i in 0..COASTER_SAMPLES {
            s.put(16 + i, (self.track(i as f64 * dx) * k) as f32);
        }
        let up = (y * k) as f32 + 0.14;
        s.label(
            [sx(x) as f32, up, 0.],
            format!("{} m/s", crate::short(self.speed().value())),
            ink::GOLD,
        );
        for (i, (e, c, name)) in [(ke, ink::GOLD, "motion"), (pe, ink::COOL, "height")]
            .into_iter()
            .enumerate()
        {
            let bx = 2.05 + 0.26 * i as f32;
            s.label(
                // Over its column's top, the second a step higher.
                [bx, COASTER_FULL as f32 + 0.1 + 0.14 * i as f32, 0.],
                format!("{name} {e} J/kg", e = crate::short(e)),
                c,
            );
        }
        kit::note(
            &mut s.flat,
            if self.smooth {
                "a bead on a smooth wire; gold: its velocity"
            } else {
                "a bead on a rough wire; gold: its velocity"
            },
        );
        s.spots = vec![Some([sx(x) as f32, (y * k) as f32, 0.])];
        Some(s)
    }
}

/// The hilly wire's scene: scene units a metre, heights through which the wire is drawn,
/// scene units a m/s for the velocity, and the columns' full height for 5 m of height's
/// energy (g × 5 m, a kilogram's worth).
pub const COASTER_SCALE: f64 = 0.4;
pub const COASTER_SAMPLES: usize = 97;
pub const COASTER_VELOCITY: f64 = 0.05;
pub const COASTER_FULL: f64 = 1.4;

pub const COASTER: Lens = Lens {
    scale: Some(0),
    params: COASTER_PARAMS,
    switches: &[Switch::term(
        "the track's smoothness",
        &["speed", "motion and height together, a kilogram"],
    )],
    poke: Some("From the top"),
    ..crate::phys::spine::lens_of("hilly-track", "4A", |_| Box::new(Coaster::new()))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_scene_holds_the_models_track_bead_and_energies() {
        let mut c = Coaster::new();
        for _ in 0..90 {
            c.step(crate::dt!(1. / 60.));
        }
        let s = c.solid().unwrap();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let (x, v) = c.state();
        let k = COASTER_SCALE;
        assert!((d(0) - (x - TRACK / 2.) * k).abs() < 1e-5);
        assert!((d(1) - c.track(x) * k).abs() < 1e-5);
        // The velocity drawn lies along the wire and is as long as the model's speed.
        let (vx, vy) = (d(2), d(3));
        assert!((vx.hypot(vy) - c.speed().value() * COASTER_VELOCITY).abs() < 1e-5);
        assert!((vy - vx * c.slope(x)).abs() < 1e-5 && vx * v >= 0.);
        // A kilogram's energies: their sum is what it had at the top, on the columns' scale.
        let per = COASTER_FULL / (G * 5.);
        assert!(((d(4) + d(5)) / per - G * c.track(0.05)).abs() < 0.3);
        // Every height the wire is drawn through is the track's.
        let dx = TRACK / (COASTER_SAMPLES - 1) as f64;
        let mut top = 0f64;
        for i in 0..COASTER_SAMPLES {
            assert!((d(16 + i) - c.track(i as f64 * dx) * k).abs() < 1e-5);
            top = top.max(d(16 + i));
        }
        assert!((d(11) - top).abs() < 1e-6);
    }

    #[test]
    fn a_bead_has_in_speed_what_it_lost_in_height_unless_the_track_rubs() {
        let mut c = Coaster::new();
        let mut worst = 0f64;
        while c.state().0 < TRACK {
            c.advance(crate::dt!(0.002));
            // √(2 g Δh), worked here from the track's heights.
            let drop = c.track(0.05) - c.track(c.state().0);
            let law = (2. * 9.806_65 * drop.max(0.)).sqrt();
            worst = worst.max((c.speed().value() - law).abs());
        }
        assert!(worst < 0.1, "{worst}");
        let lowest = (0..800)
            .map(|i| c.track(f64::from(i) / 100.))
            .fold(f64::INFINITY, f64::min);
        let most = (2. * G * (c.track(0.05) - lowest)).sqrt();
        let fastest = c.fastest.value();
        assert!((fastest / most - 1.).abs() < 0.02, "{fastest} {most}");
        let mut rough = Coaster::new();
        rough.switch(0, false);
        for _ in 0..1500 {
            if rough.state().0 < TRACK {
                rough.advance(crate::dt!(0.002));
            }
        }
        assert!(rough.fastest.value() < c.fastest.value() - 0.1);
    }
}
