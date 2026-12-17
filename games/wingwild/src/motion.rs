//! Pose in wingspans. Flight owns the centre of mass; the rig moves around it.
use crate::flight::{Bird, Kind};
use glam::{Quat, Vec2, Vec3, vec2, vec3};

#[path = "anatomy.rs"]
pub mod anatomy;

/// A short, damped neck. Inertia is in world space, in wingspans, so
/// turning the body under the head cannot instantly rotate a landing jolt.
#[derive(Default)]
pub struct Neck {
    pub(crate) offset: Vec3,
    pub(crate) velocity: Vec3,
    pub(crate) lag: Vec2,
    pub(crate) roll: f32,
}

#[derive(Clone, Copy)]
pub struct Head {
    pub center: Vec3,
    pub skull: Quat,
    pub gaze: Quat,
    scale: f32,
}

/// Skull size relative to the wingspan: an eagle's head is small for its span.
pub fn head_scale(kind: Kind) -> f32 {
    match kind {
        Kind::Albatross => 0.60,
        Kind::Eagle => 0.62,
        Kind::Falcon => 0.88,
        // A barn owl is mostly face: the disc is wide for its span.
        Kind::Owl => 1.1,
        _ => 1.,
    }
}

impl Head {
    pub fn eye(self, span: f32) -> Vec3 {
        self.center + self.skull * vec3(0., 0.029, -0.015) * span * self.scale
    }
}

impl Neck {
    pub fn step(&mut self, previous: Bird, b: Bird, dt: f32) {
        // A velocity discontinuity at touchdown is an impulse, not a
        // sustained acceleration. Limit the recoil before applying it.
        let impulse = ((b.v - previous.v) / b.kind.span()).clamp_length_max(1.);
        self.velocity -= impulse * 0.42 + (self.offset * 625. + self.velocity * 50.) * dt;
        self.offset = (self.offset + self.velocity * dt).clamp_length_max(0.016);
        self.roll += (b.bank - self.roll) * (1. - (-9. * dt).exp());
    }

    pub fn glance(&mut self, change: Vec2, dt: f32) {
        self.lag = (self.lag * (-14. * dt).exp() - change * 0.45)
            .clamp(vec2(-0.22, -0.085), vec2(0.22, 0.085));
    }

    pub fn head(&self, b: Bird, look: Vec2, pitch: f32) -> Head {
        // Counter-roll most of the bank, then look slightly into the turn.
        // The eye leads a rapid glance; the heavier skull follows it.
        let (side, front) = look.x.sin_cos();
        let gaze = Quat::from_rotation_y(look.x - b.yaw - 0.11 * self.roll)
            * Quat::from_rotation_x(pitch)
            * Quat::from_rotation_z((0.38 * self.roll - 0.63 * b.bank) * front);
        let skull = gaze
            * Quat::from_rotation_y(self.lag.x)
            * Quat::from_rotation_x(
                -0.20 + self.lag.y + 0.14 * (b.pitch - pitch + look.y).clamp(-0.6, 0.6),
            );
        // Reach forward to look past the breast, rise over the shoulder
        // to look back. Hold the eyes steadier than the beating shoulders.
        let down = ((b.pitch - pitch - 0.45) / 1.1).clamp(0., 1.);
        let tuck = ((look.y + 1.51) / (crate::LOOK_DOWN + 1.51)).clamp(0., 1.);
        let tuck = tuck * tuck * (3. - 2. * tuck) * front.max(0.);
        let stride = if b.walking {
            b.phase.sin() * b.speed.min(1.)
        } else {
            0.
        };
        // A stooping falcon draws its head back between the shoulders: the
        // bill leads a tear-drop and no bare neck shows in the mirror.
        let stoop = if b.kind == Kind::Falcon && !b.walking {
            (b.fold / crate::flight::TUCK).min(1.)
        } else {
            0.
        };
        let height = 0.079 - 0.036 * stoop
            + 0.029 * b.fold
            + 0.027 * down
            + 0.061 * tuck
            + 0.029 * (1. - front)
            - 0.004 * b.effort * (b.phase - 0.35).sin()
            + 0.004 * stride.abs();
        let pivot = vec3(
            -0.035 * side,
            height,
            -0.128 - 0.038 * front - 0.025 * down + 0.092 * tuck - 0.009 * stride + 0.04 * stoop,
        );
        let center = b.pos + (b.pose() * pivot + self.offset) * b.kind.span();
        Head {
            center,
            skull,
            gaze,
            scale: head_scale(b.kind),
        }
    }
}

