//! Terrain as squares of `fjell`'s quadtree: fine near the camera, coarser
//! out to the horizon, 32 x 32 quads each, built from `land`'s reshaped
//! heightfield on `work::Pool`.

use crate::sets::land::world::Terrain;
use fjell::chunks::Builds;
use glam::{Vec2, Vec3};
use std::sync::Arc;

pub use fjell::chunks::{Built, Key, N, Square, TREE_LEVELS, VERTS, Vertex, indices, select};

/// Builds of one chunk that may fail before its coarser square stands in.
const TRIES: u32 = 3;

pub fn build(t: &Terrain, key: Key) -> Built {
    let size = key.size();
    let step = size / N as f32;
    let o = key.origin();
    let w = N + 3;
    // the raw ground: under the sea it dips below the ice, which covers it
    let mut samples = Vec::with_capacity(w * w);
    for z in 0..w {
        for x in 0..w {
            let px = o.x + (x as f32 - 1.0) * step;
            let pz = o.y + (z as f32 - 1.0) * step;
            samples.push(t.sample(px, pz));
        }
    }
    let at = |x: usize, z: usize| samples.get(z * w + x).map_or(0.0, |s| s.h);
    let mut vertices = Vec::with_capacity(VERTS);
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for z in 0..=N {
        for x in 0..=N {
            let (gx, gz) = (x + 1, z + 1);
            let y = at(gx, gz);
            let nx = at(gx - 1, gz) - at(gx + 1, gz);
            let nz = at(gx, gz - 1) - at(gx, gz + 1);
            let normal = Vec3::new(nx, 2.0 * step, nz).normalize_or(Vec3::Y);
            let px = o.x + x as f32 * step;
            let pz = o.y + z as f32 * step;
            let Some(sample) = samples.get(gz * w + gx) else {
                continue;
            };
            let s = t.surface_of(px, pz, sample, normal);
            let pos = Vec3::new(px, y, pz);
            min = min.min(pos);
            max = max.max(pos);
            vertices.push(Vertex {
                pos: pos.to_array(),
                normal: normal.to_array(),
                snow: s.snow,
                ice: s.ice,
                scree: s.scree,
                forest: t.growth(px, pz, sample, normal).forest,
                powder: s.powder,
            });
        }
    }
    let skirt = (step * 3.0).max(6.0);
    let grid_at = |x: usize, z: usize, vs: &Vec<Vertex>| vs.get(z * (N + 1) + x).copied();
    let sides: [fn(usize) -> (usize, usize); 4] =
        [|k| (k, 0), |k| (N, k), |k| (N - k, N), |k| (0, N - k)];
    for side in sides {
        for k in 0..=N {
            let (x, z) = side(k);
            if let Some(mut v) = grid_at(x, z, &vertices) {
                v.pos[1] -= skirt;
                vertices.push(v);
            }
        }
    }
    min.y -= skirt;
    let mut trees = Vec::new();
    if key.level <= TREE_LEVELS {
        t.trees_in(o, o + Vec2::splat(size), &mut trees);
    }
    Built {
        key,
        vertices,
        trees,
        min,
        max,
    }
}

/// Builds chunks on the process's pool, nearest first.
pub struct Builder {
    builds: Builds<Key, Built>,
}

impl Builder {
    pub fn new(terrain: Terrain, threads: usize) -> Builder {
        let terrain = Arc::new(terrain);
        Builder {
            builds: Builds::new(
                work::Pool::new(
                    "land chunks",
                    threads.max(1),
                    work::Budget::process(),
                    move |k: &Key| build(&terrain, *k),
                ),
                TRIES,
            ),
        }
    }

    /// Asks for the chunks in `want` (nearest first) that are not `had`
    /// (drawn or on their way to the GPU), in place of what was still waiting.
    pub fn request(&mut self, want: &[Key], had: impl Fn(Key) -> bool) {
        self.builds.ask(want.iter().copied().filter(|k| !had(*k)));
    }

    /// A chunk built that could not be drawn counts as a failed build: asked
    /// for again until it has failed `TRIES` times, then said once.
    pub fn failed(&mut self, key: Key) {
        if self.builds.failed(key) {
            eprintln!(
                "land: chunk {key:?} failed to build {TRIES} times; coarser ground stands in"
            );
        }
    }

    /// Chunks finished since the last call.
    pub fn finished(&mut self) -> Vec<Built> {
        let taken = self.builds.take();
        for key in taken.given_up {
            eprintln!(
                "land: chunk {key:?} failed to build {TRIES} times; coarser ground stands in"
            );
        }
        taken.built.into_iter().map(|(_, b)| b).collect()
    }
}
