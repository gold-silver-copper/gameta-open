//! The expeditioner's own kit, in metres from the eye. The head can look
//! down independently: only the vehicle tilts the whole figure with it.
use crate::cockpit::{Cab, Instruments};
use crate::render::{Contact, Frustum, ThingVertex};
#[cfg(test)]
use crate::walker::EYE;
use crate::walker::{RUN, WALK, Walker};
use glam::{Mat3, Vec3, vec3};
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

type Dye = [f32; 3];
const VENTILE: Dye = [0.73, 0.117, 0.034];
const SEAM: Dye = [0.41, 0.053, 0.018];
const WOOL: Dye = [0.057, 0.093, 0.12];
const PATCH: Dye = [0.031, 0.049, 0.068];
const HIDE: Dye = [0.30, 0.117, 0.042];
const PALM: Dye = [0.105, 0.043, 0.021];
const WEB: Dye = [0.22, 0.184, 0.093];
const SHEARLING: Dye = [0.84, 0.73, 0.49];
const BRASS: Dye = [0.66, 0.406, 0.109];
const RUBBER: Dye = [0.018, 0.016, 0.014];
const ASH: Dye = [0.54, 0.245, 0.063];

struct Kit<'a> {
    clip: &'a Frustum,
    out: &'a mut Vec<ThingVertex>,
    facing: Mat3,
    origin: Vec3,
}

