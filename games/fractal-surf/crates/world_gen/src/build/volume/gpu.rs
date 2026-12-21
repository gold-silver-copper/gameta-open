//! A world's field on the GPU (`docs/gpu-fields.md`).
//!
//! Every world's field lives only in WGSL, beside its Rust file. Rust stays
//! the one source of every number: a world rolls what its field reads of a
//! visit into a typed block (`block::gpu_block!`), packed into a region's
//! [`GpuParams`], and its WGSL reads it back by name.

use glam::{DVec3, IVec3, Vec3};

use super::Visit;

/// How many floats, words and frames a world's block holds.
pub const FLOATS: usize = 48;
pub const WORDS: usize = 16;
pub const FRAMES: usize = 12;

/// What a world's WGSL field reads of a visit: its numbers by slot, and the
/// lattices it hashes cells on, each seen from the floating origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuParams {
    pub floats: [f32; FLOATS],
    pub words: [u32; WORDS],
    pub frames: [GpuFrame; FRAMES],
}

impl Default for GpuParams {
    fn default() -> Self {
        Self {
            floats: [0.0; FLOATS],
            words: [0; WORDS],
            frames: [GpuFrame::default(); FRAMES],
        }
    }
}

/// A grid of cells as the GPU sees it from the floating origin: the cells'
/// size, the origin's cell, and where in it the origin falls. The GPU has
/// no `f64`: it adds an origin-local point to `offset` in `f32` and the
/// whole cells to `index` in integers, so a point tens of kilometres out
/// lands in its cell as exactly as `sdf::cell_in` puts it there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuFrame {
    pub size: Vec3,
    pub index: IVec3,
    pub offset: Vec3,
}

impl GpuFrame {
    /// The grid of cells `size` a side (`sdf::cell_in`), seen from `origin`.
    pub fn new(origin: DVec3, size: DVec3) -> Self {
        let index = (origin / size).floor();
        Self {
            size: size.as_vec3(),
            index: index.as_ivec3(),
            offset: (origin - index * size).as_vec3(),
        }
    }

    /// The grid of `period`-metre cubes (`sdf::cell_of`).
    pub fn cubes(origin: DVec3, period: f64) -> Self {
        Self::new(origin, DVec3::splat(period))
    }

    /// The two grids of a body-centred lattice (`sdf::bcc`): the corners',
    /// and the centres', half a period on along every axis.
    pub fn bcc(origin: DVec3, period: f64) -> [Self; 2] {
        [
            Self::cubes(origin, period),
            Self::cubes(origin + DVec3::splat(period * 0.5), period),
        ]
    }

    /// The columns of `hosted::columns`, `period` across the ground: its
    /// grid on the plane (`columns_in` in `hosted.wgsl`).
    pub fn columns(origin: DVec3, period: f32) -> Self {
        Self::new(
            DVec3::new(origin.x, 0.0, origin.z),
            DVec3::new(f64::from(period), 1.0e9, f64::from(period)),
        )
    }

    /// The hexagonal grid of `made::hex_cell`, cells `apothem` from their
    /// middles to their walls (`hex_cell` in `made.wgsl`): the origin's
    /// lattice coordinates, whole (index) and the rest (offset).
    pub fn hex(origin: DVec3, apothem: f64) -> Self {
        let a = apothem;
        let (b1, b2) = (
            glam::DVec2::new(2.0 * a, 0.0),
            glam::DVec2::new(a, a * 3.0_f64.sqrt()),
        );
        let det = b1.x * b2.y - b1.y * b2.x;
        let u = (origin.x * b2.y - origin.z * b2.x) / det;
        let v = (b1.x * origin.z - b1.y * origin.x) / det;
        let whole = glam::DVec2::new(u.floor(), v.floor());
        Self {
            size: Vec3::new(crate::num::narrow(a), 0.0, 0.0),
            index: IVec3::new(
                crate::num::floor_i32_f64(whole.x),
                crate::num::floor_i32_f64(whole.y),
                0,
            ),
            offset: Vec3::new(
                crate::num::narrow(u - whole.x),
                crate::num::narrow(v - whole.y),
                0.0,
            ),
        }
    }

    /// The lattices of each octave of `terrain::Octaves` (`Octaves` in
    /// `terrain.wgsl`): octave `i` the plane turned `i` times, at its
    /// wavelength.
    pub fn octaves(origin: DVec3, octaves: &super::terrain::Octaves) -> Vec<Self> {
        let turn = glam::DVec2::new(0.8, 0.6);
        let mut at = glam::DVec2::new(origin.x, origin.z);
        let mut wavelength = octaves.wavelength;
        (0..octaves.count)
            .map(|_| {
                let frame = Self::new(
                    DVec3::new(at.x, 0.0, at.y),
                    DVec3::new(wavelength, 1.0, wavelength),
                );
                at = at.rotate(turn);
                wavelength *= 0.5;
                frame
            })
            .collect()
    }
}

/// A world's field on the GPU: how a visit's block is packed, and the WGSL
/// that reads it.
#[derive(Clone, Copy, Debug)]
pub struct GpuField {
    /// The visit's block, its frames seen from the floating origin.
    pub params: fn(&Visit, DVec3) -> GpuParams,
    /// The block's accessors (`block::gpu_block!`), before the field.
    pub block: fn() -> String,
    /// The WGSL file of the field (`include_str!` of the world's `.wgsl`),
    /// and the name of its function in it:
    /// `fn <entry>(r: u32, p: vec3<f32>, cell: f32) -> Sample`.
    pub wgsl: &'static str,
    pub entry: &'static str,
}
