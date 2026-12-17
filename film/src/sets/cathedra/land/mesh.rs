//! The land as triangles: a cell's ground on the 2 m lattice (the very
//! surface `Land::height` reads), its cliffs as upright walls, its water
//! as sheets at the water's level, its bridges' decks; and the far land,
//! coarsely.

use super::cover::{self, Cover};
use super::{CELL, Crag, Land, Place, STEP, Sample, Surface, relief, tile_of};
use crate::sets::cathedra::geom::{Mesh, Vertex, mat};
use glam::{Vec2, Vec3};
use gpu::pack::snorm8;

/// Lattice squares along a cell's side.
const N: usize = (CELL / STEP) as usize;

/// A cell of the land.
#[derive(Default, Clone)]
pub struct CellMesh {
    /// Drawn and solid: the ground, the cliffs, the bridges' decks.
    pub ground: Mesh,
    /// Drawn only: the water's surface.
    pub water: Mesh,
}

/// A flat face, its corners counter-clockwise seen from its front.
fn face(mesh: &mut Mesh, pts: &[Vec3], kind: u8, tint: [u8; 3]) {
    let Some((&a, rest)) = pts.split_first() else {
        return;
    };
    let first = mesh.vertices.len() as u32;
    let normal = rest
        .iter()
        .zip(rest.iter().skip(1))
        .fold(Vec3::ZERO, |n, (&b, &c)| n + (b - a).cross(c - a))
        .normalize_or_zero();
    if normal == Vec3::ZERO {
        return;
    }
    mesh.vertices.extend(pts.iter().map(|p| Vertex {
        pos: p.to_array(),
        normal: [snorm8(normal.x), snorm8(normal.y), snorm8(normal.z), 0],
        uv: [p.x, p.z],
        mat: [kind, 0, 0, 0],
        tint: [tint[0], tint[1], tint[2], 255],
    }));
    for i in 1..pts.len() as u32 - 1 {
        mesh.indices.extend([first, first + i, first + i + 1]);
    }
}

/// What a cover is drawn as: its material and its colour over it.
pub fn paint(cover: Cover) -> (u8, [u8; 3]) {
    match cover {
        Cover::Sea | Cover::Lake | Cover::River => (mat::DIRT, [120, 112, 92]),
        Cover::Marsh => (mat::GRASS, [128, 150, 118]),
        Cover::Sand => (mat::DIRT, [232, 216, 170]),
        Cover::Meadow => (mat::GRASS, [255, 255, 255]),
        Cover::Field => (mat::GRASS, [214, 196, 122]),
        Cover::Forest => (mat::GRASS, [118, 150, 108]),
        Cover::Heath => (mat::GRASS, [176, 156, 132]),
        Cover::Rock => (mat::ROCK, [255, 255, 255]),
        Cover::Road => (mat::DIRT, [212, 196, 164]),
        Cover::Lane => (mat::DIRT, [255, 255, 255]),
        Cover::Yard => (mat::DIRT, [226, 214, 190]),
        Cover::Orchard => (mat::GRASS, [170, 200, 140]),
        Cover::Vineyard => (mat::GRASS, [190, 190, 120]),
    }
}

/// A field's strip at `p`: the open fields lie in blocks of strips 14 m
/// wide, each block's strips running one way or the other, each strip
/// under a crop, green, or ploughed.
fn field(seed: u64, p: Vec2) -> (u8, [u8; 3]) {
    const BLOCK: f32 = 168.0;
    const STRIP: f32 = 14.0;
    let b = (p / BLOCK).floor();
    let h = seed::cell(seed, 0xf1e1d, b.x as i32, b.y as i32);
    let across = if h & 1 == 0 { p.x } else { p.y };
    let strip = (across / STRIP).floor() as i32;
    match seed::cell(h, 0x5719, strip, 0) % 5 {
        0 | 1 => (mat::GRASS, [196, 176, 96]),
        2 | 3 => (mat::GRASS, [146, 176, 98]),
        _ => (mat::DIRT, [172, 136, 104]),
    }
}

fn same(a: Option<&Crag>, b: Option<&Crag>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.at == b.at,
        _ => false,
    }
}

