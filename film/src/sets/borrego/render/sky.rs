//! The sky, worked out once from the sun's direction: sunlight scattered by
//! the air (Rayleigh), by desert dust (Mie, which also absorbs a little blue)
//! and filtered by ozone, along each direction from just above the ground.
//! From the same air come the sunlight that reaches the ground, the light the
//! whole sky sheds on it, and the colour distance takes on, so all of them
//! agree.
//!
//! The table holds radiance by angle round from the sun (0 to 180°, the sky is
//! the same either side of the sun's plane) and by height above the horizon,
//! packed towards the horizon where it changes fastest.

use glam::{DVec3, Vec3};

/// Columns (angle from the sun round the horizon) and rows (height).
pub const WIDTH: u32 = 64;
pub const HEIGHT: u32 = 64;

const EARTH: f64 = 6_360_000.0;
const TOP: f64 = 6_460_000.0;
/// The eye's height above the sea for the table: the desert floor.
const EYE: f64 = 300.0;
const RAYLEIGH: DVec3 = DVec3::new(5.802e-6, 13.558e-6, 33.1e-6);
const RAYLEIGH_HEIGHT: f64 = 8_000.0;
/// Desert dust: about three times the aerosol of clean air, scattering
/// forwards, and absorbing blue a little more than red, which yellows it.
const MIE: f64 = 1.2e-5;
const MIE_ABSORB: DVec3 = DVec3::new(1.0e-6, 1.5e-6, 2.6e-6);
const MIE_HEIGHT: f64 = 1_400.0;
const MIE_G: f64 = 0.76;
const OZONE: DVec3 = DVec3::new(0.65e-6, 1.881e-6, 0.085e-6);
/// Sunlight above the air, in the renderer's units.
const SUN: f64 = 10.0;

/// What the air gives the rest of the renderer.
pub struct Air {
    /// Half-float RGBA radiance, `WIDTH` x `HEIGHT`, row by row.
    pub table: Vec<u16>,
    /// Sunlight reaching the ground.
    pub sun: Vec3,
    /// Light the whole sky sheds on level ground.
    pub sky: Vec3,
}

/// Where along `dir` from `from` a sphere of `radius` round the earth's
/// centre is crossed going out, if it is.
fn exit(from: DVec3, dir: DVec3, radius: f64) -> Option<f64> {
    let b = from.dot(dir);
    let c = from.length_squared() - radius * radius;
    let disc = b * b - c;
    (disc >= 0.0).then(|| -b + disc.sqrt())
}

/// Where along `dir` from `from` the ground is hit, if it is.
fn ground_hit(from: DVec3, dir: DVec3) -> Option<f64> {
    let b = from.dot(dir);
    let c = from.length_squared() - EARTH * EARTH;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    (t > 0.0).then_some(t)
}

/// Extinction per metre at height `h`, and the scattering of each kind.
fn air(h: f64) -> (DVec3, DVec3, f64) {
    let r = RAYLEIGH * (-h / RAYLEIGH_HEIGHT).exp();
    let m = MIE * (-h / MIE_HEIGHT).exp();
    let ozone = OZONE * (1.0 - ((h - 25_000.0) / 15_000.0).abs()).max(0.0);
    let ext = r + DVec3::splat(m) + MIE_ABSORB * (-h / MIE_HEIGHT).exp() + ozone;
    (ext, r, m)
}

/// The share of light surviving from `from` along `dir` out of the air, or
/// nothing where the ground is in the way.
fn to_space(from: DVec3, dir: DVec3) -> DVec3 {
    if ground_hit(from, dir).is_some() {
        return DVec3::ZERO;
    }
    let far = exit(from, dir, TOP).unwrap_or(0.0);
    let steps = 12;
    let ds = far / steps as f64;
    let mut depth = DVec3::ZERO;
    for i in 0..steps {
        let p = from + dir * ds * (i as f64 + 0.5);
        depth += air(p.length() - EARTH).0 * ds;
    }
    (-depth).exp()
}

fn rayleigh_phase(mu: f64) -> f64 {
    3.0 / (16.0 * std::f64::consts::PI) * (1.0 + mu * mu)
}

fn mie_phase(mu: f64) -> f64 {
    let g = MIE_G;
    let g2 = g * g;
    3.0 / (8.0 * std::f64::consts::PI) * (1.0 - g2) * (1.0 + mu * mu)
        / ((2.0 + g2) * (1.0 + g2 - 2.0 * g * mu).max(1e-6).powf(1.5))
}

