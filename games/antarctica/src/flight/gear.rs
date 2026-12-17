//! Rigid landing gear. Fit a support plane at the actual patches, then
//! resolve normal reaction separately from friction along and across them.

use super::{
    DT, Flight, G, INCIDENCE, Impact, Kind, MAIN, ROTOR, SKI, SKID, SPAN, TAIL, forward, scale_at,
};
use crate::terrain::Land;
use crate::walker::FOOTING;
use glam::{DVec2, Vec2, Vec3};

pub(super) struct Patch {
    pub(super) height: f32,
    pub(super) grade: Vec2,
}

pub(super) fn patch(kind: Kind, s: &mut impl Land, x: f64, y: f64, yaw: f32) -> Option<Patch> {
    let nose = forward(yaw);
    let a = nose.as_dvec2() / scale_at(x, y);
    let mut at = |along: f32, left: f32| {
        let p = DVec2::new(x, y) + a * f64::from(along) + a.perp() * f64::from(left);
        let g = s.ground(p.x, p.y, FOOTING);
        (!g.sea).then_some(g.h)
    };
    let (height, fore, side) = match kind {
        Kind::Plane => {
            let l = at(MAIN, SKI)?;
            let r = at(MAIN, -SKI)?;
            let main = (l + r) * 0.5;
            let slope = (main - at(-TAIL, 0.)?) / (MAIN + TAIL);
            (main - MAIN * slope, slope, (l - r) / (2. * SKI))
        }
        Kind::Heli => {
            let fl = at(1., SKID)?;
            let fr = at(1., -SKID)?;
            let bl = at(-1., SKID)?;
            let br = at(-1., -SKID)?;
            if (fl - fr - bl + br).abs() > 0.4 {
                return None;
            }
            (
                (fl + fr + bl + br) / 4.,
                (fl - bl + fr - br) / 4.,
                (fl - fr + bl - br) / (4. * SKID),
            )
        }
    };
    let grade = nose * fore + nose.perp() * side;
    (grade.length() <= 0.30).then_some(Patch { height, grade })
}

impl Flight {
    pub(super) fn on_gear(&mut self, grade: Vec2, rig: f32, steering: f32) {
        let nose = forward(self.yaw);
        let roll = grade.dot(nose.perp()).atan() - self.roll;
        let pitch = grade.dot(nose).atan() + rig - self.pitch;
        // The gear damps rotation on touchdown rather than snapping the
        // airframe instantaneously to the surface.
        self.rates.x += (90. * roll - 17. * self.rates.x) * DT;
        self.rates.y += (55. * pitch - 14. * self.rates.y) * DT;
        self.rates.z += (steering - self.rates.z) * 6. * DT;
    }

    pub(super) fn accelerate(&mut self, force: Vec3, brake: bool) -> bool {
        let Some(grade) = self.support else {
            self.velocity += force.truncate() * DT;
            self.vertical += force.z * DT;
            return false;
        };
        let normal = (-grade).extend(1.).normalize();
        let load = -normal.dot(force);
        let dv = (force + normal * load.max(0.)) * DT;
        self.velocity += dv.truncate();
        self.vertical += dv.z;
        if load <= 0. {
            return false;
        }

        // Ski edges bite across the track even on a long slide. Neither
        // edges nor brake can arrest a skid with no weight on the gear.
        let side = forward(self.yaw).perp();
        let lateral = self.velocity.dot(side);
        let grip = 0.82 * load * DT;
        self.velocity -= side * (0.16 * lateral).clamp(-grip, grip);
        let mu = if brake {
            0.69
        } else if self.kind == Kind::Heli {
            0.47
        } else if self.velocity.length() < 0.08 && self.throttle < 0.08 {
            0.31
        } else {
            0.035
        };
        self.velocity -= self.velocity.clamp_length_max(mu * load * DT);
        self.vertical = grade.dot(self.velocity);
        true
    }

