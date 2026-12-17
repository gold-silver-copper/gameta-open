//! What changes every frame: the simulated things, drawn lit into the
//! scene and into the shadow cascades, and the blended effects (trails, dust) over it.
//!
//! Meshes carried rigidly by a body are kept on the GPU, each uploaded once, and placed each frame
//! by their body's pose: one draw for all of them. Skins and figures are kept on the GPU at rest
//! and bent there by each frame's moves of their nodes or bones (`moved.wgsl`). The rest (struts,
//! rods, the chain, and a skin or figure with a node or bone gone) are rebuilt on the CPU each
//! frame from body poses (`look.rs`).

use super::{Kit, Pass, VERTEX_LAYOUT, Vertex, shadow_source};
use crate::sets::borrego::look::Placed;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use vehicles::look::{Grain, Surface};

/// A vertex of the blended effects. Mirrors `FX_LAYOUT` and fx.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FxVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    /// The normal, and in w what this is: `MARK` or `PUFF`.
    normal: [i8; 4],
    /// sRGB colour, opacity in alpha.
    colour: [u8; 4],
}

impl FxVertex {
    pub const MARK: i8 = 0;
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

/// The bodies' shader, after the surfaces' table it reads and the moves of carried and bent
/// meshes (moved.wgsl), its grain measured from `origin` (whole metres, near what it draws, so
/// the grain keeps its precision there).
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

/// A vertex of a skin or a figure as it stands at rest, bent on the GPU by its part's moves
/// (moved.wgsl): a skin's has its coordinates in its node tetrahedron, its tetrahedron with
/// `SKIN_BIT` set, and in `share` when its triangle tore; a figure's has its rest position, its
/// two bones and the first one's share.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct BentVertex {
    vertex: Vertex,
    bones: [u32; 2],
    share: f32,
}

impl BentVertex {
    pub const SKIN_BIT: u32 = 0x8000_0000;

    pub fn new(pos: Vec3, normal: Vec3, colour: [u8; 4], bones: [u32; 2], share: f32) -> Self {
        BentVertex {
            vertex: Vertex::new(pos, normal, colour),
            bones,
            share,
        }
    }
}

const BENT_LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<BentVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Uint32x2, 4 => Float32
    ],
};

/// A skin or figure as drawn this frame: its vertices at rest (known by `id` and `revision`,
/// which changes when a skin tears) and this frame's moves of its nodes or bones.
#[derive(Debug)]
pub struct Bent {
    pub id: u64,
    pub revision: u64,
    pub rest: Arc<[BentVertex]>,
    pub moves: Vec<[f32; 4]>,
}

/// Meshes kept on the GPU, each a run of vertices in one buffer, known by an id. A mesh no
/// longer wanted is zeroed (so its triangles have no area) and its room reused; the buffer is
/// laid out afresh when it is full or more of it is gaps than meshes.
struct Arena<V> {
    label: &'static str,
    buffer: Option<wgpu::Buffer>,
    /// Vertices the buffer holds, and how far into it any is used.
    capacity: u32,
    end: u32,
    /// Each mesh's run, and its revision.
    kept: HashMap<u64, (Range<u32>, u64)>,
    holes: Vec<Range<u32>>,
    vertex: std::marker::PhantomData<V>,
}

/// A mesh an arena is to keep: its id, revision, vertex count and how to make its vertices.
struct Wanted<'a, V> {
    id: u64,
    revision: u64,
    count: u32,
    make: Box<dyn Fn() -> Vec<V> + 'a>,
}

impl<V: Pod> Arena<V> {
    fn new(label: &'static str) -> Self {
        Arena {
            label,
            buffer: None,
            capacity: 0,
            end: 0,
            kept: HashMap::new(),
            holes: Vec::new(),
            vertex: std::marker::PhantomData,
        }
    }

    fn offset(i: u32) -> u64 {
        u64::from(i) * std::mem::size_of::<V>() as u64
    }

