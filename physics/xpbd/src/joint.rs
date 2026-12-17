//! Joints between two bodies, solved inside the substep loop (Müller et al. 2020, section 3.3).
//!
//! Each joint has an anchor and a frame on each body. The frame's X axis is the hinge axis, the
//! slider axis and the twist axis; its Y axis measures hinge angles.
//!
//! Drives are springs and dampers inside the solver: the spring is a compliance (1/stiffness) on
//! the position pass and the damper an implicit impulse on the velocity pass. Neither can overshoot
//! however light the parts, so there is no damping cap to respect (vectorcraft's Avian motors had
//! one, at mass/dt).

use std::f64::consts::PI;

use glam::{DQuat, DVec3};

use crate::body::Body;
use crate::math::{angle_about, rotation_between, rotation_vector};
use crate::slots::BodyId;
use crate::{Error, over_nought};

/// A spring-damper pulling a joint towards its target. Units follow the joint: N/m, N·s/m and N
/// for a slider, N·m/rad, N·m·s/rad and N·m for a turn. `max_force` caps the spring and the damper
/// each. A stiffness of zero leaves a pure damper, which with a target speed is a velocity motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drive {
    pub stiffness: f64,
    pub damping: f64,
    pub max_force: f64,
}

/// How a joint's locked turning gives way: the turn a weld, slider or hinge axis holds is
/// a stiff spring up to `yield_torque`; past it the joint turns for good, as a bent tube or axle
/// does, and absorbs the yield torque times the angle it gave. Past `break_angle` of bending in
/// all, it snaps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plastic {
    /// N·m/rad: how stiffly it holds up to yield. Infinite is rigid, but then any error the
    /// substep leaves elsewhere reads as a huge torque and bends it, so give a real stiffness.
    pub stiffness: f64,
    /// N·m·s/rad: an implicit damper on the locked turning, so a bend's ringing dies away.
    pub damping: f64,
    /// N·m.
    pub yield_torque: f64,
    /// rad.
    pub break_angle: f64,
}