    pub(super) fn contact(&mut self, s: &mut impl Land, loaded: bool, previous: DVec2) {
        if self.obstructed(s) {
            // Stop on the near side of the wall, not inside it. A vertical
            // descent onto a roof can leave the wreck supported above ice.
            self.x = previous.x;
            self.y = previous.y;
            let ground = s.ground(self.x, self.y, FOOTING).h;
            let before = self.h - self.kind.eye() - f64::from(self.vertical * DT);
            let floor = s
                .obstacle(self.x, self.y, 1.65)
                .filter(|&roof| f64::from(roof) <= before)
                .unwrap_or(ground);
            self.crash("OBSTACLE", floor, Vec2::ZERO, 0.);
            return;
        }
        let g = s.ground(self.x, self.y, FOOTING);
        self.clearance = (self.h - self.kind.eye() - f64::from(g.h)) as f32;
        if self.struck_terrain(s) {
            // A wing or rotor can catch before the cabin reaches the ground.
            let reason = if g.sea { "OPEN WATER" } else { "TIP STRIKE" };
            self.crash(reason, g.h, Vec2::ZERO, 0.55);
            return;
        }
        // A patch may contact before the centre sample. Sampling it only
        // near the ground avoids three/four extra map queries at altitude.
        let gap = if loaded { 0.1 } else { 0. };
        if self.clearance > 0.6 {
            self.support = None;
            return;
        }
        let patch = patch(self.kind, s, self.x, self.y, self.yaw);
        let Some(p) = patch.filter(|p| !g.sea && g.h - p.height < 0.45) else {
            if self.clearance > gap {
                self.support = None;
            } else {
                let reason = if g.sea {
                    "OPEN WATER"
                } else {
                    "UNSAFE FOOTING"
                };
                self.crash(reason, g.h, Vec2::ZERO, if g.sea { 0.25 } else { 0.5 });
            }
            return;
        };
        let floor = f64::from(p.height) + self.kind.eye();
        self.clearance = (self.h - floor) as f32;
        if self.clearance > gap {
            self.support = None;
            return;
        }

        // A rapid descent parallel to a glacier needn't be a hard landing;
        // level flight straight into its flank can be. Sideways touchdowns
        // on skids/edges are less forgiving than a ski run along the track.
        let normal = (-p.grade).extend(1.).normalize();
        let closing = -normal.dot(self.velocity.extend(self.vertical));
        let nose = forward(self.yaw);
        let bank = self.roll - p.grade.dot(nose.perp()).atan();
        let pitch = self.pitch - p.grade.dot(nose).atan();
        let harsh = match self.kind {
            Kind::Plane => closing > 6.2 || self.velocity.dot(nose.perp()).abs() > 10.,
            Kind::Heli => closing > 4.4 || self.velocity.length() > 7.,
        };
        if self.clearance < -0.6
            || self.support.is_none()
                && (harsh || bank.abs() > 0.35 || !(-0.22..=0.36).contains(&pitch))
        {
            // Flat gear collapse carries much farther than digging in the
            // nose or putting the whole weight on one wing.
            let keep = 0.8 - 0.6 * bank.hypot(pitch).min(1.);
            self.crash("HARD LANDING", p.height, p.grade, keep);
            return;
        }
        self.h = floor;
        if !loaded {
            self.velocity += normal.truncate() * closing.max(0.);
        }
        self.vertical = p.grade.dot(self.velocity);
        self.clearance = 0.;
        self.support = Some(p.grade);
    }

    /// Lose normal momentum and part of the tangent in the initial crush.
    /// A strike above the surface still has to fall the rest of the way.
    fn crash(&mut self, reason: &'static str, surface: f32, grade: Vec2, keep: f32) {
        let incoming = self.velocity.extend(self.vertical);
        let normal = (-grade).extend(1.).normalize();
        let slide = (incoming - normal * incoming.dot(normal)) * keep;
        let severity = incoming.distance(slide);
        let side = self.roll.signum();
        self.impact = Some(Impact {
            reason,
            severity,
            bank: side * 0.27,
        });
        self.throttle = 0.;
        self.power = 0.;
        self.velocity = slide.truncate();
        let floor = f64::from(surface) + self.kind.eye();
        self.clearance = (self.h - floor) as f32;
        if self.clearance <= 0.1 {
            self.h = floor;
            self.vertical = slide.z;
            self.support = Some(grade);
        } else {
            self.support = None;
        }
        self.airspeed = self.velocity.length();
        // The low side digs in first. Kick the nose down and yaw into it.
        self.rates = Vec3::new(side, -1., side * (0.1 * severity).min(2.));
    }

    pub(super) fn slide(&mut self, s: &mut impl Land, hit: Impact) {
        // No engine, lift or steering. Let the broken gear plough through
        // snow under its own load, damping into a canted resting attitude.
        let rig = if self.kind == Kind::Plane {
            INCIDENCE
        } else {
            0.
        };
        self.on_gear(self.support.unwrap_or_default(), rig - 0.16, 0.);
        self.rates.x += 90. * hit.bank * DT;
        self.rotate();
        self.accelerate(-Vec3::Z * G, true);
        self.airspeed = self.velocity.length();
        if self.grounded() && self.velocity == Vec2::ZERO {
            return;
        }
        let previous = self.translate();
        let mut g = s.ground(self.x, self.y, FOOTING);
        if self.obstructed(s) || f64::from(g.h) + self.kind.eye() > self.h + 0.45 {
            self.x = previous.x;
            self.y = previous.y;
            self.velocity = Vec2::ZERO;
            g = s.ground(self.x, self.y, FOOTING);
        }
        let floor = f64::from(g.h) + self.kind.eye();
        self.clearance = (self.h - floor) as f32;
        if self.clearance > 0.1 {
            self.support = None;
            return;
        }
        self.h = floor;
        let grade = patch(self.kind, s, self.x, self.y, self.yaw)
            .map(|p| p.grade)
            .unwrap_or_default();
        if g.sea {
            self.velocity *= 1. - 3. * DT;
        }
        self.vertical = grade.dot(self.velocity);
        self.support = Some(grade);
    }

    // The downhill wing can clear the surface while the uphill wing
    // strikes a ridge. Test the tips and both axes of the main disc.
    pub(super) fn struck_terrain(&self, s: &mut impl Land) -> bool {
        if self.clearance > 8. {
            return false;
        }
        let axes = self.axes();
        let mut hit = |offset: Vec3| {
            let p = DVec2::new(self.x, self.y)
                + offset.truncate().as_dvec2() / scale_at(self.x, self.y);
            let g = s.ground(p.x, p.y, FOOTING);
            self.h - self.kind.eye() + f64::from(offset.z) <= f64::from(g.h)
        };
        match self.kind {
            Kind::Plane => [-SPAN, SPAN]
                .into_iter()
                .any(|x| hit(axes.right * x + axes.up * 2.5)),
            Kind::Heli => [axes.nose, axes.right].into_iter().any(|axis| {
                let hub = axes.up * 2.9;
                hit(hub + axis * ROTOR) || hit(hub - axis * ROTOR)
            }),
        }
    }
}
