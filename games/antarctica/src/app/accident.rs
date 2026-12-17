//! The crew member and the machine have different fates. A disabled
//! aircraft may slide to rest with a survivor aboard, or crash empty.
use super::{
    Act, App, Ctx, Input, KeyCode, Machine, Paint, Rect, Sampler, Traverse, Vehicle, Walker, edged,
    rgb, tape,
};
use crate::chunks::scale_at;
use crate::stations::Built;
use crate::terrain::Land;
use crate::walker::FOOTING;
use glam::{DVec2, DVec3};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Active,
    Falling,
    Sliding,
    Dead,
}

#[derive(Default)]
pub(super) struct Life {
    state: State,
    damage: f32,
    shock: f32,
    cause: &'static str,
    elapsed: f32,
}

impl Life {
    pub(super) fn dead(&self) -> bool {
        self.state == State::Dead
    }

    fn hurt(&mut self, cause: &'static str, speed: f32) {
        if self.dead() {
            return;
        }
        // Game scale: staging a gentle exit costs nothing. A sudden stop
        // spends a share of the expedition's reserve, not a respawn.
        let loss = ((speed * speed - 16.) * 0.7).max(0.);
        if loss <= 0. {
            return;
        }
        self.cause = cause;
        self.shock = (speed / 12.).min(1.);
        self.damage = (self.damage + loss).min(100.);
        if self.damage >= 100. {
            self.state = State::Dead;
        }
    }

    pub(super) fn landing(&mut self, prev: Walker, now: Walker, up: glam::Vec3) {
        if prev.on.grounded || !now.on.grounded {
            return;
        }
        let k = scale_at(now.x(), now.y());
        let normal_speed = -(prev.on.vel * DVec3::new(k, 1., k)).dot(up.as_dvec3());
        let absorb = if prev.skis {
            1. + 0.7 * prev.ski.crouch
        } else {
            1.
        };
        self.hurt("FALL", (normal_speed / absorb) as f32);
    }

    pub(super) fn roll(&self) -> f32 {
        let sway = match self.state {
            State::Active => 0.,
            State::Falling => 0.19 * (self.elapsed * 3.5).sin(),
            State::Sliding => 0.68,
            State::Dead => 0.94,
        };
        sway + 0.12 * self.shock * (32. * self.elapsed).sin()
    }

    fn jump(
        &mut self,
        w: &mut Walker,
        at: DVec2,
        h: f64,
        velocity: DVec2,
        vertical: f32,
        yaw: f64,
    ) {
        let v = velocity / scale_at(at.x, at.y);
        w.on = walk::Walker::new(DVec3::new(at.x, h + 0.38, -at.y), yaw);
        w.on.vel = DVec3::new(v.x, f64::from(vertical) + 1.3, -v.y);
        w.skis = false;
        w.ski = Default::default();
        w.pitch = -0.32;
        self.elapsed = 0.;
        self.state = State::Falling;
    }