pub fn cell(land: &Land, i: i32, j: i32) -> CellMesh {
    let min = Vec2::new(i as f32, j as f32) * CELL;
    let tile = tile_of(min + Vec2::splat(STEP));
    let (waters, works) = (land.waters(tile), land.works(tile));
    let sample = |p: Vec2, crag: Option<&Crag>| -> Sample {
        if tile_of(p) == tile {
            land.sample_in(&waters, &works, p, crag)
        } else {
            land.sample(p, crag)
        }
    };
    let point = |qi: usize, qj: usize| min + Vec2::new(qi as f32, qj as f32) * STEP;
    let w = N + 1;
    let grid: Vec<Sample> = (0..w * w)
        .map(|k| sample(point(k % w, k / w), None))
        .collect();
    // The crag each lattice square is on: one column and row beyond the
    // cell, for the walls along its far edges.
    let crags: Vec<Option<Crag>> = (0..w * w)
        .map(|k| land.crag(point(k % w, k / w) + Vec2::splat(STEP * 0.5)))
        .collect();
    let crag_of = |qi: usize, qj: usize| crags.get(qj * w + qi).and_then(Option::as_ref);
    // A lattice point's ground as the square on `crag` has it.
    let at = |qi: usize, qj: usize, crag: Option<&Crag>| -> Sample {
        match crag {
            Some(c) => sample(point(qi, qj), Some(c)),
            None => grid
                .get(qj * w + qi)
                .copied()
                .unwrap_or_else(|| sample(point(qi, qj), None)),
        }
    };
    let lift = |qi: usize, qj: usize, s: &Sample| {
        let p = point(qi, qj);
        Vec3::new(p.x, s.h, p.y)
    };

    let mut out = CellMesh::default();
    for qj in 0..N {
        for qi in 0..N {
            let crag = crag_of(qi, qj);
            let corners = [(qi, qj), (qi, qj + 1), (qi + 1, qj + 1), (qi + 1, qj)];
            let s = corners.map(|(a, b)| at(a, b, crag));
            let [p00, p01, p11, p10] = [
                lift(qi, qj, &s[0]),
                lift(qi, qj + 1, &s[1]),
                lift(qi + 1, qj + 1, &s[2]),
                lift(qi + 1, qj, &s[3]),
            ];
            // One sample stands for the square: its mean height, the
            // strongest of what its corners are made into, any water.
            let mut mid = s[0];
            mid.h = s.iter().map(|c| c.h).sum::<f32>() * 0.25;
            mid.level = s.iter().map(|c| c.level).fold(f32::NEG_INFINITY, f32::max);
            let rank = |x: Surface| match x {
                Surface::Road => 3,
                Surface::Lane => 2,
                Surface::Pad(_) => 1,
                Surface::Land => 0,
            };
            mid.surface = s
                .iter()
                .map(|c| c.surface)
                .max_by_key(|&x| rank(x))
                .unwrap_or(Surface::Land);
            let grade = (p11.y - p00.y).abs().max((p10.y - p01.y).abs())
                / (STEP * std::f32::consts::SQRT_2);
            let centre = point(qi, qj) + Vec2::splat(STEP * 0.5);
            let cover = cover::of(land, &works, centre, &mid, grade);
            // A town's ground is setts (its roads are earth).
            let (kind, tint) = match (cover, mid.surface) {
                (Cover::Yard, Surface::Pad(Place::City | Place::Town)) => (mat::PAVING, [255; 3]),
                (Cover::Field, _) => field(land.seed, centre),
                _ => paint(cover),
            };
            face(&mut out.ground, &[p00, p01, p11], kind, tint);
            face(&mut out.ground, &[p00, p11, p10], kind, tint);

            // Water over any corner: a sheet at the water's own level.
            if s.iter().any(|c| !c.dry()) {
                let level = |c: &Sample| if c.dry() { c.wet.shore } else { c.level };
                let most = s.iter().map(level).fold(f32::NEG_INFINITY, f32::max);
                let sheet = |p: Vec3, c: &Sample| {
                    p.with_y(if level(c).is_finite() { level(c) } else { most })
                };
                let [w00, w01, w11, w10] = [
                    sheet(p00, &s[0]),
                    sheet(p01, &s[1]),
                    sheet(p11, &s[2]),
                    sheet(p10, &s[3]),
                ];
                face(&mut out.water, &[w00, w01, w11], mat::WATER, [255; 3]);
                face(&mut out.water, &[w00, w11, w10], mat::WATER, [255; 3]);
            }

            // Where this square and the next are not on the same crag,
            // an upright wall joins them along their shared edge.
            for (other, edge) in [
                ((qi + 1, qj), [(qi + 1, qj), (qi + 1, qj + 1)]),
                ((qi, qj + 1), [(qi, qj + 1), (qi + 1, qj + 1)]),
            ] {
                let next = crag_of(other.0, other.1);
                if same(crag, next) {
                    continue;
                }
                let [(a0, a1), (b0, b1)] = edge.map(|(x, z)| {
                    let (here, there) = (at(x, z, crag), at(x, z, next));
                    (lift(x, z, &here), lift(x, z, &there))
                });
                if (a0.y - a1.y).abs().max((b0.y - b1.y).abs()) < 0.01 {
                    continue;
                }
                // It faces the lower side.
                let mut wall = [a0, b0, b1, a1];
                let out_of = Vec3::new(
                    (other.0 as f32 - qi as f32) * 1.0,
                    0.0,
                    (other.1 as f32 - qj as f32) * 1.0,
                );
                let towards = if a0.y + b0.y > a1.y + b1.y {
                    out_of
                } else {
                    -out_of
                };
                if (wall[1] - wall[0]).cross(wall[3] - wall[0]).dot(towards) < 0.0 {
                    wall.reverse();
                }
                let [q0, q1, q2, q3] = wall;
                face(&mut out.ground, &[q0, q1, q2], mat::ROCK, [255; 3]);
                face(&mut out.ground, &[q0, q2, q3], mat::ROCK, [255; 3]);
            }
        }
    }

    // The decks of the bridges whose middle is in this cell: a slab
    // along the road, its top at the road's level.
    for deck in &works.decks {
        let mid = deck
            .line
            .get(deck.line.len() / 2)
            .copied()
            .unwrap_or(Vec3::ZERO);
        let m = Vec2::new(mid.x, mid.z);
        if !(m.cmpge(min).all() && m.cmplt(min + Vec2::splat(CELL)).all()) {
            continue;
        }
        let thick = Vec3::Y * 0.5;
        for (&a, &b) in deck.line.iter().zip(deck.line.iter().skip(1)) {
            let along = (b - a).with_y(0.0).normalize_or_zero();
            let side = Vec3::new(-along.z, 0.0, along.x) * deck.half;
            let (al, ar, bl, br) = (a - side, a + side, b - side, b + side);
            let mut slab = |pts: [Vec3; 4], up: Vec3| {
                let mut pts = pts;
                if (pts[1] - pts[0]).cross(pts[2] - pts[0]).dot(up) < 0.0 {
                    pts.reverse();
                }
                let [q0, q1, q2, q3] = pts;
                face(&mut out.ground, &[q0, q1, q2], mat::STONE, [255; 3]);
                face(&mut out.ground, &[q0, q2, q3], mat::STONE, [255; 3]);
            };
            slab([al, ar, br, bl], Vec3::Y);
            slab(
                [al - thick, ar - thick, br - thick, bl - thick],
                Vec3::NEG_Y,
            );
            slab([al, bl, bl - thick, al - thick], -side);
            slab([ar, br, br - thick, ar - thick], side);
        }
    }
    out
}