impl Kit<'_> {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Dye) {
        let normal = (self.facing * (b - a).cross(c - a).normalize()).to_array();
        self.out.extend([a, b, c].map(|p| ThingVertex {
            pos: (self.origin + self.facing * p).to_array(),
            normal,
            color,
            ..Default::default()
        }));
    }

    // Sew two bevelled sections together. x cross y points along the seam
    // from a to b. Flat ends tuck inside the adjacent piece of clothing.
    fn cut(&mut self, a: Vec3, b: Vec3, x: Vec3, y: Vec3, taper: f32, dye: Dye) {
        if !self.clip.garment(
            self.origin + self.facing * a,
            self.origin + self.facing * b,
            self.facing * x,
            self.facing * y,
            taper,
        ) {
            return;
        }
        let mut u = x + y * 0.42;
        for v in [
            x * 0.42 + y,
            y - x * 0.42,
            y * 0.42 - x,
            -x - y * 0.42,
            -x * 0.42 - y,
            x * 0.42 - y,
            x - y * 0.42,
            x + y * 0.42,
        ] {
            let (p, q, r, s) = (a + u, a + v, b + v * taper, b + u * taper);
            self.tri(a, q, p, dye);
            self.tri(p, q, r, dye);
            self.tri(p, r, s, dye);
            self.tri(b, s, r, dye);
            u = v;
        }
    }

    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, dye: Dye) {
        let axis = (b - a).normalize();
        let y = axis.cross(X).normalize_or(Y);
        self.cut(a, b, y.cross(axis) * ra, y * ra, rb / ra, dye);
    }

    fn patch(&mut self, c: Vec3, half: Vec3, dye: Dye) {
        self.cut(
            c - Z * half.z,
            c + Z * half.z,
            X * half.x,
            Y * half.y,
            1.0,
            dye,
        );
    }

    fn parka(&mut self, hip: Vec3) {
        // Leave the sightline down the front of the coat open. Looking
        // down puts the eyes over the laces, well ahead of the collar.
        let belt = hip + Y * 0.104;
        let chest = vec3(0.0, -0.296, 0.306);
        self.cut(hip - Y * 0.072, belt, X * 0.206, -Z * 0.131, 0.83, VENTILE);
        self.cut(
            belt - Y * 0.016,
            chest,
            X * 0.171,
            -Z * 0.109,
            1.14,
            VENTILE,
        );
        self.cut(
            chest - Y * 0.008,
            chest + Y * 0.097,
            X * 0.197,
            -Z * 0.127,
            0.67,
            SEAM,
        );
        self.cut(
            belt - Y * 0.032,
            belt + Y * 0.032,
            X * 0.18,
            -Z * 0.122,
            1.0,
            WEB,
        );
        let clasp = belt - Z * 0.128;
        self.patch(clasp, vec3(0.048, 0.035, 0.012), BRASS);
        self.patch(clasp - Z * 0.012, vec3(0.031, 0.022, 0.006), PALM);
        let base = clasp + Y * 0.03;
        let collar = chest - Z * 0.133;
        self.cut(base, collar, X * 0.021, -Z * 0.018, 1.0, SEAM);
        self.cut(base, collar, X * 0.008, -Z * 0.021, 1.0, PALM);
        for n in 0..18 {
            let tooth = base.lerp(collar, (n as f32 + 0.5) / 18.0);
            self.patch(tooth - Z * 0.022, vec3(0.006, 0.003, 0.003), BRASS);
        }
        let pull = base.lerp(collar, 0.62) - Z * 0.033;
        self.patch(pull, vec3(0.012, 0.026, 0.005), BRASS);
        self.patch(pull - Z * 0.006, vec3(0.005, 0.014, 0.003), PALM);
        for side in [-1.0, 1.0] {
            let strap = clasp + X * (side * 0.061);
            let over = chest + vec3(side * 0.132, 0.015, -0.13);
            self.cut(strap, over, X * 0.022, -Z * 0.009, 1.0, WEB);
            for n in 0..12 {
                let stitch = strap.lerp(over, (n as f32 + 0.5) / 12.0);
                self.patch(
                    stitch + vec3(side * 0.014, 0.0, -0.009),
                    vec3(0.002, 0.006, 0.002),
                    SHEARLING,
                );
            }
            let loop_at = strap.lerp(over, 0.45);
            self.patch(loop_at, vec3(0.026, 0.017, 0.015), BRASS);
            self.patch(loop_at - Z * 0.015, vec3(0.018, 0.008, 0.005), WEB);
            // Bellows pocket with a folded flap, leather tab and popper.
            let pocket = belt + vec3(side * 0.126, -0.041, -0.115);
            self.patch(pocket, vec3(0.057, 0.068, 0.031), SEAM);
            let lid = pocket + vec3(0.0, 0.053, -0.012);
            self.patch(lid, vec3(0.059, 0.023, 0.043), VENTILE);
            self.patch(lid + Y * 0.023 - Z * 0.017, vec3(0.039, 0.003, 0.003), SEAM);
            self.patch(lid + Y * 0.023 - Z * 0.015, vec3(0.012, 0.005, 0.032), PALM);
            self.tube(
                lid + Y * 0.026 - Z * 0.032,
                lid + Y * 0.032 - Z * 0.032,
                0.007,
                0.007,
                BRASS,
            );
        }
    }

    fn arm(&mut self, side: f32, hand: Vec3, tilt: f32) {
        let shoulder = vec3(side * 0.203, -0.304, 0.212);
        // Send the elbow out past the hip, then fold it up as the hand
        // comes in. The hand, not the elbow, is constrained by the grip.
        let reach = hand - shoulder;
        let bend = vec3(side * 0.48, -1.0, 0.56).reject_from_normalized(reach.normalize());
        let elbow = shoulder
            + reach * 0.46
            + bend.normalize_or(X * side)
                * (0.12 - 0.25 * reach.length_squared()).max(0.0064).sqrt();
        let along = (hand - elbow).normalize();
        let wrist = hand - along * 0.103;
        self.tube(shoulder + Y * 0.037, elbow, 0.081, 0.067, VENTILE);
        self.tube(
            elbow - along * 0.052,
            elbow + along * 0.028,
            0.072,
            0.081,
            SEAM,
        );
        self.tube(elbow, wrist, 0.074, 0.061, VENTILE);
        let fold = elbow.lerp(wrist, 0.41);
        self.tube(fold - along * 0.016, fold, 0.071, 0.075, SEAM);
        self.tube(fold, fold + along * 0.032, 0.075, 0.067, VENTILE);
        self.tube(
            wrist - along * 0.067,
            wrist - along * 0.044,
            0.074,
            0.073,
            SEAM,
        );
        self.tube(
            wrist - along * 0.037,
            wrist + along * 0.052,
            0.078,
            0.056,
            HIDE,
        );
        self.tube(
            wrist - along * 0.041,
            wrist - along * 0.016,
            0.082,
            0.081,
            SHEARLING,
        );
        self.tube(
            wrist + along * 0.006,
            wrist + along * 0.021,
            0.072,
            0.068,
            PALM,
        );
        let turn = Mat3::from_rotation_z(tilt);
        let up = turn * Y;
        let across = turn * X;
        self.cut(
            hand - up * 0.069,
            hand + up * 0.048,
            across * 0.057,
            -Z * 0.066,
            1.09,
            HIDE,
        );
        self.cut(
            hand + up * 0.047,
            hand + up * 0.076,
            across * 0.064,
            -Z * 0.074,
            0.68,
            HIDE,
        );
        self.tube(
            hand + up * 0.04 - Z * 0.046,
            hand - up * 0.043 - Z * 0.046,
            0.053,
            0.048,
            PALM,
        );
        // Raised welt where the two cuts of hide meet across the knuckles.
        let welt = hand + up * 0.056 + Z * 0.065;
        self.tube(
            welt - across * 0.034,
            welt + across * 0.034,
            0.004,
            0.004,
            PALM,
        );
        for n in -2..=2 {
            let stitch = welt + across * (n as f32 * 0.012) + Z * 0.004;
            self.tube(
                stitch - up * 0.005,
                stitch + up * 0.005,
                0.0018,
                0.0018,
                SHEARLING,
            );
        }
        let thumb = hand - across * (side * 0.052);
        self.tube(
            thumb + Z * 0.041 - up * 0.025,
            thumb + up * 0.047 - Z * 0.019,
            0.034,
            0.026,
            PALM,
        );
    }

    fn leg(&mut self, hip: Vec3, knee: Vec3, sole: Vec3) {
        let ankle = sole + Y * 0.102;
        self.tube(hip, knee, 0.109, 0.086, WOOL);
        self.tube(knee + Y * 0.041, ankle, 0.087, 0.061, WOOL);
        self.tube(
            knee + Y * 0.059 - Z * 0.039,
            knee - Y * 0.066 - Z * 0.039,
            0.076,
            0.069,
            PATCH,
        );
        let top = ankle.lerp(knee, 0.43);
        self.tube(ankle, top, 0.073, 0.081, HIDE);
        self.tube(top - Y * 0.037, top, 0.085, 0.087, SHEARLING);
        self.tube(top - Y * 0.074, top - Y * 0.049, 0.083, 0.083, PALM);
    }

    fn boot(&mut self, sole: Vec3) {
        let ankle = sole + Y * 0.102;
        self.cut(
            sole - Z * 0.219 + Y * 0.019,
            sole + Z * 0.094 + Y * 0.019,
            X * 0.08,
            Y * 0.019,
            0.91,
            RUBBER,
        );
        self.cut(
            sole - Z * 0.208 + Y * 0.069,
            sole + Z * 0.086 + Y * 0.069,
            X * 0.076,
            Y * 0.044,
            1.03,
            PALM,
        );
        self.tube(ankle - Z * 0.096, ankle + Y * 0.056, 0.065, 0.074, HIDE);
        for z in [0.085, 0.128] {
            self.patch(sole + Y * 0.109 - Z * z, vec3(0.074, 0.012, 0.011), WEB);
        }
    }

    fn ski(&mut self, sole: Vec3, edge: f32) {
        let right = Mat3::from_rotation_z(edge) * X;
        let up = Z.cross(right);
        let base = sole - up * 0.018;
        // Ash laminations, painted tip and a turned-up nose.
        let mut last = base + Z * 0.94;
        for (z, h, dye, taper) in [
            (0.91, 0.0, SEAM, 1.0),
            (-0.72, 0.0, ASH, 1.0),
            (-0.81, 0.008, VENTILE, 1.0),
            (-0.834, 0.013, SHEARLING, 1.0),
            (-0.93, 0.052, VENTILE, 1.0),
            (-1.01, 0.14, SEAM, 0.32),
        ] {
            let next = base + Z * z + up * h;
            self.cut(last, next, right * 0.055, -up * 0.016, taper, dye);
            last = next;
        }
        self.cut(
            base + Z * 0.88 + up * 0.016,
            base - Z * 0.712 + up * 0.016,
            right * 0.009,
            -up * 0.002,
            1.0,
            PALM,
        );
        self.patch(
            sole - Z * 0.152 + Y * 0.013,
            vec3(0.093, 0.021, 0.053),
            RUBBER,
        );
        self.patch(
            sole - Z * 0.169 + Y * 0.108,
            vec3(0.081, 0.012, 0.024),
            BRASS,
        );
        for side in [-1.0, 1.0] {
            let lug = sole + X * (side * 0.084) - Z * 0.159;
            self.tube(lug, lug + Y * 0.11, 0.013, 0.012, BRASS);
        }
    }

    fn pole(&mut self, hand: Vec3, side: f32, trail: f32, normal: Vec3, feet: Vec3) {
        let dir = vec3(side * 0.19, -1.0, trail).normalize();
        let snow = normal.dot(hand - feet) / (-normal.dot(dir)).max(0.01);
        let basket = hand + dir * (snow - 0.055).clamp(0.55, 1.16);
        self.tube(hand - dir * 0.121, hand + dir * 0.111, 0.023, 0.018, PALM);
        self.tube(hand + dir * 0.10, basket, 0.012, 0.008, ASH);
        self.tube(basket - dir * 0.012, basket, 0.082, 0.079, WEB);
        self.tube(basket, basket + dir * 0.105, 0.012, 0.004, RUBBER);
    }
}

