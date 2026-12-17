//! Subantarctic sea stacks: one seeded 3.4 m lattice ringed by abyssal plain.
//! `bed` interpolates exactly the triangles `draw` emits. The lattice ends at
//! z = -200.4 and fades to `FLOOR`, so z >= -160 and the launch stay deep sea.
use crate::plumage::Mesh;
use crate::range::{Range, WIND};
use glam::{FloatExt, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

const X0: f32 = -1100.8;
const Z0: f32 = -724.;
const STEP: f32 = 3.4;
const NX: usize = 312;
const NZ: usize = 154;
const FLOOR: f32 = -48.;
const FOOT: f32 = -8.;
const SKIRT: f32 = 0.35;
const CHAIN: usize = 5;
const TUSSOCK_TRIS: usize = 15_000;

#[derive(Clone, Copy)]
struct Stack {
    c: Vec2,
    r: f32,
    h: f32,
    axis: Vec2,
    stretch: f32,
}

fn grid(i: usize, origin: f32) -> f32 {
    origin + i as f32 * STEP
}

/// The main island near (-260, -460), then a chain trailing west.
fn stacks(land: Range) -> [Stack; CHAIN + 1] {
    let roll = |i: usize, j: f32| land.scatter(vec2(i as f32 * 13. + 101., j * 7. - 53.));
    let main = Stack {
        c: vec2(
            -260. + 40. * (roll(0, 1.) - 0.5),
            -460. + 24. * (roll(0, 2.) - 0.5),
        ),
        r: 105. + 15. * roll(0, 3.),
        h: 150. + 55. * roll(0, 4.),
        axis: Vec2::from_angle(0.35 * (roll(0, 7.) - 0.5)),
        stretch: 1.15 + 0.2 * roll(0, 8.),
    };
    let mut set = [main; CHAIN + 1];
    let (mut at, mut gap) = (main.c, main.r * main.stretch * 1.6 + 25.);
    for (i, s) in set.iter_mut().enumerate().skip(1) {
        let turn = Vec2::from_angle(PI + 0.7 * (roll(i, 1.) - 0.5));
        at = (at + turn * gap).clamp(vec2(-1010., -620.), vec2(-120., -330.));
        let fall = 0.8f32.powi(i as i32);
        *s = Stack {
            c: at,
            r: 50. * fall * (0.8 + 0.4 * roll(i, 2.)),
            h: (125. * fall * (0.7 + 0.6 * roll(i, 3.))).max(24.),
            axis: Vec2::from_angle(TAU * roll(i, 6.)),
            stretch: 1. + 0.7 * roll(i, 7.),
        };
        gap = 60. + 45. * roll(i, 8.);
    }
    set
}

/// The rookery site: on the main crown, 0.5 rad off the launch bearing (+Z).
fn nest(s: Stack) -> Vec2 {
    s.c + Vec2::from_angle(0.5).rotate((-s.c).normalize_or(Vec2::Y)) * s.r * 0.55
}

/// Tussock crown, gullied stepped cliffs, drowned skirt. The main island adds
/// a windward spine, leaning pinnacles off its far flanks, a flat rookery
/// terrace with an open seaward chute, and a sand shelf facing the launch.
fn stack(land: Range, s: Stack, p: Vec2, shelf: bool) -> f32 {
    let d = p - s.c;
    if d.length_squared() > (s.r * 2.4 * s.stretch).powi(2) {
        return FLOOR;
    }
    let (taper, key) = (0.15 + 0.25 * land.scatter(s.c + 3.), s.c / 97.);
    let steps = 2. + (3. * land.scatter(s.c - 3.)).round();
    let l = vec2(d.dot(s.axis) / s.stretch, s.axis.perp_dot(d));
    let dir = l.normalize_or_zero();
    // Ridged creases notch the plan inward only, wandering as they descend.
    let gully = 1. - (2. * land.noise(dir * 9. + key + 80. + l.length() / s.r) - 1.).abs();
    let lobes = 0.3 * land.noise(dir * 1.7 + key) + 0.08 * land.noise(dir * 6.1 + key + 40.)
        - 0.1 * gully * gully;
    let q = l.length() / (s.r * (0.82 + lobes));
    let foot = 1. + taper;
    // The spine peaks 0.7 of the way to the windward rim; the lee sags.
    let up = -WIND.normalize();
    let t = q * d.normalize_or_zero().dot(up);
    let ridge = (1. - ((t - 0.7) / 0.7).powi(2)).max(0.);
    let lee = 0.2 * (-t).clamp(0., 1.);
    let top = s.h * if shelf { 0.88 + 0.24 * ridge - lee } else { 1. };
    let mut rock = if q < 1. {
        let bumps = 0.1 * s.h + 5. * (land.noise(p / 23. + key) - 0.5);
        top + bumps * (1. - q * q)
    } else if q < foot {
        let u = (foot - q) / taper;
        // Strata dip around the island; the shift vanishes at rim and foot.
        let v = u * steps + 4. * u * (1. - u) * (land.noise(dir * 4.3 + key + 20.) - 0.5);
        let ledge = (v.floor() + v.fract().smoothstep(0.35, 0.8)) / steps;
        FOOT + (top - FOOT) * u.lerp(ledge, 0.7).max(0.).powf(1.3)
    } else {
        FOOT.lerp(FLOOR, ((q - foot) / SKIRT).smoothstep(0., 1.))
    };
    if !shelf {
        return rock;
    }
    let o = d.normalize_or_zero().dot((-s.c).normalize_or(Vec2::Y));
    // Pinnacles on the rim and skirt, kept off the launch-facing third.
    let ring = q.smoothstep(0.9, 1.05) * (1. - q.smoothstep(foot + 0.1, foot + 0.3));
    let (mask, cell) = (ring * (1. - o.smoothstep(0.2, 0.4)), (p / 40.).floor());
    if mask > 0. && land.scatter(cell + 211.) < 0.3 {
        let jit = vec2(land.scatter(cell + 307.), land.scatter(cell - 419.));
        let e = p - (cell + 0.3 + 0.4 * jit) * 40.;
        let reach = e.length() * (1. + 0.4 * e.normalize_or_zero().dot(up)) / 7.;
        rock += mask * (25. + 45. * land.scatter(cell + 523.)) * (1. - reach).max(0.).powf(0.7);
    }
    // Level the rookery, then only ever cut: a widening chute falls seaward.
    let (e, out) = (p - nest(s), (nest(s) - s.c).normalize_or(Vec2::Y));
    let f = e.dot(out).clamp(0., 150.);
    let k = vec2(out.perp_dot(e), e.dot(out).min(0.)).length() - 0.3 * f;
    let pad = 0.86 * s.h - 0.004 * f * f;
    rock = rock.lerp(rock.min(pad), 1. - k.smoothstep(12., 30.));
    let w = o.smoothstep(0.8, 0.95);
    if w <= 0. {
        return rock;
    }
    let slope = 3.2 + 20. * (1.5 - q).max(0.) - 140. * (q - 1.5).max(0.);
    rock.max(FLOOR.lerp(slope + 0.3 * land.noise(p / 7.), w))
}

/// An awash reef saddle linking two neighbouring stacks.
fn reef(land: Range, a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1.)).clamp(0., 1.);
    let off = p.distance(a + ab * t);
    if off > 30. {
        return FLOOR;
    }
    -0.9 - 1.8 * land.noise(p / 19.) - 0.06 * off * off
}

