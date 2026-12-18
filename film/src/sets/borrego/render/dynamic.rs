//! What changes every frame: meshes carried rigidly by bodies, kept on the GPU and placed each
//! frame by their pose, and blended effects (smoke, dust) over the scene.

use super::{Kit, Pass, Vertex, shadow_source};
use crate::sets::borrego::look::Placed;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use vehicles::look::{Grain, Surface};

/// A vertex of the blended effects. Mirrors `FX_LAYOUT` and fx.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FxVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    /// The normal, and in w what this is: `PUFF`.
    normal: [i8; 4],
    /// sRGB colour, opacity in alpha.
    colour: [u8; 4],
}

impl FxVertex {
    pub const PUFF: i8 = 1;

    pub fn new(pos: Vec3, uv: [f32; 2], normal: Vec3, kind: i8, colour: [u8; 4]) -> Self {
        Self {
            pos: pos.to_array(),
            uv,
            normal: [
                gpu::pack::snorm8(normal.x),
                gpu::pack::snorm8(normal.y),
                gpu::pack::snorm8(normal.z),
                kind,
            ],
            colour,
        }
    }
}

const FX_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<FxVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Sint8x4, 3 => Unorm8x4],
};

/// Vertices refilled every frame and drawn as they are.
struct Stream {
    buffer: gpu::Dynamic,
    count: u32,
}

impl Stream {
    fn new(label: &'static str) -> Self {
        Stream {
            buffer: gpu::Dynamic::new(label, wgpu::BufferUsages::VERTEX),
            count: 0,
        }
    }

    fn fill<T: Pod>(&mut self, gpu: &gpu::Gpu, data: &[T]) {
        self.buffer.write(gpu, bytemuck::cast_slice(data));
        self.count = data.len() as u32;
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if let Some(b) = self.buffer.buffer()
            && self.count > 0
        {
            pass.set_vertex_buffer(0, b.slice(..));
            pass.draw(0..self.count, 0..1);
        }
    }
}

/// The bodies' shader, after the surfaces' table it reads and the moves of carried meshes
/// (moved.wgsl), its grain measured from `origin` (whole metres, near what it draws, so the grain
/// keeps its precision there).
pub(super) fn bodies_shader(origin: Vec3) -> String {
    let o = origin.round();
    format!(
        "{}const GRAIN_ORIGIN: vec3<f32> = vec3({:?}, {:?}, {:?});\n{}{}",
        surface_table(),
        o.x,
        o.y,
        o.z,
        include_str!("moved.wgsl"),
        include_str!("bodies.wgsl")
    )
}

/// The surfaces' roughness, metalness and grain as WGSL, written from the vehicles crate's table so
/// the shader and the codes in colours' alphas cannot drift apart.
fn surface_table() -> String {
    let list = |f: fn((f32, f32)) -> f32| {
        Surface::ALL
            .map(|s| format!("{:?}", f(s.roughness_metalness())))
            .join(", ")
    };
    let n = Surface::ALL.len();
    let grains = Surface::ALL
        .map(|s| format!("{}u", s.grain() as u8))
        .join(", ");
    format!(
        "const SURFACES: u32 = {n}u;\n\
         const SHADOW_ONLY: u32 = {}u;\n\
         const LAMP: u32 = {}u;\n\
         const ROUGH: array<f32, {n}> = array<f32, {n}>({});\n\
         const METAL: array<f32, {n}> = array<f32, {n}>({});\n\
         const GRAIN: array<u32, {n}> = array<u32, {n}>({grains});\n{}",
        vehicles::look::SHADOW_ONLY,
        Surface::Lamp as u8,
        list(|s| s.0),
        list(|s| s.1),
        Grain::ALL
            .map(|g| format!(
                "const GRAIN_{}: u32 = {}u;\n",
                format!("{g:?}").to_uppercase(),
                g as u8
            ))
            .concat(),
    )
}

/// A vertex of a carried mesh, in its body's frame, with the slot its placing is in.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CarriedVertex {
    vertex: Vertex,
    slot: u32,
}

const CARRIED_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<CarriedVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Uint32],
};

/// This frame's moves, bound as group 1 for the shaders (moved.wgsl).
struct Moves {
    buffer: gpu::Dynamic,
    bind: Option<wgpu::BindGroup>,
}

impl Moves {
    fn new() -> Self {
        Moves {
            buffer: gpu::Dynamic::new("moves", wgpu::BufferUsages::STORAGE),
            bind: None,
        }
    }