/// Half-cycles since setting down, wrapped after both feet have planted.
/// Integrate only the new ground distance: changing pace cannot move a
/// past footfall or throw away the fraction left after a touchdown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gait(f64);

impl Gait {
    pub fn advance(&mut self, before: Walker, w: Walker) -> bool {
        if w.skis || !w.on.grounded || w.on.stride <= before.on.stride {
            return false;
        }
        let side = self.planted();
        let stride = if w.speed() > 2.5 { 1.1 } else { 0.72 };
        let metres = (w.on.stride - before.on.stride) * crate::chunks::scale_at(w.x(), w.y());
        self.0 = (self.0 + metres / stride).rem_euclid(2.);
        self.planted() != side
    }

    pub fn planted(self) -> f32 {
        // The right boot's lift is the positive half of the cosine.
        if (0.5..1.5).contains(&self.0) {
            1.
        } else {
            -1.
        }
    }
}

/// The same pair of feet drives the garment, contact shade and trail.
pub struct Stance {
    pub facing: Mat3,
    pub ground: Mat3,
    travel: Vec3,
    run: f32,
    swing: f32,
    lift: f32,
    walk: f32,
    tuck: f32,
    edge: f32,
    skis: bool,
}

impl Stance {
    pub fn new(w: Walker, gait: Gait, up: Vec3) -> Self {
        let facing = Mat3::from_rotation_y(-(w.on.yaw as f32));
        let normal = (facing.transpose() * up).normalize_or(Y);
        let right = normal.cross(Z).normalize_or(X);
        let ground = Mat3::from_cols(right, normal, right.cross(normal));
        let speed = w.speed() as f32;
        let local = facing.transpose() * w.on.vel.as_vec3();
        let travel = vec3(local.x, 0.0, local.z).normalize_or_zero();
        let run = ((speed - WALK as f32) / (RUN - WALK) as f32).clamp(0.0, 1.0);
        let (swing, lift) = (gait.0 as f32 * std::f32::consts::PI).sin_cos();
        let walk = if w.skis { 0.0 } else { (speed / 1.4).min(1.0) };
        let tuck = if w.skis { w.ski.crouch as f32 } else { 0.0 };
        // The same edge that redirects the skier's velocity loads the outside ski.
        let edge = if w.skis {
            (w.ski.edge as f32).clamp(-1., 1.)
        } else {
            0.
        };
        Self {
            facing,
            ground,
            travel,
            run,
            swing,
            lift,
            walk,
            tuck,
            edge,
            skis: w.skis,
        }
    }

