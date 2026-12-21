//! The fixed geometry of the sky (catalogue on the GPU, graticules,
//! ecliptic, galactic equator, constellation figures, a model of the
//! galaxy) and the camera: a stereographic lens, a perspective or an
//! all-sky map, with the same projection the shaders use, for placing
//! labels, and as the engine's [`Camera`] in its ecliptic space.

use crate::ephemeris::astro::{self, DEG};
use crate::ephemeris::data::Data;
use crate::ephemeris::gfx::{SegGpu, StarGpu, Static};
use engine::world::{self, Camera, Space};
use glam::{DMat3, DVec3};

// Line groups (lines.wgsl `V.groups`).
pub const G_RADEC: usize = 0;
pub const G_ECLIPTIC: usize = 1;
pub const G_ALTAZ: usize = 2;
pub const G_FIGURES: usize = 3;
pub const G_GALACTIC: usize = 4;
pub const G_PATH: usize = 5;
pub const G_ORBITS: usize = 6;
pub const G_PRECESSION: usize = 7;
pub const G_MARKS: usize = 8;

/// The cameras' near plane, Earth radii (about 64 m): only the depth of
/// the spheres and the globe depends on it.
const NEAR: f64 = 1e-5;

/// Lines at infinity are drawn this far out (parsecs).
pub const FAR: f64 = 1.0e7;

/// Projection modes (common.wgsl).
pub const M_STEREO: f32 = 0.0;
pub const M_HAMMER: f32 = 1.0;
pub const M_MOLLWEIDE: f32 = 2.0;
pub const M_PERSP: f32 = 4.0;

/// Kilometres in one unit of the engine's Earth-centred spaces.
pub const UNIT_KM: f64 = world::EARTH_RADIUS_M / 1000.0;

/// The demo's world (equatorial J2000, z to the north celestial pole) in
/// the engine's ecliptic space (x to the equinox, y to the north ecliptic
/// pole).
pub fn to_space(v: DVec3) -> DVec3 {
    let [x, y, z] = world::equatorial_to_ecliptic(v.to_array());
    DVec3::new(x, z, -y)
}

/// Back from [`to_space`].
pub fn from_space(e: DVec3) -> DVec3 {
    let (x, y, z) = (e.x, -e.z, e.y);
    let (s, c) = world::OBLIQUITY.sin_cos();
    DVec3::new(x, c * y - s * z, s * y + c * z)
}

/// The galactic north pole and centre (J2000, IAU 1958 frame as
/// realised in J2000).
pub fn galactic_pole() -> DVec3 {
    astro::radec(192.859_48 * DEG, 27.128_25 * DEG)
}

pub fn galactic_centre() -> DVec3 {
    astro::radec(266.404_99 * DEG, -28.936_17 * DEG)
}

/// The Sun's distance from the galactic centre, parsecs (GRAVITY 2019).
pub const R_SUN_PC: f64 = 8178.0;

fn seg(a: DVec3, b: DVec3, group: usize, order: f32, col: [f32; 4]) -> SegGpu {
    SegGpu {
        a: [a.x as f32, a.y as f32, a.z as f32, group as f32],
        b: [b.x as f32, b.y as f32, b.z as f32, order],
        col,
    }
}

/// A circle of directions about `pole` at angular radius `r`, as segments.
pub fn circle(
    out: &mut Vec<SegGpu>,
    pole: DVec3,
    r: f64,
    n: usize,
    group: usize,
    col: [f32; 4],
    dist: f64,
) {
    let pole = pole.normalize();
    let e1 = pole.any_orthonormal_vector();
    let e2 = pole.cross(e1);
    let at = |i: usize| {
        let a = i as f64 / n as f64 * std::f64::consts::TAU;
        (pole * r.cos() + (e1 * a.cos() + e2 * a.sin()) * r.sin()) * dist
    };
    for i in 0..n {
        out.push(seg(at(i), at(i + 1), group, i as f32 / n as f32, col));
    }
}