impl Plastic {
    pub(crate) fn validate(&self) -> Result<(), Error> {
        over_nought(self.stiffness, "plastic stiffness")?;
        over_nought(self.yield_torque, "yield torque")?;
        over_nought(self.break_angle, "break angle")?;
        if !(self.damping >= 0.0 && self.damping.is_finite()) {
            return Err(Error::OutOfRange("plastic damping", self.damping));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JointKind {
    /// No relative motion: a weld that can break.
    Fixed,
    /// The anchors meet; the frames turn freely within the limits. `swing` caps the angle between
    /// the two X axes, `twist` the turn about them. A drive turns frame b towards `target`, given
    /// as frame b's rotation within frame a: a muscle.
    Ball {
        swing: Option<f64>,
        twist: Option<(f64, f64)>,
        drive: Option<Drive>,
        target: DQuat,
    },
    /// The anchors meet and the X axes stay together. The angle runs from frame a's Y axis to
    /// frame b's, about X.
    Hinge {
        limits: Option<(f64, f64)>,
        drive: Option<Drive>,
        target: f64,
        target_speed: f64,
    },
    /// The frames keep their relative turn and b's anchor slides along a's X axis. The position is
    /// how far b's anchor is from a's along that axis.
    Prismatic {
        limits: Option<(f64, f64)>,
        drive: Option<Drive>,
        target: f64,
        target_speed: f64,
    },
}

impl JointKind {
    /// Whether the joint constrains turning, which a particle cannot do.
    pub fn turns(&self) -> bool {
        match self {
            JointKind::Ball {
                swing,
                twist,
                drive,
                ..
            } => swing.is_some() || twist.is_some() || drive.is_some(),
            _ => true,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        let range = |r: Option<(f64, f64)>, what| match r {
            // Both ends may be open (infinite), but not both at the same infinity: there is no
            // angle or travel to hold there.
            Some((lo, hi))
                if lo.is_nan()
                    || hi.is_nan()
                    || lo > hi
                    || lo == f64::INFINITY
                    || hi == f64::NEG_INFINITY =>
            {
                Err(Error::OutOfRange(what, hi - lo))
            }
            _ => Ok(()),
        };
        let number = |v: f64, what| {
            if v.is_finite() {
                Ok(())
            } else {
                Err(Error::NotFinite(what))
            }
        };
        let drive = |d: Option<Drive>| match d {
            Some(d) if d.stiffness.is_nan() || d.stiffness < 0.0 => {
                Err(Error::OutOfRange("drive stiffness", d.stiffness))
            }
            Some(d) if !(d.damping >= 0.0 && d.damping.is_finite()) => {
                Err(Error::OutOfRange("drive damping", d.damping))
            }
            Some(d) if d.max_force.is_nan() || d.max_force < 0.0 => {
                Err(Error::OutOfRange("drive max force", d.max_force))
            }
            _ => Ok(()),
        };
        match *self {
            JointKind::Fixed => Ok(()),
            JointKind::Ball {
                swing,
                twist,
                drive: d,
                target,
            } => {
                if let Some(s) = swing
                    && (s.is_nan() || s < 0.0)
                {
                    return Err(Error::OutOfRange("swing limit", s));
                }
                range(twist, "twist limits")?;
                drive(d)?;
                if !target.is_finite() || target.length() < 1e-6 {
                    return Err(Error::NotFinite("ball target"));
                }
                Ok(())
            }
            JointKind::Hinge {
                limits,
                drive: d,
                target,
                target_speed,
            }
            | JointKind::Prismatic {
                limits,
                drive: d,
                target,
                target_speed,
            } => {
                range(limits, "joint limits")?;
                drive(d)?;
                number(target, "drive target")?;
                number(target_speed, "drive target speed")
            }
        }
    }

    pub fn ball() -> JointKind {
        JointKind::Ball {
            swing: None,
            twist: None,
            drive: None,
            target: DQuat::IDENTITY,
        }
    }
    pub fn hinge() -> JointKind {
        JointKind::Hinge {
            limits: None,
            drive: None,
            target: 0.0,
            target_speed: 0.0,
        }
    }
    pub fn prismatic() -> JointKind {
        JointKind::Prismatic {
            limits: None,
            drive: None,
            target: 0.0,
            target_speed: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Joint {
    pub(crate) a: BodyId,
    pub(crate) b: BodyId,
    pub(crate) local_a: DVec3,
    pub(crate) local_b: DVec3,
    pub(crate) frame_a: DQuat,
    pub(crate) frame_b: DQuat,
    pub(crate) kind: JointKind,
    pub(crate) break_force: f64,
    pub(crate) break_torque: f64,
    pub(crate) collide_connected: bool,
    pub(crate) plastic: Option<Plastic>,
    /// How far the locked turn has given for good (rad), and the work that took (J).
    pub(crate) bent: f64,
    pub(crate) absorbed: f64,
    /// Bent past its break angle: from the moment it passes it, it holds nothing (not its
    /// anchors, drive or limits in the rest of that pass, nor anything in later substeps), and it
    /// goes at the step's end.
    pub(crate) snapped: bool,
    pub(crate) force: DVec3,
    pub(crate) torque: DVec3,
    pub(crate) sum_force: DVec3,
    pub(crate) sum_torque: DVec3,
}

impl Joint {
    pub(crate) fn new(
        a: BodyId,
        b: BodyId,
        local_a: DVec3,
        local_b: DVec3,
        frame_a: DQuat,
        frame_b: DQuat,
        kind: JointKind,
    ) -> Joint {
        Joint {
            a,
            b,
            local_a,
            local_b,
            frame_a,
            frame_b,
            kind,
            break_force: f64::INFINITY,
            break_torque: f64::INFINITY,
            collide_connected: false,
            plastic: None,
            bent: 0.0,
            absorbed: 0.0,
            snapped: false,
            force: DVec3::ZERO,
            torque: DVec3::ZERO,
            sum_force: DVec3::ZERO,
            sum_torque: DVec3::ZERO,
        }
    }

    pub fn bodies(&self) -> (BodyId, BodyId) {
        (self.a, self.b)
    }

    /// Anchors in each body's frame.
    pub fn anchors_local(&self) -> (DVec3, DVec3) {
        (self.local_a, self.local_b)
    }

    /// Joint frames relative to each body's frame.
    pub fn frames_local(&self) -> (DQuat, DQuat) {
        (self.frame_a, self.frame_b)
    }

    pub fn kind(&self) -> JointKind {
        self.kind
    }

    /// Mean force (N) and torque (N·m) over a step past which the joint breaks.
    pub fn strength(&self) -> (f64, f64) {
        (self.break_force, self.break_torque)
    }

    /// How far the locked turning has bent for good so far (rad), summed over every bend.
    pub fn bent(&self) -> f64 {
        self.bent
    }

    /// Energy the joint has absorbed by bending for good (J).
    pub fn absorbed(&self) -> f64 {
        self.absorbed
    }

    /// Whether the two bodies' colliders still touch each other.
    pub fn collide_connected(&self) -> bool {
        self.collide_connected
    }

    /// Mean force the joint put on body b over the last step (N, world). On a wheel's axle joint
    /// (b the wheel) this is the frame holding the wheel: about minus the ground's push on the
    /// tyre, less the wheel's own weight and the force accelerating it.
    pub fn force(&self) -> DVec3 {
        self.force
    }

    /// Mean torque the joint put on body b over the last step (N·m, world), from its turning parts.
    pub fn torque(&self) -> DVec3 {
        self.torque
    }

    /// The hinge angle or slider position now, and its rate; zero for other kinds.
    pub fn coordinate(&self, a: &Body, b: &Body) -> (f64, f64) {
        let (qa, qb) = (a.rotation * self.frame_a, b.rotation * self.frame_b);
        let x = qa * DVec3::X;
        match self.kind {
            JointKind::Hinge { .. } => (
                angle_about(qa * DVec3::Y, qb * DVec3::Y, x),
                (b.angular_velocity - a.angular_velocity).dot(x),
            ),
            JointKind::Prismatic { .. } => {
                let (pa, pb) = (a.world_point(self.local_a), b.world_point(self.local_b));
                (
                    (pb - pa).dot(x),
                    (b.point_velocity(pb) - a.point_velocity(pa)).dot(x),
                )
            }
            _ => (0.0, 0.0),
        }
    }

    fn frames(&self, a: &Body, b: &Body) -> (DQuat, DQuat) {
        (a.rotation * self.frame_a, b.rotation * self.frame_b)
    }

    /// Turns a by `err` relative to b (rotation vector), shared by inverse inertia.
    fn angular(
        &mut self,
        a: &mut Body,
        b: &mut Body,
        err: DVec3,
        compliance: f64,
        max: f64,
        h: f64,
    ) -> bool {
        let theta = err.length();
        if theta < 1e-9 {
            return false;
        }
        let n = err / theta;
        let ((wa, ta), (wb, tb)) = (a.twist(n), b.twist(n));
        let w = wa + wb;
        let alpha = compliance / (h * h);
        if w + alpha <= 0.0 {
            return false;
        }
        let free = theta / (w + alpha);
        let lambda = free.min(max * h * h);
        a.turn(ta * lambda);
        b.turn(-tb * lambda);
        self.sum_torque -= n * lambda / (h * h);
        lambda < free
    }

    /// Holds the locked turn `err` (frame b's turn away from frame a, as a rotation vector):
    /// rigidly, or as a plastic spring. What its yield torque cannot hold flows for good, as a
    /// beam's does: frame b is turned back by that much, so the bend stays.
    fn lock(&mut self, a: &mut Body, b: &mut Body, err: DVec3, h: f64) {
        let Some(p) = self.plastic else {
            self.angular(a, b, err, 0.0, f64::INFINITY, h);
            return;
        };
        let theta = err.length();
        if theta < 1e-9 {
            return;
        }
        let n = err / theta;
        let w = a.twist(n).0 + b.twist(n).0;
        let alpha = 1.0 / (p.stiffness * h * h);
        if !self.angular(a, b, err, 1.0 / p.stiffness, p.yield_torque, h) {
            return;
        }
        // Held at the yield torque: the spring stretched to it, the rest of the turn flows.
        let flow = (theta - (w + alpha) * p.yield_torque * h * h).max(0.0);
        let qb = b.rotation * self.frame_b;
        self.frame_b = (b.rotation.inverse() * DQuat::from_scaled_axis(-n * flow) * qb).normalize();
        self.bent += flow;
        self.absorbed += p.yield_torque * flow;
        self.snapped = self.bent > p.break_angle;
    }

    /// Moves a's anchor by `err` relative to b's.
    #[allow(clippy::too_many_arguments)]
    fn positional(
        &mut self,
        a: &mut Body,
        b: &mut Body,
        pa: DVec3,
        pb: DVec3,
        err: DVec3,
        compliance: f64,
        max: f64,
        h: f64,
    ) {
        let c = err.length();
        if c < 1e-9 {
            return;
        }
        let n = err / c;
        let (ra, rb) = (pa - a.position, pb - b.position);
        let ((wa, ta), (wb, tb)) = (a.lever(ra, n), b.lever(rb, n));
        let w = wa + wb;
        let alpha = compliance / (h * h);
        if w + alpha <= 0.0 {
            return;
        }
        let lambda = (c / (w + alpha)).min(max * h * h);
        a.shove(n * lambda, ta * lambda);
        b.shove(-n * lambda, -tb * lambda);
        self.sum_force -= n * lambda / (h * h);
    }

    fn anchors(&self, a: &Body, b: &Body) -> (DVec3, DVec3) {
        (a.world_point(self.local_a), b.world_point(self.local_b))
    }

    /// Turns frame b towards `target` within frame a.
    fn hold_rotation(
        &mut self,
        a: &mut Body,
        b: &mut Body,
        target: DQuat,
        compliance: f64,
        max: f64,
        h: f64,
    ) {
        let (qa, qb) = self.frames(a, b);
        let err = rotation_vector(qb * (qa * target.normalize()).inverse());
        self.angular(a, b, err, compliance, max, h);
    }

    pub(crate) fn solve_position(&mut self, a: &mut Body, b: &mut Body, h: f64) {
        if self.snapped {
            return;
        }
        match self.kind {
            JointKind::Fixed | JointKind::Prismatic { .. } => {
                let (qa, qb) = self.frames(a, b);
                let err = rotation_vector(qb * qa.inverse());
                self.lock(a, b, err, h);
                if self.snapped {
                    return;
                }
            }
            JointKind::Ball {
                swing,
                twist,
                drive,
                target,
            } => {
                if let Some(d) = drive.filter(|d| d.stiffness > 0.0) {
                    self.hold_rotation(a, b, target, 1.0 / d.stiffness, d.max_force, h);
                }
                if let Some(max) = swing {
                    let (qa, qb) = self.frames(a, b);
                    let (a1, a2) = (qa * DVec3::X, qb * DVec3::X);
                    let turn = rotation_between(a1, a2);
                    let angle = turn.length();
                    if angle > max {
                        self.angular(a, b, turn * ((angle - max) / angle), 0.0, f64::INFINITY, h);
                    }
                }
                if let Some((lo, hi)) = twist {
                    let (qa, qb) = self.frames(a, b);
                    let n = (qa * DVec3::X + qb * DVec3::X).normalize_or_zero();
                    let flat = |v: DVec3| (v - n * v.dot(n)).normalize_or_zero();
                    let phi = angle_about(flat(qa * DVec3::Y), flat(qb * DVec3::Y), n);
                    let over = phi - phi.clamp(lo, hi);
                    if over != 0.0 && n != DVec3::ZERO {
                        self.angular(a, b, n * over, 0.0, f64::INFINITY, h);
                    }
                }
            }
            JointKind::Hinge {
                limits,
                drive,
                target,
                ..
            } => {
                let (qa, qb) = self.frames(a, b);
                let err = rotation_between(qa * DVec3::X, qb * DVec3::X);
                self.lock(a, b, err, h);
                if self.snapped {
                    return;
                }
                let angle = |j: &Joint, a: &Body, b: &Body| {
                    let (qa, qb) = j.frames(a, b);
                    let x = qa * DVec3::X;
                    (angle_about(qa * DVec3::Y, qb * DVec3::Y, x), x)
                };
                if let Some(d) = drive.filter(|d| d.stiffness > 0.0) {
                    let (phi, x) = angle(self, a, b);
                    let off = (phi - target + PI).rem_euclid(2.0 * PI) - PI;
                    self.angular(a, b, x * off, 1.0 / d.stiffness, d.max_force, h);
                }
                // Limits last, so no drive can push past them.
                if let Some((lo, hi)) = limits {
                    let (phi, x) = angle(self, a, b);
                    let over = phi - phi.clamp(lo, hi);
                    if over != 0.0 {
                        self.angular(a, b, x * over, 0.0, f64::INFINITY, h);
                    }
                }
            }
        }
        let (pa, pb) = self.anchors(a, b);
        match self.kind {
            JointKind::Prismatic {
                limits,
                drive,
                target,
                ..
            } => {
                let x = self.frames(a, b).0 * DVec3::X;
                let d = pb - pa;
                self.positional(a, b, pa, pb, d - x * d.dot(x), 0.0, f64::INFINITY, h);
                let along = |j: &Joint, a: &Body, b: &Body| {
                    let (pa, pb) = j.anchors(a, b);
                    (pa, pb, (pb - pa).dot(x))
                };
                if let Some(d) = drive.filter(|d| d.stiffness > 0.0) {
                    let (pa, pb, s) = along(self, a, b);
                    self.positional(
                        a,
                        b,
                        pa,
                        pb,
                        x * (s - target),
                        1.0 / d.stiffness,
                        d.max_force,
                        h,
                    );
                }
                // Travel stops last, so no drive can push past them.
                if let Some((lo, hi)) = limits {
                    let (pa, pb, s) = along(self, a, b);
                    let over = s - s.clamp(lo, hi);
                    if over != 0.0 {
                        self.positional(a, b, pa, pb, x * over, 0.0, f64::INFINITY, h);
                    }
                }
            }
            _ => self.positional(a, b, pa, pb, pb - pa, 0.0, f64::INFINITY, h),
        }
    }

    /// The drives' dampers, as implicit impulses: a damper of rate c on a relative speed v with
    /// inverse mass w gives v / (1 + c·h·w) after the substep, never past zero.
    pub(crate) fn solve_velocity(&mut self, a: &mut Body, b: &mut Body, h: f64) {
        if self.snapped {
            return;
        }
        let damped = |rate: f64, c: f64, w: f64, max: f64| {
            (-rate * c * h / (1.0 + c * h * w)).clamp(-max * h, max * h)
        };
        match self.kind {
            JointKind::Hinge {
                drive: Some(d),
                target_speed,
                ..
            } if d.damping > 0.0 => {
                let x = self.frames(a, b).0 * DVec3::X;
                let rate = (b.angular_velocity - a.angular_velocity).dot(x) - target_speed;
                let ((wa, ta), (wb, tb)) = (a.twist(x), b.twist(x));
                let j = damped(rate, d.damping, wa + wb, d.max_force);
                a.kick(DVec3::ZERO, -ta * j);
                b.kick(DVec3::ZERO, tb * j);
                self.sum_torque += x * j / h;
            }
            JointKind::Ball { drive: Some(d), .. } if d.damping > 0.0 => {
                let rel = b.angular_velocity - a.angular_velocity;
                let rate = rel.length();
                if rate > 1e-9 {
                    let m = rel / rate;
                    let ((wa, ta), (wb, tb)) = (a.twist(m), b.twist(m));
                    let j = damped(rate, d.damping, wa + wb, d.max_force);
                    a.kick(DVec3::ZERO, -ta * j);
                    b.kick(DVec3::ZERO, tb * j);
                    self.sum_torque += m * j / h;
                }
            }
            JointKind::Prismatic {
                drive: Some(d),
                target_speed,
                ..
            } if d.damping > 0.0 => {
                let x = self.frames(a, b).0 * DVec3::X;
                let (pa, pb) = self.anchors(a, b);
                let (ra, rb) = (pa - a.position, pb - b.position);
                let rate = (b.point_velocity(pb) - a.point_velocity(pa)).dot(x) - target_speed;
                let ((wa, ta), (wb, tb)) = (a.lever(ra, x), b.lever(rb, x));
                let j = damped(rate, d.damping, wa + wb, d.max_force);
                a.kick(-x * j, -ta * j);
                b.kick(x * j, tb * j);
                self.sum_force += x * j / h;
            }
            _ => {}
        }
        // A plastic lock's damper, on the turning the joint locks (all of it, or across a
        // hinge's axis).
        if let Some(p) = self.plastic.filter(|p| p.damping > 0.0) {
            let mut rel = b.angular_velocity - a.angular_velocity;
            if let JointKind::Hinge { .. } = self.kind {
                let x = self.frames(a, b).0 * DVec3::X;
                rel -= x * rel.dot(x);
            }
            let rate = rel.length();
            if rate > 1e-9 {
                let m = rel / rate;
                let ((wa, ta), (wb, tb)) = (a.twist(m), b.twist(m));
                let w = wa + wb;
                // Capped at the yield torque on its own, like the spring: it is the same metal.
                // Spring and damper together can reach about twice the yield torque for a
                // substep while the bend is fast.
                let j = (-rate * p.damping * h / (1.0 + p.damping * h * w))
                    .clamp(-p.yield_torque * h, p.yield_torque * h);
                a.kick(DVec3::ZERO, -ta * j);
                b.kick(DVec3::ZERO, tb * j);
                self.sum_torque += m * j / h;
            }
        }
    }

    /// Ends a step of `substeps`: the means become the readouts. True if the joint broke.
    pub(crate) fn finish(&mut self, substeps: u32) -> bool {
        let n = substeps.max(1) as f64;
        self.force = self.sum_force / n;
        self.torque = self.sum_torque / n;
        self.sum_force = DVec3::ZERO;
        self.sum_torque = DVec3::ZERO;
        if !self.force.is_finite() || !self.torque.is_finite() {
            self.force = DVec3::ZERO;
            self.torque = DVec3::ZERO;
        }
        self.force.length() > self.break_force
            || self.torque.length() > self.break_torque
            || self.snapped
    }
}
