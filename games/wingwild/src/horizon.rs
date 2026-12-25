//! Vale only. Keep the hidden 4x4 core resident too: on a snap the
//! outgoing side of the moving mesh immediately uncovers complete blocks.
use crate::plumage::{BLOCK, Mesh, block_anchor};
use crate::range::Range;
use glam::{IVec2, Mat4, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use gpu::wgpu::{BufferUsages, IndexFormat, RenderPass};
use gpu::{Dynamic, Gpu};
use std::collections::HashMap;

// A three-level clipmap. Every patch is 20 cells across. The outer two
// annuli have a hole exactly the size of the preceding square. The last
// reaches 164 km, so even 2.5 tiles of camera drift on each axis leave
// the whole 128 km visibility disc covered while its successor streams.
const SNAP: f32 = 4. * BLOCK;
const REACH: f32 = 128_000.;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Tile {
    corner: IVec2,
    scale: u8,
    // Only the exposed edges of a ring meet coarser neighbours. Include
    // this in the cache key: today's edge may be tomorrow's interior.
    seam: IVec2,
}

fn tiles(anchor: Vec2) -> impl Iterator<Item = Tile> {
    [1_u8, 2, 4].into_iter().flat_map(move |scale| {
        let span = BLOCK * f32::from(scale);
        (-8..8).flat_map(move |z| {
            (-8..8).filter_map(move |x| {
                if scale > 1 && (-4..4).contains(&x) && (-4..4).contains(&z) {
                    return None;
                }
                let corner = anchor + vec2(x as f32, z as f32) * span;
                let nearest = anchor.clamp(corner, corner + span);
                if nearest.distance_squared(anchor) > (REACH + SNAP).powi(2) {
                    return None;
                }
                let edge = |i| match i {
                    -8 => -1,
                    7 => 1,
                    _ => 0,
                };
                Some(Tile {
                    corner: corner.as_ivec2(),
                    scale,
                    seam: IVec2::new(edge(x), edge(z)),
                })
            })
        })
    })
}
const BUDGET: usize = 1024 * 1024;

struct Bounds {
    center: Vec3,
    half: Vec3,
}

struct Block {
    tile: Tile,
    active: bool,
    bounds: Bounds,
    count: u32,
    data: Dynamic,
    indices: Dynamic,
}

struct Upload {
    block: Block,
    words: Vec<u32>,
    indices: Vec<u32>,
}

// Use the full vertex as key: a water vertex above the bed, or a crease
// with two normals, must not be welded. Regular blocks shrink from 2400
// vertices to 441. The two streams need a buffer each: WebGL never lets one
// that held indices be read as vertices.
fn build(r: Range, tile: Tile) -> Upload {
    let mut mesh = Mesh::default();
    mesh.outer_block(r, tile.corner.as_vec2(), tile.scale, tile.seam);
    let mut unique = HashMap::new();
    let mut words = Vec::new();
    let mut indices = Vec::with_capacity(mesh.0.len());
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.0 {
        let key = vertex.map(f32::to_bits);
        let index = unique.entry(key).or_insert_with(|| {
            let [x, y, z, ..] = vertex;
            let p = vec3(x, y, z);
            low = low.min(p);
            high = high.max(p);
            let index = (words.len() / 7) as u32;
            words.extend(key);
            index
        });
        indices.push(*index);
    }
    // Conservative for the curved projection and its reflected image.
    // At 128 km the horizon falls about 1.29 km below the tangent plane.
    let block = Block {
        tile,
        active: false,
        bounds: Bounds {
            center: (low + high) * 0.5,
            half: (high - low) * 0.5 + vec3(1., 2200., 1.),
        },
        count: indices.len() as u32,
        data: Dynamic::new("ridge", BufferUsages::VERTEX),
        indices: Dynamic::new("ridge indices", BufferUsages::INDEX),
    };
    Upload {
        block,
        words,
        indices,
    }
}

impl Bounds {
    // Support point of the box along each inward clip plane. In particular
    // the sun uses ordinary depth while the eye uses reversed depth. Both
    // have the same WebGPU clip volume: -w..w in xy, 0..w in z.
    fn visible(&self, clip: Mat4) -> bool {
        let t = clip.transpose();
        let (x, y, z, w) = (t.x_axis, t.y_axis, t.z_axis, t.w_axis);
        [w + x, w - x, w + y, w - y, z, w - z]
            .into_iter()
            .all(|plane| {
                plane.dot(self.center.extend(1.)) + plane.truncate().abs().dot(self.half) >= 0.
            })
    }
}

// The moving Vale mesh and swell grid share this layout. Keep the order
// within each cell (including the provoking vertex of mixed cover faces).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Part {
    Forest,
    Ground,
    Water,
    Spray,
    Bed,
    Sky,
}