/// Landing give and idle care: a pure function of the flight state, applied
/// to the drawn copy only. `Head` never reads it, so the eye view keeps the
/// player's gaze, and the solver never sees the pose.
#[derive(Clone, Copy)]
pub struct Care {
    /// Body dip in wingspans; the feet stay where contact put them.
    pub crouch: f32,
    /// Chase-view skull turn about the neck, and its shift in wingspans.
    pub head: Quat,
    pub shift: Vec3,
    bow: f32,
    open: f32,
    lift: f32,
    shiver: f32,
}

impl Care {
    pub fn new(b: Bird) -> Self {
        let mut care = Self {
            crouch: 0.,
            head: Quat::IDENTITY,
            shift: Vec3::ZERO,
            bow: 0.,
            open: 0.,
            lift: 0.,
            shiver: 0.,
        };
        if !b.walking {
            return care;
        }
        // The legs give under the catch, then push back up, while the
        // loose wings rock once for balance. Zero at touch and at rest.
        let give = b.settle - b.settle.powi(3);
        // The soles remain on their support until toe-off. The legs load
        // the breast on the actual impulse curve, not a separate clock.
        let (coil, extension) = b.takeoff_pose();
        care.crouch = 0.07 * give + 0.037 * coil - 0.016 * extension;
        care.open = 0.5 * give;
        care.lift = 0.3 * give * (b.settle * 9.).sin();
        let wet = b.perch.is_none() && b.wade > 0.;
        // As `Kind::floats`: deeper water carries the breast.
        let afloat = wet && b.wade > 0.097 * b.kind.span();
        let (start, period) = if afloat {
            (3., 14.)
        } else if wet {
            (2., 15.)
        } else {
            (6., 11.)
        };
        let t = b.still - start;
        if t < 0. {
            return care;
        }
        let turn = (t / period).floor();
        let c = t - turn * period;
        // Eased bouts with a held middle, exactly zero at both ends.
        let win = |from: f32, len: f32| {
            let x = ((c - from) / len).clamp(0., 1.);
            let k = (6. * x * (1. - x)).min(1.);
            k * k * (3. - 2. * k)
        };
        // Afloat: bathe, rouse, preen. Wading: two sips, each swallowed
        // bill-up, then a bath and a shake. Dry or perched: preen each
        // shoulder in turn, then rouse.
        let (sip, gulp, bathe, rouse, preen) = if afloat {
            (0., 0., win(0., 5.), win(5.5, 1.4), win(8., 4.5))
        } else if wet {
            (
                win(0., 2.2) + win(3., 2.2),
                win(1.9, 1.) + win(4.9, 1.),
                win(7., 5.),
                win(12.4, 1.4),
                0.,
            )
        } else {
            (0., 0., 0., win(8.4, 1.3), win(0., 3.6) + win(4.4, 3.4))
        };
        let side = if (c < 4.) == (turn % 2. < 1.) {
            -1.
        } else {
            1.
        };
        let splash = 0.5 + 0.5 * (b.still * 3.1).sin();
        care.crouch += 0.045 * bathe * splash + 0.012 * rouse;
        care.bow = 0.5 * sip + 0.22 * bathe;
        care.open += 0.16 * preen + 0.3 * rouse + 0.3 * bathe;
        care.lift -= side * 0.15 * preen;
        care.shiver = 0.35 * rouse + 0.45 * bathe * (1. - splash);
        care.head = Quat::from_rotation_y(-side * 1.9 * preen)
            * Quat::from_rotation_x(
                0.45 * gulp
                    - 0.75 * sip
                    - 0.6 * bathe * splash
                    - preen * (0.55 + 0.1 * (b.still * 13.).sin()),
            );
        care.shift = vec3(side * 0.014, -0.012, 0.03) * preen
            - vec3(0., 0.03, 0.02) * sip
            - Vec3::Y * (0.02 * bathe * splash);
        care
    }

    /// The bird as drawn: wings loosened, body bowed, feathers shivering.
    pub fn posed(&self, mut b: Bird) -> Bird {
        b.fold *= 1. - self.open;
        b.pitch -= self.bow;
        b.flex.y += self.lift;
        if self.shiver > 0. {
            b.effort = self.shiver;
            b.phase = b.still * 38.;
        }
        b
    }
}