pub fn build(data: &Data) -> Static {
    let stars: Vec<StarGpu> = data
        .stars
        .iter()
        .map(|s| {
            let d = (s.pos[0] * s.pos[0] + s.pos[1] * s.pos[1] + s.pos[2] * s.pos[2]).sqrt();
            StarGpu {
                pos: [s.pos[0], s.pos[1], s.pos[2], s.mag],
                col: [s.rgb[0], s.rgb[1], s.rgb[2], d.max(1e-3)],
            }
        })
        .collect();
    let mut segs = Vec::new();
    // Right ascension every hour, declination every ten degrees.
    let grid = [0.35, 0.5, 0.9, 0.5];
    for h in 0..24 {
        let ra = f64::from(h) * 15.0 * DEG;
        for k in 0..80 {
            let d0 = (-80.0 + f64::from(k) * 2.0) * DEG;
            let d1 = d0 + 2.0 * DEG;
            segs.push(seg(
                astro::radec(ra, d0) * FAR,
                astro::radec(ra, d1) * FAR,
                G_RADEC,
                0.0,
                grid,
            ));
        }
    }
    for k in -8..=8 {
        let dec = f64::from(k) * 10.0 * DEG;
        let col = if k == 0 { [0.5, 0.8, 1.2, 0.8] } else { grid };
        circle(
            &mut segs,
            DVec3::Z,
            std::f64::consts::FRAC_PI_2 - dec,
            180,
            G_RADEC,
            col,
            FAR,
        );
    }
    // The ecliptic, the Sun's path; the galactic equator.
    let ecl_pole = astro::ecl_to_eq(DVec3::Z);
    circle(
        &mut segs,
        ecl_pole,
        std::f64::consts::FRAC_PI_2,
        360,
        G_ECLIPTIC,
        [1.3, 0.9, 0.35, 0.9],
        FAR,
    );
    circle(
        &mut segs,
        galactic_pole(),
        std::f64::consts::FRAC_PI_2,
        360,
        G_GALACTIC,
        [0.8, 0.5, 1.2, 0.7],
        FAR,
    );
    // The circle the celestial pole draws in 25,772 years.
    circle(
        &mut segs,
        ecl_pole,
        astro::OBLIQUITY,
        360,
        G_PRECESSION,
        [1.2, 0.8, 0.4, 1.0],
        FAR,
    );
    // Constellation figures, revealed in order of prominence.
    let mut order: Vec<usize> = (0..data.constellations.len()).collect();
    order.sort_by_key(|&i| {
        data.constellations
            .get(i)
            .map(|c| (c.rank, c.id.clone()))
            .unwrap_or((9, String::new()))
    });
    let total: usize = data
        .constellations
        .iter()
        .map(|c| c.segments.len())
        .sum::<usize>()
        .max(1);
    let mut done = 0usize;
    for i in order {
        let Some(c) = data.constellations.get(i) else {
            continue;
        };
        for (a, b) in &c.segments {
            let a = DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
            let b = DVec3::new(f64::from(b[0]), f64::from(b[1]), f64::from(b[2]));
            segs.push(seg(
                a,
                b,
                G_FIGURES,
                done as f32 / total as f32,
                [0.35, 0.65, 1.3, 0.85],
            ));
            done += 1;
        }
    }
    Static {
        stars,
        galaxy: galaxy(),
        segs,
    }
}

fn hash(a: u32, b: u32) -> f64 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    f64::from(x) / f64::from(u32::MAX)
}

/// A model of the Milky Way as particles (parsecs, world frame, Sun at
/// the origin): an exponential disc with four logarithmic spiral arms
/// (pitch 12 degrees, the same as the volume model in galaxy.wgsl), a bar
/// 27 degrees from the Sun-centre line, and a bulge. A model, not a map: no one has seen the galaxy from outside.
pub fn galaxy() -> Vec<StarGpu> {
    let gc = galactic_centre();
    let gnp = galactic_pole();
    let ex = -gc; // from the centre towards the Sun
    let ez = gnp.normalize();
    let ey = ez.cross(ex).normalize();
    let centre = gc * R_SUN_PC;
    let n = 140_000u32;
    let mut out = Vec::with_capacity(n as usize);
    let gauss = |i: u32, k: u32| {
        let u1 = hash(i, k).max(1e-9);
        let u2 = hash(i, k + 101);
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    };
    let pitch = 12f64.to_radians();
    for i in 0..n {
        let kind = hash(i, 1);
        let (x, y, z, col, mag) = if kind < 0.22 {
            // Bulge and bar, its near end towards positive longitude.
            let bar = -27f64.to_radians();
            let (a, b, c) = (
                gauss(i, 2) * 1500.0,
                gauss(i, 3) * 600.0,
                gauss(i, 4) * 450.0,
            );
            let (s, co) = bar.sin_cos();
            (
                a * co - b * s,
                a * s + b * co,
                c,
                [1.0, 0.78, 0.5],
                -0.6 + hash(i, 5) * 1.5,
            )
        } else {
            let r = -3000.0 * (hash(i, 6).max(1e-6)).ln() + 1500.0;
            let r = r.min(16_000.0);
            let arm = (hash(i, 7) * 4.0).floor();
            let on_arm = hash(i, 8) < 0.7;
            // The arms of the volume model (galaxy.wgsl): the Sun between two.
            let theta0 = arm * std::f64::consts::FRAC_PI_2
                + (r / 8178.0).ln() / pitch.tan()
                + std::f64::consts::FRAC_PI_4;
            let spread = if on_arm {
                gauss(i, 9) * 0.22
            } else {
                hash(i, 9) * std::f64::consts::TAU
            };
            let th = theta0 + spread;
            let h = gauss(i, 10) * if on_arm { 120.0 } else { 300.0 };
            let young = on_arm && hash(i, 11) < 0.6;
            let col = if young {
                [0.6, 0.78, 1.25]
            } else {
                [1.0, 0.88, 0.72]
            };
            let mag = if young { 0.2 } else { 1.0 } + hash(i, 13) * 1.5;
            (r * th.cos(), r * th.sin(), h, col, mag)
        };
        let p = centre + ex * x + ey * y + ez * z;
        out.push(StarGpu {
            pos: [p.x as f32, p.y as f32, p.z as f32, mag as f32],
            col: [col[0], col[1], col[2], 30_000.0],
        });
    }
    out
}

