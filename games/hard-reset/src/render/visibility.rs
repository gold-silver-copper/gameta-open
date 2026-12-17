//! Conservative camera tests. Use the actual clip matrix so camera roll and
//! the off-centre preview projection need no special cases.

use super::{Cam, Inst, Light, MAX_LIGHTS, Shape};
use glam::{Mat4, Vec3, Vec4};
use std::ops::Range;

pub struct Bounds {
    center: Vec3,
    half: Vec3,
}

impl Bounds {
    pub fn new(inst: &Inst, shape: Shape) -> Self {
        let [x, y, z, at] = inst.model.map(Vec4::from_array);
        // The ring has a tube round a unit circle. Other primitives fit
        // inside the unit cube, including the caps of rods and limbs.
        let scale = if shape == Shape::Ring { 1.125 } else { 1.0 };
        Self {
            center: at.truncate(),
            half: (x.abs() + y.abs() + z.abs()).truncate() * scale + Vec3::splat(0.001),
        }
    }
}

pub struct Frustum([Vec4; 5]);

impl Frustum {
    pub fn new(clip: Mat4) -> Self {
        let [x, y, z, w] = clip.transpose().to_cols_array_2d().map(Vec4::from_array);
        // Reversed infinite projection: near is z <= w, no far cutoff.
        Self([w + x, w - x, w + y, w - y, w - z])
    }

    pub fn sees(&self, b: &Bounds) -> bool {
        self.0
            .iter()
            .all(|p| p.dot(b.center.extend(1.0)) + p.truncate().abs().dot(b.half) >= -0.001)
    }

    // Reuse the immutable room buffer. Draw through small gaps rather than
    // paying for another draw call. The sun still uses the entire buffer.
    pub fn ranges(&self, blocks: &[Bounds], out: &mut Vec<Range<u32>>) {
        out.clear();
        for (i, block) in (0u32..).zip(blocks) {
            if self.sees(block) {
                match out.last_mut() {
                    Some(r) if i - r.end <= 16 => r.end = i + 1,
                    _ => out.push(i..i + 1),
                }
            }
        }
    }
}

// Each bit indexes one of the already selected lights. Intersect one column,
// one row and one distance band per fragment, rather than scanning all lamps.
pub const BINS: usize = 32;
pub type LightBins = [[u32; 4]; BINS];

pub fn light_bins(cam: &Cam, lights: &[Light]) -> LightBins {
    let clip = cam.view_proj.transpose();
    let [x, y, _, w] = clip.to_cols_array_2d().map(Vec4::from_array);
    // Adjacent strips share a plane. Screen y points down.
    let planes: [[Vec4; 2]; BINS + 1] = std::array::from_fn(|j| {
        let edge = w * (j as f32 * (2.0 / BINS as f32) - 1.0);
        [x - edge, -y - edge].map(|p| p / p.truncate().length())
    });
    let mut bins = [[0; 4]; BINS];
    for (i, lamp) in lights.iter().take(MAX_LIGHTS).enumerate() {
        let bit = 1u32 << i;
        let pos = lamp.pos.extend(1.0);
        let distance = lamp.pos.distance(cam.eye);
        // Fixture glow has its own radius. Pad for CPU/GPU roundoff.
        let radius = lamp.radius.max(1.3) + 0.01;
        let sides = planes.iter().zip(planes.iter().skip(1));
        for (j, (bin, ([left, top], [right, bottom]))) in bins.iter_mut().zip(sides).enumerate() {
            let [column, row, band, _] = bin;
            if left.dot(pos) >= -radius && right.dot(pos) <= radius {
                *column |= bit;
            }
            if top.dot(pos) >= -radius && bottom.dot(pos) <= radius {
                *row |= bit;
            }
            let start = j as f32 * 2.0;
            if distance + radius >= start && (j + 1 == BINS || distance - radius <= start + 2.0) {
                *band |= bit;
            }
        }
    }
    bins
}
