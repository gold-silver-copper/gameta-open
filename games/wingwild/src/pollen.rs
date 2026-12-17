//! Bees working the flowers that `botany::draw` plants around the bird.
//! Stateless and bounded: one bee at some flowering sites, walking a bloom
//! and crossing to the next head on its own clock. No bee leaves its plant.
use crate::botany::soil;
use crate::plumage::{Mesh, tint};
use crate::range::{Range, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::{PI, TAU};

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The three flower heads botany grows at ground cell `q`, and their
/// scale. Keep the site rules identical to `botany::draw`; the test
/// below fails when the two disagree.
fn blooms(land: Range, q: Vec2, viewer: Vec3, agl: f32, travel: f32) -> Option<([Vec3; 3], f32)> {
    let hash = |k: f32| land.scatter(q + vec2(37., 91.) * k);
    let p = (q + vec2(hash(1.), hash(2.))) * 2.;
    let dist = p.distance(viewer.xz());
    if dist >= 10. || dist <= 0.8 {
        return None;
    }
    let (y, slope) = soil(land, p);
    let (grade, above, v) = (slope.length(), y - land.surface(p).water_y, hash(3.));
    let moist = (p.x * 0.17 + (p.y * 0.083).sin()).cos() * 0.22 + 0.49 - 0.22 * grade - y * 0.0007;
    if grade > 1.2
        || above < 0.17 + 0.65 * grade
        || (above < 3.5 && grade * grade < 0.44 && v < 0.85)
        || y > 340.
        || v < (0.14 + grade * 0.37 + y * 0.0008).min(0.92)
        || (moist + 0.23 * hash(5.) > 0.66 && y < 235.)
    {
        return None;
    }
    let fade = ease((10. - dist) / 3.) * ease((dist - 0.8) / 0.7) * ease((16. - agl) / 6.);
    let size = fade * (0.68 + hash(4.) * 0.6);
    let wave = (p - WIND.normalize() * travel).dot(vec2(0.39, 0.23)).sin();
    let bend = land.prevailing() * (0.008 + wave * 0.005);
    let head = |k: f32| {
        let o = Vec2::from_angle(v * TAU + k * 2.4) * (0.09 + 0.021 * k) + bend;
        point(p, y) + point(o, 0.19 + 0.05 * k + o.dot(slope)) * size
    };
    Some(([0., 1., 2.].map(head), size))
}

pub fn draw(mesh: &mut Mesh, land: Range, viewer: Vec3, travel: f32, time: f32) {
    let agl = viewer.y - land.floor(viewer.xz());
    // Too high to make out an insect, or too cold for one to fly.
    if agl >= 16. || land.heat() < 0.12 {
        return;
    }
    let cell = (viewer.xz() / 2.).floor();
    for (x, z) in (-5..=5).flat_map(|z| (-5..=5).map(move |x| (x, z))) {
        let q = cell + vec2(x as f32, z as f32);
        let hash = |k: f32| land.scatter(q + vec2(37., 91.) * k);
        // Most plants stand unvisited.
        if hash(8.) > 0.3 {
            continue;
        }
        let Some((heads, size)) = blooms(land, q, viewer, agl, travel) else {
            continue;
        };
        // Each bee keeps its own time: a long visit, then a short crossing.
        let u = time / (4. + 5. * hash(9.)) + 7. * hash(10.);
        let n = u.floor() as usize;
        let (Some(&from), Some(&to)) = (heads.get(n % 3), heads.get((n + 1) % 3)) else {
            continue;
        };
        let t = ease((u.fract() - 0.72) / 0.28);
        let lift = (PI * t).sin();
        let crawl = Vec2::from_angle(time * 1.3 + TAU * hash(11.)) * 0.011;
        let at = from.lerp(to, t) + point(crawl, 0.012 + 0.07 * lift) * size;
        let ahead = (to - from).xz().normalize_or(Vec2::X);
        let (fore, side) = (point(ahead, 0.) * size, point(ahead.perp(), 0.) * size);
        mesh.oval(
            at - fore * 0.004,
            vec3(0.007, 0.006, 0.007) * size,
            tint(0x1c1712),
        );
        mesh.oval(at + fore * 0.005, Vec3::splat(0.005 * size), tint(0xe2a52c));
        // Wings lie folded on the bloom and blur only on the crossing.
        let beat = lift * (time * 190.).sin();
        for s in [-1., 1.] {
            let tip = at - fore * 0.012
                + side * (s * (0.004 + 0.011 * lift))
                + Vec3::Y * (size * (0.006 + 0.007 * beat));
            mesh.tri(
                at,
                at - fore * 0.004 + side * (s * 0.005),
                tip,
                tint(0xd9dee0),
                0.,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bees_keep_to_the_flower_heads_botany_draws() {
        let mut checked = 0;
        for seed in 0..8 {
            let land = Range::new(seed);
            let viewer = crate::summit::meadow(land).pos;
            let agl = viewer.y - land.floor(viewer.xz());
            let mut plants = Mesh::default();
            crate::botany::draw(&mut plants, land, viewer, 3.);
            let cell = (viewer.xz() / 2.).floor();
            for (x, z) in (-5..=5).flat_map(|z| (-5..=5).map(move |x| (x, z))) {
                let q = cell + vec2(x as f32, z as f32);
                let Some((heads, size)) = blooms(land, q, viewer, agl, 3.) else {
                    continue;
                };
                if size < 0.2 {
                    continue;
                }
                for head in heads {
                    let rooted = plants.0.iter().any(|v| {
                        let [x, y, z, ..] = *v;
                        vec3(x, y, z).distance(head) < 0.002
                    });
                    assert!(rooted, "seed {seed}: no flower under a bee at {head}");
                    checked += 1;
                }
            }
            let make = || {
                let mut m = Mesh::default();
                draw(&mut m, land, viewer, 3., 12.5);
                m.0
            };
            let bees = make();
            assert_eq!(bees, make());
            assert!(bees.iter().flatten().all(|n| n.is_finite()));
        }
        assert!(checked > 0, "no flowering site in any meadow");
    }
}
