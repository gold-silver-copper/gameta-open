//! Short-wheelbase four-wheel drive. The front wheels steer; unlike the
//! tractor, the truck has to back and fill to turn in tight quarters.
use crate::chunks::scale_at;
use crate::stations::Stations;
use crate::terrain::{Land, Sampler};
use crate::walker::{FOOTING, Intent, Walker};
use glam::{DVec2, Vec2};

pub const WHEELBASE: f32 = 2.24;
pub const TRACK: f32 = 1.46;
pub const RADIUS: f32 = 0.38;
pub const LUGS: usize = 16;

mod drive;
mod power;

#[derive(Clone, Copy, Debug)]
pub struct Rover {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub throttle: f32,
    pub steer: f32,
    pub at: DVec2,
    pub height: f32,
    pub yaw_rate: f32,
    velocity: Vec2,
    impact: Option<f32>,
    coast: crate::yard::Coast,
    // Front left/right, rear left/right, in the same order as contact().
    rock: [f32; 4],
    twist: f32,
    tread: [f32; 4],
    reaction: Vec2,
    slip: f32,
    engine: power::Engine,
}

impl Rover {
    pub fn new(w: &mut Walker, s: &mut impl Land, stations: &Stations) -> Result<Self, String> {
        let mut r = Self {
            yaw: w.yaw(),
            pitch: 0.,
            roll: 0.,
            throttle: 0.,
            steer: 0.,
            at: DVec2::new(w.x(), w.y()),
            height: 0.,
            yaw_rate: 0.,
            velocity: Vec2::ZERO,
            impact: None,
            coast: Default::default(),
            rock: [0.; 4],
            twist: 0.,
            tread: [0.; 4],
            reaction: Vec2::ZERO,
            slip: 0.,
            engine: power::Engine::default(),
        };
        r.contact(s, stations)?;
        r.seat(w);
        Ok(r)
    }

    fn ahead(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn velocity(&self) -> Vec2 {
        self.velocity
    }

    pub fn impact(&self) -> Option<f32> {
        self.impact
    }

    pub fn settled(&self) -> bool {
        self.velocity == Vec2::ZERO && self.yaw_rate == 0.
    }

    pub fn along(&self) -> f32 {
        self.velocity.dot(self.ahead())
    }

    fn grade(&self) -> Vec2 {
        let nose = self.ahead();
        nose * self.pitch.tan() + nose.perp() * self.roll.tan()
    }

    pub fn vertical(&self) -> f32 {
        self.velocity.dot(self.grade())
    }

    pub fn on_rock(&self) -> bool {
        self.rock.iter().sum::<f32>() > 2.
    }

    fn contact(&mut self, s: &mut impl Land, stations: &Stations) -> Result<(), &'static str> {
        let p = self.at;
        let k = scale_at(p.x, p.y);
        if stations
            .fixed(p.x, p.y, 4.)
            .any(|b| b.covers(p.x, p.y, (2.1 / k) as f32))
        {
            return Err("Too close to a station building");
        }
        let a = self.ahead().as_dvec2() / k;
        let front = a * f64::from(WHEELBASE * 0.5);
        let left = a.perp() * f64::from(TRACK * 0.5);
        let mut patch = |q: DVec2| {
            let g = s.ground(q.x, q.y, FOOTING);
            (!g.sea).then_some(g).ok_or("Keep all four wheels on land")
        };
        let centre = patch(p)?;
        let corners = [
            patch(p + front + left)?,
            patch(p + front - left)?,
            patch(p - front + left)?,
            patch(p - front - left)?,
        ];
        let [fl, fr, bl, br] = corners.map(|g| g.h);
        self.rock = corners.map(|g| g.rock);
        self.twist = (fl - fr - bl + br) * 0.25;
        self.pitch = ((fl - bl + fr - br) / (2. * WHEELBASE)).atan();
        self.roll = ((fl - fr + bl - br) / (2. * TRACK)).atan();
        if self.pitch.abs() > 0.32 || self.roll.abs() > 0.24 || self.twist.abs() > 0.55 * 0.25 {
            return Err("Too steep or uneven for the rover");
        }
        // The axles, not the ground midway between them, support the cab.
        self.height = (fl + fr + bl + br) * 0.25;
        if centre.h > self.height + 0.27 {
            return Err("Not enough axle clearance");
        }
        if stations.overlaps(
            crate::cockpit::Cab::Rover,
            p.x,
            p.y,
            self.yaw.into(),
            self.height.into(),
        ) {
            return Err("Parked vehicle in the way");
        }
        Ok(())
    }

