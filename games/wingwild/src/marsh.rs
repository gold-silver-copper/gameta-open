//! Sea-level marsh along the Vale's estuary threads. Every plant is rooted
//! on the static bed and water table and zoned by its height above still
//! water: bulrush in the shallows, tawny sedge up the bank, then willow
//! scrub, flower drifts and grass on the bar tops. All of it is soft and
//! under 2.5 m, so no contact geometry is needed and the channels stay open.
use super::{Mesh, tint};
use crate::drainage::Vale;
use crate::range::{Range, WIND, point};
use glam::{FloatExt, Vec2, Vec3, vec2};
use std::f32::consts::TAU;

/// Downstream extent of the marsh, in the Vale's world x.
pub const X0: f32 = 1880.;
pub const X1: f32 = 3100.;
pub const MAX_VERTICES: usize = 25_000;
const CELL: f32 = 4.;
/// Half the window in cells: 160 m either side of the mesh centre.
const N: i32 = 40;
/// No single cell emits more than this (the willow uses 54).
const LARGEST: usize = 64;

enum Plant {
    Rush,
    Sedge,
    Log,
    Willow,
    Bloom,
    Grass,
}

/// Blade count, outward spread, half width at the foot and height.
struct Tuft(i32, f32, f32, f32);

/// World-owned cells in square rings outward from the centre, so the
/// vertex cap can only ever trim the far edge of the window.
pub fn draw(mesh: &mut Mesh, r: Range, vale: Vale, center: Vec2) {
    let reach = N as f32 * CELL;
    if center.x < X0 - reach
        || center.x > X1 + reach
        || (center.y - vale.outlet(center.x.clamp(X0, X1)).y).abs() > 500. + reach
    {
        return;
    }
    let start = mesh.0.len();
    let origin = (center / CELL).round();
    for k in 0..=N {
        for dz in -k..=k {
            let stride = if dz.abs() == k { 1 } else { 2 * k as usize };
            for dx in (-k..=k).step_by(stride.max(1)) {
                if mesh.0.len() - start > MAX_VERTICES - LARGEST {
                    return;
                }
                plant(mesh, r, vale, origin + vec2(dx as f32, dz as f32), center);
            }
        }
    }
}

fn quad(mesh: &mut Mesh, [a, b, c, d]: [Vec3; 4], col: Vec3) {
    mesh.paint([(a, col * 0.8), (b, col), (c, col * 1.1)]);
    mesh.paint([(a, col * 0.8), (c, col * 1.1), (d, col)]);
}

// Blades spiral by the golden angle and alternate their winding; the
// whole tuft leans downwind. Dark at the foot, pale at the fine tip.
fn tuft(mesh: &mut Mesh, root: Vec3, t: Tuft, lean: Vec2, phase: f32, tone: Vec3, pale: Vec3) {
    let Tuft(blades, spread, half, height) = t;
    for i in 0..blades {
        let a = phase + i as f32 * 2.4;
        let ray = Vec2::from_angle(a);
        let vary = 0.75 + 0.25 * (a * 3.7).sin();
        let foot = root + point(ray * (0.3 * spread), 0.);
        let top = root + point(ray * spread + lean * height, height * vary);
        let side = point(ray.perp(), 0.) * if i % 2 == 0 { half } else { -half };
        let shade = 0.85 + 0.15 * (a * 1.9).cos();
        mesh.paint([
            (foot - side, tone * (0.5 * shade)),
            (foot + side, tone * (0.62 * shade)),
            (top, pale * shade),
        ]);
    }
}

