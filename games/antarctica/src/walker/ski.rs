//! Fjell's downhill model in ground metres. The skis turn under the gaze;
//! contact, not steering alone, redirects the centre of mass.
use super::{FOOTING, GRAVITY, Intent, JUMP, Land, Walker, scale_at, slope, stands};
use glam::DVec3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ski {
    pub neck: f32,
    pub crouch: f64,
    pub edge: f64,
    pub carve: f64,
    pub slip: f64,
    pub air: f64,
    pub recovery: f64,
    fore: f64,
    spin: f64,
    legs: f64,
    compression: f64,
    stroke: f64,
    side: f64,
    double: bool,
}
const STROKE: f64 = 0.70;
const PUSH: f64 = 0.39;

impl Ski {
    pub fn drop(self) -> f64 {
        (0.38 * self.crouch + self.legs + 0.46 * (self.recovery * 2.).min(1.)).clamp(-0.10, 0.79)
    }
    pub fn roll(self) -> f32 {
        (0.115 * self.edge + 0.36 * (self.recovery * 2.).min(1.)) as f32
    }
    pub fn arm(self, side: f32) -> f32 {
        if !self.double && self.side != f64::from(side) {
            return 0.;
        }
        let t = STROKE - self.stroke;
        if t < PUSH {
            (std::f64::consts::PI * t / PUSH).cos() as f32
        } else {
            ((t - STROKE) / (STROKE - PUSH)) as f32
        }
    }
    fn poles(&mut self, want: Intent, speed: f64, up: f64, dt: f64) -> f64 {
        self.stroke = (self.stroke - dt).max(0.);
        let skate = want.forward > 0. && speed < 7. && up > 0.93;
        if self.stroke == 0. && (want.plant || skate) && want.forward >= 0. && self.recovery == 0. {
            self.stroke = STROKE;
            self.double = want.plant;
            self.side = if self.side > 0. { -1. } else { 1. };
        }
        let t = STROKE - self.stroke;
        if t >= PUSH || want.forward < 0. || self.recovery > 0. {
            return 0.;
        }
        // The basket cannot pull once the skis outrun the hands.
        let (power, limit) = if self.double { (12., 12.) } else { (8.5, 8.5) };
        power * (std::f64::consts::PI * t / PUSH).sin() * (1. - speed / limit).clamp(0., 1.)
    }
    fn load(&mut self, want: Intent, dt: f64) {
        self.recovery = (self.recovery - dt).max(0.);
        let blend = 1. - (-8. * dt).exp();
        let crouch = if want.run {
            1.
        } else {
            0.55 * f64::from(want.forward.max(0.))
        };
        self.crouch += (crouch - self.crouch) * blend;
        self.fore += (f64::from(want.fore) - self.fore) * blend;
        let command = if self.recovery > 0. {
            0.
        } else {
            f64::from(want.right + 0.7 * want.lean)
        };
        self.edge += (command - self.edge) * blend;
        // Damped leg travel moves the eyes, never the contacts.
        self.compression -= (250. * self.legs + 20. * (1. + self.crouch) * self.compression) * dt;
        self.legs += self.compression * dt;
        if !(-0.10..=0.39).contains(&self.legs) {
            self.legs = self.legs.clamp(-0.10, 0.39);
            self.compression = 0.;
        }
    }
}

fn normal(s: &mut impl Land, x: f64, y: f64, k: f64) -> DVec3 {
    let (east, north, steep) = slope(s, x, y, k);
    // A step into a wall must not turn forward speed into a launch. Such
    // faces are handled by the sweep, not by following the averaged rise.
    if steep > 2.2 {
        DVec3::Y
    } else {
        DVec3::new(-east, 1., north).normalize()
    }
}

fn tangent(v: DVec3, n: DVec3) -> DVec3 {
    v - n * v.dot(n)
}

