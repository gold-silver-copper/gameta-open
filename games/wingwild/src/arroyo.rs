//! Sparse desert life on the gorge's real shelves: cottonwood stands at the
//! wall foot, silver brush and red-flowered yucca on benches, the rim's
//! brink and mesa edges. Every site is found by walking the emitted bed
//! outward from the river, so nothing floats or roots on a steep face.
use crate::arch::SITES;
use crate::canyon::{bed, center};
use crate::plumage::{Mesh, tint};
use crate::range::{Range, point};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// No life is planted further downstream than this.
const END: f32 = 3200.;
/// Vertices allowed before a bank scan may start; one scan adds under 900.
const BUDGET: usize = 74_000;

/// Rooting point at `p`: the lowest of five bed samples across a foot of
/// radius `r`, if the middle is dry and the ground gentler than 0.4.
fn root(land: Range, p: Vec2, r: f32) -> Option<Vec3> {
    let around = [Vec2::ZERO, Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y];
    let h @ [mid, ..] = around.map(|d| bed(land, p + d * r));
    let lo = h.iter().copied().fold(f32::MAX, f32::min);
    let hi = h.iter().copied().fold(f32::MIN, f32::max);
    (mid > 0.35 && hi - lo < 0.8 * r).then(|| point(p, lo - 0.05))
}

/// A three-sided taper from a foot of radius `r` up to `tip`.
fn spike(mesh: &mut Mesh, base: Vec3, tip: Vec3, r: f32, turn: f32, col: Vec3) {
    let rim = |j: f32| base + point(Vec2::from_angle(turn + j * TAU / 3.) * r, 0.);
    for j in [0., 1., 2.] {
        mesh.tri(rim(j), rim(j + 1.), tip, col * (0.8 + 0.2 * j), 4.);
    }
}

/// A faceted leaf mass: a skewed octahedron, bright above and shaded beneath.
fn tuft(mesh: &mut Mesh, c: Vec3, r: Vec3, turn: f32, col: Vec3) {
    let rim = |j: i32| {
        let v = Vec2::from_angle(turn + j as f32 * TAU / 4.);
        c + r * vec3(v.x, 0.3 * (j % 2) as f32 - 0.15, v.y)
    };
    for j in 0..4 {
        let (a, b) = (rim(j), rim(j + 1));
        mesh.tri(a, b, c + Vec3::Y * r.y, col * (0.92 + 0.07 * j as f32), 4.);
        mesh.tri(b, a, c - Vec3::Y * r.y * 0.7, col * 0.6, 4.);
    }
}

/// A pale trunk leaning out from the wall under two or three crown masses.
fn cottonwood(mesh: &mut Mesh, at: Vec3, h: f32, lean: Vec2, n: f32) {
    let head = at + point(lean * h * 0.3, 0.);
    spike(
        mesh,
        at,
        head + Vec3::Y * h * 0.78,
        0.045 * h,
        n * TAU,
        tint(0xb9ab94),
    );
    let leaf = tint(0xa6cc70).lerp(tint(0xb2d470), n);
    for k in 0..2 + i32::from(n > 0.5) {
        let kf = k as f32;
        let out = Vec2::from_angle(n * 40. + kf * 2.6) * h * 0.24 * kf.min(1.);
        let r = h * (0.31 - 0.05 * kf);
        let c = head + point(out, h * (0.76 - 0.1 * kf));
        tuft(
            mesh,
            c,
            vec3(r, 0.8 * r, r),
            n * 9. + kf,
            leaf * (1. - 0.07 * kf),
        );
    }
}

/// A grey-green rosette, a bare stalk and a red flame of flowers.
fn yucca(mesh: &mut Mesh, at: Vec3, h: f32, n: f32) {
    let leaf = tint(0x7f9a78);
    for j in [0., 1., 2., 3.] {
        let v = Vec2::from_angle(n * TAU + j * TAU / 4.);
        let (w, tip) = (point(v.perp(), 0.) * 0.05 * h, point(v * 0.28 * h, 0.2 * h));
        mesh.tri(at - w, at + w, at + tip, leaf * (0.8 + 0.1 * j), 4.);
    }
    spike(mesh, at, at + Vec3::Y * h, 0.02 * h, n * 5., leaf * 0.8);
    let bloom = tint(0xd5382b).lerp(tint(0xee6a3a), n);
    tuft(
        mesh,
        at + Vec3::Y * 0.72 * h,
        vec3(0.09, 0.3, 0.09) * h,
        n * 7.,
        bloom,
    );
}