fn plant(mesh: &mut Mesh, r: Range, vale: Vale, cell: Vec2, center: Vec2) {
    // Whole-metre sites take the terrain's single-sample path.
    let n = r.scatter(cell + vec2(907., -311.));
    let p = cell * CELL + (vec2(n, r.scatter(cell * 3.)) * (CELL - 0.01)).floor();
    let fade = p.x.smoothstep(X0, X0 + 90.) * (1. - p.x.smoothstep(X1 - 90., X1));
    if r.scatter(cell + vec2(17., -41.)) >= fade {
        return;
    }
    let s = vale.surface(r, p);
    let e = s.bed - s.water_y;
    if !(-0.5..4.5).contains(&e) {
        return;
    }
    let h = r.scatter(cell + vec2(-59., 233.));
    let patch = r.noise(p * 0.031 + 71.);
    // Dither the detail radius so a rebuild never swaps a whole ring.
    let near = p.distance_squared(center) < (46. + 26. * n).powi(2);
    let kind = if e < 0.05 {
        (patch > 0.45).then_some(Plant::Rush)
    } else if e < 1.5 {
        if h < 0.012 && e < 1.1 {
            Some(Plant::Log)
        } else {
            (h < 1.15 - 0.5 * e).then_some(Plant::Sedge)
        }
    } else if r.noise(p * 0.017 + 23.) > 0.6 {
        (h < 0.5 && e < 3.8).then_some(Plant::Willow)
    } else if r.noise(p * 0.045 + 57.) > 0.62 {
        (h < 0.7).then_some(Plant::Bloom)
    } else {
        (near && h < 0.3).then_some(Plant::Grass)
    };
    let Some(kind) = kind else { return };
    // Nothing roots on the rock prows or a cut bank steeper than 0.55.
    let rise = |d: Vec2| vale.surface(r, p + d).bed - s.bed;
    let grade = vec2(rise(Vec2::X * 2.), rise(Vec2::Y * 2.)) * 0.5;
    if grade.length_squared() > 0.3 {
        return;
    }
    let bed = s.bed;
    let ground = |o: Vec2| point(p + o, bed + grade.dot(o) - 0.15);
    let wind = WIND.normalize_or(Vec2::X);
    let phase = n * 40.;
    let ring =
        |j: i32, step: f32| Vec2::from_angle(phase + j as f32 * 2.4) * (0.35 + step * j as f32);
    let root = ground(Vec2::ZERO);
    match kind {
        Plant::Sedge => {
            let dry = 0.35 + 0.4 * e.min(1.) + 0.25 * patch;
            let tone = tint(0x7f8b44).lerp(tint(0xc4a25a), dry);
            if near {
                for j in 0..3 {
                    let t = Tuft(5, 0.4, 0.13, 0.65 + 0.35 * h);
                    let at = ground(ring(j, 0.5));
                    tuft(mesh, at, t, wind * 0.25, phase + j as f32, tone, tone * 1.2);
                }
            } else {
                let t = Tuft(3, 1.1, 0.6, 0.85);
                tuft(mesh, root, t, wind * 0.2, phase, tone, tone * 1.15);
            }
        }
        Plant::Rush => {
            let (leaf, pale, head) = (tint(0x5f7d38), tint(0xb9b56a), tint(0x4a2f1c));
            // Roots sit on the submerged bed; keep the emergent height.
            let tall = 1.7 + (-e).max(0.);
            if !near {
                let t = Tuft(3, 0.5, 0.4, tall + 0.2);
                tuft(mesh, root, t, wind * 0.05, phase, leaf, pale);
            }
            let shoots = if near { 4 } else { 0 };
            for j in 0..shoots {
                let at = ground(ring(j, 0.3));
                let height = tall + 0.4 * (phase + j as f32 * 1.7).sin();
                let t = Tuft(3, 0.22, 0.08, height);
                tuft(mesh, at, t, wind * 0.06, phase + j as f32, leaf, pale);
                if j % 2 == 0 {
                    let c = at + Vec3::Y * (0.8 * height);
                    let (up, side) = (Vec3::Y * 0.17, point(wind.perp(), 0.) * 0.05);
                    quad(mesh, [c - up, c + side, c + up, c - side], head);
                }
            }
        }
        Plant::Willow => {
            let bark = tint(0x8a5f38);
            let leaf = tint(0x8d9a62).lerp(tint(0xb0a060), patch);
            let tall = 1.3 + 1.8 * h;
            if near {
                for j in 0..6 {
                    let a = phase + j as f32 * 1.05;
                    let ray = Vec2::from_angle(a);
                    let vary = 0.8 + 0.2 * (a * 2.3).sin();
                    let tip = root + point(ray * (1.1 * vary) + wind * 0.25, tall * vary);
                    let side = point(ray.perp(), 0.);
                    let (l, m) = (root - side * 0.06, root + side * 0.06);
                    mesh.paint([(l, bark * 0.6), (m, bark * 0.7), (tip, bark)]);
                    let mid = root.lerp(tip, 0.4);
                    for sign in [-1., 1.] {
                        let spray = mid.lerp(tip, 0.45) + side * (0.45 * sign) + Vec3::Y * 0.12;
                        let lit = leaf * (1. + 0.12 * sign);
                        mesh.paint([(mid, leaf * 0.6), (spray, lit), (tip, leaf * 1.25)]);
                    }
                }
            } else {
                let turn = |i: i32| Vec2::from_angle(phase + i as f32 * TAU / 4.) * 1.25;
                let apex = root + point(wind * 0.3, tall);
                for i in 0..4 {
                    let col = leaf * (0.7 + 0.13 * i as f32);
                    let (u, v) = (root + point(turn(i), 0.4), root + point(turn(i + 1), 0.4));
                    mesh.paint([(u, col * 0.7), (v, col * 0.7), (apex, col * 1.15)]);
                }
            }
        }
        Plant::Log => {
            // Stranded roughly along the flow, butt upstream, half sunk.
            let flow = (vale.outlet(p.x + 3.) - vale.outlet(p.x - 3.)).normalize_or(Vec2::X);
            let axis = Vec2::from_angle(n - 0.5).rotate(flow);
            let half = 1.5 + 1.7 * patch;
            let (thick, thin) = (0.24, 0.11);
            let a = ground(axis * -half) + Vec3::Y * (0.15 + 0.6 * thick);
            let b = ground(axis * half) + Vec3::Y * (0.15 + 0.6 * thin);
            let across = point(axis.perp(), 0.);
            let rim = |i: i32, c: Vec3, radius: f32| {
                let (sin, cos) = (i as f32 * TAU / 4. + TAU / 8.).sin_cos();
                c + (across * cos + Vec3::Y * sin) * radius
            };
            let (silver, heart) = (tint(0x9a948a), tint(0x5a4d40));
            for (i, shade) in (0..4).zip([1., 0.8, 0.55, 0.72]) {
                let (u, v) = (rim(i, a, thick), rim(i + 1, a, thick));
                quad(
                    mesh,
                    [u, v, rim(i + 1, b, thin), rim(i, b, thin)],
                    silver * shade,
                );
                mesh.paint([(a, heart * 0.7), (u, heart), (v, heart)]);
            }
            for (t, sign) in [(0.3, 1.), (0.62, -1.)] {
                let foot = a.lerp(b, t) + Vec3::Y * 0.1;
                let along = point(axis, 0.) * 0.09;
                let top = foot + across * (0.35 * sign) + Vec3::Y * (0.5 + 0.3 * h);
                let (u, v) = (foot - along, foot + along);
                mesh.paint([(u, silver * 0.6), (v, silver * 0.7), (top, silver)]);
            }
        }
        Plant::Bloom => {
            // One species per drift: flag iris, cotton grass, loosestrife.
            let petal = tint(if patch < 0.42 {
                0xe6c53a
            } else if patch < 0.58 {
                0xece6d2
            } else {
                0xa45fb0
            });
            let meadow = tint(0x8a9a4c);
            let (x, z) = (Vec3::X, Vec3::Z);
            if near {
                let t = Tuft(5, 0.35, 0.1, 0.5);
                tuft(mesh, root, t, wind * 0.2, phase, meadow, meadow * 1.2);
                for j in 0..4 {
                    let c = ground(ring(j, 0.35)) + Vec3::Y * (0.7 + 0.12 * j as f32);
                    let size = 0.11 + 0.03 * j as f32;
                    quad(
                        mesh,
                        [c + x * size, c + z * size, c - x * size, c - z * size],
                        petal,
                    );
                }
            } else {
                let c = root + Vec3::Y * 0.45;
                let size = 0.8 + 0.5 * h;
                let wash = petal.lerp(meadow, 0.45);
                quad(
                    mesh,
                    [c + x * size, c + z * size, c - x * size, c - z * size],
                    wash,
                );
            }
        }
        Plant::Grass => {
            let tone = tint(0x8a9a4c).lerp(tint(0xb7a45c), patch);
            let t = Tuft(5, 0.45, 0.12, 0.45 + 0.25 * h);
            tuft(mesh, root, t, wind * 0.25, phase, tone, tone * 1.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marsh_is_bounded_low_pure_and_confined_to_the_estuary() {
        for seed in [0, 3, 31] {
            let r = Range::highlands(seed);
            let vale = Vale::new(r);
            for x in [1700., 1900., 2300., 2700., 3050., 3300.] {
                let center = vale.outlet(x) + vec2(9., 37.);
                let (mut a, mut b) = (Mesh::default(), Mesh::default());
                draw(&mut a, r, vale, center);
                draw(&mut b, r, vale, center);
                assert!(a.0 == b.0 && a.0.len() <= MAX_VERTICES && a.0.len() % 3 == 0);
                if !(1800. ..3200.).contains(&x) {
                    assert!(a.0.is_empty(), "marsh leaked outside the estuary at {x}");
                } else if (2000. ..3000.).contains(&x) {
                    assert!(!a.0.is_empty(), "no marsh beside the channel at {x}");
                }
                for [x, y, z, ..] in a.0 {
                    let s = vale.surface(r, vec2(x, z));
                    assert!(y.is_finite() && (X0 - 6. ..X1 + 6.).contains(&x));
                    assert!(y - s.bed.max(s.water_y) < 5., "tall growth at {x} {z}");
                }
            }
        }
    }
}
