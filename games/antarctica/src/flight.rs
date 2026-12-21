//! Two light piston aircraft. Ground velocity lives in the map's east/north
//! frame, in physical m/s. Only the last step to a map position uses scale.

mod gear;
mod plane;
mod rotor;

use crate::chunks::scale_at;
use crate::cockpit::Cab;
use crate::terrain::Land;
use crate::walker::{FOOTING, Walker};
use crate::weather::Air;
use glam::{DVec2, Vec2, Vec3};
use window::{Input, KeyCode};

const DT: f32 = 1.0 / 100.0;
const G: f32 = 9.81;

// Rigging dimensions in metres, shared with the parked models.
pub const MAIN: f32 = 0.52;
pub const TAIL: f32 = 5.84;
pub const SKI: f32 = 1.14;
pub const SKID: f32 = 0.94;
pub const ROTOR: f32 = 5.3;
pub const REDUCTION: f32 = 7.5;
pub const SPAN: f32 = 7.2;
pub const INCIDENCE: f32 = 0.095;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plane,
    Heli,
}

impl Kind {
    pub fn cab(self) -> Cab {
        match self {
            Self::Plane => Cab::Plane,
            Self::Heli => Cab::Heli,
        }
    }

    pub fn eye(self) -> f64 {
        match self {
            Self::Plane => 2.35,
            Self::Heli => 1.88,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub reason: &'static str,
    /// Estimated change of velocity at first contact, m/s. Not the
    /// speed left over during the subsequent slide.
    pub severity: f32,
    /// Permanent list from the collapsed gear, radians (right low positive).
    pub bank: f32,
}

struct Stand {
    x: f64,
    y: f64,
    h: f64,
    yaw: f32,
    grade: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    /// Pilot's eye above sea level, metres (not the height of the skis).
    pub h: f64,
    /// Propeller or main rotor angle in radians.
    pub phase: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub throttle: f32,
    pub vertical: f32,
    pub airspeed: f32,
    velocity: Vec2,
    power: f32,
    pub trim: f32,
    /// Actual cyclic or stick after control travel, right and aft positive.
    pub stick: Vec2,
    /// Body rates p, q, r: right bank, nose up, nose right (rad/s).
    rates: Vec3,
    density: f32,
    alpha: f32,
    beta: f32,
    rotor: rotor::Rotor,
    clearance: f32,
    /// Last validated gear contact plane. No support in flight.
    support: Option<Vec2>,
    remainder: f32,
    impact: Option<Impact>,
}

#[derive(Default, Clone, Copy)]
struct Controls {
    power: f32,
    pitch: f32,
    bank: f32,
    pedal: f32,
    trim: f32,
    brake: bool,
}

fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

impl Controls {
    fn stick(self) -> Vec2 {
        Vec2::new(self.bank, self.pitch)
    }
}

// East, north, up. Positive bank tips the lift vector to starboard.
struct Axes {
    nose: Vec3,
    right: Vec3,
    up: Vec3,
}

impl Flight {
    pub fn new(kind: Kind, w: Walker, s: &mut impl Land) -> Result<Self, String> {
        let g = s.ground(w.x(), w.y(), FOOTING);
        if g.sea {
            return Err("Choose a landing site on dry ground".into());
        }
        let patch = gear::patch(kind, s, w.x(), w.y(), w.yaw())
            .filter(|p| g.h - p.height < 0.45)
            .ok_or("Need dry, even ground under the landing gear")?;
        let start = Stand {
            x: w.x(),
            y: w.y(),
            h: f64::from(patch.height) + kind.eye(),
            yaw: w.yaw(),
            grade: patch.grade,
        };
        let f = Self::parked(kind, start);
        if f.obstructed(s) || f.struck_terrain(s) {
            return Err("Clear the wings or rotor first".into());
        }
        Ok(f)
    }

    fn parked(kind: Kind, start: Stand) -> Self {
        let nose = forward(start.yaw);
        Self {
            kind,
            x: start.x,
            y: start.y,
            h: start.h,
            phase: 0.0,
            yaw: start.yaw,
            pitch: start.grade.dot(nose).atan() + if kind == Kind::Plane { INCIDENCE } else { 0. },
            roll: start.grade.dot(nose.perp()).atan(),
            throttle: 0.0,
            vertical: 0.0,
            airspeed: 0.0,
            velocity: Vec2::ZERO,
            power: if kind == Kind::Heli { 0.16 } else { 0. },
            trim: 0.0,
            stick: Vec2::ZERO,
            rates: Vec3::ZERO,
            density: 1.,
            alpha: 0.,
            beta: 0.,
            rotor: rotor::Rotor::default(),
            clearance: 0.0,
            support: Some(start.grade),
            remainder: 0.0,
            impact: None,
        }
    }

    /// Persists for the life of a wreck, even after it stops moving.
    pub fn impact(&self) -> Option<Impact> {
        self.impact
    }

    pub fn grounded(&self) -> bool {
        self.support.is_some()
    }

    pub fn settled(&self) -> bool {
        self.grounded()
            && self.velocity == Vec2::ZERO
            && (self.impact.is_none() || self.rates.length_squared() < 0.0001)
    }

    /// Ground track in physical east/north m/s, not map units or airspeed.
    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    pub fn park(self) -> Option<Self> {
        if self.impact.is_some() || self.speed() >= 0.5 {
            return None;
        }
        Some(Self::parked(
            self.kind,
            Stand {
                x: self.x,
                y: self.y,
                h: self.h,
                yaw: self.yaw,
                grade: self.support?,
            },
        ))
    }

    pub fn speed(&self) -> f64 {
        f64::from(self.velocity.length())
    }

    /// Equivalent airspeed (m/s), approximating IAS without instrument
    /// or compressibility errors. The exhaust/wash still use true airspeed.
    pub fn indicated(&self) -> f32 {
        self.airspeed * self.density.sqrt()
    }

    pub fn motor(&self) -> compose::door::sfx::EngineNote {
        // A radial driving a propeller vs a governed flat six: the rotor
        // holds nearly constant rpm as the governor opens the throttle.
        let (revs, cylinders) = match self.kind {
            Kind::Plane => (
                780.0 + 1490.0 * self.power.sqrt() + 3.0 * self.airspeed.min(60.0),
                9.0,
            ),
            Kind::Heli => (2680.0 * self.rotor.speed, 6.0),
        };
        compose::door::sfx::EngineNote {
            revs: if self.impact.is_some() { 0. } else { revs },
            limit: 2900.0,
            cylinders,
            load: self.power,
            throttle: if self.kind == Kind::Heli {
                self.power
            } else {
                self.throttle
            },
            cut: self.impact.is_some(),
        }
    }

    pub fn status(&self) -> String {
        let lever = match self.kind {
            Kind::Plane => "THR",
            Kind::Heli => "COL",
        };
        if let Some(hit) = self.impact {
            return format!(
                "WRECK: {}   IMPACT {:.1} m/s   GS {:.0} kt",
                hit.reason,
                hit.severity,
                self.speed() * 1.944
            );
        }
        let phase = if self.support.is_some() {
            "GROUND"
        } else if self.kind == Kind::Plane && self.stalled() {
            "STALL"
        } else {
            "AIR"
        };
        let dynamics = match self.kind {
            Kind::Plane => format!(
                "AOA {:+.1}° SLIP {:+.1}°",
                self.alpha.to_degrees(),
                self.beta.to_degrees()
            ),
            Kind::Heli => format!(
                "NR {:.0} RPM TQ {:.0}%",
                self.motor().revs / REDUCTION,
                self.power * 100.
            ),
        };
        format!(
            "{phase} {lever} {:.0}% TRIM {:+.1}° {dynamics} IAS {:.0} kt GS {:.0} kt {:+.1} m/s {:.0} m AGL",
            self.throttle * 100.0,
            self.trim.to_degrees(),
            self.indicated() * 1.944,
            self.speed() * 1.944,
            self.vertical,
            self.clearance
        )
    }

    pub fn step(&mut self, s: &mut impl Land, input: &Input, air: &Air, dt: f32) {
        use KeyCode::*;
        let c = Controls {
            power: input.axis(KeyW, KeyS),
            pitch: input.axis(ArrowDown, ArrowUp),
            bank: input.axis(ArrowRight, ArrowLeft),
            pedal: input.axis(KeyE, KeyQ),
            trim: input.axis(BracketRight, BracketLeft),
            brake: input.key(Space),
        };
        self.advance(s, c, air, dt);
    }

    /// A vacant aircraft idles down and coasts. The ski brake acts only
    /// when loaded; the helicopter doesn't get a pilot to flare it.
    pub fn unattended(&mut self, s: &mut impl Land, air: &Air, dt: f32) {
        let c = Controls {
            power: -1.,
            brake: self.kind == Kind::Plane,
            ..Default::default()
        };
        self.advance(s, c, air, dt);
    }

    fn advance(&mut self, s: &mut impl Land, c: Controls, air: &Air, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let wind = Vec2::new(air.wind[0] as f32, air.wind[1] as f32) * air.speed;
        self.remainder += dt.min(0.25);
        while self.remainder >= DT {
            self.remainder -= DT;
            self.tick(s, c, wind, air.temperature);
        }
    }

    // A single radius would prevent walking the plane past a low box
    // under the wing. Test the swept rotor, wing and tail at their heights.
    fn obstructed(&self, s: &impl Land) -> bool {
        let floor = self.h - self.kind.eye();
        if s.overlaps(self.kind.cab(), self.x, self.y, self.yaw.into(), floor) {
            return true;
        }
        let floor = floor as f32;
        if !s
            .obstacle(self.x, self.y, 8.)
            .is_some_and(|roof| roof >= floor)
        {
            return false;
        }
        let a = forward(self.yaw).as_dvec2() / scale_at(self.x, self.y);
        let hits = |fore: f64, left: f64, radius, above| {
            let p = DVec2::new(self.x, self.y) + a * fore + a.perp() * left;
            s.obstacle(p.x, p.y, radius)
                .is_some_and(|roof| roof >= floor + above)
        };
        if hits(0., 0., 1.65, 0.) || hits(-2., 0., 1.25, 0.5) || hits(-4., 0., 1.2, 0.5) {
            return true;
        }
        match self.kind {
            Kind::Plane => {
                hits(1.6, 0., 1., 0.65)
                    || hits(-5.9, 0., 1.9, 0.)
                    || [-6., -4., -2., 2., 4., 6.]
                        .into_iter()
                        .any(|x| hits(0., x, 1.53, 2.5 + x as f32 * self.roll.sin()))
            }
            Kind::Heli => {
                hits(-6., 0., 1.35, 0.7)
                    || hits(-0.6, 0., ROTOR, 2.9 - ROTOR * self.pitch.hypot(self.roll))
            }
        }
    }

    fn axes(&self) -> Axes {
        let heading = forward(self.yaw);
        let right = (-heading.perp()).extend(0.);
        let nose = heading.extend(0.) * self.pitch.cos() + Vec3::Z * self.pitch.sin();
        let up = right.cross(nose);
        let (sin, cos) = self.roll.sin_cos();
        Axes {
            nose,
            right: right * cos - up * sin,
            up: up * cos + right * sin,
        }
    }

    fn rotate(&mut self) {
        // Body angular velocity is not Euler angle velocity. In a steep
        // bank pitch rate turns the nose, and rudder also changes pitch.
        let (sin, cos) = self.roll.sin_cos();
        let yaw = (self.rates.y * sin + self.rates.z * cos) / self.pitch.cos();
        let pitch = self.rates.y * cos - self.rates.z * sin;
        let roll = self.rates.x + yaw * self.pitch.sin();
        self.yaw = (self.yaw + yaw * DT).rem_euclid(std::f32::consts::TAU);
        // Non-aerobatic envelope: keep the horizon and controls upright.
        self.pitch = (self.pitch + pitch * DT).clamp(-1.18, 1.18);
        self.roll = (self.roll + roll * DT).clamp(-1.33, 1.33);
    }

    fn tick(&mut self, s: &mut impl Land, c: Controls, wind: Vec2, temperature: f32) {
        if let Some(hit) = self.impact {
            if !self.settled() {
                self.slide(s, hit);
            }
            return;
        }
        // Cold air offsets some of the pressure loss on the high plateau.
        // Density relative to a 0 C sea-level day, polar scale height ~7.6 km.
        self.density =
            ((-(self.h as f32) / 7600.0).exp() * 273.15 / (273.15 + temperature)).clamp(0.3, 1.2);
        let plane = self.kind == Kind::Plane;
        // More lever travel per second away from the fine hover range.
        let rate = if plane {
            0.35
        } else if (0.47..0.61).contains(&self.throttle) {
            0.17
        } else {
            0.245
        };
        self.throttle = (self.throttle + c.power * rate * DT).clamp(0.0, 1.0);
        self.trim = (self.trim + c.trim * 0.04 * DT).clamp(-0.15, 0.15);
        let air = (self.velocity - wind).extend(self.vertical);
        self.airspeed = air.length();
        let axes = self.axes();
        let force = match self.kind {
            Kind::Plane => self.plane(c, air, axes),
            Kind::Heli => self.rotor(c, air, axes),
        };
        let reduction = if plane { 1.0 } else { REDUCTION };
        let turns = self.motor().revs * DT / (60.0 * reduction);
        self.phase = (self.phase + turns * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU);
        self.rotate();
        let loaded = self.accelerate(force - Vec3::Z * G, c.brake);
        let previous = self.translate();
        self.contact(s, loaded, previous);
    }

    fn translate(&mut self) -> DVec2 {
        let previous = DVec2::new(self.x, self.y);
        let k = scale_at(self.x, self.y);
        self.x += f64::from(self.velocity.x * DT) / k;
        self.y += f64::from(self.velocity.y * DT) / k;
        self.h += f64::from(self.vertical * DT);
        previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Ground;

    struct Strip;

    impl Land for Strip {
        fn ground(&mut self, _: f64, _: f64, _: f32) -> Ground {
            Ground::default()
        }
    }

    fn parked(kind: Kind) -> Result<Flight, String> {
        let w = Walker::set_down(&mut Strip, 0.0, 0.0, 0.0).ok_or("no strip")?;
        Flight::new(kind, w, &mut Strip)
    }

    fn run(f: &mut Flight, c: Controls, seconds: usize) {
        for _ in 0..seconds * 100 {
            f.advance(&mut Strip, c, &Air::default(), DT);
            assert!(f.h >= f.kind.eye() && f.impact().is_none());
        }
    }

    fn coast_to_rest(f: &mut Flight, s: &mut impl Land, seconds: usize) {
        for _ in 0..seconds * 100 {
            f.unattended(s, &Air::default(), DT);
            if f.settled() {
                break;
            }
        }
        assert!(f.settled() && f.speed() == 0., "{f:?}");
        assert_eq!(f.park().is_some(), f.impact().is_none());
    }

    #[test]
    fn ski_plane_needs_a_run_then_glides_and_brakes_to_a_stop() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        let open = Controls {
            power: 1.0,
            ..Default::default()
        };
        run(&mut f, open, 6);
        assert!(f.support.is_some() && f.y > 10.0 && f.park().is_none());
        run(&mut f, open, 26);
        assert!(f.clearance > 30.0 && f.vertical > 0.0);
        let mut bank = f;
        run(
            &mut bank,
            Controls {
                bank: 1.0,
                ..Default::default()
            },
            3,
        );
        assert!(bank.roll > 0.3 && bank.x > f.x && bank.yaw.sin() > 0.0);
        let mut trimmed = f;
        run(
            &mut trimmed,
            Controls {
                trim: 1.0,
                ..Default::default()
            },
            1,
        );
        run(&mut trimmed, Controls::default(), 1);
        assert!(trimmed.pitch > f.pitch);
        run(
            &mut f,
            Controls {
                power: -1.0,
                ..Default::default()
            },
            12,
        );
        assert!(f.clearance > 0.0 && f.vertical < 0.0);
        run(
            &mut f,
            Controls {
                brake: true,
                ..Default::default()
            },
            60,
        );
        assert!(f.park().is_some());
        Ok(())
    }

    #[test]
    fn collective_lifts_vertically_then_cyclic_and_wind_move_the_ship() -> Result<(), String> {
        let mut f = parked(Kind::Heli)?;
        run(
            &mut f,
            Controls {
                power: 1.0,
                ..Default::default()
            },
            3,
        );
        run(&mut f, Controls::default(), 4);
        assert!(f.clearance > 3.0 && f.speed() < 0.01 && f.park().is_none());
        let mut cyclic = f;
        run(
            &mut cyclic,
            Controls {
                pitch: -1.0,
                ..Default::default()
            },
            3,
        );
        assert!(cyclic.pitch < 0.0 && cyclic.y > 5.0);
        let mut drift = f;
        let east = Air {
            speed: 9.0,
            wind: [1.0, 0.0],
            ..Default::default()
        };
        for _ in 0..300 {
            drift.advance(&mut Strip, Controls::default(), &east, DT);
        }
        assert!(drift.x > f.x && drift.airspeed < east.speed);
        run(
            &mut f,
            Controls {
                power: -1.0,
                ..Default::default()
            },
            1,
        );
        run(&mut f, Controls::default(), 30);
        assert!(f.park().is_some());
        Ok(())
    }

    struct Plateau(f64);

    impl Land for Plateau {
        fn ground(&mut self, _: f64, y: f64, _: f32) -> Ground {
            Ground {
                h: (2900.0 + self.0 * y * scale_at(0.0, 0.0)) as f32,
                ..Ground::default()
            }
        }
    }

    #[test]
    fn touchdown_measures_velocity_into_the_glacier_not_vertical_speed() -> Result<(), String> {
        for (grade, descent, hard) in [(0.24, 0.0, true), (-0.24, 10.0, false)] {
            let mut land = Plateau(grade);
            let w = Walker::set_down(&mut land, 0.0, 0.0, 0.0).ok_or("no ground")?;
            let mut f = Flight::new(Kind::Plane, w, &mut land)?;
            f.support = None;
            f.h += 0.001;
            f.velocity = Vec2::Y * 38.0;
            f.vertical = -descent;
            f.step(&mut land, &Input::default(), &Air::default(), DT);
            assert_eq!(f.impact().is_some(), hard);
            assert!(f.support.is_some());
            if hard {
                coast_to_rest(&mut f, &mut land, 10);
            } else {
                assert!((f.vertical - f.velocity.y * grade as f32).abs() < 0.05);
                let ground = land.ground(f.x, f.y, FOOTING);
                assert!((f.h - f.kind.eye() - f64::from(ground.h)).abs() < 0.001);
            }
        }
        Ok(())
    }

    #[test]
    fn both_aircraft_climb_from_a_windy_high_plateau() -> Result<(), String> {
        let mut land = Plateau(0.005);
        let w = Walker::set_down(&mut land, 0.0, 0.0, 0.0).ok_or("no strip")?;
        let mut open = Input::default();
        open.press(window::Button::Key(KeyCode::KeyW));
        let neutral = Input::default();
        for kind in [Kind::Plane, Kind::Heli] {
            for north in [-1.0, 1.0] {
                let air = Air {
                    temperature: -30.0,
                    wind: [0.0, north],
                    speed: 4.0,
                    ..Air::default()
                };
                let mut f = Flight::new(kind, w, &mut land)?;
                let seconds = if kind == Kind::Plane { 27 } else { 12 };
                for i in 0..seconds * 100 {
                    let input = if i < 300 { &open } else { &neutral };
                    f.step(&mut land, input, &air, DT);
                    assert!((0.0..std::f32::consts::TAU).contains(&f.phase));
                    assert!(f.impact().is_none());
                }
                assert!(f.clearance > 6.0 && f.vertical > 0.5, "{f:?}");
            }
        }
        Ok(())
    }

    struct Jetty {
        bollard: Vec2,
        top: f32,
    }
    impl Land for Jetty {
        fn ground(&mut self, x: f64, _: f64, _: f32) -> Ground {
            Ground {
                sea: x < -0.6,
                ..Default::default()
            }
        }
        fn obstacle(&self, x: f64, y: f64, radius: f32) -> Option<f32> {
            let p = Vec2::new(x as f32, y as f32) * scale_at(0., 0.) as f32;
            (self.bollard.distance(p) <= radius).then_some(self.top)
        }
    }

    #[test]
    fn dry_seat_is_not_enough_and_spinning_clearance_depends_on_height() -> Result<(), String> {
        let mut pier = Jetty {
            bollard: Vec2::new(4.7, 0.),
            top: 1.,
        };
        for kind in [Kind::Plane, Kind::Heli] {
            let w = Walker::set_down(&mut pier, 0., 0., 0.).ok_or("no pier")?;
            assert!(Flight::new(kind, w, &mut pier).is_err());
            let mut f = parked(kind)?;
            pier.top = 1.;
            assert!(!f.obstructed(&pier));
            pier.top = 4.;
            assert!(f.obstructed(&pier));
            f.h += 10.;
            assert!(!f.obstructed(&pier));
            f.h -= 10.;
            f.support = None;
            f.velocity = Vec2::Y * 7.;
            f.tick(&mut pier, Controls::default(), Vec2::ZERO, 0.);
            assert!(f.impact().is_some() && f.speed() == 0. && f.grounded());
            coast_to_rest(&mut f, &mut pier, 3);
        }
        Ok(())
    }

    #[test]
    fn gear_collapse_costs_momentum_then_skids_to_rest_without_repair() -> Result<(), String> {
        for kind in [Kind::Plane, Kind::Heli] {
            let mut f = parked(kind)?;
            f.x = 100.;
            f.y = 200.;
            f.support = None;
            f.h += 0.01;
            f.vertical = -9.;
            f.velocity = Vec2::Y * 19.;
            f.tick(&mut Strip, Controls::default(), Vec2::ZERO, 0.);
            let hit = f.impact().ok_or("gear did not fail")?;
            assert!(hit.severity > 7. && hit.severity < 19.);
            assert!(f.grounded() && !f.settled() && f.motor().cut);
            assert!(f.x > 99. && f.y >= 200. && (0.1..19.).contains(&f.speed()));
            let contact = f.y;
            let mut vacant = f;
            let full = Controls {
                power: 1.,
                bank: 1.,
                ..Default::default()
            };
            for _ in 0..600 {
                let speed = f.speed();
                f.advance(&mut Strip, full, &Air::default(), DT);
                vacant.unattended(&mut Strip, &Air::default(), DT);
                assert!(f.speed() <= speed && f.h >= kind.eye());
            }
            assert!(f.settled() && f.y > contact && f.roll.abs() > 0.1);
            assert!(f.park().is_none() && f.throttle == 0.);
            assert_eq!(f.impact().map(|i| i.severity), Some(hit.severity));
            assert_eq!((f.x, f.y, f.yaw), (vacant.x, vacant.y, vacant.yaw));
        }
        Ok(())
    }

    #[test]
    fn leaving_in_flight_preserves_motion_until_landing_or_impact() -> Result<(), String> {
        for kind in [Kind::Plane, Kind::Heli] {
            let mut f = parked(kind)?;
            f.h += 18.;
            f.support = None;
            f.velocity = Vec2::Y * 24.;
            f.throttle = 0.6;
            f.unattended(&mut Strip, &Air::default(), DT);
            assert!(!f.grounded() && f.y > 0. && f.velocity().y > 23.);
            let first = f.y;
            coast_to_rest(&mut f, &mut Strip, 60);
            assert!(f.y > first);
        }
        Ok(())
    }

    #[test]
    fn ditching_stays_out_at_sea() -> Result<(), String> {
        let mut land = Jetty {
            bollard: Vec2::ZERO,
            top: 1.,
        };
        let mut f = parked(Kind::Plane)?;
        f.x = -100.;
        f.velocity = Vec2::Y * 22.;
        coast_to_rest(&mut f, &mut land, 4);
        assert_eq!(f.impact().map(|i| i.reason), Some("OPEN WATER"));
        assert!(f.x < -90. && f.y > 0.);
        Ok(())
    }

    #[test]
    fn parking_preserves_the_pad_and_heading() -> Result<(), String> {
        for kind in [Kind::Plane, Kind::Heli] {
            let mut f = parked(kind)?;
            f.x = 20.;
            f.yaw = 1.5;
            f.throttle = 0.5;
            f.velocity = Vec2::X * 0.2;
            let next = f.park().ok_or("stopped aircraft would not park")?;
            assert!(next.settled() && next.throttle == 0. && next.support == f.support);
            assert!(next.x == f.x && next.yaw == f.yaw);
        }
        Ok(())
    }

    #[test]
    fn tail_ski_needs_motion_and_braking_locks_it() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        let steer = Controls {
            pedal: 1.,
            ..Default::default()
        };
        for _ in 0..100 {
            f.tick(&mut Strip, steer, -Vec2::Y * 7., 0.);
        }
        assert!(f.yaw.abs() < 1e-5);
        f.velocity = Vec2::Y * 5.;
        let mut braked = f;
        run(&mut f, steer, 1);
        run(
            &mut braked,
            Controls {
                brake: true,
                ..steer
            },
            1,
        );
        assert!(f.yaw.sin() > 0.1 && braked.yaw.abs() < 1e-5);
        assert!(f.park().is_none() && braked.park().is_some());
        Ok(())
    }

    #[test]
    fn flare_arrests_drift_but_leaves_collective_and_heading_to_the_pilot() -> Result<(), String> {
        let mut f = parked(Kind::Heli)?;
        f.support = None;
        f.h += 40.;
        f.velocity = Vec2::Y * 6.;
        f.throttle = 0.47;
        f.power = f.throttle;
        let mut free = f;
        for _ in 0..600 {
            let wind = Vec2::X * 7.;
            f.tick(
                &mut Strip,
                Controls {
                    brake: true,
                    pedal: 0.2,
                    ..Default::default()
                },
                wind,
                0.,
            );
            free.tick(&mut Strip, Controls::default(), wind, 0.);
        }
        assert!(f.clearance > 0. && f.vertical < 0. && f.yaw > 0.5);
        assert!(f.speed() < 0.4 && free.speed() > 2.);
        Ok(())
    }

    #[test]
    fn stall_costs_lift_and_adds_drag() {
        let (lift, drag) = plane::wing(0.24, 0.);
        let (stalled, separated) = plane::wing(0.4, 0.);
        assert!(stalled < lift && separated > drag);
    }

    #[test]
    fn unpowered_wing_never_adds_energy_in_the_air_frame() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        f.support = None;
        for pitch in [-0.45, 0.08, 0.53] {
            for bank in [-1., 0., 1.] {
                for air in [
                    Vec3::Y * 40.,
                    Vec3::new(-9., 24., -4.),
                    Vec3::new(8., -15., 2.),
                ] {
                    f.pitch = pitch;
                    f.roll = bank;
                    f.airspeed = air.length();
                    let force = f.plane(Controls::default(), air, f.axes());
                    assert!(force.dot(air) < 0., "{f:?} {force:?}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn trim_trades_airspeed_for_height_and_separation_costs_roll_control() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        f.h += 400.;
        f.support = None;
        f.velocity = Vec2::Y * 36.;
        let mut trimmed = f;
        trimmed.trim = 0.07;
        let mut stalled = f;
        stalled.pitch = 0.46;
        let mut attached = f;
        let bank = Controls {
            bank: 1.,
            ..Default::default()
        };
        for plane in [&mut attached, &mut stalled] {
            plane.tick(&mut Strip, bank, Vec2::ZERO, 0.);
        }
        assert!(stalled.stalled() && !attached.stalled());
        assert!(stalled.rates.x < attached.rates.x && stalled.rates.y < 0.);
        run(&mut stalled, Controls::default(), 2);
        assert!(!stalled.stalled());
        run(&mut f, Controls::default(), 3);
        run(&mut trimmed, Controls::default(), 3);
        assert!(trimmed.h > f.h && trimmed.airspeed < f.airspeed);
        Ok(())
    }

    #[test]
    fn full_aft_zoom_stalls_and_unloading_recovers_before_touchdown() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        run(
            &mut f,
            Controls {
                power: 1.,
                ..Default::default()
            },
            32,
        );
        let climb_speed = f.indicated();
        let mut separated = false;
        for _ in 0..1100 {
            f.tick(
                &mut Strip,
                Controls {
                    pitch: 1.,
                    ..Default::default()
                },
                Vec2::ZERO,
                0.,
            );
            if f.stalled() {
                separated = true;
                break;
            }
        }
        assert!(separated && f.indicated() < climb_speed);
        let slow = f.indicated();
        run(&mut f, Controls::default(), 10);
        assert!(!f.stalled() && f.indicated() > slow && f.clearance > 0.);
        Ok(())
    }

    #[test]
    fn collective_step_borrows_rotor_energy_and_disturbs_anti_torque() -> Result<(), String> {
        let mut f = parked(Kind::Heli)?;
        f.h += 60.;
        f.support = None;
        f.throttle = 0.55;
        run(&mut f, Controls::default(), 5);
        let steady = f;
        f.throttle = 0.78;
        for _ in 0..20 {
            f.tick(&mut Strip, Controls::default(), Vec2::ZERO, 0.);
        }
        assert!(f.motor().revs < steady.motor().revs && f.power > steady.power);
        assert!(f.rates.z > steady.rates.z && f.vertical > steady.vertical);
        let droop = f.motor().revs;
        run(&mut f, Controls::default(), 3);
        assert!(f.motor().revs > droop);
        Ok(())
    }

    #[test]
    fn translating_or_hovering_in_ground_effect_needs_less_collective() -> Result<(), String> {
        let mut f = parked(Kind::Heli)?;
        f.support = None;
        f.throttle = 0.55;
        // Fixed disc test stand, vary only horizontal air and ground gap.
        let thrust = |mut rig: Flight, gap: f32, speed: f32| {
            rig.clearance = gap;
            rig.airspeed = speed;
            let mut up = 0.;
            for _ in 0..300 {
                up = rig
                    .rotor(Controls::default(), Vec3::Y * speed, rig.axes())
                    .z;
            }
            up
        };
        let hover = thrust(f, 30., 0.);
        assert!(thrust(f, 0.5, 0.) > hover);
        assert!(thrust(f, 30., 14.) > hover);
        Ok(())
    }

    struct Ridge;

    impl Land for Ridge {
        fn ground(&mut self, x: f64, _: f64, _: f32) -> Ground {
            let across = x * scale_at(0., 0.);
            Ground {
                h: if across > 4. {
                    4.
                } else if across.abs() > 0.8 {
                    0.2
                } else {
                    0.
                },
                ..Default::default()
            }
        }
    }

    #[test]
    fn patches_support_the_airframe_but_a_clear_seat_cannot_save_the_tips() -> Result<(), String> {
        for kind in [Kind::Plane, Kind::Heli] {
            let patch = gear::patch(kind, &mut Ridge, 0., 0., 0.).ok_or("no patch")?;
            assert!(patch.height > Ridge.ground(0., 0., FOOTING).h);
            let mut f = parked(kind)?;
            f.h += 0.5;
            f.support = None;
            f.tick(&mut Ridge, Controls::default(), Vec2::ZERO, 0.);
            assert!(f.impact().is_some() && !f.grounded() && f.park().is_none());
            coast_to_rest(&mut f, &mut Ridge, 3);
        }
        Ok(())
    }

    #[test]
    fn unloading_the_gear_takes_away_braking_and_lateral_grip() -> Result<(), String> {
        for kind in [Kind::Plane, Kind::Heli] {
            let mut loaded = parked(kind)?;
            loaded.velocity = Vec2::new(3., 6.);
            let mut light = loaded;
            loaded.accelerate(-Vec3::Z * G, true);
            light.accelerate(-Vec3::Z * 0.1, true);
            assert!(loaded.velocity.x < light.velocity.x && loaded.velocity.y < light.velocity.y);
        }
        Ok(())
    }

    #[test]
    fn paused_clock_does_not_move_and_hitch_cannot_skip_a_runway() -> Result<(), String> {
        let mut f = parked(Kind::Plane)?;
        let open = Controls {
            power: 1.0,
            ..Default::default()
        };
        for dt in [f32::NAN, f32::INFINITY, -1.0, 0.0] {
            f.advance(&mut Strip, open, &Air::default(), dt);
        }
        assert_eq!(f.throttle, 0.0);
        f.advance(&mut Strip, open, &Air::default(), 1000.0);
        assert!(f.throttle > 0.0 && f.throttle < 0.1 && f.support.is_some());
        Ok(())
    }
}