struct Cell {
    low: Vec3,
    high: Vec3,
    indices: Vec<u32>,
}

struct Batch {
    part: Part,
    bounds: Bounds,
    indices: std::ops::Range<u32>,
}

pub(super) struct Land {
    data: Dynamic,
    indices: Dynamic,
    batches: Vec<Batch>,
}

// Direct mapped, not a growing hash table per vertex. A collision only
// costs reuse: require all seven words, including colour and shed rank.
fn index(words: &mut Vec<u32>, cache: &mut [([u32; 7], u32)], v: [f32; 7]) -> u32 {
    let key @ [x, y, z, ..] = v.map(f32::to_bits);
    let h = (x ^ y.rotate_left(11) ^ z.rotate_left(22)).wrapping_mul(0x9e37_79b9);
    let next = (words.len() / 7) as u32;
    if let Some((old, i)) = cache.get_mut((h >> 20) as usize) {
        if *i != u32::MAX && *old == key {
            return *i;
        }
        (*old, *i) = (key, next);
    }
    words.extend(key);
    next
}

impl Land {
    pub(super) fn new() -> Self {
        Self {
            data: Dynamic::new("watershed", BufferUsages::VERTEX),
            indices: Dynamic::new("watershed indices", BufferUsages::INDEX),
            batches: Vec::new(),
        }
    }

    pub(super) fn upload(gpu: &Gpu, mesh: Mesh, center: Option<Vec2>) -> Self {
        let mut land = Self::new();
        let Some(center) = center else {
            land.data.write(gpu, bytemuck::cast_slice(&mesh.0));
            return land;
        };
        let (words, indices) = land.pack(mesh, center);
        land.data.write(gpu, bytemuck::cast_slice(&words));
        land.indices.write(gpu, bytemuck::cast_slice(&indices));
        land
    }

    // The vertices, seven words each, and the indices into them.
    fn pack(&mut self, mesh: Mesh, center: Vec2) -> (Vec<u32>, Vec<u32>) {
        let mut cells = HashMap::new();
        let mut cache = vec![([0; 7], u32::MAX); 4096];
        let mut words = Vec::with_capacity(mesh.0.len() * 7);
        let mut indices = Vec::with_capacity(mesh.0.len());
        for &[a, b, c] in mesh.0.as_chunks::<3>().0 {
            let [x, y, z, .., mat] = a;
            let [_, by, ..] = b;
            let [_, cy, ..] = c;
            let part = if (1. ..2.).contains(&mat) {
                if y.max(by).max(cy) < -0.05 {
                    Part::Bed
                } else {
                    Part::Ground
                }
            } else if mat == 2. || mat == 7. {
                Part::Water
            } else if mat == 3. {
                Part::Sky
            } else if mat == 8.75 {
                Part::Spray
            } else {
                Part::Forest
            };
            // Coarsen outwards around the installed snap, not the live eye.
            // The first corner chooses a bucket; all three determine its box.
            let delta = vec2(x, z) - center;
            let edge = delta.abs().max_element();
            let width = [24, 72, 216, 648, 2048]
                .into_iter()
                .find(|&w| edge < 6. * w as f32)
                .unwrap_or(8192);
            let tile = (delta / width as f32).floor().as_ivec2();
            let key = (part, width, tile.y, tile.x);
            let cell = cells.entry(key).or_insert_with(|| Cell {
                low: vec3(x, y, z),
                high: vec3(x, y, z),
                indices: Vec::new(),
            });
            for v @ [x, y, z, ..] in [a, b, c] {
                let p = vec3(x, y, z);
                cell.low = cell.low.min(p);
                cell.high = cell.high.max(p);
                cell.indices.push(index(&mut words, &mut cache, v));
            }
        }
        drop(mesh);
        let mut cells: Vec<_> = cells.into_iter().collect();
        cells.sort_unstable_by_key(|&(key, _)| key);
        let mut start = 0;
        for ((part, ..), cell) in cells {
            let end = start + cell.indices.len() as u32;
            // Four metres includes all three wave amplitudes (2.36 m),
            // canopy gusts and rounding. Ballistic spray bypasses the test.
            // Include the projected curvature in both directions (mirror
            // and eye). Allow for a late moving mesh and the camera boom.
            let outer = (cell.low.xz() - center)
                .abs()
                .max((cell.high.xz() - center).abs());
            let sag = (outer.length() + 256.).powi(2) / 12_742_000.;
            self.batches.push(Batch {
                part,
                bounds: Bounds {
                    center: (cell.low + cell.high) * 0.5,
                    half: (cell.high - cell.low) * 0.5 + vec3(4., 4. + sag, 4.),
                },
                indices: start..end,
            });
            indices.extend(cell.indices);
            start = end;
        }
        (words, indices)
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, clip: Mat4, show: impl Fn(Part) -> bool) {
        let Some(buffer) = self.data.buffer() else {
            return;
        };
        pass.set_vertex_buffer(0, buffer.slice(..));
        let Some(indices) = self.indices.buffer() else {
            pass.draw(0..(self.data.len() / 28) as u32, 0..1);
            return;
        };
        pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
        // Merge adjacent surviving cells. No frame allocations or sorting.
        let mut run = 0..0;
        for b in &self.batches {
            if !show(b.part) || (b.part != Part::Spray && !b.bounds.visible(clip)) {
                continue;
            }
            if run.end != b.indices.start {
                if !run.is_empty() {
                    pass.draw_indexed(run, 0, 0..1);
                }
                run = b.indices.clone();
            } else {
                run.end = b.indices.end;
            }
        }
        if !run.is_empty() {
            pass.draw_indexed(run, 0, 0..1);
        }
    }
}