/// Light scattered towards the eye along `dir`, the sun towards `sun`.
fn radiance(dir: DVec3, sun: DVec3) -> DVec3 {
    let eye = DVec3::new(0.0, EARTH + EYE, 0.0);
    let far = ground_hit(eye, dir)
        .or_else(|| exit(eye, dir, TOP))
        .unwrap_or(0.0)
        // Below the horizon the ground is drawn; only the air up to it counts,
        // and the haze shader asks no further than the land reaches.
        .min(200_000.0);
    let steps = 32;
    let mu = dir.dot(sun);
    let (pr, pm) = (rayleigh_phase(mu), mie_phase(mu));
    let mut depth = DVec3::ZERO;
    let mut light = DVec3::ZERO;
    // Samples bunch up near the eye, where the air is thickest.
    let at = |i: f64| far * (i / steps as f64).powi(2);
    for i in 0..steps {
        let (t0, t1) = (at(i as f64), at(i as f64 + 1.0));
        let ds = t1 - t0;
        let p = eye + dir * (t0 + t1) * 0.5;
        let (ext, r, m) = air(p.length() - EARTH);
        let through = (-(depth + ext * ds * 0.5)).exp();
        let sunlit = to_space(p, sun);
        light += through * sunlit * (r * pr + DVec3::splat(m * pm)) * ds;
        depth += ext * ds;
    }
    // Light scattered more than once fills the shadows of the air a little.
    // Times pi: the renderer lights a surface by albedo times irradiance,
    // leaving out the 1/pi of Lambert's law, so radiance is scaled to match.
    light * 1.3 * SUN * std::f64::consts::PI
}

/// The direction of table cell (column, row): `around` from the sun's side of
/// the sky, `up` above the horizon.
pub fn direction(u: f64, v: f64, sun: DVec3) -> DVec3 {
    let around = u * std::f64::consts::PI;
    let s = v * 2.0 - 1.0;
    let up = s.signum() * s * s * std::f64::consts::FRAC_PI_2;
    let flat = DVec3::new(sun.x, 0.0, sun.z).normalize_or(DVec3::X);
    let side = DVec3::Y.cross(flat);
    let horizontal = flat * around.cos() + side * around.sin();
    horizontal * up.cos() + DVec3::Y * up.sin()
}

/// The sky for a sun towards `sun` (a unit vector).
pub fn air_for(sun: Vec3) -> Air {
    let sun = sun.as_dvec3().normalize_or(DVec3::Y);
    let mut table = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    let mut sky = DVec3::ZERO;
    for row in 0..HEIGHT {
        for col in 0..WIDTH {
            let (u, v) = (
                (col as f64 + 0.5) / WIDTH as f64,
                (row as f64 + 0.5) / HEIGHT as f64,
            );
            let dir = direction(u, v, sun);
            let l = radiance(dir, sun);
            table.extend([l.x, l.y, l.z, 1.0].map(|v| gpu::pack::half(v as f32)));
            if dir.y > 0.0 {
                // The cell's solid angle: both sides of the sun's plane.
                let s = v * 2.0 - 1.0;
                let dup = 2.0 * s.abs() * std::f64::consts::FRAC_PI_2 / HEIGHT as f64 * 2.0;
                let daround = std::f64::consts::PI / WIDTH as f64;
                let omega = 2.0 * daround * dup * dir.y.acos().sin();
                sky += l / std::f64::consts::PI * dir.y * omega;
            }
        }
    }
    let eye = DVec3::new(0.0, EARTH + EYE, 0.0);
    Air {
        table,
        sun: (to_space(eye, sun) * SUN).as_vec3(),
        sky: sky.as_vec3(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clear desert sky is blue overhead and paler at the horizon, brightest
    /// round the sun; the sun reaching the ground is yellower than above the
    /// air; and the sky sheds a tenth to a third of what the sun does on level
    /// ground, as clear skies measure.
    #[test]
    fn the_sky_is_blue_above_pale_below_and_lights_a_fraction_of_the_sun() {
        let sun = Vec3::new(-0.6, 0.6, 0.5).normalize();
        let air = air_for(sun);
        let s = sun.as_dvec3();
        let up = radiance(DVec3::Y, s);
        let horizon = radiance(direction(0.5, 0.52, s), s);
        let near_sun = radiance(
            direction(
                0.02,
                0.5 + (s.y.asin() / std::f64::consts::FRAC_PI_2).sqrt() * 0.5,
                s,
            ),
            s,
        );
        assert!(up.z > up.x * 1.8, "zenith {up}");
        assert!(horizon.z / horizon.x < up.z / up.x, "horizon {horizon}");
        assert!(
            near_sun.length() > 3.0 * up.length(),
            "near the sun {near_sun}"
        );
        assert!(
            air.sun.x > air.sun.z && air.sun.z > 0.5 * air.sun.x,
            "sun {}",
            air.sun
        );
        let level = air.sun.length() * sun.y;
        let ratio = air.sky.length() / level;
        assert!((0.1..0.35).contains(&ratio), "sky to sun {ratio}");
    }

    /// The table holds each radiance as its nearest half float, and only finite ones: one too
    /// bright for a half is the largest half, not infinity.
    #[test]
    fn the_table_holds_the_sky_as_finite_halves() {
        let sun = Vec3::new(-0.6, 0.6, 0.5).normalize();
        let air = air_for(sun);
        assert!(air.table.iter().all(|&h| gpu::pack::unhalf(h).is_finite()));
        let s = sun.as_dvec3().normalize_or(DVec3::Y);
        let first = radiance(direction(0.5 / WIDTH as f64, 0.5 / HEIGHT as f64, s), s);
        let packed = [first.x, first.y, first.z, 1.0].map(|v| gpu::pack::half(v as f32));
        assert_eq!(air.table.get(..4), Some(&packed[..]));
    }
}