impl Walker {
    pub(super) fn glide(&mut self, s: &mut impl Land, mut want: Intent, dt: f64) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        self.on.before = self.on.pos;
        let span = dt.min(0.12);
        let steps = (span / 0.01).ceil();
        for _ in 0..steps as usize {
            self.ski_step(s, want, span / steps);
            want.jump = false;
        }
    }

    fn ski_step(&mut self, s: &mut impl Land, want: Intent, dt: f64) {
        let (x, y) = (self.x(), self.y());
        let k = scale_at(x, y);
        let metres = DVec3::new(k, 1., k);
        let mut v = self.on.vel * metres;
        let ski = &mut self.ski;
        ski.load(want, dt);
        let flow = v - DVec3::new(want.wind[0], 0., -want.wind[1]);
        let drag = (0.0034 - 0.0018 * ski.crouch) * (1. - 0.1 * ski.fore);
        let force = -DVec3::Y * GRAVITY - flow * (drag * flow.length());
        if self.on.grounded {
            let n = normal(s, x, y, k);
            let rock = s.ground(x, y, FOOTING).rock > 0.5;
            let ice = want.blue && !rock;
            let powder = if rock || ice {
                0.
            } else {
                f64::from(want.drift)
            };
            let brake = want.forward < 0. || ski.recovery > 0.;
            let speed = v.length();
            let push = ski.poles(want, speed, n.y, dt);
            let pivot = if push > 0. && ski.double { 1.5 } else { 1. };
            let steer = ski.edge * (1. - 0.4 * ski.crouch);
            let rate = 3.45 * steer * (1. + 0.30 * ski.fore) * pivot / (1. + 0.16 * speed);
            self.on.yaw = (self.on.yaw + rate * dt).rem_euclid(std::f64::consts::TAU);
            let fwd = tangent(self.on.ahead(), n).normalize_or_zero();
            let right = fwd.cross(n);
            v = tangent(v + force * dt, n);
            let along = v.dot(fwd);
            let slip = v.dot(right);
            let load = GRAVITY * n.y;
            let grip = (if ice { 2.4 } else { 7. } + 7. * steer.abs()) * (1. + 0.25 * ski.fore);
            // A fast turn on ice must wash out, not rotate the entire velocity.
            let bite = if ice { 0.35 } else { 1.25 };
            let scrub = if brake {
                slip.abs()
            } else {
                slip.abs() * (1. - (-grip * dt).exp())
            };
            let lateral = slip - slip.signum() * scrub.min(load * bite * dt);
            let keep = if brake || along.abs() < 0.5 {
                0.
            } else if ice {
                0.5
            } else {
                0.9
            };
            let mut run =
                along.signum() * (along * along + keep * (slip * slip - lateral * lateral)).sqrt();
            let sink = 3. * powder * (1. + 0.6 * ski.fore) / (1. + (speed / 12.).powi(2));
            let mu = if rock {
                0.46
            } else if ice {
                0.018
            } else {
                0.045
            };
            let plough = if !brake {
                0.
            } else if ice {
                0.24
            } else {
                0.54
            };
            let friction = load * (mu + plough) + sink;
            run += push * dt;
            run = run.signum() * (run.abs() - friction * dt).max(0.);
            v = fwd * run + right * lateral;
            if brake
                && v.length() < 0.5
                && force.dot(fwd).abs() < friction + 0.06 * load
                && force.dot(right).abs() < bite * load
            {
                v = DVec3::ZERO;
            }
            ski.slip = lateral;
            ski.carve = ((slip - lateral).abs() / (dt * GRAVITY)).min(1.);
            if want.jump && ski.recovery == 0. && n.y > 0.65 {
                v += n * (JUMP * (1. + 0.5 * ski.crouch));
                self.on.grounded = false;
            }
        } else {
            ski.slip = 0.;
            ski.carve = 0.;
            ski.stroke = 0.;
            ski.spin = (ski.spin + 7. * ski.edge * dt).clamp(-4., 4.);
            self.on.yaw = (self.on.yaw + ski.spin * dt).rem_euclid(std::f64::consts::TAU);
            v += force * dt;
        }
        self.ski_contact(s, v, metres, dt);
    }
    // Sweep the actual path, including a ballistic arc over a convex break.
    fn ski_contact(&mut self, s: &mut impl Land, mut v: DVec3, metres: DVec3, dt: f64) {
        let ski = &mut self.ski;
        let pieces = (v.length() * dt / 0.12).ceil().max(1.) as u32;
        let part = dt / f64::from(pieces);
        for _ in 0..pieces {
            let mut next = self.on.pos + v / metres * part;
            let mut h = f64::from(s.ground(next.x, -next.z, FOOTING).h);
            if !stands(s, next.x, -next.z) || h > self.on.pos.y + 0.35 {
                v.x = 0.;
                v.z = 0.;
                if self.on.grounded {
                    v.y = 0.;
                }
                next = self.on.pos + v * part;
                h = f64::from(s.ground(next.x, -next.z, FOOTING).h);
            }
            self.on.pos = next;
            let gap = next.y - h;
            let reach = if self.on.grounded {
                0.002 + (0.32 + 1.5 * ski.crouch) * part
            } else {
                0.
            };
            if gap > reach {
                self.on.grounded = false;
                ski.air += part;
                continue;
            }
            let up = normal(s, next.x, -next.z, metres.x);
            let into = -v.dot(up);
            ski.compression += into.max(0.);
            if ski.air > 0.08 {
                let cross = v.dot(self.on.ahead().cross(DVec3::Y)).abs();
                let shock = into.max(0.) + 0.8 * cross;
                if shock > 10. + 8. * ski.crouch {
                    ski.recovery = 1.6;
                    v *= 0.28;
                } else if shock > 5. + 5. * ski.crouch {
                    v *= 0.72;
                }
            }
            v = tangent(v, up);
            self.on.pos.y = h;
            self.on.grounded = true;
            ski.air = 0.;
            ski.spin = 0.;
        }
        self.on.vel = v / metres;
    }
}