pub struct Pose {
    pub heave: f32,
    pub roll: f32,
    pub gaze: Quat,
    pub rudder: f32,
    pub fan: f32,
    pub elevator: f32,
    /// Sideslip on the tail: fan yaw about the roots (radians, positive
    /// swings the tips right), right-edge lift and right-side splay.
    pub yaw: f32,
    pub twist: f32,
    pub skew: f32,
    breeze: f32,
    clock: f32,
}

impl Pose {
    pub fn new(b: Bird, time: f32) -> Self {
        // A symmetric load swell keeps the glide alive; sampled in space too,
        // so dives read faster. Only simulated twist from steering or
        // uneven airflow raises one wing; the clock cannot fake a gust.
        let clock = time * 2.1 + 0.047 * b.pos.x - 0.061 * b.pos.z;
        let open = 1. - b.fold;
        let stroke = if b.kind == Kind::Albatross { 0.34 } else { 1. };
        let breeze = stroke * open * (0.05 * clock.sin() + 0.03 * (clock * 1.73 + 1.4).sin());
        let roll = -0.25 * b.flex.y;
        let heave = -0.019 * stroke * b.effort * (b.phase - 0.35).sin() - 0.083 * breeze;
        // Short glances separated by holds. A turn draws the gaze inward;
        // counter-roll the skull so the eyes stay near the horizon.
        let scan = (time * 1.36 + 1.7 * (time * 0.61).sin()).sin();
        let glance = 0.38 * (scan * 3.5).tanh() * (time * 0.81).sin().powi(2);
        // A slip with the bill right of the airflow trails the fan right,
        // as a rudder holding that yaw, rolls its right edge up and opens
        // the right side while the left closes. The kite steers with its
        // forked tail; the jay flicks; the albatross barely uses its stub.
        let slip = (3. * b.slip).tanh();
        let (swing, lift, splay) = match b.kind {
            Kind::Albatross => (0.10, 0.012, 0.12),
            Kind::Hawk => (0.22, 0.026, 0.34),
            Kind::Kite => (0.24, 0.045, 0.30),
            Kind::Jay => (0.32, 0.024, 0.28),
            Kind::Eagle => (0.18, 0.024, 0.22),
            Kind::Falcon => (0.16, 0.016, 0.16),
            Kind::Owl => (0.20, 0.020, 0.40),
        };
        let gaze = Quat::from_rotation_z(0.83 * b.bank - roll)
            * Quat::from_rotation_y(glance - 0.43 * b.bank)
            * Quat::from_rotation_x(-0.39 * b.pitch - 0.15 * scan * scan);
        Self {
            heave,
            roll,
            gaze,
            rudder: open * (0.035 * b.bank + 0.30 * b.flex.y),
            fan: open * (0.013 * (clock * 0.69).sin() + 0.019 * b.bank.abs() + 0.04 * b.flex.x),
            elevator: open
                * (0.16 * breeze - 0.11 * b.flex.x + 0.019 * b.effort * (b.phase - 1.5).sin()),
            yaw: swing * slip,
            // Folded hands lie over the tail: keep the fan flat under them.
            twist: lift * slip * open,
            skew: splay * slip * open,
            breeze,
            clock,
        }
    }

    /// Outermost point of the long hand, shared with the surf sounds
    /// and the water drag model. Other species use a span approximation.
    pub fn tip(&self, b: Bird, side: f32) -> Vec3 {
        let wing = self.wing(b, side);
        let local = if b.kind == Kind::Albatross {
            wing.sail(side, b.fold, 1., 0.5)
        } else {
            wing.bend(vec3(side * 0.47, 0.026, 0.), 0.) * (1. - b.fold)
        };
        b.pos
            + b.pose()
                * Quat::from_rotation_z(self.roll)
                * (local + Vec3::Y * self.heave)
                * b.kind.span()
    }