    fn foot(&self, side: f32) -> (Vec3, Vec3, f32, f32) {
        let Self {
            travel,
            run,
            swing,
            lift,
            walk,
            edge,
            ..
        } = *self;
        let phase = side * swing * walk;
        let up = (side * lift).max(0.0) * walk;
        // A sideways shuffle keeps the boots on their own sides.
        let step = phase * vec3(travel.x * 0.035, 0.0, travel.z * (0.275 + run * 0.103));
        let mut contact = vec3(side * 0.136, 0.01, -0.088 + side * 0.026 * (1.0 - walk))
            + step
            + Y * (up * (0.119 + run * 0.092));
        if self.skis {
            contact += vec3(side * 0.041 - edge * 0.17, 0.045, -side * edge * 0.115);
        }
        (contact, step, phase, up)
    }

    pub fn center(&self, side: f32) -> Vec3 {
        let (mut p, ..) = self.foot(side);
        // A boot extends 219 mm ahead and 94 mm behind the ankle.
        if !self.skis {
            p.z -= (0.219 - 0.094) * 0.5;
        }
        self.facing * (self.ground * p)
    }
}

/// Portable indicator for the field anemometer. The shoulder and mitten
/// follow the handle; looking up at the cups takes the dial out of sight.
#[derive(Clone, Copy)]
pub struct Meter {
    pub raised: f32,
    pub speed: f32,
}

