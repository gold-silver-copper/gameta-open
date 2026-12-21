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