fn height(land: Range, set: &[Stack], p: Vec2) -> f32 {
    let edge = (p - vec2(X0, Z0))
        .min(vec2(grid(NX, X0), grid(NZ, Z0)) - p)
        .min_element();
    let fade = (edge / 24.).clamp(0., 1.);
    if fade.is_nan() || fade <= 0. {
        return FLOOR;
    }
    let mut h = FLOOR;
    for (i, s) in set.iter().enumerate() {
        h = h.max(stack(land, *s, p, i == 0));
        if let Some(b) = set.get(i + 1) {
            h = h.max(reef(land, s.c, b.c, p));
        }
    }
    FLOOR + (h - FLOOR) * fade * fade * (3. - 2. * fade)
}

/// Bed height at `p = (x, z)`, exactly on the emitted terrain triangles.
pub fn bed(land: Range, p: Vec2) -> f32 {
    let f = vec2((p.x - X0) / STEP, (p.y - Z0) / STEP);
    if !(0. ..NX as f32).contains(&f.x) || !(0. ..NZ as f32).contains(&f.y) {
        return FLOOR;
    }
    let (i, k) = ((f.x as usize).min(NX - 1), (f.y as usize).min(NZ - 1));
    let (s, t) = (f.x - i as f32, f.y - k as f32);
    let set = stacks(land);
    let h = |a: usize, b: usize| height(land, &set, vec2(grid(a, X0), grid(b, Z0)));
    let (ha, hc) = (h(i, k), h(i + 1, k + 1));
    if s >= t {
        let hb = h(i + 1, k);
        ha + s * (hb - ha) + t * (hc - hb)
    } else {
        let hd = h(i, k + 1);
        ha + t * (hd - ha) + s * (hc - hd)
    }
}

/// A dry, level terrace under the main spine looking out to the open sea.
pub fn rookery(land: Range) -> Vec3 {
    let [main, ..] = stacks(land);
    let p = nest(main);
    vec3(p.x, bed(land, p), p.y)
}