impl Meter {
    fn hold(self, kit: &mut Kit<'_>, rest: Vec3) -> Vec3 {
        let hand = rest.lerp(vec3(0.147, -0.267, -0.433), self.raised);
        let mut m = crate::cockpit::Shop {
            origin: kit.facing * hand,
            axes: kit.facing * Mat3::from_rotation_y(-0.29) * Mat3::from_rotation_x(-0.22),
            out: kit.out,
        };
        m.part(vec3(0., 0.024, 0.), vec3(0.046, 0.253, 0.051), RUBBER);
        m.part(
            vec3(0., 0.194, 0.),
            vec3(0.159, 0.182, 0.074),
            [0.98, 0.35, 0.015],
        );
        m.part(vec3(0., 0.194, 0.036), vec3(0.147, 0.168, 0.011), PATCH);
        m.dial(vec3(0., 0.205, 0.048), self.speed, 40, 0);
        m.legend(vec3(0., 0.123, 0.044), "M/S", 0.014, [1.8, 1.6, 1.1]);
        hand
    }
}

pub fn on_foot(
    out: &mut Vec<ThingVertex>,
    w: Walker,
    time: f32,
    up: Vec3,
    gait: Gait,
    meter: Option<Meter>,
    clip: &Frustum,
) -> Contact {
    let stance = Stance::new(w, gait, up);
    let Stance {
        facing,
        ground,
        run,
        walk,
        swing,
        edge,
        tuck,
        ..
    } = stance;
    let normal = ground.y_axis;
    let feet = -Y * w.eye_height() as f32;
    let mut kit = Kit {
        clip,
        out,
        facing,
        origin: Vec3::ZERO,
    };
    let hip = vec3(
        0.026 * walk * swing - 0.055 * edge,
        -0.69 - 0.055 * tuck,
        0.211 + 0.054 * tuck,
    );
    kit.parka(hip);
    let mut shadow = Contact {
        right: (facing * ground.x_axis)
            .extend(u8::from(w.skis) as f32)
            .to_array(),
        back: (facing * ground.z_axis)
            .extend(u8::from(w.on.grounded) as f32)
            .to_array(),
        soles: [[0.; 4]; 2],
    };
    for (side, footprint) in [-1.0, 1.0].into_iter().zip(&mut shadow.soles) {
        let (contact, step, phase, up) = stance.foot(side);
        let sole = feet + ground * contact;
        let mut shoe = Kit {
            clip,
            out: kit.out,
            facing: facing * ground,
            origin: facing * sole,
        };
        *footprint = shoe.origin.extend(contact.y).to_array();
        shoe.boot(Vec3::ZERO);
        if w.skis {
            shoe.ski(Vec3::ZERO, -edge * 0.29);
        }
        let thigh = hip + X * (side * 0.103);
        let knee = thigh.lerp(sole, 0.44)
            + vec3(edge * 0.086, up * 0.038, -0.052 - up * 0.141 - tuck * 0.116);
        kit.leg(thigh, knee, sole);
        let breath = (time * 1.83).sin() * 0.006;
        let arm = w.ski.arm(side);
        let hand = if w.skis {
            vec3(
                side * (0.357 - 0.112 * tuck) + edge * 0.064,
                -0.537 + breath + 0.116 * tuck - side * edge * 0.071 + arm * 0.09,
                -0.344 - 0.108 * tuck + side * 0.032 - arm * 0.23,
            )
        } else {
            vec3(
                side * (0.321 - phase.abs() * 0.036),
                -0.865 + breath + run * 0.167 + phase.abs() * 0.08,
                -0.084 - side * 0.032,
            ) - step * 0.82
        };
        let hand = if let Some(meter) = meter.filter(|_| side > 0. && !w.skis) {
            meter.hold(&mut kit, hand)
        } else {
            hand
        };
        kit.arm(side, hand, -side * 0.11);
        if w.skis {
            kit.pole(hand, side, 0.35 + tuck * 0.74 - arm * 0.78, normal, feet);
        }
    }
    shadow
}