    pub fn seat(&self, w: &mut Walker) {
        let v = self.velocity.as_dvec2() / scale_at(self.at.x, self.at.y);
        w.on.pos = glam::DVec3::new(self.at.x, f64::from(self.height), -self.at.y);
        w.on.vel = glam::DVec3::new(v.x, 0., -v.y);
        w.on.grounded = true;
        w.set_yaw(self.yaw);
        w.pitch = self.pitch;
        w.skis = false;
    }

    pub fn park(self) -> Option<Self> {
        (self.impact.is_none() && self.velocity.length() < 0.5 && self.yaw_rate.abs() < 0.3)
            .then(|| self.stopped())
    }

    fn stopped(self) -> Self {
        Self {
            velocity: Vec2::ZERO,
            coast: Default::default(),
            yaw_rate: 0.,
            throttle: 0.,
            steer: 0.,
            tread: [0.; 4],
            reaction: Vec2::ZERO,
            slip: 0.,
            engine: power::Engine::default(),
            ..self
        }
    }

    pub fn drive(
        &mut self,
        s: &mut Sampler,
        stations: &Stations,
        w: &mut Walker,
        input: Intent,
        brake: bool,
        dt: f32,
    ) {
        self.advance(s, stations, input, brake, dt);
        self.seat(w);
    }

    pub fn unattended(&mut self, s: &mut Sampler, stations: &Stations, dt: f32) {
        if self.settled() {
            return;
        }
        let brake = self.coast.brake(dt);
        self.advance(s, stations, Intent::default(), brake, dt);
        if self.park().is_some() || self.coast.spent() {
            *self = self.stopped();
        }
    }

    fn advance(
        &mut self,
        s: &mut Sampler,
        stations: &Stations,
        mut input: Intent,
        brake: bool,
        dt: f32,
    ) {
        if self.impact.is_some() {
            return;
        }
        input.blue = s.blue(self.at.x, self.at.y);
        let dt = dt.clamp(0., 0.25);
        let steps = (dt * 100.).ceil() as u32;
        for _ in 0..steps {
            let h = dt / steps as f32;
            let mut next = *self;
            next.forces(input, brake, h);
            next.at += next.velocity.as_dvec2() * (f64::from(h) / scale_at(self.at.x, self.at.y));
            if next.contact(s, stations).is_err() {
                self.impact = crate::yard::shock(next.velocity.length());
                *self = self.stopped();
                break;
            }
            *self = next;
        }
    }

    pub fn gear(&self) -> i8 {
        self.engine.gear
    }

    pub fn motor(&self) -> compose::door::sfx::EngineNote {
        self.engine.note(self.throttle)
    }

    pub fn wheel_speed(&self) -> f32 {
        self.tread.iter().map(|v| v.abs()).sum::<f32>() * 0.25
    }

    pub fn slip(&self) -> f32 {
        self.slip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Shelf;
    impl Land for Shelf {
        fn ground(&mut self, x: f64, y: f64, _: f32) -> crate::terrain::Ground {
            crate::terrain::Ground {
                sea: y > 10.,
                h: (x - 4.).max(0.) as f32,
                ..Default::default()
            }
        }
    }

    #[test]
    fn both_axles_need_safe_ground() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        for (x, y) in [(0., 9.9), (6., 0.)] {
            let mut w = Walker::set_down(&mut Shelf, x, y, 0.).ok_or("no footing")?;
            assert!(Rover::new(&mut w, &mut Shelf, &stations).is_err());
        }
        Ok(())
    }

