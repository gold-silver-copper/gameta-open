//! A red-tailed hawk riding a kettle: broad banked wings, fingered dark
//! primaries, a pale chest with a belly band and a fanned russet tail.
//! Geometry is in span units in the bird's local frame (-Z forward, +X right).
use crate::{
    flight::Bird,
    plumage::{Mesh, tint},
};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Body stations (z, radius); a zero radius closes the spindle in a point.
const NEAR: [(f32, f32); 9] = [
    (-0.225, 0.),
    (-0.2, 0.022),
    (-0.165, 0.03),
    (-0.135, 0.028),
    (-0.08, 0.047),
    (0., 0.056),
    (0.09, 0.046),
    (0.17, 0.026),
    (0.205, 0.),
];
const MID: [(f32, f32); 3] = [(-0.215, 0.), (-0.02, 0.056), (0.2, 0.)];

pub fn draw(mesh: &mut Mesh, b: Bird, eye: Vec3, time: f32, visibility: f32, morph: f32) {
    let vis = visibility.clamp(0., 1.);
    let d = b.pos.distance(eye);
    if vis < 0.01 || !d.is_finite() || d > 600. {
        return;
    }
    // 2 = near (~550 vertices), 1 = mid (~54), 0 = distant (12).
    let lod = if d < 45. {
        2
    } else if d < 190. {
        1
    } else {
        0
    };
    // Grow and darken slowly with range so the silhouette stays a few pixels wide.
    let far = ((d - 40.) / 260.).clamp(0., 1.);
    let s = b.kind.span() * vis * (1. + 1.2 * far);
    let q = b.pose();
    let world = |v: Vec3| b.pos + q * (v * s);
    let at = |x: f32, y: f32, z: f32| world(vec3(x, y, z));
    let below = (eye - b.pos).dot(q * Vec3::Y) < 0.;
    let light = 1. - far * if below { 0.45 } else { 0.25 };
    let shade = |hex: u32| tint(hex) * light;
    let mantle = shade(0x583c2b).lerp(shade(0x805735), morph);
    let band = shade(0x745236).lerp(shade(0xc0a07b), morph);
    // Each surface shows the side facing the eye; no doubled layers.
    let face = |top: u32, under: u32| shade(if below { under } else { top });
    let seed = b.pos.x * 0.071 + b.pos.z * 0.113;
    let breath = 0.035 * (time * 1.3 + seed).sin();
    let gust = 0.05 * (time * 2.9 + seed * 1.7).sin() * (time * 0.73 + seed).sin().powi(2);
    let flap = b.effort.clamp(0., 1.) * b.phase.sin() * 0.7;
    let soar = 1. - b.effort.clamp(0., 1.);

    // Body: spindle with a pale chest, streaked belly band and darker head.
    if lod == 0 {
        mesh.tri(
            at(0., 0.01, -0.22),
            at(-0.05, 0., 0.17),
            at(0.05, 0., 0.17),
            if below { shade(0xe6dac4) } else { mantle },
            0.,
        );
    } else {
        let (stations, sides): (&[(f32, f32)], usize) = if lod == 2 {
            (NEAR.as_slice(), 8)
        } else {
            (MID.as_slice(), 3)
        };
        let ring = |z: f32, r: f32, k: usize| {
            let t = TAU * k as f32 / sides as f32;
            let lift = if z < -0.12 { 0.012 } else { 0. };
            at(r * t.sin(), lift - 0.9 * r * t.cos(), z)
        };
        for w in stations.windows(2) {
            let [(z0, r0), (z1, r1)] = w else { continue };
            let zm = 0.5 * (z0 + z1);
            for k in 0..sides {
                let lower = (TAU * (k as f32 + 0.5) / sides as f32).cos() > 0.3;
                let color = match (lower, zm) {
                    (true, z) if z < -0.13 => shade(0xc8b292),
                    (true, z) if lod == 2 && (0.02..0.1).contains(&z) => {
                        // Paired streaks on the flanks frame a paler midline.
                        if k == 0 || k == sides - 1 {
                            band.lerp(shade(0xf1e8d6), 0.32)
                        } else {
                            band
                        }
                    }
                    (true, z) if z < 0.1 => shade(0xf1e8d6),
                    (true, _) => shade(0xeadcc4),
                    (false, z) if z < -0.12 => shade(0x4f3522),
                    _ => mantle,
                };
                let (p0, p1) = (ring(*z0, *r0, k), ring(*z0, *r0, k + 1));
                let (p2, p3) = (ring(*z1, *r1, k + 1), ring(*z1, *r1, k));
                if *r0 > 0. {
                    mesh.tri(p0, p1, p2, color, 0.);
                }
                if *r1 > 0. {
                    mesh.tri(p0, p2, p3, color, 0.);
                }
            }
        }
    }
    if lod == 2 {
        // Hooked dark bill under a yellow cere.
        mesh.tri(
            at(-0.009, 0.004, -0.214),
            at(0.009, 0.004, -0.214),
            at(0., -0.016, -0.243),
            tint(0x2b2b30),
            0.,
        );
        mesh.tri(
            at(-0.01, 0.011, -0.208),
            at(0.01, 0.011, -0.208),
            at(0., 0.006, -0.229),
            tint(0xe5b83a),
            0.,
        );
    }

    // Tail: a russet fan, spread wider while soaring and turning.
    let feathers = match lod {
        2 => 6,
        1 => 2,
        _ => 1,
    };
    let spread = (0.3 + 0.4 * soar * (0.6 + 0.5 * b.bank.abs())).min(0.75);
    let root = at(0., 0., 0.17);
    let tip = |a: f32| at(0.19 * a.sin(), 0.004 + 0.02 * breath, 0.17 + 0.19 * a.cos());
    let russet = face(0x9c4123, 0xd39c7e).lerp(face(0xc5612c, 0xefc49b), (morph * 5.).fract());
    for k in 0..feathers {
        let a0 = -spread + 2. * spread * k as f32 / feathers as f32;
        let a1 = -spread + 2. * spread * (k + 1) as f32 / feathers as f32;
        let tone = if k % 2 == 0 { 1. } else { 0.92 };
        mesh.tri(root, tip(a0), tip(a1), russet * tone, 0.);
    }

    // Wings: broad, slightly dihedral, curling at the hand, breathing with the air.
    let tuck = b.fold.clamp(0., 1.);
    for sd in [-1f32, 1.] {
        let dih = 0.13 + breath + flap + 0.5 * b.flex.x + sd * (gust + 0.25 * b.flex.y);
        let (sn, cs) = dih.sin_cos();
        let wing = |u: f32, c: f32| {
            let out = 0.36 * u;
            let lead = -0.055 - 0.025 * (PI * u.min(1.)).sin() + 0.035 * u;
            let trail = 0.105 - 0.055 * u * u;
            let camber = 0.04 * u * u * (1. + 4. * breath) + 0.01 * (PI * c).sin();
            vec3(
                sd * (0.014 + out * cs * (1. - 0.64 * tuck)),
                0.01 * (0.17 - lead - (trail - lead) * c) / 0.39 + out * sn + camber,
                lead + (trail - lead) * c + out * tuck * 0.69,
            )
        };
        if lod == 0 {
            let c = face(0x5e4129, 0xd8ccb8);
            mesh.tri(
                world(wing(0., 0.)),
                world(wing(1.3, 0.5)),
                world(wing(0., 1.)),
                c,
                0.,
            );
            continue;
        }
        let stations: usize = if lod == 2 { 6 } else { 3 };
        let rows: &[f32] = if lod == 2 { &[0., 0.32, 1.] } else { &[0., 1.] };
        for i in 0..stations - 1 {
            let (u0, u1) = (
                i as f32 / (stations - 1) as f32,
                (i + 1) as f32 / (stations - 1) as f32,
            );
            let um = 0.5 * (u0 + u1);
            for (r, w) in rows.windows(2).enumerate() {
                let [c0, c1] = w else { continue };
                let front = r == 0 && rows.len() > 2;
                // Dark patagial bar and carpal comma underneath; greyer outer hand.
                let col = match (front, um) {
                    (true, u) if u > 0.75 => face(0x3b2a1d, 0x2e221a),
                    (true, u) if u > 0.1 => face(0x5a3d26, 0x4a3324),
                    (_, u) if u > 0.6 => face(0x4a3626, 0xb0a69c),
                    _ if below => shade(0xece2d0),
                    _ => mantle,
                };
                let (a, bb) = (world(wing(u0, *c0)), world(wing(u1, *c0)));
                let (cc, dd) = (world(wing(u1, *c1)), world(wing(u0, *c1)));
                mesh.tri(a, bb, cc, col, 0.);
                mesh.tri(a, cc, dd, col, 0.);
            }
        }
        // Separated dark primaries fanning back from the wrist.
        let fingers: usize = if lod == 2 { 5 } else { 1 };
        for k in 0..fingers {
            let f = if fingers > 1 {
                k as f32 / (fingers - 1) as f32
            } else {
                0.5
            };
            let c = 0.08 + 0.72 * f;
            let (base, base2) = (wing(1., c), wing(1., c + 0.16));
            let a = -0.12 + (0.5 + 0.25 * soar) * f + tuck;
            let dir = vec3(
                sd * a.cos() * cs,
                a.cos() * sn + 0.05 + 0.03 * breath,
                a.sin(),
            );
            let len = 0.11 - 0.035 * (f - 0.35).abs();
            let dark = face(0x2a1f17, 0x231a14);
            if lod == 2 {
                let (t1, t2) = (world(base + dir * len), world(base2 + dir * len * 0.9));
                mesh.tri(world(base), world(base2), t2, dark, 0.);
                mesh.tri(world(base), t2, t1, dark, 0.);
            } else {
                mesh.tri(world(base), world(base2), world(base + dir * len), dark, 0.);
            }
        }
    }
}