    /// Writes `data` (one move of zeros when there are none: a binding is never empty).
    fn fill(&mut self, gpu: &gpu::Gpu, layout: &wgpu::BindGroupLayout, data: &[[f32; 4]]) {
        let data: &[[f32; 4]] = if data.is_empty() { &[[0.0; 4]] } else { data };
        if self.buffer.write(gpu, bytemuck::cast_slice(data))
            && let Some(buffer) = self.buffer.buffer()
        {
            self.bind = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("moves"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            }));
        }
    }
}

/// The carried meshes on the GPU, three vertices to a triangle, each with the slot its placing
/// is in this frame; drawn all at once. A mesh no longer wanted is zeroed (so its triangles have
/// no area) and its room reused; the buffer is laid out afresh when it is full or more of it is
/// gaps than meshes.
struct Carrying {
    buffer: Option<wgpu::Buffer>,
    /// Vertices the buffer holds, and how far into it any is used.
    capacity: u32,
    end: u32,
    /// Each kept mesh's vertex run in `buffer`.
    kept: HashMap<u64, Range<u32>>,
    holes: Vec<Range<u32>>,
    /// Scratch sets/buffers reused across frames.
    seen: HashSet<u64>,
    fresh: Vec<usize>,
    gone: Vec<u64>,
    slots: HashMap<u64, u32>,
    free_slots: Vec<u32>,
    count: u32,
    placings: Vec<[f32; 4]>,
    moves: Moves,
}

impl Carrying {
    fn new() -> Self {
        Carrying {
            buffer: None,
            capacity: 0,
            end: 0,
            kept: HashMap::new(),
            holes: Vec::new(),
            seen: HashSet::new(),
            fresh: Vec::new(),
            gone: Vec::new(),
            slots: HashMap::new(),
            free_slots: Vec::new(),
            count: 0,
            placings: Vec::new(),
            moves: Moves::new(),
        }
    }

    fn offset(i: u32) -> u64 {
        u64::from(i) * std::mem::size_of::<CarriedVertex>() as u64
    }

    fn prepare(&mut self, gpu: &gpu::Gpu, layout: &wgpu::BindGroupLayout, placed: &[Placed]) {
        self.seen.clear();
        self.fresh.clear();
        for (i, p) in placed.iter().enumerate() {
            let id = p.mesh.id;
            if self.seen.insert(id) && !self.kept.contains_key(&id) {
                self.fresh.push(i);
            }
            if !self.slots.contains_key(&id) {
                let slot = self.free_slots.pop().unwrap_or_else(|| {
                    self.count += 1;
                    self.count - 1
                });
                self.slots.insert(id, slot);
            }
        }
        // Fast path: the exact same set of carried meshes is already on the GPU.
        let removed = self.seen.len() < self.kept.len();
        if !self.fresh.is_empty() || removed {
            self.sync_arena(&gpu.device, &gpu.queue, placed);
        }
        // Each mesh's placing: rows of its turn, with its shift in w.
        self.placings.clear();
        self.placings.resize(self.count as usize * 3, [0.0; 4]);
        for p in placed {
            let Some(&slot) = self.slots.get(&p.mesh.id) else {
                continue;
            };
            let m = Mat3::from_quat(p.turn).transpose();
            let rows = [
                m.x_axis.extend(p.at.x),
                m.y_axis.extend(p.at.y),
                m.z_axis.extend(p.at.z),
            ];
            for (i, row) in rows.iter().enumerate() {
                if let Some(to) = self.placings.get_mut(slot as usize * 3 + i) {
                    *to = row.to_array();
                }
            }
        }
        self.moves.fill(gpu, layout, &self.placings);
    }

    fn sync_arena(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, placed: &[Placed]) {
        self.gone.clear();
        for &id in self.kept.keys() {
            if !self.seen.contains(&id) {
                self.gone.push(id);
            }
        }
        for &id in &self.gone {
            if let Some(range) = self.kept.remove(&id) {
                if let Some(b) = &self.buffer {
                    let zeros = vec![0u8; range.len() * std::mem::size_of::<CarriedVertex>()];
                    queue.write_buffer(b, Self::offset(range.start), &zeros);
                }
                self.holes.push(range);
            }
            if let Some(slot) = self.slots.remove(&id) {
                self.free_slots.push(slot);
            }
        }
        let adding: u32 = self
            .fresh
            .iter()
            .filter_map(|&i| placed.get(i))
            .map(|p| p.mesh.mesh.tris.len() as u32 * 3)
            .sum();
        let used: u32 = self.kept.values().map(|r| r.len() as u32).sum();
        let holes: u32 = self.holes.iter().map(|h| h.len() as u32).sum();
        if self.end + adding > self.capacity || holes > (used + adding).max(4096) {
            self.lay_out(device, queue, placed);
            return;
        }
        for &i in &self.fresh {
            let Some(p) = placed.get(i) else { continue };
            let n = p.mesh.mesh.tris.len() as u32 * 3;
            let start = match self.holes.iter().position(|h| h.len() as u32 >= n) {
                Some(idx) => {
                    let h = self.holes.swap_remove(idx);
                    if h.len() as u32 > n {
                        self.holes.push(h.start + n..h.end);
                    }
                    h.start
                }
                None => {
                    self.end += n;
                    self.end - n
                }
            };
            if let Some(b) = &self.buffer {
                let slot = self.slots.get(&p.mesh.id).copied().unwrap_or(0);
                let verts = carried_vertices(p, slot);
                queue.write_buffer(b, Self::offset(start), bytemuck::cast_slice(&verts));
            }
            self.kept.insert(p.mesh.id, start..start + n);
        }
    }