fn distance(corner: Vec2, anchor: Vec2) -> f32 {
    (corner + BLOCK * 0.5 - anchor).abs().max_element()
}

#[derive(Default)]
pub(super) struct Cache {
    anchor: Option<Vec2>,
    resident: Option<Vec2>,
    blocks: Vec<Block>,
    pending: Option<Vec2>,
    skyline: Option<work::Pool<Tile, Upload>>,
    uploads: Vec<Upload>,
}

impl Cache {
    // Track the bird even if the fine mesh falls behind. Keep the previous
    // square intact until every replacement block is on the GPU.
    pub(super) fn target(&mut self, r: Range, center: Vec2) {
        if r.vale.is_none()
            || self.pending.is_some()
            || self
                .resident
                .is_some_and(|p| (center - p).abs().max_element() < SNAP * 0.625)
        {
            return;
        }
        let anchor = (center / SNAP).round() * SNAP;
        let cached: std::collections::HashSet<_> = self.blocks.iter().map(|b| b.tile).collect();
        let missing = tiles(anchor).filter(|tile| !cached.contains(tile));
        let skyline = self.skyline.get_or_insert_with(|| {
            work::Pool::new("skyline", 1, work::Budget::process(), move |key: &Tile| {
                build(r, *key)
            })
        });
        skyline.ask(missing);
        self.pending = Some(anchor);
    }