// ---------------------------------------------------------------- camera

/// A camera: an orientation (rows right, up, forward as world vectors),
/// two projections and a mix between them, their scales (screen heights
/// per map unit) and a pan.
#[derive(Clone, Copy)]
pub struct Cam {
    pub rot: DMat3,
    pub mode: [f32; 2],
    pub mix: f32,
    pub scale: [f32; 2],
    pub pan: [f32; 2],
    pub aspect: f32,
}

/// Rows (right, up, forward) looking along `fwd` with `up` roughly up.
pub fn look(fwd: DVec3, up: DVec3) -> DMat3 {
    let f = fwd.normalize_or_zero();
    let r = f.cross(up).normalize_or_zero();
    let u = r.cross(f);
    DMat3::from_cols(r, u, f).transpose()
}

/// The stereographic scale for a vertical field of view (degrees).
pub fn stereo_scale(fov_deg: f64) -> f32 {
    (1.0 / (2.0 * (fov_deg.to_radians() / 4.0).tan())) as f32
}

impl Cam {
    /// A pinhole camera of vertical field `fov_deg`.
    pub fn persp(rot: DMat3, fov_deg: f64, aspect: f32) -> Cam {
        let k = (1.0 / (fov_deg.to_radians() / 2.0).tan()) as f32;
        Cam {
            rot,
            mode: [M_PERSP, M_PERSP],
            mix: 0.0,
            scale: [k, k],
            pan: [0.0, 0.0],
            aspect,
        }
    }

    pub fn stereo(rot: DMat3, fov_deg: f64, aspect: f32) -> Cam {
        let k = stereo_scale(fov_deg);
        Cam {
            rot,
            mode: [M_STEREO, M_STEREO],
            mix: 0.0,
            scale: [k, k],
            pan: [0.0, 0.0],
            aspect,
        }
    }

    /// The engine's camera looking where this one does, from `eye` in
    /// ecliptic `space` (the first lens's vertical field; the shaders
    /// project with the lens itself).
    pub fn camera(&self, space: Space, eye: DVec3) -> Camera {
        let k = f64::from(self.scale[0]).max(1e-6);
        let fov = if self.mode[0] == M_PERSP {
            2.0 * (1.0 / k).atan()
        } else {
            4.0 * (1.0 / (2.0 * k)).atan()
        };
        let fwd = to_space(self.rot.row(2));
        let up = to_space(self.rot.row(1));
        Camera::look(space, eye, eye + fwd, up, fov.to_degrees(), NEAR, None)
    }

