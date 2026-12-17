//! The world's rocks drawn as instanced meshes: one mesh per shape, the
//! convex hull the physics collides with, scaled and turned per rock. The
//! plants' worker gathers them with the plants.

use super::{Kit, Pass, VERTEX_LAYOUT, Vertex, shaders};
use ::mesh::Frustum;
use borrego_world::{Bed, Rock, SHAPES, World, shape_points};
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec2, Vec3};
use std::ops::Range;
use wgpu::util::DeviceExt;
use xpbd::Hull;

/// Boulders are gathered out to here, stones nearer; a rock is drawn while
/// it is nearer than `SEEN_PER_METRE` times its size.
const BOULDER_REACH: f32 = 700.0;
const STONE_REACH: f32 = 90.0;
const SEEN_PER_METRE: f32 = 450.0;

/// Mirrors the instance inputs of rocks.wgsl, and of the plants' shadow
/// shader, which places a rock as it does a plant.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    /// Position and turn.
    a: [f32; 4],
    /// Size, 1 (the same across as up), unused.
    b: [f32; 4],
    /// Colour, linear RGB.
    c: [f32; 4],
}

impl Instance {
    fn of(r: &Rock) -> Self {
        Self {
            a: [r.at.x, r.at.y, r.at.z, r.turn],
            b: [r.size(), 1.0, 0.0, 0.0],
            c: r.colour.extend(0.0).to_array(),
        }
    }
}

/// Where the shape point `local` of `rock` is drawn: `plant_place` in
/// plant_place.wgsl for the rock's instance.
#[cfg(test)]
pub fn drawn_rock_point(rock: &Rock, local: Vec3) -> Vec3 {
    let i = Instance::of(rock);
    let [x, y, z, turn] = i.a;
    let [scale, wide, ..] = i.b;
    let v = local * Vec3::new(wide, 1.0, wide);
    let (s, c) = turn.sin_cos();
    Vec3::new(x, y, z) + Vec3::new(c * v.x - s * v.z, v.y, s * v.x + c * v.z) * scale
}

/// The rocks near where the eye was.
pub fn gather(world: &World, at: Vec2) -> Vec<Rock> {
    world
        .rocks_near(at, BOULDER_REACH, Bed::Boulders)
        .chain(world.rocks_near(at, STONE_REACH, Bed::Stones))
        .collect()
}

pub struct Rocks {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Each shape's indices in the shared buffer.
    parts: Vec<Range<u32>>,
    instances: gpu::Dynamic,
    placed: Vec<(usize, Instance, Vec3, f32)>,
    /// Per pass, the view first: each shape's run of instances.
    draws: Vec<Vec<(usize, Range<u32>)>>,
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
}