    pub fn wing(&self, b: Bird, side: f32) -> Wing {
        // The outer wing trails the elbow and folds back on the recovery
        // stroke. Rotate two bones instead of stretching a flat wing up/down.
        let drive = b.effort * if b.kind == Kind::Albatross { 0.34 } else { 1. };
        // The owl folds through one long, unhurried recovery instead of a
        // snapped half-beat, and its soft tips barely flutter.
        let (recovery, hush) = if b.kind == Kind::Owl {
            ((0.5 + 0.5 * b.phase.cos()).powi(2) * drive, 0.4)
        } else {
            (b.phase.cos().max(0.) * drive, 1.)
        };
        // Species move differently: resting dihedral, wrist droop, how far
        // the hand lags the beat, stroke sizes, suppleness under load and arm
        // length. The eagle holds a shallow V with an upturned hand and rows
        // a deep, stiff arm stroke. The falcon is flat, stiff and long-handed.
        let (dihedral, droop, lag, arm_swing, hand_swing, supple, reach) = match b.kind {
            Kind::Albatross => (0.035, -0.025, 0.56, 0.73, 0.88, 0.58, 0.26),
            Kind::Hawk => (0.16, -0.12, 0.83, 0.81, 1.00, 1.00, 0.20),
            Kind::Kite => (0.24, -0.04, 1.05, 0.62, 0.82, 1.15, 0.20),
            Kind::Jay => (0.07, -0.20, 0.60, 0.95, 1.10, 0.80, 0.20),
            Kind::Eagle => (0.14, 0.05, 0.92, 1.00, 0.84, 0.70, 0.24),
            Kind::Falcon => (0.04, -0.10, 0.70, 0.72, 0.95, 0.75, 0.17),
            Kind::Owl => (0.12, -0.06, 1.00, 0.88, 0.78, 1.10, 0.21),
        };
        // The falcon reopens through a swept "M": wrists forward, hands raked
        // back, most at half fold and again under pull-out load.
        let rake = if b.kind == Kind::Falcon {
            0.1 + 2.6 * b.fold * (1. - b.fold) + 1.1 * b.flex.x.max(0.)
        } else {
            0.
        };
        let bias = self.breeze + supple * (b.flex.x - side * b.flex.y);
        let shoulder = dihedral + bias + drive * arm_swing * b.phase.sin();
        let wrist =
            droop + 1.46 * bias + drive * hand_swing * (b.phase - lag).sin() - 0.47 * recovery;
        let sweep = 0.32 * recovery + 0.16 * b.brake + 0.21 * b.flex.x.abs() + rake;
        let bone = |angle: f32, yaw: f32| {
            vec3(
                side * angle.cos() * yaw.cos(),
                angle.sin(),
                angle.cos() * yaw.sin(),
            )
        };
        Wing {
            arm: bone(shoulder, sweep * 0.35 - 0.6 * rake),
            hand: bone(wrist, sweep),
            twist: 0.44 * drive * (b.phase - 0.52).cos() + bias + b.brake * 0.26,
            flutter: self.clock * 3.3 + b.phase * 0.7,
            amplitude: hush
                * (0.007 + drive * 0.018 + b.flex.x.abs() * 0.04)
                * if b.kind == Kind::Albatross { 0.35 } else { 1. },
            reach,
        }
    }
}

pub struct Wing {
    /// Arm bone length in wingspans; the wrist sits at `0.031 + reach`.
    pub reach: f32,
    arm: Vec3,
    hand: Vec3,
    twist: f32,
    flutter: f32,
    amplitude: f32,
}
impl Wing {
    pub fn sail(&self, side: f32, fold: f32, t: f32, u: f32) -> Vec3 {
        let chord = 0.088 * (1. - 0.48 * t - 0.50 * t.powi(5));
        let trail = chord * u;
        let root = vec3(
            side * (0.031 + 0.469 * t),
            0.026,
            -0.072 + 0.075 * t.powi(3),
        );
        let camber = 0.32 * trail * (1. - u);
        let p = root + vec3(0., camber, trail);
        let tucked = vec3(side * (0.031 + 0.042 * t), p.y + 0.014 * t, p.z + 0.19 * t);
        self.bend(p, trail).lerp(tucked, fold)
    }