    #[test]
    fn loaded_engine_picks_up_progressively_and_lugs_up_a_grade() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut Shelf, 0., 0., 0.).ok_or("no footing")?;
        let mut truck = Rover::new(&mut w, &mut Shelf, &stations)?;
        let go = Intent {
            forward: 1.,
            ..Default::default()
        };
        truck.forces(go, false, 0.01);
        let first = truck.throttle;
        for _ in 0..80 {
            truck.forces(go, false, 0.01);
        }
        assert!(first > 0. && first < truck.throttle && truck.along() > 1.);
        let mut hill = truck;
        hill.pitch = 0.15;
        for _ in 0..100 {
            truck.forces(go, false, 0.01);
            hill.forces(go, false, 0.01);
        }
        assert!(hill.vertical() > 0. && hill.along() < truck.along());
        let mut coast = hill;
        for _ in 0..80 {
            hill.forces(Intent::default(), true, 0.01);
            coast.forces(Intent::default(), false, 0.01);
        }
        assert!(coast.along() > hill.along() && hill.park().is_some());
        for _ in 0..100 {
            hill.forces(Intent::default(), false, 0.01);
        }
        assert!(hill.along().abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn wheelspin_revs_the_engine_but_does_not_trigger_an_upshift() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut Shelf, 0., 0., 0.).ok_or("no footing")?;
        let mut snow = Rover::new(&mut w, &mut Shelf, &stations)?;
        let mut ice = snow;
        let go = Intent {
            forward: 1.,
            ..Default::default()
        };
        for _ in 0..200 {
            snow.forces(go, false, 0.01);
            ice.forces(Intent { blue: true, ..go }, false, 0.01);
        }
        assert!(ice.along() < snow.along() && ice.motor().revs > snow.motor().revs);
        assert!(ice.wheel_speed() > snow.wheel_speed() && ice.slip() > snow.slip());
        assert_eq!(ice.gear(), 1);
        let mut cut = false;
        for _ in 0..200 {
            snow.forces(go, false, 0.01);
            cut |= snow.motor().cut;
        }
        assert!(cut && snow.gear() > 1);
        let reverse = Intent {
            forward: -1.,
            ..Default::default()
        };
        snow.forces(reverse, false, 0.01);
        assert!(snow.gear() > 0);
        for _ in 0..350 {
            snow.forces(reverse, false, 0.01);
        }
        assert!(snow.along() < 0. && snow.gear() == -1);
        Ok(())
    }

    #[test]
    fn a_skid_carries_angular_momentum_after_lockup() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut Shelf, 0., 0., 0.).ok_or("no footing")?;
        let mut r = Rover::new(&mut w, &mut Shelf, &stations)?;
        for step in 0..300 {
            r.forces(
                Intent {
                    forward: 1.,
                    right: if step < 200 { 0. } else { 1. },
                    ..Default::default()
                },
                false,
                0.01,
            );
        }
        let angle = r.yaw;
        for _ in 0..25 {
            r.forces(Intent::default(), true, 0.01);
        }
        assert!(r.wheel_speed() < 0.1 && r.slip() > 1.);
        assert!(r.yaw > angle && r.yaw_rate > 0. && r.steer.abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn locked_wheels_slide_without_steering_the_chassis() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut Shelf, 0., 0., 0.).ok_or("no footing")?;
        for blue in [false, true] {
            let mut r = Rover::new(&mut w, &mut Shelf, &stations)?;
            r.velocity = Vec2::Y * 10.;
            let turn = Intent {
                right: 1.,
                blue,
                ..Default::default()
            };
            for _ in 0..50 {
                r.forces(turn, true, 0.01);
            }
            assert!(r.velocity.y > 0. && r.velocity.y < 10.);
            assert!(r.velocity.x.abs() < 1e-5);
            assert!(
                r.ahead().dot(Vec2::Y) > 0.99999,
                "yaw under lock: {}",
                r.yaw
            );
            r.forces(turn, false, 0.01);
            assert!(r.ahead().x > 0. && r.velocity.x > 0.);
        }
        Ok(())
    }

    #[test]
    fn steering_needs_motion_and_reverses_in_reverse() -> Result<(), String> {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut Shelf, 0., 0., 0.).ok_or("no footing")?;
        let mut r = Rover::new(&mut w, &mut Shelf, &stations)?;
        let turn = Intent {
            right: 1.,
            ..Default::default()
        };
        for _ in 0..50 {
            r.forces(turn, false, 0.01);
        }
        assert!(r.yaw.abs() < 1e-5);
        for forward in [-1., 1.] {
            let mut moving = r;
            for _ in 0..100 {
                moving.forces(Intent { forward, ..turn }, false, 0.01);
            }
            assert!(moving.yaw.sin() * forward > 0.1);
            assert!(moving.park().is_none());
            let mut ice = moving;
            for _ in 0..50 {
                moving.forces(Intent::default(), true, 0.01);
                ice.forces(
                    Intent {
                        blue: true,
                        ..Default::default()
                    },
                    true,
                    0.01,
                );
            }
            assert!(ice.velocity.length() > moving.velocity.length());
        }
        Ok(())
    }
}