    /// Sweep in ground metres, keeping map scale out of gravity and drag.
    /// While airborne the look keys cannot reset the inherited velocity.
    fn fall(&mut self, w: &mut Walker, land: &mut impl Land, wind: DVec3, dt: f32) {
        let span = f64::from(dt.clamp(0., 0.2));
        let k = scale_at(w.x(), w.y());
        let units = DVec3::new(k, 1., k);
        let mut v = w.on.vel * units;
        let n = (span * (v.length() / 0.22).max(100.)).ceil().max(1.) as usize;
        let step = span / n as f64;
        w.on.before = w.on.pos;
        for _ in 0..n {
            if self.state == State::Falling {
                let flow = v - wind;
                v -= (DVec3::Y * 9.81 + flow * (0.0034 * flow.length())) * step;
            } else {
                v = v.move_towards(DVec3::ZERO, 6.5 * step);
            }
            let mut next = w.on.pos + v / units * step;
            let mut surface = land.ground(next.x, -next.z, FOOTING);
            if f64::from(surface.h) > w.h() + 0.45
                || (next.y < f64::from(surface.h) + 2. && land.blocked(next.x, -next.z))
            {
                self.hurt("COLLISION", v.x.hypot(v.z) as f32);
                v.x = 0.;
                v.z = 0.;
                next.x = w.x();
                next.z = -w.y();
                surface = land.ground(next.x, -next.z, FOOTING);
            }
            w.on.pos = next;
            if self.dead() {
                break;
            }
            let floor = f64::from(surface.h);
            if next.y > floor + if w.on.grounded { 0.25 } else { 0. } {
                self.state = State::Falling;
                w.on.grounded = false;
                continue;
            }
            if surface.sea {
                self.hurt("IN THE SEA", 20.);
            } else if self.state == State::Falling {
                let (dx, dy, _) = crate::walker::slope(land, next.x, -next.z, k);
                let up = DVec3::new(-dx, 1., dy).normalize();
                let normal = -v.dot(up);
                let tangent = v + up * normal;
                // A landing on the slope sheds less than hitting it head-on.
                self.state = State::Sliding;
                self.hurt(
                    "LANDING",
                    normal.max(0.).hypot(0.68 * tangent.length()) as f32,
                );
                v = tangent * 0.64;
            }
            w.on.pos.y = floor;
            w.on.grounded = true;
            v.y = 0.;
            if self.dead() {
                break;
            }
            if v.length() < 0.2 {
                self.state = State::Active;
                v = DVec3::ZERO;
                break;
            }
        }
        w.on.vel = if self.dead() { DVec3::ZERO } else { v / units };
    }
}

impl App {
    pub(super) fn wrecked(&self) -> bool {
        match &self.vehicle {
            Some(Vehicle::Flight(f)) => f.impact().is_some(),
            Some(Vehicle::Rover(r)) => r.impact().is_some(),
            None => self
                .traverse
                .as_ref()
                .is_some_and(|t| t.aboard && t.impact().is_some()),
        }
    }

    /// A moving dismount transfers the machine back to the world, not to
    /// its stand. Keep a survey tractor with its survey instead of making
    /// a second copy of it in the yard.
    pub(super) fn bail(&mut self) -> bool {
        let (seat, speed, vz) = match &self.vehicle {
            Some(Vehicle::Flight(f))
                if !f.grounded() || f.impact().is_some() || f.speed() >= 0.5 =>
            {
                (
                    Vehicle::Flight(*f).berth(),
                    f.velocity().as_dvec2(),
                    f.vertical,
                )
            }
            Some(Vehicle::Rover(r)) if !r.settled() || r.impact().is_some() => (
                Vehicle::Rover(*r).berth(),
                r.velocity().as_dvec2(),
                r.vertical(),
            ),
            None if let Some(t) = self
                .traverse
                .as_ref()
                .filter(|t| t.aboard && (!t.settled() || t.impact().is_some())) =>
            {
                (t.berth(), t.tractor().v, t.instruments().vertical)
            }
            _ => return false,
        };
        let Some((at, out)) = seat.exit(&self.stations) else {
            return false;
        };
        let Some(w) = &mut self.walker else {
            return false;
        };
        self.life.jump(
            w,
            at,
            seat.h,
            speed + out * 1.6,
            vz,
            seat.yaw + f64::from(self.head.x),
        );
        if let Some(v) = self.vehicle.take() {
            self.yard.park(Machine::Motor(v), &mut self.stations);
        } else if let Some(t) = &mut self.traverse {
            t.aboard = false;
            if t.roaming()
                && let Some(t) = self.traverse.take()
            {
                self.yard
                    .park(Machine::Tractor(Box::new(t)), &mut self.stations);
            }
        }
        self.change_seat();
        self.restream();
        true
    }

