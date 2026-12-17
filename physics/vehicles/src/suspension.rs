//! Springs and dampers, as felt at the wheel (ported from vectorcraft). A damper resists a wheel
//! coming back down harder than one going up, gives way past where its shims open, and a cone
//! stiffens it over the last of the stroke; springs rise near the end of the stroke, from a
//! fork's trapped air and a shock's linkage.
//!
//! `xpbd` drives are linear springs and dampers solved implicitly, which stays stable on light
//! parts where a force worked out ahead of the step does not. So each step the curves are read at
//! the joint's position and speed and handed to the drive as the straight line touching them.

use xpbd::{Drive, JointKind};

use crate::smooth;

/// A damper's force: `slow` N·s/m up to `knee` m/s, where the shims open, then `fast` N·s/m.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Damper {
    pub slow: f64,
    pub knee: f64,
    pub fast: f64,
}

impl Damper {
    fn force(&self, speed: f64) -> f64 {
        self.slow * speed.min(self.knee) + self.fast * (speed - self.knee).max(0.0)
    }
}

/// The cone at the end of the stroke pushes like oil through a closing hole, by the square of the
/// speed (N per (m/s)²), from this share of the stroke on.
const CONE: f64 = 2_500.0;
const CONE_STARTS: f64 = 0.7;

/// One end's spring and damper at the wheel: travel in metres from full extension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curves {
    /// The whole stroke, and how far the laden vehicle sits down at rest.
    pub travel: f64,
    pub sag: f64,
    /// What the spring holds at the sag (N).
    pub load: f64,
    /// Rate (N/m), how much more it pushes by the end as a share of rate × travel, and how late.
    pub rate: f64,
    pub rising: f64,
    pub lateness: i32,
    pub compression: Damper,
    pub rebound: Damper,
}

impl Curves {
    fn rise(&self, x: f64) -> f64 {
        let t = (x / self.travel).clamp(0.0, 1.0);
        self.rising * self.rate * self.travel * t.powi(self.lateness)
    }

    /// The spring's push at `x`: exactly `load` at the sag.
    pub fn spring(&self, x: f64) -> f64 {
        let preload = self.load - self.rate * self.sag - self.rise(self.sag);
        preload + self.rate * x + self.rise(x)
    }

    pub fn stiffness(&self, x: f64) -> f64 {
        let t = (x / self.travel).clamp(0.0, 1.0);
        self.rate * (1.0 + self.rising * f64::from(self.lateness) * t.powi(self.lateness - 1))
    }

    /// The damper's force opposing `speed` (positive compressing) at `x`.
    pub fn damper(&self, x: f64, speed: f64) -> f64 {
        if speed >= 0.0 {
            let cone = smooth(CONE_STARTS, 1.0, x / self.travel);
            self.compression.force(speed) + CONE * cone * speed * speed
        } else {
            -self.rebound.force(-speed)
        }
    }
}

/// A suspension joint: a slider (`arm` = 1, travel along the joint's axis) or a pivot (`arm`
/// the lever from the pivot to the wheel, m). `sign` is +1 when the joint's coordinate grows as
/// the wheel compresses. The joint was built at the sag, so coordinate 0 is the sag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strut {
    pub curves: Curves,
    pub arm: f64,
    pub sign: f64,
    pub slider: bool,
}

impl Strut {
    /// Compression at the wheel (m) for joint coordinate `q`.
    pub fn travel(&self, q: f64) -> f64 {
        self.curves.sag + self.sign * self.arm * q
    }

    /// The joint's limits: full extension to full compression.
    fn limits(&self) -> (f64, f64) {
        let a = -self.curves.sag / (self.sign * self.arm);
        let b = (self.curves.travel - self.curves.sag) / (self.sign * self.arm);
        (a.min(b), a.max(b))
    }

    /// The joint kind that behaves like the curves at coordinate `q` moving at `rate`.
    pub fn kind(&self, q: f64, rate: f64) -> JointKind {
        self.kind_with(q, rate, 0.0, 0.0)
    }

    /// The same with something else pushing the wheel down too (an anti-roll bar): `push` N at
    /// this travel, growing by `stiffer` N per metre the wheel comes up.
    pub fn kind_with(&self, q: f64, rate: f64, push: f64, stiffer: f64) -> JointKind {
        let c = &self.curves;
        let x = self.travel(q);
        let speed = self.sign * self.arm * rate;
        let r2 = self.arm * self.arm;
        let k = (c.stiffness(x) + stiffer).max(1.0);
        // The damper's slope at this speed; near rest, its slope at 1 mm/s (its slow rate), so
        // a wheel at rest is damped as it starts to move.
        let v = if speed.abs() > 1e-3 {
            speed
        } else {
            1e-3_f64.copysign(speed)
        };
        let damping = c.damper(x, v) / v;
        let drive = Drive {
            stiffness: k * r2,
            damping: damping.max(0.0) * r2,
            max_force: 2.0e5 * self.arm,
        };
        // The line touching the spring curve at x, in the joint's coordinate.
        let target = q - self.sign * (c.spring(x) + push) / (k * self.arm);
        let limits = Some(self.limits());
        if self.slider {
            JointKind::Prismatic {
                limits,
                drive: Some(drive),
                target,
                target_speed: 0.0,
            }
        } else {
            JointKind::Hinge {
                limits,
                drive: Some(drive),
                target,
                target_speed: 0.0,
            }
        }
    }
}
