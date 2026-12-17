//! A small indexed stream shared by both shadow cascades and the colour pass.
//! Cross sections follow the posed skeleton; material changes are vertex data,
//! not draw calls. Texture coordinates follow the cloth rather than the room.

use super::draw::{Look, Vis};
use glam::{Quat, Vec3};
use gpu::wgpu;
use std::f32::consts::TAU;
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 3],
    material: f32,
}

#[derive(Clone, Copy)]
pub struct Ring {
    pub center: Vec3,
    pub across: Vec3,
    pub back: Vec3,
}

impl Ring {
    pub fn new(center: Vec3, q: Quat, width: f32, depth: f32) -> Self {
        Self {
            center,
            across: q * Vec3::X * width,
            back: q * Vec3::Z * depth,
        }
    }

    pub fn at(self, s: f32, c: f32) -> Vec3 {
        self.center + self.across * s - self.back * c
    }
}

#[derive(Default)]
pub struct Cloth {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    runs: Vec<(Vis, Range<u32>)>,
    visibility: Option<Vis>,
}

impl Cloth {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.runs.clear();
    }

    pub fn show(&mut self, vis: Vis) {
        self.visibility = Some(vis);
    }

    pub fn loft(&mut self, rings: &[Ring], sides: u32, look: Look) {
        self.cut(rings, sides, look, |ring, _, s, c| ring.at(s, c));
    }

    /// Knit ribs taper out at both joins so the neighbouring surfaces can
    /// reuse exactly the same cross sections without overlaid geometry.
    pub fn ribbed(&mut self, rings: &[Ring], sides: u32, look: Look) {
        self.cut(rings, sides, look, |row, j, s, c| {
            let k = if j == 0 || j + 1 == rings.len() {
                1.0
            } else {
                1.0 + 0.026 * (s.atan2(c) * (sides / 4) as f32).cos()
            };
            row.at(s * k, c * k)
        });
    }

    /// Sections run along local +Y; the seam starts at the back. A cut can
    /// shape individual points (cheekbones, coat folds, etc.) before normals
    /// are computed from the two tangents of the *deformed* surface.
    pub fn cut(
        &mut self,
        rings: &[Ring],
        sides: u32,
        look: Look,
        point: impl Fn(Ring, usize, f32, f32) -> Vec3,
    ) {
        let Some(first) = rings.first() else { return };
        let sides = sides.clamp(3, 48);
        let vis = self.visibility.unwrap_or(Vis::Both);
        let start = self.indices.len() as u32;
        let base = self.vertices.len() as u32;
        let du = TAU / sides as f32;
        let (ds, dc) = du.sin_cos();
        let mut y = 0.0;
        let mut prev = *first;
        for (j, &row) in rings.iter().enumerate() {
            y += row.center.distance(prev.center);
            let width = row.across.length().max(row.back.length());
            let next = rings.get(j + 1).copied();
            let line = base + j as u32 * (sides + 1);
            for i in 0..=sides {
                let angle = du * (i % sides) as f32;
                let (sin, cos) = angle.sin_cos();
                let (s, c) = (-sin, -cos);
                let here = point(row, j, s, c);
                let up = next.map_or(here, |r| point(r, j + 1, s, c))
                    - point(prev, j.saturating_sub(1), s, c);
                let around = point(row, j, s * dc + c * ds, c * dc - s * ds)
                    - point(row, j, s * dc - c * ds, c * dc + s * ds);
                let radial = (here - row.center).normalize_or(Vec3::Z);
                let n = up.cross(around).normalize_or(radial);
                self.vertices.push(Vertex {
                    pos: here.into(),
                    normal: n.into(),
                    uv: [(i as f32 * du - TAU * 0.5) * width, y],
                    color: look.color.into(),
                    material: f32::from(look.mat) + if vis == Vis::Main { 32.0 } else { 0.0 },
                });
                if i < sides && next.is_some() {
                    let a = line + i;
                    let b = a + sides + 1;
                    self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
            prev = row;
        }
        let end = self.indices.len() as u32;
        if let Some((last, range)) = self.runs.last_mut()
            && *last == vis
        {
            range.end = end;
        } else {
            self.runs.push((vis, start..end));
        }
    }
}

pub struct Stream {
    pub cloth: Cloth,
    vertices: gpu::Dynamic,
    indices: gpu::Dynamic,
}

impl Stream {
    pub fn new() -> Self {
        Self {
            cloth: Cloth::default(),
            vertices: gpu::Dynamic::new("hr tailoring", wgpu::BufferUsages::VERTEX),
            indices: gpu::Dynamic::new("hr tailoring indices", wgpu::BufferUsages::INDEX),
        }
    }

    pub fn upload(&mut self, gpu: &gpu::Gpu) {
        self.vertices
            .write(gpu, bytemuck::cast_slice(&self.cloth.vertices));
        self.indices
            .write(gpu, bytemuck::cast_slice(&self.cloth.indices));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, skip: Vis) {
        if self.cloth.indices.is_empty() {
            return;
        }
        if let (Some(v), Some(i)) = (self.vertices.buffer(), self.indices.buffer()) {
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            for (vis, range) in &self.cloth.runs {
                if *vis != skip {
                    pass.draw_indexed(range.clone(), 0, 0..1);
                }
            }
        }
    }
}