impl Rocks {
    pub fn new(kit: &Kit) -> Self {
        let stride = std::mem::size_of::<Instance>() as u64;
        let scene_layout = [
            Some(VERTEX_LAYOUT),
            Some(wgpu::VertexBufferLayout {
                array_stride: stride,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4],
            }),
        ];
        let shadow_layout = [
            Some(VERTEX_LAYOUT),
            Some(wgpu::VertexBufferLayout {
                array_stride: stride,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4],
            }),
        ];
        let pipeline = kit.pipeline(
            "rocks",
            shaders::ROCKS,
            "vs_main",
            Pass::Scene,
            &scene_layout,
        );
        let shadow_pipeline = kit.pipeline(
            "rock shadow",
            shaders::SHADOW,
            "vs_plant",
            Pass::Shadow,
            &shadow_layout,
        );
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut parts = Vec::new();
        for shape in 0..SHAPES {
            let start = indices.len() as u32;
            for v in mesh(&shape_points(shape), shape < SHAPES / 2) {
                indices.push(vertices.len() as u32);
                vertices.push(v);
            }
            parts.push(start..indices.len() as u32);
        }
        let buffer = |label, contents: &[u8], usage| {
            kit.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                })
        };
        Self {
            vertices: buffer(
                "rock vertices",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "rock indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            parts,
            instances: gpu::Dynamic::new("rock instances", wgpu::BufferUsages::VERTEX),
            placed: Vec::new(),
            draws: Vec::new(),
            pipeline,
            shadow_pipeline,
        }
    }

    /// Takes in the rocks a worker gathered.
    pub fn receive(&mut self, rocks: &[Rock]) {
        self.placed = rocks
            .iter()
            .map(|r| {
                let size = r.size();
                let instance = Instance::of(r);
                (usize::from(r.shape), instance, r.at, size)
            })
            .collect();
    }

    /// Lays out this frame's instances for each pass, as the plants do.
    pub fn prepare(&mut self, gpu: &gpu::Gpu, eye: Vec3, passes: &[(Frustum, f32)]) {
        let mut all = Vec::new();
        self.draws.clear();
        let mut by_shape: Vec<Vec<Instance>> = self.parts.iter().map(|_| Vec::new()).collect();
        for (planes, smallest) in passes {
            for (shape, instance, at, size) in &self.placed {
                let reach = Vec3::splat(*size * 1.6);
                if 2.0 * size >= *smallest
                    && at.distance(eye) < SEEN_PER_METRE * size
                    && planes.sees_box(*at - reach, *at + reach)
                    && let Some(list) = by_shape.get_mut(*shape)
                {
                    list.push(*instance);
                }
            }
            let mut draws = Vec::new();
            for (shape, list) in by_shape.iter_mut().enumerate() {
                if !list.is_empty() {
                    let start = all.len() as u32;
                    all.append(list);
                    draws.push((shape, start..all.len() as u32));
                }
            }
            self.draws.push(draws);
        }
        self.instances.write(gpu, bytemuck::cast_slice(&all));
    }

    /// Draws the rocks laid out for pass `index` of the last `prepare`.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, index: usize) {
        let (Some(draws), Some(instances)) = (self.draws.get(index), self.instances.buffer())
        else {
            return;
        };
        pass.set_pipeline(if index == 0 {
            &self.pipeline
        } else {
            &self.shadow_pipeline
        });
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (shape, instances) in draws {
            if let Some(part) = self.parts.get(*shape) {
                pass.draw_indexed(part.clone(), 0, instances.clone());
            }
        }
    }
}

/// The triangles of the hull the physics builds from `points`, each its own
/// three vertices, wound to face out. A rounded rock's normals lean towards
/// its centre's outward direction, so it shades round between flat facets.
fn mesh(points: &[Vec3], rounded: bool) -> Vec<Vertex> {
    let wide: Vec<DVec3> = points.iter().map(|p| p.as_dvec3()).collect();
    let Ok(hull) = Hull::new(&wide) else {
        return Vec::new();
    };
    let corners: Vec<Vec3> = hull.points().iter().map(|p| p.as_vec3()).collect();
    let centre = corners.iter().sum::<Vec3>() / corners.len().max(1) as f32;
    let mut out = Vec::new();
    for (normal, face) in hull.faces() {
        let n = normal.as_vec3();
        let at = |i: &u16| corners.get(usize::from(*i)).copied();
        let mut around = face.iter().filter_map(at);
        let Some(first) = around.next() else {
            continue;
        };
        let rest: Vec<Vec3> = around.collect();
        for pair in rest.windows(2) {
            if let [b, c] = *pair {
                for p in [first, b, c] {
                    let normal = if rounded {
                        (n + 1.2 * (p - centre).normalize_or(n)).normalize_or(n)
                    } else {
                        n
                    };
                    out.push(Vertex::new(p, normal, [255, 255, 255, 255]));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shape's mesh is closed and faces out: each triangle's corners
    /// wind round a normal pointing away from the rock's middle.
    #[test]
    fn rock_meshes_face_out() {
        for shape in 0..SHAPES {
            let points = shape_points(shape);
            let centre = points.iter().sum::<Vec3>() / points.len() as f32;
            let m = mesh(&points, false);
            assert!(m.len() >= 12 && m.len().is_multiple_of(3), "shape {shape}");
            for t in m.chunks(3) {
                let p: Vec<Vec3> = t.iter().map(|v| Vec3::from_array(v.pos())).collect();
                if let [a, b, c] = p.as_slice() {
                    let face = (*b - *a).cross(*c - *a);
                    assert!(
                        face.dot((*a + *b + *c) / 3.0 - centre) > 0.0,
                        "shape {shape}"
                    );
                }
            }
        }
    }
}
