//! Shared globe orbit camera, lighting, and outro HUD helpers for timelines.

use engine::hud::{self, Hud};
use engine::world::{Camera, Geodetic, Space, globe_dir as dir};
use glam::DVec3;

/// Drag `(lat, lon)` over a globe of unit radius with altitude-scaled sensitivity.
pub fn globe_drag(lat: &mut f64, lon: &mut f64, dist: f64, dx: f32, dy: f32, h: f32, min_above: f64) {
    let k = 180.0 / f64::from(h.max(1.0)) * (dist - 1.0).max(min_above);
    *lon -= f64::from(dx) * k;
    *lat = (*lat + f64::from(dy) * k).clamp(-85.0, 85.0);
}

/// Zoom `dist` exponentially relative to the unit globe surface.
pub fn globe_wheel_surface(dist: &mut f64, steps: f32, min_dist: f64, max_dist: f64) {
    *dist = (1.0 + (*dist - 1.0) * 0.85f64.powf(f64::from(steps))).clamp(min_dist, max_dist);
}

/// Sun direction over `(lat, lon)` blended between day (`0.0`) and night (`1.0`).
pub fn sun_for(lat: f64, lon: f64, night: f64) -> DVec3 {
    let day = dir((lat + 25.0).clamp(-60.0, 60.0), lon + 35.0);
    let dark = dir(lat * 0.3 - 10.0, lon + 140.0);
    day.lerp(dark, night).normalize_or(DVec3::Y)
}

/// Local-space camera circling `at` (metres) at `dist` metres, `pitch`/`yaw` degrees.
pub fn local_cam(
    centre: (f64, f64),
    at: DVec3,
    dist: f64,
    pitch: f64,
    yaw: f64,
    fov: f64,
) -> Camera {
    let (p, y) = (pitch.to_radians(), yaw.to_radians());
    let back = DVec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos());
    let eye = at + back * dist;
    Camera::look(
        Space::Local(Geodetic::new(centre.0, centre.1, 0.0)),
        eye,
        at,
        DVec3::Y,
        fov,
        (dist * 0.002).max(0.5),
        None,
    )
}

/// Draw centered credits lines plus a bottom rainbow greeting scroller.
#[allow(clippy::too_many_arguments)]
pub fn draw_outro(
    hud: &mut Hud<'_>,
    credits: &[&str],
    greetings: &str,
    st: f32,
    y_frac: f32,
    size: f32,
    line_step: f32,
    color: [f32; 4],
    blank_gap: f32,
    delay: f32,
    step_t: f32,
) {
    let u = hud.unit;
    let mut y = hud.h * y_frac;
    for (i, line) in credits.iter().enumerate() {
        if line.is_empty() {
            y += blank_gap * u;
            continue;
        }
        hud.centred(line, y, size, color, st + delay + i as f32 * step_t, 0.5);
        y += line_step * u;
    }
    hud.scroller(greetings, hud.h - 70.0 * u, 3.0, st + 1.0, 260.0, hud::rainbow);
}

/// Shortest-arc linear interpolation between two angles in degrees.
pub fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let d = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    a + d * t
}

/// Evaluate a sorted piecewise-smoothstep keyframe track `(t, value)` in `f64`.
pub fn track_smooth(t: f64, keys: &[(f64, f64)]) -> f64 {
    let Some(&first) = keys.first() else {
        return 0.0;
    };
    if t <= first.0 {
        return first.1;
    }
    for pair in keys.windows(2) {
        if let &[(t0, v0), (t1, v1)] = pair
            && t < t1
        {
            let u = ((t - t0) / (t1 - t0).max(1e-12)).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            return v0 + (v1 - v0) * s;
        }
    }
    keys.last().map_or(first.1, |k| k.1)
}

/// Easing curve over normalized scene progress `u` in `0..=1`.
#[derive(Clone, Copy)]
pub enum Ease {
    Linear,
    /// A smoothstep over that span of the scene's progress.
    Smooth(f32, f32),
    /// Up over the first span, down over the second.
    Window(f32, f32, f32, f32),
}

impl Ease {
    pub fn at(self, u: f32) -> f32 {
        let sm = |a: f32, b: f32, x: f32| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self {
            Ease::Linear => u,
            Ease::Smooth(a, b) => sm(a, b, u),
            Ease::Window(a, b, c, d) => sm(a, b, u) * (1.0 - sm(c, d, u)),
        }
    }
}

/// A scalar animated over a scene from `from` to `to` through `ease`.
#[derive(Clone, Copy)]
pub struct Key {
    pub from: f32,
    pub to: f32,
    pub ease: Ease,
}

pub const fn key(from: f32, to: f32) -> Key {
    Key {
        from,
        to,
        ease: Ease::Linear,
    }
}

pub const fn eased(from: f32, to: f32, ease: Ease) -> Key {
    Key { from, to, ease }
}

pub const fn fixed(v: f32) -> Key {
    key(v, v)
}

impl Key {
    pub fn at(self, u: f32) -> f32 {
        let t = self.ease.at(u);
        self.from + (self.to - self.from) * t
    }
}

/// A 3D point animated over a scene from `from` to `to` through `ease`.
#[derive(Clone, Copy)]
pub struct VKey {
    pub from: glam::Vec3,
    pub to: glam::Vec3,
    pub ease: Ease,
}

pub const fn vfixed(x: f32, y: f32, z: f32) -> VKey {
    let v = glam::Vec3::new(x, y, z);
    VKey {
        from: v,
        to: v,
        ease: Ease::Linear,
    }
}

impl VKey {
    pub fn at(self, u: f32) -> glam::Vec3 {
        self.from.lerp(self.to, self.ease.at(u))
    }
}