    pub fn bend(&self, p: Vec3, trail: f32) -> Vec3 {
        let span = (p.x.abs() - 0.031).max(0.);
        let outer = (span - self.reach).max(0.);
        let joint = self.arm * span.min(self.reach) + self.hand * outer;
        let tip = outer * 3.8;
        let ripple = self.amplitude * tip * (self.flutter - span * 13.).sin();
        let pitch = self.twist * (0.45 + tip);
        vec3(p.x.signum() * 0.031, p.y, p.z)
            + joint
            + vec3(0., ripple + trail * pitch.sin(), trail * (pitch.cos() - 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::Range;

    #[test]
    fn gaze_leads_the_bill_then_the_skull_catches_up() {
        let b = Bird::new(Range::new(0));
        let mut neck = Neck::default();
        let look = vec2(-1., 0.);
        neck.glance(look, 1. / 60.);
        let first = neck.head(b, look, 0.);
        let forward = first.gaze * Vec3::NEG_Z;
        assert!((first.skull * Vec3::NEG_Z).x < forward.x);
        for _ in 0..60 {
            neck.glance(Vec2::ZERO, 1. / 60.);
        }
        let settled = neck.head(b, look, 0.);
        assert!((settled.gaze * Vec3::NEG_Z).distance(forward) < 1e-5);
        assert!(
            (settled.skull * Vec3::NEG_Z)
                .dot(settled.gaze * Vec3::X)
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn care_waits_for_rest_and_never_moves_the_eye() {
        let mut b = Bird::new(Range::new(0));
        b.walking = true;
        let neck = Neck::default();
        let look = vec2(0.4, 0.1);
        let calm = neck.head(b, look, 0.2);
        assert!(Care::new(b).head == Quat::IDENTITY && Care::new(b).crouch == 0.);
        // Preening dry, sipping and bathing in the shallows, bathing afloat.
        for (still, wade) in [(9., 0.), (3., 0.05), (12.67, 0.05), (6.6, 2.)] {
            (b.still, b.wade, b.settle) = (still, wade, 0.5);
            let care = Care::new(b);
            let drawn = care.posed(b);
            assert!(care.crouch > 0. && care.head.angle_between(Quat::IDENTITY) > 0.2);
            assert!(drawn.pos == b.pos && drawn.v == b.v && drawn.fold <= b.fold);
            let head = neck.head(b, look, 0.2);
            assert!(head.gaze == calm.gaze && head.skull == calm.skull);
            assert!(head.center == calm.center);
        }
        b.walking = false;
        assert!(Care::new(b).crouch == 0. && Care::new(b).head == Quat::IDENTITY);
    }

    #[test]
    fn head_recoils_on_contact_and_settles_in_steady_motion() {
        let mut neck = Neck::default();
        let mut b = Bird::new(Range::new(47));
        let incoming = b;
        b.v.y = 0.;
        neck.step(incoming, b, 1. / 120.);
        assert!(neck.offset.y < 0.);
        for _ in 0..120 {
            neck.step(b, b, 1. / 120.);
        }
        assert!(neck.offset.length() < 1e-5);
    }

    #[test]
    fn gliding_tips_move_without_stretching_the_bones() {
        let b = Bird::new(Range::new(0));
        let root = vec3(0.031, 0., 0.);
        let joints = |t| {
            let wing = Pose::new(b, t).wing(b, 1.);
            (
                wing.bend(root + Vec3::X * 0.20, 0.),
                wing.bend(root + Vec3::X * 0.45, 0.),
            )
        };
        let mut travel = 0_f32;
        for frame in 0..120 {
            let (elbow, tip) = joints(frame as f32 / 60.);
            assert!((elbow.distance(root) - 0.20).abs() < 0.001);
            // The outer feathers can flutter by a few millimetres.
            assert!((tip.distance(elbow) - 0.25).abs() < 0.01);
            travel = travel.max(tip.distance(joints(0.).1));
        }
        assert!((0.01..0.16).contains(&travel));
    }

    #[test]
    fn only_simulated_twist_raises_one_wing() {
        let mut b = Bird::new(Range::new(0));
        let tip = |b: Bird, t: f32, side: f32| {
            Pose::new(b, t)
                .wing(b, side)
                .bend(vec3(side * 0.48, 0., 0.), 0.)
        };
        for t in [0., 0.7, 3.1] {
            let mirror = tip(b, t, -1.) * vec3(-1., 1., 1.);
            assert!(tip(b, t, 1.).distance(mirror) < 1e-5);
        }
        b.flex.y = -0.1;
        assert!(tip(b, 0., 1.).y > tip(b, 0., -1.).y + 0.02);
    }
}
