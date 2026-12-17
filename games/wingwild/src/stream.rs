//! The surveyed reach: a fixed 4 m patch over its 256 m block, stitched to
//! the ring edges actually emitted around it, and the water clipped by
//! signed depth on the same triangles with local channel hydraulics.
#[path = "hydraulics.rs"]
mod hydraulics;

use crate::range::{Range, point};
use crate::watershed::Reach;
use glam::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};

const SIDE: f32 = 256.;
const STEP: f32 = 4.;
const CELLS: usize = 64;
/// Samples per row: the patch's vertices plus a border for normals.
const W: usize = CELLS + 3;

type Vertex = [f32; 7];

fn pos(v: &Vertex) -> Vec3 {
    let [x, y, z, ..] = *v;
    vec3(x, y, z)
}

/// Whether a ring vertex lies in the closed block square.
pub fn inside(block: Vec2, v: &Vertex) -> bool {
    let q = pos(v).xz() - block;
    q.min_element() >= 0. && q.max_element() <= SIDE
}

/// Whether a ring vertex lies on the block's perimeter.
pub fn rim(block: Vec2, v: &Vertex) -> bool {
    let q = pos(v).xz() - block;
    inside(block, v) && (q.min_element() == 0. || q.max_element() == SIDE)
}

/// Emit the patch. `seams` are the ring edges lying on the block's rim.
pub fn patch(out: &mut Vec<Vertex>, land: Range, reach: Reach, seams: &[[Vertex; 2]]) {
    let o = reach.block;
    let at = |i: usize, j: usize| o + (vec2(i as f32, j as f32) - 1.) * STEP;
    let wet: Vec<(f32, f32)> = (0..W * W)
        .map(|k| {
            let s = land.surface(at(k % W, k / W));
            (s.bed, s.water_y)
        })
        .collect();
    let height = |i: usize, j: usize| point(at(i, j), wet.get(j * W + i).map_or(0., |v| v.0));
    let ground: Vec<Vertex> = (0..(CELLS + 1).pow(2))
        .map(|k| {
            let (i, j) = (k % (CELLS + 1) + 1, k / (CELLS + 1) + 1);
            let p = height(i, j);
            let normal = (height(i, j + 1) - height(i, j - 1))
                .cross(height(i + 1, j) - height(i - 1, j))
                .normalize_or(Vec3::Y);
            [p.x, p.y, p.z, normal.x, normal.y, normal.z, 1.]
        })
        .collect();
    let g = |i: usize, j: usize| ground.get(j * (CELLS + 1) + i).copied();
    let dir = (reach.mouth - reach.source).normalize_or_zero();
    let flow = hydraulics::velocity_grid(&wet, W, CELLS, STEP, dir);
    let corner = |i: usize, j: usize| {
        let &(bed, w) = wet.get((j + 1) * W + i + 1)?;
        let vel = flow.get(j * (CELLS + 1) + i).copied().unwrap_or(Vec2::ZERO);
        Some((at(i + 1, j + 1), w, w - bed, vel))
    };
    let water = |&(p, w, d, v): &(Vec2, f32, f32, Vec2)| [p.x, w, p.y, v.x, v.y, d.max(0.), 7.];
    let mut poly = Vec::with_capacity(4);
    for j in 0..CELLS {
        for i in 0..CELLS {
            if let (Some(a), Some(b), Some(c), Some(d)) =
                (g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1))
            {
                out.extend([a, b, c, a, c, d]);
            }
            let (Some(a), Some(b), Some(c), Some(d)) = (
                corner(i, j),
                corner(i + 1, j),
                corner(i + 1, j + 1),
                corner(i, j + 1),
            ) else {
                continue;
            };
            for tri in [[a, b, c], [a, c, d]] {
                // The lake plane already covers zero-level water.
                if tri.iter().all(|t| t.1 <= 0.) || tri.iter().all(|t| t.2 <= 0.) {
                    continue;
                }
                poly.clear();
                for (p, q) in tri.iter().zip(tri.iter().cycle().skip(1)) {
                    if p.2 > 0. {
                        poly.push(*p);
                    }
                    if (p.2 > 0.) != (q.2 > 0.) {
                        let t = p.2 / (p.2 - q.2);
                        poly.push((
                            p.0.lerp(q.0, t),
                            p.1 + (q.1 - p.1) * t,
                            0.,
                            p.3.lerp(q.3, t) * 0.15,
                        ));
                    }
                }
                if let Some((first, rest)) = poly.split_first() {
                    for pair in rest.windows(2) {
                        if let [b, c] = pair {
                            out.extend([water(first), water(b), water(c)]);
                        }
                    }
                }
            }
        }
    }
    // Preserve the surveyed shoreline. Bridge the gap at the finer of
    // the two spacings, even where the ring collapses alternate vertices.
    let line = |p: Vec2| {
        let f = (p - o) / STEP;
        let c = f.floor().clamp(Vec2::ZERO, Vec2::splat(CELLS as f32 - 1.));
        let t = f - c;
        let h = |di, dj| g(c.x as usize + di, c.y as usize + dj).map_or(0., |v| pos(&v).y);
        let (n, s) = (
            h(0, 0) + (h(1, 0) - h(0, 0)) * t.x,
            h(0, 1) + (h(1, 1) - h(0, 1)) * t.x,
        );
        n + (s - n) * t.y
    };
    for [a, b] in seams {
        let length = pos(a).xz().distance(pos(b).xz());
        let steps = ((length / STEP) as usize).max(1);
        let pair = |i: usize| {
            let t = i as f32 / steps as f32;
            let p = pos(a).lerp(pos(b), t);
            let [_, _, _, nx, ny, nz, mat] = *a;
            let ring = [p.x, p.y, p.z, nx, ny, nz, mat];
            let patch = [p.x, line(p.xz()), p.z, nx, ny, nz, mat];
            (ring, patch)
        };
        let mut prev = pair(0);
        for i in 1..=steps {
            let next = pair(i);
            if prev.0 != prev.1 || next.0 != next.1 {
                out.extend([prev.0, next.0, next.1, prev.0, next.1, prev.1]);
            }
            prev = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surveyed_stream_patch_emits_bounded_downstream_flow_and_depth() {
        for seed in 47..=49 {
            let base = Range::new(seed);
            let launch = crate::summit::perched(base).pos.xz();
            let land = base.survey(launch);
            let reach = land.reach.expect("viable reach");
            let dir = (reach.mouth - reach.source).normalize();
            let mut first = Vec::new();
            let mut second = Vec::new();
            patch(&mut first, land, reach, &[]);
            patch(&mut second, land, reach, &[]);
            assert_eq!(first, second);
            assert!(first.len().is_multiple_of(3));
            let mut water_verts = 0usize;
            let mut max_speed = 0f32;
            let mut max_depth = 0f32;
            for &[x, y, z, vx, vz, depth, mat] in &first {
                assert!(x.is_finite() && y.is_finite() && z.is_finite());
                assert!(vx.is_finite() && vz.is_finite() && depth.is_finite());
                if mat == 7. {
                    water_verts += 1;
                    let vel = vec2(vx, vz);
                    let speed = vel.length();
                    assert!(
                        depth >= 0. && speed <= 1.66,
                        "seed {seed}: d={depth} v={vel:?}"
                    );
                    assert!(
                        vel.dot(dir) >= -1e-4,
                        "upstream flow on seed {seed}: vel={vel:?} dir={dir:?}"
                    );
                    max_speed = max_speed.max(speed);
                    max_depth = max_depth.max(depth);
                }
            }
            assert!(water_verts > 0 && max_speed > 0.2 && max_depth > 0.4);
        }
    }

    #[test]
    fn surveyed_stream_rim_and_seam_stitching_are_finite() {
        let base = Range::new(47);
        let launch = crate::summit::perched(base).pos.xz();
        let land = base.survey(launch);
        let reach = land.reach.expect("viable reach");
        let a = [reach.block.x, 12., reach.block.y, 0., 1., 0., 1.];
        let b = [reach.block.x + 16., 14., reach.block.y, 0., 1., 0., 1.];
        assert!(inside(reach.block, &a) && rim(reach.block, &a));
        assert!(inside(reach.block, &b) && rim(reach.block, &b));
        let mut out = Vec::new();
        patch(&mut out, land, reach, &[[a, b]]);
        assert!(!out.is_empty() && out.len().is_multiple_of(3));
        assert!(out.iter().flatten().all(|v| v.is_finite()));
    }
}