    /// Keeps the meshes `wanted`, and only those. Returns the ids of those no longer kept.
    fn keep(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        wanted: &[Wanted<V>],
    ) -> Vec<u64> {
        let current = |w: &Wanted<V>| {
            self.kept
                .get(&w.id)
                .is_some_and(|(_, revision)| *revision == w.revision)
        };
        let fresh: Vec<usize> = (0..wanted.len())
            .filter(|&i| wanted.get(i).is_some_and(|w| !current(w)))
            .collect();
        let gone: Vec<u64> = self
            .kept
            .iter()
            .filter(|(id, (_, revision))| {
                !wanted
                    .iter()
                    .any(|w| w.id == **id && w.revision == *revision)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in &gone {
            if let Some((range, _)) = self.kept.remove(id) {
                if let Some(b) = &self.buffer {
                    let zeros = vec![0u8; range.len() * std::mem::size_of::<V>()];
                    queue.write_buffer(b, Self::offset(range.start), &zeros);
                }
                self.holes.push(range);
            }
        }
        let adding: u32 = fresh
            .iter()
            .filter_map(|&i| wanted.get(i))
            .map(|w| w.count)
            .sum();
        let used: u32 = self.kept.values().map(|(r, _)| r.len() as u32).sum();
        let holes: u32 = self.holes.iter().map(|h| h.len() as u32).sum();
        if self.end + adding > self.capacity || holes > (used + adding).max(4096) {
            self.lay_out(device, queue, wanted);
            return gone;
        }
        for w in fresh.iter().filter_map(|&i| wanted.get(i)) {
            let n = w.count;
            let start = match self.holes.iter().position(|h| h.len() as u32 >= n) {
                Some(i) => {
                    let h = self.holes.swap_remove(i);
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
                queue.write_buffer(b, Self::offset(start), bytemuck::cast_slice(&(w.make)()));
            }
            self.kept.insert(w.id, (start..start + n, w.revision));
        }
        gone
    }

    /// Lays out every mesh `wanted` afresh in a new buffer with room to grow.
    fn lay_out(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, wanted: &[Wanted<V>]) {
        let total: u32 = wanted.iter().map(|w| w.count).sum();
        self.capacity = (total + total / 2).next_power_of_two().max(4096);
        let mut all: Vec<V> = Vec::with_capacity(total as usize);
        self.kept.clear();
        for w in wanted {
            if self.kept.contains_key(&w.id) {
                continue;
            }
            let start = all.len() as u32;
            all.extend((w.make)());
            self.kept
                .insert(w.id, (start..all.len() as u32, w.revision));
        }
        self.holes.clear();
        self.end = all.len() as u32;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(self.label),
            size: Self::offset(self.capacity),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !all.is_empty() {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&all));
        }
        self.buffer = Some(buffer);
    }

    fn range(&self, id: u64) -> Option<Range<u32>> {
        self.kept.get(&id).map(|(r, _)| r.clone())
    }
}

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
/// is in this frame; drawn all at once.
struct Carrying {
    arena: Arena<CarriedVertex>,
    slots: HashMap<u64, u32>,
    free_slots: Vec<u32>,
    count: u32,
    placings: Vec<[f32; 4]>,
    moves: Moves,
}

impl Carrying {
    fn prepare(&mut self, gpu: &gpu::Gpu, layout: &wgpu::BindGroupLayout, placed: &[Placed]) {
        // Each mesh drawn keeps its slot; a new one takes a free slot.
        for p in placed {
            if !self.slots.contains_key(&p.mesh.id) {
                let slot = self.free_slots.pop().unwrap_or_else(|| {
                    self.count += 1;
                    self.count - 1
                });
                self.slots.insert(p.mesh.id, slot);
            }
        }
        let slots = &self.slots;
        let wanted: Vec<Wanted<CarriedVertex>> = placed
            .iter()
            .map(|p| {
                let slot = slots.get(&p.mesh.id).copied().unwrap_or(0);
                Wanted {
                    id: p.mesh.id,
                    revision: 0,
                    count: p.mesh.mesh.tris.len() as u32 * 3,
                    make: Box::new(move || carried_vertices(p, slot)),
                }
            })
            .collect();
        for id in self.arena.keep(&gpu.device, &gpu.queue, &wanted) {
            if let Some(slot) = self.slots.remove(&id) {
                self.free_slots.push(slot);
            }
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

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if let (Some(v), Some(bind)) = (&self.arena.buffer, &self.moves.bind)
            && self.arena.end > 0
        {
            pass.set_bind_group(1, bind, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.draw(0..self.arena.end, 0..1);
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

/// The skins and figures on the GPU at rest, and this frame's moves of each: one draw each,
/// its moves starting at the instance index.
struct Bending {
    arena: Arena<BentVertex>,
    all_moves: Vec<[f32; 4]>,
    draws: Vec<(Range<u32>, u32)>,
    moves: Moves,
}

impl Bending {
    fn prepare(&mut self, gpu: &gpu::Gpu, layout: &wgpu::BindGroupLayout, bent: &[Bent]) {
        let wanted: Vec<Wanted<BentVertex>> = bent
            .iter()
            .map(|b| Wanted {
                id: b.id,
                revision: b.revision,
                count: b.rest.len() as u32,
                make: Box::new(move || b.rest.to_vec()),
            })
            .collect();
        self.arena.keep(&gpu.device, &gpu.queue, &wanted);
        self.all_moves.clear();
        self.draws.clear();
        for b in bent {
            if let Some(range) = self.arena.range(b.id) {
                self.draws.push((range, self.all_moves.len() as u32));
                self.all_moves.extend_from_slice(&b.moves);
            }
        }
        self.moves.fill(gpu, layout, &self.all_moves);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if let (Some(v), Some(bind)) = (&self.arena.buffer, &self.moves.bind)
            && !self.draws.is_empty()
        {
            pass.set_bind_group(1, bind, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            for (range, base) in &self.draws {
                pass.draw(range.clone(), *base..*base + 1);
            }
        }
    }
}

pub struct Dynamic {
    solid: wgpu::RenderPipeline,
    solid_shadow: wgpu::RenderPipeline,
    carried: wgpu::RenderPipeline,
    carried_shadow: wgpu::RenderPipeline,
    bent: wgpu::RenderPipeline,
    bent_shadow: wgpu::RenderPipeline,
    blended: wgpu::RenderPipeline,
    solids: Stream,
    /// The layout of the moves (group 1) the GPU-moved meshes read.
    moves_layout: wgpu::BindGroupLayout,
    carrying: Carrying,
    bending: Bending,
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
            bent: moved("bent", &scene(&bodies), "vs_bent", Pass::Scene, BENT_LAYOUT),
            bent_shadow: moved(
                "bent shadow",
                &shadow_source(),
                "vs_bent",
                Pass::Shadow,
                BENT_LAYOUT,
            ),
            carrying: Carrying {
                arena: Arena::new("carried meshes"),
                slots: HashMap::new(),
                free_slots: Vec::new(),
                count: 0,
                placings: Vec::new(),
                moves: Moves::new(),
            },
            bending: Bending {
                arena: Arena::new("bent meshes"),
                all_moves: Vec::new(),
                draws: Vec::new(),
                moves: Moves::new(),
            },
            solid: kit.pipeline(
                "bodies",
                &scene(&bodies),
                "vs_main",
                Pass::Scene,
                &[Some(VERTEX_LAYOUT)],
            ),
            solid_shadow: kit.pipeline(
                "bodies shadow",
                &shadow_source(),
                "vs_terrain",
                Pass::Shadow,
                &[Some(VERTEX_LAYOUT)],
            ),
            blended: kit.pipeline(
                "effects",
                &scene(include_str!("fx.wgsl")),
                "vs_main",
                Pass::Blend,
                &[Some(FX_LAYOUT)],
            ),
            solids: Stream::new("bodies"),
            effects: Stream::new("effects"),
            moves_layout,
        }
    }

    /// Takes this frame's meshes.
    pub fn prepare(
        &mut self,
        gpu: &gpu::Gpu,
        solids: &[Vertex],
        carried: &[Placed],
        bent: &[Bent],
        effects: &[FxVertex],
    ) {
        self.solids.fill(gpu, solids);
        self.carrying.prepare(gpu, &self.moves_layout, carried);
        self.bending.prepare(gpu, &self.moves_layout, bent);
        self.effects.fill(gpu, effects);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.solid);
        self.solids.draw(pass);
        pass.set_pipeline(&self.carried);
        self.carrying.draw(pass);
        pass.set_pipeline(&self.bent);
        self.bending.draw(pass);
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.solid_shadow);
        self.solids.draw(pass);
        pass.set_pipeline(&self.carried_shadow);
        self.carrying.draw(pass);
        pass.set_pipeline(&self.bent_shadow);
        self.bending.draw(pass);
    }

    /// The effects, after everything solid and the sky.
    pub fn draw_blended(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.blended);
        self.effects.draw(pass);
    }
}
