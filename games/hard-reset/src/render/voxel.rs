//! The room's big fixed blocks as a grid of filled cells: what the shader
//! marches through to keep a lamp's light in its own room and the sky's
//! light out of interiors, and what tells the eye whether it is indoors.
//! Derived from the same blocks the player collides with.

use super::draw::turn;
use crate::api::{Block, Mat};
use glam::{Mat3, Vec3};

/// The most cells along x, y and z.
const MOST: [f32; 3] = [192.0, 64.0, 192.0];
/// The smallest a cell is (m).
const FINEST: f32 = 0.2;

pub struct Grid {
    pub min: Vec3,
    pub cell: f32,
    pub dim: [u32; 3],
    /// 255 where a cell is filled; x fastest, then y, then z.
    pub data: Vec<u8>,
}

/// Half the size of the box round a turned block.
fn reach(b: &Block) -> Vec3 {
    let m = Mat3::from_quat(turn(b));
    let h = b.half.abs();
    m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z
}

/// Whether a block is a wall, floor or slab that stops light: solid,
/// opaque, and at least 0.7 m across two ways.
fn stops_light(b: &Block) -> bool {
    let clear = matches!(b.mat, Mat::Glass | Mat::Water | Mat::Light | Mat::Foliage);
    let mut h = b.half.abs().to_array();
    h.sort_by(f32::total_cmp);
    let [_, mid, _] = h;
    b.solid && !clear && mid >= 0.35
}

impl Grid {
    pub fn build(blocks: &[Block]) -> Grid {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for b in blocks {
            let r = reach(b);
            lo = lo.min(b.center - r);
            hi = hi.max(b.center + r);
        }
        if !(lo.is_finite() && hi.is_finite()) || blocks.is_empty() {
            lo = Vec3::splat(-1.0);
            hi = Vec3::splat(1.0);
        }
        let ext = (hi - lo).max(Vec3::splat(1.0));
        let [mx, my, mz] = MOST;
        let cell = (ext.x / mx).max(ext.y / my).max(ext.z / mz).max(FINEST);
        let cells = |e: f32, most: f32| ((e / cell).ceil().clamp(1.0, most)) as u32;
        let dim = [cells(ext.x, mx), cells(ext.y, my), cells(ext.z, mz)];
        let [nx, ny, nz] = dim;
        let mut data = vec![0u8; (nx * ny * nz) as usize];
        let top = Vec3::new(nx as f32, ny as f32, nz as f32);
        for b in blocks.iter().filter(|b| stops_light(b)) {
            let inv = turn(b).inverse();
            let r = reach(b) + cell;
            let from = ((b.center - r - lo) / cell).floor().clamp(Vec3::ZERO, top);
            let to = ((b.center + r - lo) / cell).ceil().clamp(Vec3::ZERO, top);
            let fat = b.half.abs() + cell * 0.5;
            for k in from.z as u32..to.z as u32 {
                for j in from.y as u32..to.y as u32 {
                    for i in from.x as u32..to.x as u32 {
                        let p = lo + (Vec3::new(i as f32, j as f32, k as f32) + 0.5) * cell;
                        let q = (inv * (p - b.center)).abs();
                        if q.cmple(fat).all()
                            && let Some(v) = data.get_mut((i + nx * (j + ny * k)) as usize)
                        {
                            *v = 255;
                        }
                    }
                }
            }
        }
        Grid {
            min: lo,
            cell,
            dim,
            data,
        }
    }

    /// Whether the cell holding `p` is filled (nothing is, outside the grid).
    pub fn filled(&self, p: Vec3) -> bool {
        let c = ((p - self.min) / self.cell).floor();
        let [nx, ny, nz] = self.dim;
        if c.min_element() < 0.0 || c.x >= nx as f32 || c.y >= ny as f32 || c.z >= nz as f32 {
            return false;
        }
        let at = c.x as u32 + nx * (c.y as u32 + ny * c.z as u32);
        self.data.get(at as usize).is_some_and(|v| *v > 0)
    }

    /// How much of the sky a point sees, 0..1: five rays, up and aslant.
    pub fn sky(&self, p: Vec3) -> f32 {
        let rays = [
            Vec3::Y,
            Vec3::new(0.6, 0.8, 0.0),
            Vec3::new(-0.6, 0.8, 0.0),
            Vec3::new(0.0, 0.8, 0.6),
            Vec3::new(0.0, 0.8, -0.6),
        ];
        let open = |d: Vec3| (1..40).all(|i| !self.filled(p + d * (i as f32 * self.cell)));
        rays.iter().filter(|d| open(**d)).count() as f32 / rays.len() as f32
    }
}

// The room grid is immutable and too coarse for moving leaves. In addition
// to that grid, intersect each lamp ray with up to four nearby opaque panels
// in their current local frames. Pack the axes in units of half-extents;
// the fourth component is the lamp coordinate along that axis.
pub type Panels = [[glam::Vec4; 3]; 4];

#[derive(Default)]
pub struct Moving(Vec<(Block, bool)>);

impl Moving {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn add(&mut self, block: Block, kind: crate::api::Kind) {
        use crate::api::Kind;
        if !matches!(kind, Kind::Fixed | Kind::Switch(_)) && stops_light(&block) {
            self.0.push((
                block,
                matches!(kind, Kind::Swing(_) | Kind::Slide(_) | Kind::Lift(_)),
            ));
        }
    }

    pub fn pack(&self, lamp: &crate::api::Light, out: &mut Panels) -> usize {
        let mut ranks = [f32::INFINITY; 4];
        let mut count = 0;
        for &(b, mechanism) in &self.0 {
            let delta = lamp.pos - b.center;
            if delta.length_squared() > (lamp.radius + b.half.length()).powi(2) {
                continue;
            }
            let q = turn(&b);
            let half = b.half.abs().max(Vec3::splat(0.001));
            let gap = ((q.conjugate() * delta).abs() - half).max(Vec3::ZERO);
            let d2 = gap.length_squared();
            if d2 < 1e-6 || d2 > lamp.radius * lamp.radius {
                continue;
            }
            // A nearby mechanism takes precedence over loose furniture.
            let score = if mechanism { d2 * 0.25 } else { d2 };
            let mut candidate = score;
            let mut axes = [Vec3::X / half.x, Vec3::Y / half.y, Vec3::Z / half.z].map(|axis| {
                let world = q * axis;
                world.extend(world.dot(delta))
            });
            // Test the most separated slab (in panel units) first. Only
            // permute axes: the segment intersection is unchanged.
            let [first, second, third] = &mut axes;
            for other in [second, third] {
                if other.w.abs() > first.w.abs() {
                    std::mem::swap(first, other);
                }
            }
            for (rank, slot) in ranks.iter_mut().zip(out.iter_mut()) {
                if candidate < *rank {
                    std::mem::swap(rank, &mut candidate);
                    std::mem::swap(slot, &mut axes);
                }
            }
            count = (count + 1).min(out.len());
        }
        count
    }
}