    /// An impact is an edge, not a property to charge for on every frame
    /// spent in the broken cab. A later slide into water is a new hazard.
    pub(super) fn check_impact(&mut self, already_broken: bool) {
        if !already_broken
            && self.wrecked()
            && let Some(sounds) = &self.sounds
        {
            sounds.impact();
        }
        if let Some(Vehicle::Flight(f)) = self.vehicle
            && let Some(hit) = f.impact()
        {
            if f.grounded()
                && (hit.reason == "OPEN WATER"
                    || Sampler::new(&self.store).ground(f.x, f.y, FOOTING).sea)
            {
                self.life.hurt("IN THE SEA", 20.);
            } else if !already_broken {
                self.life.hurt(hit.reason, hit.severity);
            }
        } else if !already_broken {
            let stop = match &self.vehicle {
                Some(Vehicle::Rover(r)) => r.impact(),
                _ => self
                    .traverse
                    .as_ref()
                    .filter(|t| t.aboard)
                    .and_then(Traverse::impact),
            };
            if let Some(speed) = stop {
                self.life.hurt("COLLISION", speed);
            }
        }
    }

    /// A free fall or a fatal impact owns the controls. Neither the map
    /// nor a camera nor the keys of the next cab can interrupt it.
    pub(super) fn accident_step(&mut self, ctx: &mut Ctx, input: &Input, dt: f32) -> bool {
        let mut s = Sampler::new(&self.store);
        let occupied = self.vehicle.as_ref().map(Vehicle::berth).or_else(|| {
            self.traverse
                .as_ref()
                .filter(|t| t.aboard)
                .map(Traverse::berth)
        });
        self.yard
            .advance(&mut s, &mut self.stations, &self.air, dt, occupied);
        if let Some(t) = &mut self.traverse {
            t.unattended(&mut s, &self.stations, dt);
        }
        self.life.shock = (self.life.shock - 1.2 * dt).max(0.);
        self.life.elapsed += dt;
        match self.life.state {
            State::Active => return false,
            State::Dead => {
                if input.key_pressed(KeyCode::KeyN) {
                    self.act(ctx, Act::NewExpedition, (0., 0.));
                } else if input.key_pressed(KeyCode::Escape) {
                    ctx.exit();
                } else if let Some(Vehicle::Flight(f)) = &mut self.vehicle
                    && !f.settled()
                {
                    f.unattended(
                        &mut Built {
                            land: &mut s,
                            stations: &self.stations,
                        },
                        &self.air,
                        dt,
                    );
                    if let Some(w) = &mut self.walker {
                        w.on.pos = DVec3::new(f.x, f.h - crate::walker::EYE, -f.y);
                        w.set_yaw(f.yaw);
                    }
                }
            }
            State::Falling | State::Sliding => {
                if let Some(w) = &mut self.walker {
                    let turn = view::Look::default().turn(input);
                    w.look(turn.x, -turn.y, 1.);
                    self.stations.build_near(&mut s, w.x(), w.y());
                    let wind = DVec3::new(self.air.wind[0], 0., -self.air.wind[1])
                        * f64::from(self.air.speed);
                    let before = *w;
                    let mut ground = Built {
                        land: &mut s,
                        stations: &self.stations,
                    };
                    if let Some(mut deck) = self.traverse.as_ref().and_then(|t| t.deck(&mut ground))
                    {
                        self.life.fall(w, &mut deck, wind, dt);
                    } else {
                        self.life.fall(w, &mut ground, wind, dt);
                    }
                    if let Some(t) = &mut self.traverse {
                        t.on_snow(before, w);
                    }
                }
            }
        }
        true
    }

    pub(super) fn accident_status(&self) -> String {
        let wrecks = self.yard.wrecks()
            + usize::from(
                self.wrecked() || self.traverse.as_ref().is_some_and(|t| t.impact().is_some()),
            );
        let state = match self.life.state {
            State::Dead => "dead",
            State::Falling => "falling",
            State::Sliding => "sliding",
            State::Active if self.wrecked() => "wrecked",
            State::Active => "active",
        };
        let cause = if self.life.cause.is_empty() {
            "none".to_owned()
        } else {
            self.life.cause.replace(' ', "_")
        };
        format!(
            " life {state} hp {:.0} cause {cause} wrecks {wrecks}",
            (100. - self.life.damage).ceil()
        )
    }