    /// Lays out every mesh `placed` afresh in a new buffer with room to grow.
    fn lay_out(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, placed: &[Placed]) {
        let total: u32 = placed
            .iter()
            .map(|p| p.mesh.mesh.tris.len() as u32 * 3)
            .sum();
        self.capacity = (total + total / 2).next_power_of_two().max(4096);
        let mut all: Vec<CarriedVertex> = Vec::with_capacity(total as usize);
        self.kept.clear();
        for p in placed {
            if self.kept.contains_key(&p.mesh.id) {
                continue;
            }
            let start = all.len() as u32;
            let slot = self.slots.get(&p.mesh.id).copied().unwrap_or(0);
            all.extend(carried_vertices(p, slot));
            self.kept.insert(p.mesh.id, start..all.len() as u32);
        }
        self.holes.clear();
        self.end = all.len() as u32;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("carried meshes"),
            size: Self::offset(self.capacity),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !all.is_empty() {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&all));
        }
        self.buffer = Some(buffer);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if let (Some(v), Some(bind)) = (&self.buffer, &self.moves.bind)
            && self.end > 0
        {
            pass.set_bind_group(1, bind, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.draw(0..self.end, 0..1);
        }
    }
}

/// A carried mesh's triangles, three vertices each, in slot `slot`.
fn carried_vertices(p: &Placed, slot: u32) -> Vec<CarriedVertex> {
    let m = &p.mesh.mesh;
    m.tris
        .iter()
        .flatten()
        .map(|&i| {
            let i = i as usize;
            let vertex = match (m.positions.get(i), m.normals.get(i), m.colours.get(i)) {
                (Some(p), Some(n), Some(c)) => Vertex::new(*p, *n, *c),
                _ => Vertex::zeroed(),
            };
            CarriedVertex { vertex, slot }
        })
        .collect()
}

pub struct Dynamic {
    carried: wgpu::RenderPipeline,
    carried_shadow: wgpu::RenderPipeline,
    blended: wgpu::RenderPipeline,
    /// The layout of the moves (group 1) the GPU-moved meshes read.
    moves_layout: wgpu::BindGroupLayout,
    carrying: Carrying,
    effects: Stream,
}

impl Dynamic {
    pub fn new(kit: &Kit) -> Self {
        let scene = |file: &str| {
            format!(
                "{}{}{}",
                include_str!("common.wgsl"),
                include_str!("lit.wgsl"),
                file
            )
        };
        // What moves draws no grain (it would slide over a moving mesh), so any origin does.
        let bodies = bodies_shader(Vec3::ZERO);
        let moves_layout = kit
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("moves"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let moved = |label, source: &str, vs, pass, layout| {
            kit.pipeline_with(
                label,
                source,
                vs,
                pass,
                &[Some(layout)],
                Some(&moves_layout),
            )
        };
        Dynamic {
            carried: moved(
                "carried",
                &scene(&bodies),
                "vs_carried",
                Pass::Scene,
                CARRIED_LAYOUT,
            ),
            carried_shadow: moved(
                "carried shadow",
                &shadow_source(),
                "vs_carried",
                Pass::Shadow,
                CARRIED_LAYOUT,
            ),
            carrying: Carrying::new(),
            blended: kit.pipeline(
                "effects",
                &scene(include_str!("fx.wgsl")),
                "vs_main",
                Pass::Blend,
                &[Some(FX_LAYOUT)],
            ),
            effects: Stream::new("effects"),
            moves_layout,
        }
    }

    /// Takes this frame's meshes.
    pub fn prepare(&mut self, gpu: &gpu::Gpu, carried: &[Placed], effects: &[FxVertex]) {
        self.carrying.prepare(gpu, &self.moves_layout, carried);
        self.effects.fill(gpu, effects);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.carried);
        self.carrying.draw(pass);
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.carried_shadow);
        self.carrying.draw(pass);
    }

    /// The effects, after everything solid and the sky.
    pub fn draw_blended(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.blended);
        self.effects.draw(pass);
    }
}