pub fn seated(out: &mut Vec<ThingVertex>, cab: Cab, i: &Instruments, clip: &Frustum) {
    let facing = Mat3::from_rotation_y(-i.yaw)
        * Mat3::from_rotation_x(i.pitch)
        * Mat3::from_rotation_z(-i.roll);
    let mut kit = Kit {
        clip,
        out,
        facing,
        origin: Vec3::ZERO,
    };
    let hip = vec3(0.0, -0.652, 0.065);
    kit.parka(hip);
    for side in [-1.0, 1.0] {
        let knee = vec3(side * 0.184, -0.605, -0.362);
        let sole = vec3(side * 0.166, -1.04, -0.548);
        kit.leg(hip + X * (side * 0.107), knee, sole);
        kit.boot(sole);
        let (center, radius, tilt) = match cab {
            Cab::Cat | Cab::Rover => (vec3(0.0, -0.37, -0.46), 0.185, -i.steer * 0.88),
            Cab::Plane => (
                vec3(0.0, -0.36, -0.48 + i.pull * 0.1),
                0.18,
                -i.steer * 0.60,
            ),
            Cab::Heli if side > 0.0 => (
                vec3(0.105 + i.steer * 0.09, -0.37, -0.44 + i.pull * 0.1),
                0.0,
                0.0,
            ),
            Cab::Heli => (vec3(-0.325, -0.52 + i.throttle * 0.15, -0.3), 0.0, 0.0),
        };
        kit.arm(
            side,
            center + Mat3::from_rotation_z(tilt) * X * (side * radius),
            tilt,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(mesh: &[ThingVertex]) {
        assert!(!mesh.is_empty());
        for v in mesh {
            assert!((0.10..2.6).contains(&Vec3::from(v.pos).length()));
            assert!(Vec3::from(v.normal).is_normalized());
        }
    }

    #[test]
    fn changing_pace_and_substep_size_preserves_the_fractional_stride() {
        let cross = |parts: usize| {
            let mut gait = Gait::default();
            let mut w = Walker {
                on: walk::Walker::new(glam::DVec3::ZERO, 0.),
                pitch: 0.,
                ski: Default::default(),
                skis: false,
            };
            w.on.grounded = true;
            let mut steps = 0;
            for speed in [WALK, RUN, WALK] {
                w.on.vel = glam::DVec3::NEG_Z * speed;
                for _ in 0..parts {
                    let before = w;
                    w.on.stride += 3.7 / parts as f64;
                    steps += usize::from(gait.advance(before, w));
                }
            }
            (steps, gait.0)
        };
        let (steps, phase) = cross(100);
        let (fine_steps, fine_phase) = cross(337);
        assert!(steps > 0 && steps == fine_steps);
        assert!((phase - fine_phase).abs() < 1e-9);
    }

    #[test]
    fn looking_down_can_see_both_boot_toes() {
        for skis in [false, true] {
            let w = Walker {
                on: walk::Walker::new(glam::DVec3::ZERO, 0.0),
                pitch: -1.45,
                ski: Default::default(),
                skis,
            };
            let mut mesh = Vec::new();
            on_foot(&mut mesh, w, 0.0, Y, Gait::default(), None, &Frustum::ALL);
            // Sightlines through the toe boxes must reach the feet before
            // hitting any part of the coat, arms, or knees.
            for side in [-1.0, 1.0] {
                let ray = vec3(
                    side * if skis { 0.177 } else { 0.136 },
                    -1.55,
                    -0.246 + side * 0.026,
                );
                let mut nearest = f32::INFINITY;
                for [p, q, r] in mesh.as_chunks::<3>().0 {
                    let corners = Mat3::from_cols(p.pos.into(), q.pos.into(), r.pos.into());
                    if corners.determinant().abs() < 1e-10 {
                        continue;
                    }
                    let weights = corners.inverse() * ray;
                    if weights.min_element() >= 0.0 {
                        nearest = nearest.min(1.0 / weights.element_sum());
                    }
                }
                assert!(
                    (0.91..1.08).contains(&nearest),
                    "side {side}, skis {skis}: {nearest}"
                );
            }
        }
    }

    #[test]
    fn boots_and_skis_stand_on_the_local_plane() {
        let up = vec3(0.32, 1.0, -0.21).normalize();
        for skis in [false, true] {
            let mut w = Walker {
                on: walk::Walker::new(glam::DVec3::ZERO, 1.2),
                pitch: -1.2,
                ski: Default::default(),
                skis,
            };
            let mut mesh = Vec::new();
            on_foot(&mut mesh, w, 0.0, up, Gait::default(), None, &Frustum::ALL);
            let clearance = mesh
                .iter()
                .filter(|v| v.color == if skis { SEAM } else { RUBBER })
                .map(|v| (Vec3::from(v.pos) + Y * EYE as f32).dot(up))
                .fold(f32::INFINITY, f32::min);
            assert!((0.0..0.035).contains(&clearance));
            for speed in [WALK, RUN, 16.0] {
                w.on.vel = glam::DVec3::NEG_Z * speed;
                for phase in [0.0, 0.5, 1.0, 1.5] {
                    mesh.clear();
                    w.on.grounded = true;
                    let contact = on_foot(&mut mesh, w, 1.0, up, Gait(phase), None, &Frustum::ALL);
                    let right = Vec3::from_slice(&contact.right);
                    let back = Vec3::from_slice(&contact.back);
                    assert!(back.cross(right).distance(up) < 1e-5);
                    assert!(contact.back[3] > 0.);
                    assert_eq!(contact.right[3] > 0., skis);
                    for [x, y, z, lift] in contact.soles {
                        let sole = vec3(x, y, z);
                        assert!(((sole + Y * EYE as f32).dot(up) - lift).abs() < 1e-5);
                        // A rubber sole corner must still be near the shadow's origin
                        // through a stride, a turn and a change of slope.
                        assert!(
                            mesh.iter()
                                .any(|v| v.color == RUBBER
                                    && Vec3::from(v.pos).distance(sole) < 0.14)
                        );
                    }
                    sound(&mesh);
                }
            }
        }
    }

    #[test]
    fn raising_the_meter_keeps_it_clear_of_the_eye() {
        let w = Walker {
            on: walk::Walker::new(glam::DVec3::ZERO, 0.0),
            pitch: 0.,
            ski: Default::default(),
            skis: false,
        };
        let mut mesh = Vec::new();
        for i in 0..=12 {
            mesh.clear();
            let meter = Meter {
                raised: i as f32 / 12.,
                speed: i as f32 * 4.,
            };
            on_foot(
                &mut mesh,
                w,
                0.,
                Y,
                Gait::default(),
                Some(meter),
                &Frustum::ALL,
            );
            sound(&mesh);
        }
    }

    // Independent triangle-level reference, including the shader's bend.
    // The mesh builder may omit work only if this test rejects it too.
    fn candidates(mesh: &[ThingVertex], vp: glam::Mat4, scale: f32) -> usize {
        mesh.as_chunks::<3>()
            .0
            .iter()
            .filter(|tri| {
                let clip = tri.map(|v| {
                    let mut p = Vec3::from(v.pos) * scale;
                    p.y -= (p.x * p.x + p.z * p.z) / (2. * crate::chunks::EARTH as f32);
                    vp * p.extend(1.)
                });
                !(clip.iter().all(|v| v.x < -v.w)
                    || clip.iter().all(|v| v.x > v.w)
                    || clip.iter().all(|v| v.y < -v.w)
                    || clip.iter().all(|v| v.y > v.w))
            })
            .count()
    }

    #[test]
    fn rejecting_whole_garment_pieces_preserves_every_candidate_and_both_contacts() {
        use glam::Mat4;
        let mut full = Vec::new();
        let mut visible = Vec::new();
        for (fov, aspect) in [(0.56, 0.8), (1.22, 1.78), (1.79, 3.0)] {
            for pitch in [-1.45, -0.63, -0.21, 0., 0.3, 1.4] {
                let projection = gpu::depth::projection(fov, aspect, 0.05);
                let yaw = 1.4;
                let vp = projection * Mat4::from_rotation_x(-pitch) * Mat4::from_rotation_y(yaw);
                for skis in [false, true] {
                    let mut w = Walker {
                        on: walk::Walker::new(glam::DVec3::ZERO, f64::from(yaw)),
                        pitch,
                        ski: Default::default(),
                        skis,
                    };
                    w.on.vel = glam::DVec3::X * 14.;
                    w.on.grounded = true;
                    let draw = |mesh: &mut Vec<_>, clip| {
                        mesh.clear();
                        on_foot(
                            mesh,
                            w,
                            1.,
                            vec3(0.38, 1., -0.36).normalize(),
                            Gait(0.7),
                            (!skis).then_some(Meter {
                                raised: 0.8,
                                speed: 12.,
                            }),
                            clip,
                        )
                    };
                    let clip = Frustum::new(vp);
                    let before = draw(&mut full, &Frustum::ALL);
                    let after = draw(&mut visible, &clip);
                    assert_eq!(candidates(&full, vp, 0.5), candidates(&visible, vp, 0.5));
                    for (a, b) in before.soles.into_iter().zip(after.soles) {
                        assert!(glam::Vec4::from(a).distance(b.into()) < 1e-6);
                    }
                    if pitch > 1. {
                        assert!(visible.len() < full.len() / 2);
                    }
                }
                let pilot = Instruments {
                    yaw,
                    pitch: 0.6,
                    roll: -1.1,
                    steer: 1.,
                    ..Default::default()
                };
                let seat = Mat4::from_rotation_y(-yaw)
                    * Mat4::from_rotation_x(pilot.pitch)
                    * Mat4::from_rotation_z(-pilot.roll);
                let vp = projection
                    * Mat4::from_rotation_x(-pitch)
                    * Mat4::from_rotation_y(1.1)
                    * seat.transpose();
                full.clear();
                visible.clear();
                seated(&mut full, Cab::Plane, &pilot, &Frustum::ALL);
                seated(&mut visible, Cab::Plane, &pilot, &Frustum::new(vp));
                assert_eq!(candidates(&full, vp, 1.), candidates(&visible, vp, 1.));
            }
        }
    }

    #[test]
    fn stays_clear_of_eye_at_full_lock() {
        let mut mesh = Vec::new();
        for cab in [Cab::Plane, Cab::Cat, Cab::Rover, Cab::Heli] {
            for steer in [-1.0, 0.0, 1.0] {
                for pull in [-1.0, 1.0] {
                    mesh.clear();
                    seated(
                        &mut mesh,
                        cab,
                        &Instruments {
                            steer,
                            pull,
                            throttle: 1.0,
                            yaw: 2.0,
                            pitch: 0.6,
                            roll: -1.0,
                            ..Default::default()
                        },
                        &Frustum::ALL,
                    );
                    sound(&mesh);
                }
            }
        }
    }
}
