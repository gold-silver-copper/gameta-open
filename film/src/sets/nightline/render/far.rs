//! A tile as it is seen from far off, cheaply: the ground's shape in
//! quads of `STEP` metres with the lamps' pools on it, the blocks (the
//! taller near, only the tallest further out) each as a box, with its
//! windows lit as near, and each lamp a point of light that stays a pixel or so wide however
//! far it is. A mountain tile is its land, dark against the sky's glow,
//! with the lamps of its road.

use super::mesh::{self, Mesh, Vertex};
use super::stream::{self, Built, CELLS, Level};
use crate::sets::nightline::buildings::Mass;
use crate::sets::nightline::city::{City, EXTENT};
use crate::sets::nightline::map::{Kind, Tile};
use glam::{DVec2, Vec3};
use std::sync::Arc;
use xpbd::DVec3;

/// The far ground's quads, metres a side.
const STEP: f64 = 64.0;
/// The blocks drawn far: at least this tall over their street.
const BLOCKS_LOW: f64 = 12.0;
const LIGHTS_LOW: f64 = 50.0;
/// How far a far light's square reaches from its vertex at the least,
/// radians: to a corner of the square `FAR_PIXEL` (`scene.wgsl`) across.
pub const PIXEL: f32 = 0.002;
/// How dark the far ground and land are.
const GROUND: f32 = 0.06;
const LAND: f32 = 0.012;

/// The far version of `tile` at `level`.
pub fn build(tile: Option<Arc<Tile>>, level: Level) -> Option<Built> {
    let tile = tile?;
    let city = &tile.city;
    let mut cells: Vec<Mesh> = (0..CELLS * CELLS).map(|_| Mesh::default()).collect();
    // Each cell's lower blocks (`Level::Blocks` only): drawn only nearer
    // the eye (`stream::DETAIL`).
    let mut detail: Vec<Mesh> = Vec::new();
    match tile.kind {
        Kind::City => {
            ground(&mut cells, |p| city.height(p.x, p.y), GROUND, Some(city));
            if level == Level::Blocks {
                detail = (0..CELLS * CELLS).map(|_| Mesh::default()).collect();
            }
            for m in city.masses.iter() {
                let tall = m.top - m.street;
                let into = if tall >= LIGHTS_LOW {
                    &mut cells
                } else if level == Level::Blocks && tall >= BLOCKS_LOW {
                    &mut detail
                } else {
                    continue;
                };
                if let Some(cell) = at(into, m.centre) {
                    mesh::mass(cell, &Mass { round: false, ..*m });
                }
            }
        }
        Kind::Mountain => {
            ground(&mut cells, |p| city.height(p.x, p.y), LAND, None);
        }
    }
    for l in &city.lamps {
        if let Some(cell) = at(&mut cells, DVec2::new(l.head.x, l.head.z)) {
            light(cell, l.head.as_vec3(), l.colour * 16.0, 0.5);
        }
    }
    Some(stream::gather(tile.key, cells, detail, level))
}

/// The mesh of the cell a tile-local point is in.
fn at(cells: &mut [Mesh], p: DVec2) -> Option<&mut Mesh> {
    let [cx, cz] = stream::cell_of(p);
    cells.get_mut(cz * CELLS + cx)
}

/// The ground in quads of `STEP`, its height from `height` (in the tile's
/// own coordinates), `albedo` dark, lit by `city`'s lamps where it has them
/// (each corner the mean of the light over the quad round it).
fn ground(cells: &mut [Mesh], height: impl Fn(DVec2) -> f64, albedo: f32, city: Option<&City>) {
    let n = (2.0 * EXTENT / STEP) as usize;
    let corner = |i: usize, j: usize| DVec2::new(i as f64, j as f64) * STEP - EXTENT;
    let vertex = |i: usize, j: usize| {
        let p = corner(i, j);
        let e = STEP * 0.5;
        let normal = DVec3::new(
            height(p - DVec2::X * e) - height(p + DVec2::X * e),
            2.0 * e,
            height(p - DVec2::Y * e) - height(p + DVec2::Y * e),
        )
        .normalize_or(DVec3::Y);
        let pos = DVec3::new(p.x, height(p), p.y);
        let light = city.map_or(Vec3::ZERO, |c| {
            let k = 8;
            let mut sum = Vec3::ZERO;
            for b in 0..k {
                for a in 0..k {
                    let q = p + (DVec2::new(a as f64, b as f64) / k as f64 - 0.5) * STEP;
                    sum += c.lamp_light(DVec3::new(q.x, c.height(q.x, q.y), q.y), DVec3::Y);
                }
            }
            sum / (k * k) as f32
        });
        mesh::plain(
            pos.as_vec3(),
            normal.as_vec3(),
            Vec3::splat(albedo),
            light,
            false,
        )
    };
    let side = n + 1;
    let corners: Vec<Vertex> = (0..side * side)
        .map(|k| vertex(k % side, k / side))
        .collect();
    for j in 0..n {
        for i in 0..n {
            let get = |i: usize, j: usize| corners.get(j * side + i).copied();
            let (Some(a), Some(b), Some(c), Some(d)) =
                (get(i, j), get(i, j + 1), get(i + 1, j + 1), get(i + 1, j))
            else {
                continue;
            };
            if let Some(m) = at(cells, corner(i, j) + STEP * 0.5) {
                m.quad([a, b, c, d]);
            }
        }
    }
}

/// A lamp seen from afar: a point of light `radius` across at its truest,
/// never less than a pixel or so wide (its light spread over what it covers).
pub fn light(mesh: &mut Mesh, at: Vec3, colour: Vec3, radius: f32) {
    let corner = |x: f32, y: f32| Vertex {
        pos: at.into(),
        normal: [0.0, 1.0, 0.0],
        light: colour.into(),
        a: [x, y, radius, 0.0],
        b: [mesh::FAR_LIGHT, 0.0, 0.0, 0.0],
        c: [0.0; 4],
    };
    mesh.quad([
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]);
}
