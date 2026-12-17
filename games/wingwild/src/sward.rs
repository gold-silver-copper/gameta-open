//! Multiscale sward: world-anchored, jittered clumps of blades in three
//! layers that thin softly with distance, rooted on the terrain's own
//! triangles and shaded under the real tree crowns.
use crate::plumage::{Mesh, tint};
use crate::range::{Range, TREE_CELL, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use std::f32::consts::TAU;

/// Ground samples reach this many metres either side of the viewer.
const HALF: i32 = 18;
const SIDE: i32 = 2 * HALF + 1;
// Per-axis scan bounds are ceil(2 * outer / spacing) + 2. Even a
// fully dense square emits <190k vertices; never truncate one side.
/// Spacing, inner edge and band, outer edge and band, segments, most blades.
const LAYERS: [(f32, f32, f32, f32, f32, i32, f32); 3] = [
    (0.19, -1., 1., 3.5, 0.7, 3, 4.),
    (0.4, 2.8, 0.7, 9.5, 1.5, 2, 3.),
    (0.75, 8., 1.5, 17., 5., 1, 4.),
];

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Bed and water level on the integer lattice the terrain mesh is built on.
struct Ground(Vec2, Vec<(f32, f32)>, Range);
impl Ground {
    fn at(&self, q: Vec2) -> Option<(f32, f32)> {
        let i = (q - self.0).as_ivec2();
        let inside = i.min_element() >= 0 && i.max_element() < SIDE;
        inside
            .then(|| self.1.get((i.y * SIDE + i.x) as usize).copied())
            .flatten()
    }
    /// Height, nearby water and slope on the mesh's own q..q+1 diagonal split.
    fn sample(&self, p: Vec2) -> Option<(f32, f32, Vec2)> {
        if self
            .2
            .reach
            .is_some_and(|r| (-1. ..0.).contains(&r.edge(p)))
        {
            let (y, slope) = crate::botany::soil(self.2, p);
            return Some((y, 0., slope));
        }
        let (q, f) = (p.floor(), p - p.floor());
        let ((a, wa), (c, wc)) = (self.at(q)?, self.at(q + Vec2::ONE)?);
        let (slope, wb) = if f.x > f.y {
            let (b, wb) = self.at(q + Vec2::X)?;
            (vec2(b - a, c - b), wb)
        } else {
            let (d, wd) = self.at(q + Vec2::Y)?;
            (vec2(c - d, d - a), wd)
        };
        Some((a + f.dot(slope), wa.max(wb).max(wc), slope))
    }
}

pub fn draw(mesh: &mut Mesh, land: Range, viewer: Vec3) {
    let eye = viewer.xz();
    let agl = viewer.y - land.floor(eye);
    let district = crate::climate::at(land, eye);
    let tree_line = district.map_or(225., |c| 185. + 415. * c.warmth);
    if agl >= 18. || viewer.y > tree_line + 125. {
        return;
    }
    let origin = eye.floor() - HALF as f32;
    let lattice = |i: i32| land.lattice(origin + vec2((i % SIDE) as f32, (i / SIDE) as f32));
    let beds = (0..SIDE * SIDE).map(lattice).map(|s| (s.bed, s.water_y));
    let ground = Ground(origin, beds.collect(), land);
    let cell = (eye / TREE_CELL).floor();
    let trees: Vec<(Vec2, f32)> = (0..49)
        .filter_map(|i| land.tree(cell + vec2((i % 7 - 3) as f32, (i / 7 - 3) as f32)))
        .map(|t| (t.base.xz(), t.height))
        .filter(|(b, h)| b.distance(eye) < 17.6 + 0.3 * h)
        .collect();
    // Body, wet, dry or silvered, tip; then a height scale per biome.
    let (palette, tall) = if let Some(c) = district {
        (
            [0x78833f, 0x345b3a, 0xb9a663, 0xd9ce8b],
            (0.64 + 0.46 * c.rain) * (1. - 0.65 * ease((viewer.y - 170.) / 230.)),
        )
    } else {
        match land.seed % 3 {
            0 => ([0x3f8a52, 0x2b6a4c, 0xa8c4ae, 0xd2e2cc], 1.05),
            1 => ([0x927048, 0x885770, 0xb09256, 0xd3b686], 0.7),
            _ => ([0x6e7f35, 0x3f5c2e, 0xc2aa62, 0xd8c47c], 0.85),
        }
    };
    let [mut body, wet, dry, tip] = palette.map(tint);
    let moisture = district.map_or(0., |c| c.rain - 0.5);
    body = body.lerp(
        if moisture > 0. {
            tint(0x33714a)
        } else {
            tint(0xe2b264)
        },
        moisture.abs() * 1.8,
    );
    let (wind, aloft) = (WIND.normalize(), ease((18. - agl) / 8.));
    for (layer, (s, a, fa, b, fb, segs, most)) in LAYERS.into_iter().enumerate() {
        let (lo, hi) = (
            ((eye - b) / s).floor().as_ivec2(),
            ((eye + b) / s).ceil().as_ivec2(),
        );
        for (x, z) in (lo.y..=hi.y).flat_map(|z| (lo.x..=hi.x).map(move |x| (x, z))) {
            let key = vec2(
                x as f32 + 7919. * layer as f32,
                z as f32 - 6301. * layer as f32,
            );
            let h = |k: f32| land.scatter(key + vec2(k * 1009., k * -2003.));
            let p = (vec2(x as f32, z as f32) + vec2(h(0.), h(1.))) * s;
            let d = p.distance(eye);
            if d <= a || d >= b {
                continue;
            }
            let weight = ease((d - a) / fa) * (1. - ease((d - b + fb) / fb));
            let dry_land = |&(y, w, _): &(f32, f32, Vec2)| y - w >= 0.15 && y >= 0.25;
            let Some((y, _, slope)) = ground.sample(p).filter(dry_land) else {
                continue;
            };
            let (shade, trunk) = trees.iter().fold((0f32, false), |(sh, tr), (t, th)| {
                let r = p.distance(*t);
                (
                    sh.max(1. - ease((r - 0.5) / (0.28 * th))),
                    tr || r < 0.022 * th + 0.12,
                )
            });
            let grade = slope.length();
            let moist = 0.49 + 0.55 * moisture + 0.22 * (p.x * 0.17 + (p.y * 0.083).sin()).cos()
                - 0.22 * grade
                - 0.0007 * y
                + 0.18 * (land.noise(p * 0.05) - 0.5);
            let patch = land.noise(p * 0.21 + 31.);
            let tuft = land.noise(p * 0.83 - 17.);
            let dens = (0.6 + 0.9 * (patch - 0.5) + 0.5 * (tuft - 0.5) + 0.35 * (moist - 0.45))
                .clamp(0.3, 1.)
                * (1. - ease((y - tree_line) / 70.))
                * (1. - ease((grade - 0.7) / 0.6))
                * (1. - 0.55 * shade);
            // Thin by a fixed per-site threshold and shrink to nothing at
            // it, so a moving viewer never pops a whole blade in or out.
            let live = weight * dens - h(2.);
            if trunk || live <= 0. {
                continue;
            }
            let grow = (live * 4.).min(1.) * aloft * ease((d - 0.08) / 0.29) * (1. - 0.45 * shade);
            let sere = ease((0.42 - moist) / 0.3).max(0.7 * ease((patch - 0.62) / 0.25));
            let col = body.lerp(wet, ease((moist - 0.5) / 0.3)).lerp(dry, sere);
            let col = col.lerp(tint(0x5c4630), 0.55 * shade) * (1. - 0.3 * shade);
            // Keep blades below the sight line of a bird on the ground.
            let cap = 0.04 + 0.36 * agl.max(0.) + 0.11 * d;
            let stand = (0.115 + 0.33 * patch + 0.10 * moist) * tall;
            let blades = ((1. + dens * (most - 1.) + h(3.)) as usize).min(most as usize);
            for j in 0..blades {
                let n = h(4. + j as f32);
                let r = |k: f32| (n * k).fract();
                let root = p + Vec2::from_angle(r(1.) * TAU) * (s * 0.4 * r(7.3).sqrt());
                let height = (stand * (0.45 + 0.9 * r(13.7))).min(cap) * grow;
                let found = ground
                    .sample(root)
                    .filter(|g| height >= 0.01 && dry_land(g));
                let Some((ry, _, grade)) = found else {
                    continue;
                };
                let v = (Vec2::from_angle(r(31.9) * TAU) + wind * 0.6).normalize_or(wind);
                let lean = 0.12 + 0.6 * r(71.3);
                let width = (0.006 + 0.018 * s) * (0.7 + 0.6 * r(97.1)) * grow.sqrt().max(0.5);
                let light = (0.8 + 0.38 * r(151.7)) * (0.9 + 0.1 * v.y);
                let blade = col.lerp(dry, ((r(211.3) - 0.6) * 0.9).max(0.)) * light;
                let base = point(root, ry - 0.007);
                // Segments crowd toward the tip, where the blade curls.
                let along = |k: i32| 1. - (1. - k as f32 / segs as f32).powf(1.3);
                for k in 0..segs {
                    let (t0, t1) = (along(k), along(k + 1));
                    let quad = [
                        (t0, -1.),
                        (t0, 1.),
                        (t1, 1.),
                        (t0, -1.),
                        (t1, 1.),
                        (t1, -1.),
                    ];
                    for (t, side) in quad.into_iter().take(if k + 1 < segs { 6 } else { 3 }) {
                        let edge = v.perp() * (side * width * (1. - t).sqrt());
                        let rise = height * t * (1. - 0.3 * lean * t);
                        let q = base
                            + point(v * (lean * height * t * t) + edge, rise + edge.dot(grade));
                        let c = blade.lerp(tip, 0.35 * t * t) * (0.48 + 0.66 * t);
                        mesh.0.push([q.x, q.y, q.z, c.x, c.y, c.z, 9. + 0.5 * t]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_is_finite_bounded_and_repeatable_at_the_bank_and_meadow() {
        let land = Range::new(47);
        let surveyed = land.survey(crate::summit::perched(land).pos.xz());
        let stream = surveyed.reach.expect("surveyed reach");
        for (r, eye) in [
            (land, crate::summit::meadow(land).pos),
            (
                surveyed,
                point(stream.mouth, surveyed.floor(stream.mouth) + 1.),
            ),
        ] {
            let make = || {
                let mut m = Mesh::default();
                draw(&mut m, r, eye);
                m.0
            };
            let vertices = make();
            assert_eq!(vertices, make());
            assert!(vertices.len() < 190_000);
            assert!(vertices.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