/// Emit all canyon flora once. Sites step unevenly downstream; each bank is
/// walked outward and the first gentle ground of each zone (river bank,
/// wall bench, rim brink, mesa top) may hold one narrow cluster.
pub fn draw(mesh: &mut Mesh, land: Range) {
    let start = mesh.0.len();
    let plateau = bed(land, vec2(1e6, 0.));
    let (mut u, mut i) = (72., 0.);
    while u < END {
        i += 1.;
        u += 8. + 14. * land.scatter(vec2(i, 211.));
        // Leave both arch reaches bare: their piers and soffits stay clean.
        if SITES.iter().any(|z| (z + u).abs() < 36.) {
            continue;
        }
        let mid = center(land, -u);
        for side in [-1., 1.] {
            if mesh.0.len() - start > BUDGET {
                return;
            }
            let h = |k: f32| land.scatter(vec2(i * side, 300. + k));
            let grove = land.scatter(vec2((u / 55.).floor(), 17. * side)) > 0.4;
            let (mut w, mut last, mut run, mut done) = (26., f32::MIN, 0, 0u8);
            while w < 340. {
                // Fine steps cross the narrow wall shelves, coarse ones the mesas.
                let step = if w < 130. { 0.75 } else { 6. };
                let p = vec2(mid + side * w, -u);
                let y = bed(land, p);
                w += step;
                let calm = y > 0.35 && (y - last).abs() < 0.4 * step;
                run = if calm { run + 1 } else { 0 };
                last = y;
                let tops = [9., plateau - 4., plateau + 8.];
                let zone = tops.iter().filter(|&&top| y >= top).count() as u8;
                let need = if zone > 0 && step < 1. { 3 } else { 1 };
                if run < need || done & (1 << zone) != 0 {
                    continue;
                }
                let z = 100. * f32::from(zone);
                // Trees only hard against a wall, clear of the flight lane.
                let wall = bed(land, p + vec2(side * 7., 0.)) > y + 6.;
                let trees = zone == 0 && grove && wall && w > 34.;
                let count = i32::from(trees || h(z + 2.) < 0.36) * (2 + (2.2 * h(z + 3.)) as i32);
                let before = mesh.0.len();
                for k in 0..count {
                    let k = z + 10. * k as f32;
                    let q = p + vec2(side * (h(k + 4.) - 0.5) * 1.4, (h(k + 5.) - 0.5) * 11.);
                    let (n, spire) = (h(k + 6.), !trees && h(k + 8.) < 0.35);
                    let big = if zone > 1 { 1.5 } else { 1. };
                    let r = if trees { 1. } else { (0.5 + 0.5 * n) * big };
                    let Some(at) = root(land, q, if spire { 0.4 } else { 0.8 * r }) else {
                        continue;
                    };
                    if trees {
                        let lean = vec2(-side * 0.35, 0.6 * n - 0.3);
                        cottonwood(mesh, at, 4.2 + 2.6 * h(k + 7.), lean, n);
                    } else if spire {
                        yucca(mesh, at, (1.5 + 1.6 * n) * big, n);
                    } else {
                        let tone = tint(0xb4b8a8).lerp(tint(0x8c9382), h(k + 9.));
                        tuft(
                            mesh,
                            at + Vec3::Y * 0.3 * r,
                            vec3(r, 0.55 * r, r),
                            n * TAU,
                            tone,
                        );
                    }
                }
                // An empty try leaves the zone open for the next sample.
                if count == 0 || mesh.0.len() > before {
                    done |= 1 << zone;
                }
            }
        }
    }
}