    pub(super) fn upload(
        &mut self,
        gpu: &Gpu,
        installed: Option<Vec2>,
        cold: bool,
    ) -> Result<(), String> {
        let Some(skyline) = &self.skyline else {
            return Ok(());
        };
        self.anchor = installed.map(block_anchor);
        let Some(target) = self.pending else {
            return Ok(());
        };
        // Check before draining: the last block could finish just after take().
        let complete = cold || skyline.idle();
        let ready = if cold {
            skyline.finish()
        } else {
            skyline.take()
        };
        for result in ready {
            let work::Done::Built(_, upload) = result else {
                return Err("skyline worker failed".into());
            };
            self.uploads.push(upload);
        }
        let mut bytes = 0;
        while let Some(next) = self.uploads.last() {
            let size = (next.words.len() + next.indices.len()) * 4;
            if !cold && bytes > 0 && bytes + size > BUDGET {
                break;
            }
            let Some(Upload {
                mut block,
                words,
                indices,
            }) = self.uploads.pop()
            else {
                break;
            };
            block.data.write(gpu, bytemuck::cast_slice(&words));
            block.indices.write(gpu, bytemuck::cast_slice(&indices));
            self.blocks.push(block);
            bytes += size;
        }
        if complete && self.uploads.is_empty() {
            // Activate all new resolutions at once. Drawing a partially
            // uploaded coarser ring over the old one would shimmer.
            let keep: std::collections::HashSet<_> = tiles(target).collect();
            self.blocks.retain_mut(|b| {
                b.active = keep.contains(&b.tile);
                b.active
            });
            self.resident = self.pending.take();
        }
        Ok(())
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, clip: Mat4) {
        let Some(anchor) = self.anchor else { return };
        for block in &self.blocks {
            if !block.active
                || (block.tile.scale == 1
                    && distance(block.tile.corner.as_vec2(), anchor) < 2. * BLOCK)
                || !block.bounds.visible(clip)
            {
                continue;
            }
            if let (Some(buffer), Some(indices)) = (block.data.buffer(), block.indices.buffer()) {
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
                pass.draw_indexed(0..block.count, 0, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_visible_cell_has_one_owner_even_at_the_end_of_a_snap() {
        // Expand each tile in units of the finest block. No overlap, no
        // uncovered corner if the eye drifts on both axes before a swap.
        for center in [Vec2::ZERO, vec2(-SNAP, 2. * SNAP)] {
            let mut occupied = std::collections::HashSet::new();
            for tile in tiles(center) {
                let origin = ((tile.corner.as_vec2() - center) / BLOCK).as_ivec2();
                for x in 0..i32::from(tile.scale) {
                    for z in 0..i32::from(tile.scale) {
                        assert!(occupied.insert(origin + IVec2::new(x, z)));
                    }
                }
            }
            for x in -32..32 {
                for z in -32..32 {
                    let point = IVec2::new(x, z);
                    let p = (point.as_vec2() + 0.5).abs() * BLOCK;
                    let nearest = (p - (SNAP * 0.625 + BLOCK * 0.5)).max(Vec2::ZERO);
                    if nearest.length() <= REACH {
                        assert!(occupied.contains(&point));
                    }
                }
            }
        }
    }

    #[test]
    fn adjoining_negative_blocks_share_true_edge_and_halo_normals() {
        let r = Range::highlands(17);
        let seam = -3. * BLOCK;
        let side = |x| {
            let mut mesh = Mesh::default();
            mesh.outer_block(r, vec2(x, -BLOCK), 1, IVec2::ZERO);
            let mut edge = Vec::new();
            for vertex @ [px, y, z, .., mat] in mesh.0 {
                if px == seam && mat == 1. {
                    assert_eq!(y, r.surface(vec2(px, z)).bed);
                    edge.push(vertex);
                }
            }
            edge.sort_by(|[_, _, a, ..], [_, _, b, ..]| a.total_cmp(b));
            edge.dedup();
            edge
        };
        let west = side(seam - BLOCK);
        assert!(!west.is_empty());
        assert_eq!(west, side(seam));
    }

    #[test]
    fn offshore_blocks_leave_all_water_to_the_swell_grid() {
        let mut r = Range::highlands(17);
        for time in [0., 7.] {
            r.sea_time = time;
            let mut mesh = Mesh::default();
            mesh.outer_block(r, vec2(BLOCK, -BLOCK), 1, IVec2::ZERO);
            assert!(!mesh.0.is_empty());
            assert!(mesh.0.iter().all(|&[.., mat]| mat == 1.));
        }
    }

    #[test]
    fn packed_faces_keep_straddlers_and_distinct_shed_ranks() {
        let p = vec3(-512., 0., -256.);
        let mut mesh = Mesh::default();
        for mat in [22.25, 22.75] {
            mesh.tri(p - Vec3::X * 32., p, p + Vec3::Y, Vec3::ONE, mat);
        }
        let mut land = Land::new();
        let (vertices, indices) = land.pack(mesh, vec2(-512., -256.));
        let clip = Mat4::from_translation(-p + Vec3::Z * 0.5);
        assert!(land.batches.iter().all(|b| b.bounds.visible(clip)));
        assert_eq!(indices.len(), 6);
        for (i, &v) in indices.iter().enumerate() {
            let rank = f32::from_bits(vertices[v as usize * 7 + 6]);
            assert_eq!(rank, if i < 3 { 22.25 } else { 22.75 });
        }
    }

    #[test]
    fn conservative_cull_keeps_straddlers_and_mirrored_peaks() {
        let bounds = Bounds {
            center: vec3(0., 2., 0.5),
            half: Vec3::splat(0.25),
        };
        assert!(!bounds.visible(Mat4::IDENTITY));
        let clip = Mat4::from_translation(vec3(0., 3.2, 0.));
        assert!(bounds.visible(clip * Mat4::from_scale(vec3(1., -1., 1.))));
    }
}