/// The land from `min`, `n` by `n` squares of `step` metres: the ground
/// before anything is built on it, water drawn at its level.
pub fn far(land: &Land, min: Vec2, n: usize, step: f32) -> Mesh {
    let w = n + 1;
    let grid: Vec<(Vec3, bool)> = (0..w * w)
        .map(|k| {
            let p = min + Vec2::new((k % w) as f32, (k / w) as f32) * step;
            let (h, level, _) = land.ground0(p);
            (Vec3::new(p.x, h.max(level), p.y), level > h)
        })
        .collect();
    let mut mesh = Mesh::default();
    for qj in 0..n {
        for qi in 0..n {
            let get =
                |a: usize, b: usize| grid.get(b * w + a).copied().unwrap_or((Vec3::ZERO, false));
            let (c00, c01, c11, c10) = (
                get(qi, qj),
                get(qi, qj + 1),
                get(qi + 1, qj + 1),
                get(qi + 1, qj),
            );
            let wet = c00.1 && c01.1 && c11.1 && c10.1;
            let grade = (c11.0.y - c00.0.y).abs().max((c10.0.y - c01.0.y).abs()) / (step * 1.414);
            let (kind, tint) = if wet {
                (mat::WATER, [255; 3])
            } else if grade > 0.7 {
                (mat::ROCK, [255; 3])
            } else {
                (mat::GRASS, [255; 3])
            };
            face(&mut mesh, &[c00.0, c01.0, c11.0], kind, tint);
            face(&mut mesh, &[c00.0, c11.0, c10.0], kind, tint);
        }
    }
    mesh
}

pub fn skyline(land: &Land, at: Vec3, n: usize, from: f32) -> Vec<f32> {
    (0..n)
        .map(|k| {
            let dir = Vec2::from_angle(k as f32 / n.max(1) as f32 * std::f32::consts::TAU);
            let mut far = from;
            let mut best = f32::NEG_INFINITY;
            while far <= 6000.0 {
                let h =
                    relief::rough(land.seed, Vec2::new(at.x, at.z) + dir * far).max(relief::SEA);
                best = best.max((h - at.y) / far);
                far *= 1.18;
            }
            best
        })
        .collect()
}