/// Emit the visible part of the archipelago lattice as material 1 with
/// smooth normals in the colour channel, then tussock tufts as material 4.
pub fn draw(mesh: &mut Mesh, land: Range) {
    let set = stacks(land);
    let (cols, rows) = (NX + 1, NZ + 1);
    let hs: Vec<f32> = (0..rows)
        .flat_map(|k| (0..cols).map(move |i| vec2(grid(i, X0), grid(k, Z0))))
        .map(|p| height(land, &set, p))
        .collect();
    let hy = |i: usize, k: usize| hs.get(k * cols + i).copied().unwrap_or(FLOOR);
    let verts: Vec<[f32; 7]> = (0..rows)
        .flat_map(|k| (0..cols).map(move |i| (i, k)))
        .map(|(i, k)| {
            let (il, kl) = (i.saturating_sub(1), k.saturating_sub(1));
            let dx = (grid(i + 1, X0) - grid(il, X0)).max(1e-3);
            let dz = (grid(k + 1, Z0) - grid(kl, Z0)).max(1e-3);
            let gx = (hy(il, k) - hy((i + 1).min(cols - 1), k)) / dx;
            let gz = (hy(i, kl) - hy(i, (k + 1).min(rows - 1))) / dz;
            let n = vec3(gx, 1., gz).normalize_or(Vec3::Y);
            [grid(i, X0), hy(i, k), grid(k, Z0), n.x, n.y, n.z, 1.]
        })
        .collect();
    let v = |i: usize, k: usize| verts.get(k * cols + i).copied().unwrap_or_default();
    // Same winding and diagonal as `canyon::draw`, mirrored because z grows.
    for k in 0..rows - 1 {
        for i in 0..cols - 1 {
            let (a, b, c, d) = (v(i, k), v(i + 1, k), v(i + 1, k + 1), v(i, k + 1));
            // Even the deepest trough cannot reveal these triangles.
            if [a, b, c, d].iter().any(|[_, h, ..]| *h > -2.4) {
                mesh.0.extend([a, b, c, a, c, d]);
            }
        }
    }
    let start = mesh.0.len();
    let down = WIND.normalize();
    for k in 1..NZ {
        for i in 1..NX {
            let cell = vec2(i as f32, k as f32);
            let n = land.scatter(cell + 977.);
            let g = hy;
            let h = g(i, k);
            let rough = (g(i + 1, k) - h).abs().max((g(i, k + 1) - h).abs());
            if n > 0.24 || h < 14. || rough > 1.6 || mesh.0.len() >= start + TUSSOCK_TRIS * 3 {
                continue;
            }
            let jitter = vec2(land.scatter(cell * 3. + 5.), land.scatter(cell * 5. - 9.));
            let p = vec2(grid(i, X0), grid(k, Z0)) + jitter * STEP;
            tuft(mesh, vec3(p.x, bed(land, p) - 0.08, p.y), n / 0.24, down);
        }
    }
}

/// Three blades combed downwind, olive at the root and straw at the tip.
fn tuft(mesh: &mut Mesh, base: Vec3, n: f32, down: Vec2) {
    let tall = 0.8 + 0.6 * n;
    let root = vec3(0.3, 0.32, 0.16);
    let tip = vec3(0.72, 0.62, 0.36).lerp(vec3(0.55, 0.58, 0.3), n);
    for j in 0..3 {
        let a = Vec2::from_angle(TAU * (j as f32 / 3. + n));
        let side = vec3(-a.y, 0., a.x) * 0.2;
        let lean = a * 0.3 + down * 0.45 * tall;
        let top = base + vec3(lean.x, tall, lean.y);
        for (p, c) in [(base - side, root), (base + side, root), (top, tip)] {
            mesh.0.push([p.x, p.y, p.z, c.x, c.y, c.z, 4.]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bed_lies_on_the_mesh_and_the_launch_sea_stays_open() {
        for seed in [0, 7, 48] {
            let land = Range::new(seed);
            let (mut mesh, mut again) = (Mesh::default(), Mesh::default());
            draw(&mut mesh, land);
            draw(&mut again, land);
            assert!(mesh.0 == again.0);
            assert!(mesh.0.len() / 3 < 120_000);
            let terrain = mesh.0.as_chunks::<3>().0.iter();
            for tri in terrain.filter(|t| t.iter().all(|v| v[6] < 2.)).step_by(41) {
                let p = tri.iter().map(|v| vec3(v[0], v[1], v[2])).sum::<Vec3>() / 3.;
                let y = bed(land, vec2(p.x, p.z));
                assert!(y.is_finite() && (y - p.y).abs() < 0.05, "{p} vs {y}");
            }
            for x in (-3000..3000).step_by(23) {
                for z in (-160..3000).step_by(23) {
                    assert!(bed(land, vec2(x as f32, z as f32)) < -20.);
                }
            }
            for a in 0..64 {
                let p = Vec2::from_angle(a as f32 * TAU / 64.) * 249.;
                assert!(bed(land, p) < -20.);
            }
            let (top, peak) = (rookery(land), stacks(land)[0].h);
            assert!(top.y > 0.8 * peak, "seed {seed}: {top}");
            for o in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                assert!((bed(land, vec2(top.x, top.z) + o * 5.) - top.y).abs() < 5.);
            }
        }
    }
}