    pub(super) fn accident_ui(&self, p: &mut Paint, big: &mut Paint, w: f32, h: f32) -> bool {
        let life = &self.life;
        let warning = rgb(0xffb177);
        if life.shock > 0. {
            p.rect(
                Rect::new(0., 0., w, h),
                rgb(0xc75032).with_alpha(0.43 * life.shock),
            );
        }
        if life.dead() {
            p.rect(Rect::new(0., 0., w, h), rgb(0x090e15).with_alpha(0.54));
            let y = (h * 0.62).floor();
            p.rect(Rect::new(0., y, w, h - y), rgb(0x0a1119).with_alpha(0.86));
            let title = "YOU DIED";
            big.dot = (w / 240.).floor().max(2.).min((h / 50.).floor().max(2.));
            edged(
                big,
                (w - big.text_width(title)) * 0.5,
                y + h * 0.04,
                title,
                rgb(0xffddc7),
                1.,
            );
            let hint = "N  New expedition     Esc  Quit";
            for (line, at) in [(life.cause, 0.80), (hint, 0.89)] {
                let x = (w - p.text_width(line)) * 0.5;
                edged(p, x, h * at, line, warning, 0.95);
            }
            return true;
        }
        let state = match life.state {
            State::Falling => "FREE FALL",
            State::Sliding => "SLIDING",
            _ if self.wrecked() => "WRECK   Enter to get out",
            _ => "",
        };
        if !state.is_empty() || life.damage > 0. {
            let line = format!("{}   HEALTH {:.0}", state, (100. - life.damage).ceil());
            tape(p, w * 0.025, h * 0.09, &line, warning, 0.96);
        }
        matches!(life.state, State::Falling | State::Sliding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Ground;

    struct Snow(bool);
    impl Land for Snow {
        fn ground(&mut self, _: f64, _: f64, _: f32) -> Ground {
            Ground {
                sea: self.0,
                ..Default::default()
            }
        }
    }

    #[test]
    fn velocity_is_inherited_and_impact_belongs_to_the_landing() {
        for (height, speed, fatal) in [
            (0., 2., false),
            (0., 11., false),
            (0., 32., true),
            (32., 0., true),
        ] {
            let mut w = Walker::set_down(&mut Snow(false), 0., 0., 0.).unwrap();
            let mut life = Life::default();
            life.jump(&mut w, DVec2::ZERO, height, DVec2::X * speed, 0., 0.);
            assert!((w.speed() - speed).abs() < 1e-6);
            for _ in 0..500 {
                if life.state == State::Falling {
                    assert_eq!(life.damage, 0.);
                }
                if !matches!(life.state, State::Falling | State::Sliding) {
                    break;
                }
                life.fall(&mut w, &mut Snow(false), DVec3::ZERO, 0.01);
            }
            assert!(w.on.grounded && w.speed() == 0.);
            assert_eq!(life.dead(), fatal);
            if speed > 0. {
                assert!(w.x() > 0.);
            }
            if speed == 11. {
                assert!(life.damage > 0. && life.state == State::Active);
            }
        }
    }

    #[test]
    fn landing_in_open_water_is_not_a_set_down() {
        let mut w = Walker::set_down(&mut Snow(false), 1., 2., 0.).unwrap();
        let mut life = Life::default();
        life.jump(&mut w, DVec2::new(1., 2.), 1., DVec2::ZERO, 0., 0.);
        for _ in 0..10 {
            life.fall(&mut w, &mut Snow(true), DVec3::ZERO, 0.1);
            if life.dead() {
                break;
            }
        }
        assert!(life.dead() && life.cause == "IN THE SEA");
        assert_eq!((w.x(), w.y()), (1., 2.));
    }
}
