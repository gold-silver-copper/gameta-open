//! The camera as the CPU sees it: projecting points to the screen, for
//! sizes of things on screen, outlines and the intro's letters. The world
//! itself is drawn on the GPU (`gfx`).

use crate::camera::Cam;
use glam::Vec3;

pub const NEAR: f32 = 0.15;

/// A camera prepared for one frame.
#[derive(Clone, Copy)]
pub struct Eye {
    pub pos: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub fwd: Vec3,
    pub focal: f32,
    pub cx: f32,
    pub cy: f32,
    pub w: f32,
    pub h: f32,
}

impl Eye {
    pub fn new(cam: &Cam, w: usize, h: usize) -> Eye {
        Eye {
            pos: cam.pos,
            right: cam.right,
            up: cam.up,
            fwd: cam.fwd,
            focal: (w as f32 * 0.5) / (cam.fov * 0.5).tan(),
            cx: w as f32 * 0.5,
            cy: h as f32 * 0.5,
            w: w as f32,
            h: h as f32,
        }
    }

    /// (x, y, depth) in camera space.
    pub fn cam_space(&self, p: Vec3) -> (f32, f32, f32) {
        let d = p - self.pos;
        (d.dot(self.right), d.dot(self.up), d.dot(self.fwd))
    }

    /// Screen x, y and depth, if in front.
    pub fn project(&self, p: Vec3) -> Option<(f32, f32, f32)> {
        let (x, y, z) = self.cam_space(p);
        if z < NEAR {
            return None;
        }
        Some((
            self.cx + x / z * self.focal,
            self.cy - y / z * self.focal,
            z,
        ))
    }
}