    /// How far along the morph a view-frame direction is (common.wgsl
    /// `mix_at`): behind the viewer, a stereographic lens unrolls first.
    fn mix_at(&self, d: DVec3) -> f32 {
        let m = self.mix;
        if m <= 0.0 {
            return 0.0;
        }
        if self.mode[0] == M_STEREO && self.mode[1] != M_STEREO {
            let ss = |e0: f64, e1: f64, x: f64| {
                let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let behind = (ss(-0.2, -0.85, d.z) * ss(0.0, 0.3, f64::from(m))) as f32;
            return m + (1.0 - m) * behind;
        }
        m
    }

    /// A world direction to pixel coordinates (top-left origin) in a
    /// `w` x `h` frame, if it is drawable and on screen-ish.
    pub fn px_of(&self, dir: DVec3, w: f32, h: f32) -> Option<[f32; 2]> {
        let d = self.rot * dir.normalize_or_zero();
        let m = self.mix_at(d);
        let st = |mode: f32| mode == M_STEREO;
        let stereo =
            if st(self.mode[0]) { 1.0 - m } else { 0.0 } + if st(self.mode[1]) { m } else { 0.0 };
        if (stereo >= 0.5 && d.z < -0.6) || (self.mode[0] == M_PERSP && d.z <= 0.02) {
            return None;
        }
        let pa = project1(d, self.mode[0]);
        let p = if m > 0.0 {
            let pb = project1(d, self.mode[1]);
            [
                pa[0] * self.scale[0] * (1.0 - m) + pb[0] * self.scale[1] * m,
                pa[1] * self.scale[0] * (1.0 - m) + pb[1] * self.scale[1] * m,
            ]
        } else {
            [pa[0] * self.scale[0], pa[1] * self.scale[0]]
        };
        let (x, y) = (p[0] + self.pan[0], p[1] + self.pan[1]);
        let nx = x / self.aspect;
        let px = [(nx * 0.5 + 0.5) * w, (0.5 - y * 0.5) * h];
        (px[0] > -0.2 * w && px[0] < 1.2 * w && px[1] > -0.2 * h && px[1] < 1.2 * h).then_some(px)
    }
}

fn project1(d: DVec3, mode: f32) -> [f32; 2] {
    let d = d.as_vec3();
    if mode == M_PERSP {
        let z = d.z.max(1e-4);
        return [d.x / z, d.y / z];
    }
    if mode == M_STEREO {
        let k = 2.0 / (1.0 + d.z).max(1e-4);
        return [d.x * k, d.y * k];
    }
    let lon = d.x.atan2(d.z);
    let lat = d.y.clamp(-1.0, 1.0).asin();
    let s2 = std::f32::consts::SQRT_2;
    if mode == M_HAMMER {
        let den = (1.0 + lat.cos() * (lon * 0.5).cos()).sqrt();
        return [lat.cos() * (lon * 0.5).sin() / den, (lat.sin() / den) / 2.0];
    }
    if mode == M_MOLLWEIDE {
        let mut th = lat;
        for _ in 0..8 {
            let f = 2.0 * th + (2.0 * th).sin() - std::f32::consts::PI * lat.sin();
            th -= f / (2.0 + 2.0 * (2.0 * th).cos()).max(1e-4);
        }
        return [
            (2.0 * s2 / std::f32::consts::PI * lon * th.cos()) / (2.0 * s2),
            (s2 * th.sin()) / (2.0 * s2),
        ];
    }
    [lon / std::f32::consts::PI, lat / std::f32::consts::PI]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Straight ahead is the screen centre; up is up.
    #[test]
    fn the_camera_looks_where_it_points() {
        let fwd = astro::radec(1.0, 0.3);
        let cam = Cam::stereo(look(fwd, DVec3::Z), 60.0, 1.6);
        let c = cam.px_of(fwd, 1600.0, 1000.0).unwrap_or([0.0; 2]);
        assert!((c[0] - 800.0).abs() < 0.5 && (c[1] - 500.0).abs() < 0.5);
        let above = astro::radec(1.0, 0.4);
        let a = cam.px_of(above, 1600.0, 1000.0).unwrap_or([0.0; 2]);
        assert!(a[1] < 499.0);
        // Thirty degrees up is the top edge of a 60 degree field.
        let top = astro::radec(1.0, 0.3 + 30f64.to_radians());
        let t = cam.px_of(top, 1600.0, 1000.0).unwrap_or([0.0; 2]);
        assert!(t[1].abs() < 1.0, "{t:?}");
        // The engine's camera looks the same way, in its ecliptic space.
        let c = cam.camera(Space::Ecliptic { era: 0.4 }, DVec3::ZERO);
        let ahead = c.view_proj(1.6).project_point3(to_space(fwd).as_vec3());
        assert!(ahead.x.abs() < 1e-4 && ahead.y.abs() < 1e-4, "{ahead:?}");
        let back = from_space(to_space(above));
        assert!((back - above).length() < 1e-12);
    }
}
