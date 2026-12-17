//! Minimal vector, camera and colour helpers replacing the retired `bare` crate.

use std::ops::{Add, Mul, Neg, Sub};

/// Transparent pixel sentinel for 2D overlay textures.
pub const TRANSPARENT: u32 = 0xFF00_0000;

/// Blends two 0xRRGGBB colours. `t` of 0.0 gives `a`.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let s = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let channel = |shift: u32| {
        let (x, y) = ((a >> shift) & 0xFF, (b >> shift) & 0xFF);
        ((x * (256 - s) + y * s) >> 8) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 0.0 { self * (1.0 / l) } else { self }
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

pub struct Cam {
    pub pos: V3,
    pub right: V3,
    pub up: V3,
    pub fwd: V3,
    pub fov: f32,
}

impl Cam {
    /// A camera with any orientation. `fwd` and `up` need not be exact: they
    /// are made perpendicular here.
    pub fn from_axes(pos: V3, fwd: V3, up: V3, fov_degrees: f32) -> Cam {
        let fwd = fwd.norm();
        let right = fwd.cross(up).norm();
        Cam {
            pos,
            right,
            up: right.cross(fwd),
            fwd,
            fov: fov_degrees.to_radians(),
        }
    }
}
