//! Desert plants drawn as instanced meshes built in code: one mesh per form
//! and level of detail, one instance per plant the world places near the eye.
//!
//! A worker gathers the plants around the eye now and then; every frame each
//! pass (the view, then each shadow cascade) gets the plants inside its own
//! bounds, each with the mesh detail its distance from the eye calls for.
//!
//! A plant that has been trampled is drawn stem by stem instead, each stem's mesh where the
//! simulation has it (`brush.rs`); a plant whole is the same meshes standing as they grew.

use super::jobs::Jobs;
use super::terrain::TRIES;
use super::{Done, Kit, Pass, VERTEX_LAYOUT, Vertex, shaders};
use crate::sets::borrego::World;
use crate::sets::borrego::brush::StemDraw;
use ::mesh::Frustum;
use borrego_world::{Form, Plant, PlantKey, leaning};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};
use seed::Rng;
use seed::num::smoothstep;
use std::collections::HashMap;
use std::collections::HashSet;
use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Plants are drawn out to this distance, in metres.
pub const REACH: f32 = 600.0;
/// Plants nearer than this many metres per metre of their height get the
/// detailed mesh, up to `NEAR`: a bush shows its twigs a few tens of metres
/// out, a tree its branches further.
const NEAR_PER_METRE: f32 = 25.0;
const NEAR: f32 = 90.0;
/// The low scrub is drawn out to this distance; beyond it the ground draws
/// it as the share of the ground its crowns cover (terrain.wgsl).
pub const SCRUB_REACH: f32 = 170.0;
/// The scrub shrinks away from this distance to `SCRUB_REACH`, measured
/// across the ground from the eye, as the ground takes it over.
pub const SCRUB_FADE: f32 = 130.0;
/// The eye moves this far before the plants around it are gathered again.
const REGATHER: f32 = 15.0;

/// Every form, in the order of `slot`.
const FORMS: [Form; 15] = [
    Form::Evergreen,
    Form::Beech,
    Form::Pine,
    Form::Spruce,
    Form::Cypress,
    Form::Palm,
    Form::SmokeTree,
    Form::PaloVerde,
    Form::Ocotillo,
    Form::Cholla,
    Form::Shrub,
    Form::Creosote,
    Form::Bursage,
    Form::Grass,
    Form::Barrel,
];

/// Where `form` sits in `FORMS`. A match, so a new form does not compile
/// until it has a place (and `build` a mesh).
fn slot(form: Form) -> usize {
    match form {
        Form::Evergreen => 0,
        Form::Beech => 1,
        Form::Pine => 2,
        Form::Spruce => 3,
        Form::Cypress => 4,
        Form::Palm => 5,
        Form::SmokeTree => 6,
        Form::PaloVerde => 7,
        Form::Ocotillo => 8,
        Form::Cholla => 9,
        Form::Shrub => 10,
        Form::Creosote => 11,
        Form::Bursage => 12,
        Form::Grass => 13,
        Form::Barrel => 14,
    }
}

/// Mirrors the instance inputs of plants.wgsl and shadow.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    /// Position.
    a: [f32; 4],
    /// Height, width share, tint, how freely it sways.
    b: [f32; 4],
    /// How it is turned, a quaternion.
    c: [f32; 4],
}

/// The plants and rocks a worker found around `at`.
pub struct Gathered {
    at: Vec3,
    plants: Vec<Plant>,
    scrub: Vec<Plant>,
    pub rocks: Vec<borrego_world::Rock>,
}

/// A gathered plant ready to draw: its form's slot, its instance and the box
/// it fills.
struct Placed {
    key: PlantKey,
    slot: usize,
    at: Vec3,
    /// Nearer than this the detailed mesh is drawn.
    near: f32,
    /// One of the low scrub, which the ground takes over with distance.
    scrub: bool,
    instance: Instance,
    lo: Vec3,
    hi: Vec3,
}

/// One mesh in the shared buffers.
struct Part {
    indices: Range<u32>,
    base_vertex: i32,
}

/// One draw call: a part and the instances using it in one pass.
struct Draw {
    part: usize,
    instances: Range<u32>,
}

pub struct Plants {
    /// The plants this scene keeps; the others are never drawn.
    pub keep: fn(Form) -> bool,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: gpu::Dynamic,
    /// Two per form, at `2 * slot`: detailed, then simple; then the same for each stem of
    /// each form, at the indices in `stem_parts`.
    parts: Vec<Part>,
    stem_parts: Vec<Vec<usize>>,
    /// Per form, the trunk a plant with stems stands on (detailed, then simple), if it has one.
    base_parts: Vec<Option<usize>>,
    /// Per form: the detailed mesh's crown radius per metre of height.
    spreads: Vec<f32>,
    placed: Vec<Placed>,
    /// Where each plant is in `placed`, and which of them are drawn stem by stem this frame.
    index: HashMap<PlantKey, usize>,
    trampled: Vec<bool>,
    /// Per pass: the view first, then each shadow cascade.
    draws: Vec<Vec<Draw>>,
    /// Where the eye was when the plants were last gathered.
    gathered_at: Option<Vec3>,
    gathering: bool,
    /// Gatherings failed in a row.
    failures: u32,
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
}

impl Plants {
    pub fn new(kit: &Kit) -> Self {
        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4],
        };
        let layout = [Some(VERTEX_LAYOUT), Some(instance_layout)];
        let pipeline = kit.pipeline("plants", shaders::PLANTS, "vs_main", Pass::Scene, &layout);
        let shadow_pipeline = kit.pipeline(
            "plant shadow",
            shaders::SHADOW,
            "vs_plant_turned",
            Pass::Shadow,
            &layout,
        );

        let mut all = Mesh::default();
        let mut parts = Vec::new();
        let mut spreads = Vec::new();
        let mut add = |mesh: Mesh, parts: &mut Vec<Part>| {
            let base_vertex = all.vertices.len() as i32;
            let start = all.indices.len() as u32;
            all.indices.extend(&mesh.indices);
            all.vertices.extend(&mesh.vertices);
            parts.push(Part {
                indices: start..all.indices.len() as u32,
                base_vertex,
            });
        };
        for form in FORMS {
            spreads.push(mesh_spread(form));
            for near in [true, false] {
                add(build(form, near), &mut parts);
            }
        }
        let mut stem_parts = Vec::new();
        for form in FORMS {
            let mut list = Vec::new();
            for i in 0..form.stems().len() {
                list.push(parts.len());
                for near in [true, false] {
                    add(stem_mesh(form, i, near), &mut parts);
                }
            }
            stem_parts.push(list);
        }
        let mut base_parts = Vec::new();
        for form in FORMS {
            let mut near = Mesh::default();
            base(&mut near, form, true);
            if near.indices.is_empty() || form.stems().is_empty() {
                base_parts.push(None);
                continue;
            }
            base_parts.push(Some(parts.len()));
            add(near, &mut parts);
            let mut far = Mesh::default();
            base(&mut far, form, false);
            add(far, &mut parts);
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
            keep: |_| true,
            vertices: buffer(
                "plant vertices",
                bytemuck::cast_slice(&all.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "plant indices",
                bytemuck::cast_slice(&all.indices),
                wgpu::BufferUsages::INDEX,
            ),
            instances: gpu::Dynamic::new("plant instances", wgpu::BufferUsages::VERTEX),
            parts,
            stem_parts,
            base_parts,
            spreads,
            placed: Vec::new(),
            index: HashMap::new(),
            trampled: Vec::new(),
            draws: Vec::new(),
            gathered_at: None,
            gathering: false,
            failures: 0,
            pipeline,
            shadow_pipeline,
        }
    }

    /// Asks `jobs` to gather the plants around `eye` again once it has moved
    /// far enough. Returns 1 while a gathering is on its way, else 0.
    pub fn update(&mut self, eye: Vec3, jobs: &Jobs<Done>, world: &Arc<World>) -> usize {
        if self.gathering {
            return 1;
        }
        if self.failed() {
            return 0;
        }
        let flat = Vec3::new(eye.x, 0.0, eye.z);
        if self
            .gathered_at
            .is_some_and(|at| at.distance(flat) < REGATHER)
        {
            return 0;
        }
        self.gathering = true;
        let world = Arc::clone(world);
        let keep = self.keep;
        jobs.spawn(
            move || {
                let at = Vec2::new(eye.x, eye.z);
                let plants = world.plants_near(at, REACH).filter(|p| keep(p.form)).collect();
                // The eye can come this much nearer the edge before the next
                // gathering.
                let scrub = world
                    .scrub_near(at, SCRUB_REACH + REGATHER)
                    .filter(|p| keep(p.form))
                    .collect();
                let rocks = super::rocks::gather(&world, at);
                Done::Plants(Gathered {
                    at: eye,
                    plants,
                    scrub,
                    rocks,
                })
            },
            Done::PlantsLost,
        );
        1
    }

    /// The gathering failed: try again next frame, up to `TRIES` times in a
    /// row; after that the plants drawn stay as they are.
    pub fn lost(&mut self) {
        self.gathering = false;
        self.failures += 1;
        if self.failures == TRIES {
            eprintln!("gathering plants failed {TRIES} times; no longer trying");
        }
    }

    pub fn failed(&self) -> bool {
        self.failures >= TRIES
    }

    /// Takes in the plants a worker gathered.
    pub fn receive(&mut self, g: Gathered) {
        self.gathering = false;
        self.failures = 0;
        self.gathered_at = Some(Vec3::new(g.at.x, 0.0, g.at.z));
        let scrub = g.plants.len();
        self.placed = g
            .plants
            .iter()
            .chain(&g.scrub)
            .enumerate()
            .map(|(i, plant)| {
                let slot = slot(plant.form);
                // A plant with stems is drawn as its stems stand, as the physics has them; the
                // rest as wide as their crowns.
                let wide = if plant.form.stems().is_empty() {
                    let spread = self.spreads.get(slot).copied().unwrap_or(1.0);
                    plant.crown / plant.height.max(0.1) / spread
                } else {
                    1.0
                };
                let height = plant.height.max(0.1);
                let reach = Vec3::new(plant.crown, 0.0, plant.crown);
                Placed {
                    key: plant.key(i >= scrub),
                    slot,
                    at: plant.at,
                    near: near_within(height),
                    scrub: i >= scrub,
                    instance: Instance {
                        a: [plant.at.x, plant.at.y - 0.03 * height, plant.at.z, 0.0],
                        b: [height, wide, tint(plant.variety), sway(plant.form)],
                        c: plant.turn().to_array(),
                    },
                    lo: plant.at - reach - Vec3::Y * 0.1 * height,
                    hi: plant.at + reach + Vec3::Y * height,
                }
            })
            .collect();
        self.index = self
            .placed
            .iter()
            .enumerate()
            .map(|(i, p)| (p.key, i))
            .collect();
    }

    /// Lays out this frame's instances. Each pass gives its clip planes (the
    /// view, then each cascade, whose sides reach towards the sun so casters
    /// beyond it are kept) and the smallest plant it can show: a shadow under
    /// four texels across would hardly be seen. Plants are detailed near `eye`.
    /// `stems` are the trampled plants' stems, drawn instead of the plants in `trampled`.
    pub fn prepare(
        &mut self,
        gpu: &gpu::Gpu,
        eye: Vec3,
        passes: &[(Frustum, f32)],
        stems: &[StemDraw],
        trampled: &HashSet<PlantKey>,
    ) {
        let mut all = Vec::new();
        self.draws.clear();
        self.trampled.clear();
        self.trampled.resize(self.placed.len(), false);
        for key in trampled {
            if let Some(t) = self.index.get(key).and_then(|&i| self.trampled.get_mut(i)) {
                *t = true;
            }
        }
        let mut by_part: Vec<Vec<Instance>> = self.parts.iter().map(|_| Vec::new()).collect();
        for (planes, smallest) in passes {
            for s in stems {
                let size = s.height;
                let reach = Vec3::splat(s.height * 1.1);
                let (lo, hi) = (s.root - reach, s.root + reach);
                let shown = if s.scrub {
                    scrub_shown(Vec2::new(s.root.x - eye.x, s.root.z - eye.z).length())
                } else {
                    1.0
                };
                if shown <= 0.0 || size < *smallest || !planes.sees_box(lo, hi) {
                    continue;
                }
                let far = s.root.distance(eye) >= near_within(s.height);
                let part = self
                    .stem_parts
                    .get(slot(s.form))
                    .and_then(|list| list.get(usize::from(s.stem)))
                    .map(|first| first + usize::from(far));
                let shade = if s.loose { 0.8 } else { 1.0 };
                if let Some(list) = part.and_then(|p| by_part.get_mut(p)) {
                    list.push(Instance {
                        a: [s.root.x, s.root.y, s.root.z, 0.0],
                        b: [s.height * shown.sqrt(), 1.0, tint(s.variety) * shade, 0.0],
                        c: s.turn.to_array(),
                    });
                }
            }
            // A trampled plant keeps only its trunk here, if it has one; its stems are drawn
            // above.
            for (p, trampled) in self.placed.iter().zip(&self.trampled) {
                let first = if *trampled {
                    match self.base_parts.get(p.slot).copied().flatten() {
                        Some(first) => first,
                        None => continue,
                    }
                } else {
                    2 * p.slot
                };
                let size = (p.hi - p.lo).max_element();
                let shown = if p.scrub {
                    scrub_shown(Vec2::new(p.at.x - eye.x, p.at.z - eye.z).length())
                } else {
                    1.0
                };
                if shown > 0.0 && size >= *smallest && planes.sees_box(p.lo, p.hi) {
                    let part = first + usize::from(p.at.distance(eye) >= p.near);
                    if let Some(list) = by_part.get_mut(part) {
                        let [height, wide, tint, free] = p.instance.b;
                        // Crown area falls as the ground's share of it rises.
                        list.push(Instance {
                            a: p.instance.a,
                            b: [height * shown.sqrt(), wide, tint, free],
                            c: p.instance.c,
                        });
                    }
                }
            }
            let mut draws = Vec::new();
            for (part, list) in by_part.iter_mut().enumerate() {
                if !list.is_empty() {
                    let start = all.len() as u32;
                    all.append(list);
                    draws.push(Draw {
                        part,
                        instances: start..all.len() as u32,
                    });
                }
            }
            self.draws.push(draws);
        }
        self.instances.write(gpu, bytemuck::cast_slice(&all));
    }

    /// Draws the plants laid out for pass `index` of the last `prepare`.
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
        for d in draws {
            if let Some(part) = self.parts.get(d.part) {
                pass.draw_indexed(part.indices.clone(), part.base_vertex, d.instances.clone());
            }
        }
    }
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

/// Nearer than this a plant `height` tall gets the detailed mesh.
fn near_within(height: f32) -> f32 {
    (NEAR_PER_METRE * height).clamp(15.0, NEAR)
}

/// How a plant's colour is shaded, by its own number.
fn tint(variety: f32) -> f32 {
    0.85 + 0.25 * (variety * 13.0).fract()
}

/// The share of a scrub plant's crown still drawn as a plant, `flat` metres
/// across the ground from the eye: what the ground's canopy does not cover.
fn scrub_shown(flat: f32) -> f32 {
    1.0 - smoothstep(SCRUB_FADE, SCRUB_REACH, flat)
}

/// sRGB colour bytes of wood and solid parts.
fn rgb(r: f32, g: f32, b: f32) -> [u8; 4] {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(r), byte(g), byte(b), 255]
}

/// sRGB colour bytes of foliage: a mass of leaves and twigs the light and
/// the eye see into and through (plants.wgsl).
fn leafy(r: f32, g: f32, b: f32) -> [u8; 4] {
    let [r, g, b, _] = rgb(r, g, b);
    [r, g, b, 0]
}

/// What each mesh's draws are made with, so it is built the same way every
/// run: a stem's leaves and twigs, and a solid plant.
const STEM_LEAVES: u64 = 0x1eaf;
const SOLID: u64 = 0x5011d;

impl Mesh {
    /// How far the mesh reaches from its stem, across the ground.
    fn spread(&self) -> f32 {
        self.vertices
            .iter()
            .map(|v| v.pos)
            .fold(0.0, |r, [x, _, z]| Vec2::new(x, z).length().max(r))
    }

    /// A tapered tube from `a` (radius `ra`) to `b` (radius `rb`).
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: u32, colour: [u8; 4]) {
        self.column(a, b, (ra, rb), sides, |_| 1.0, colour);
    }

    /// A tapered column of `sides` from `a` (radius `ra`) to `b` (radius `rb`), its `k`th
    /// edge `ridge(k)` of that out.
    fn column(
        &mut self,
        a: Vec3,
        b: Vec3,
        (ra, rb): (f32, f32),
        sides: u32,
        ridge: impl Fn(usize) -> f32,
        colour: [u8; 4],
    ) {
        let base = self.vertices.len() as u32;
        let around = ::mesh::ring(Vec3::ZERO, b - a, 1.0, sides as usize);
        for (k, c) in around.enumerate() {
            let out = c.n * ridge(k);
            self.vertices.push(Vertex::new(a + out * ra, c.n, colour));
            self.vertices.push(Vertex::new(b + out * rb, c.n, colour));
        }
        let sides = (self.vertices.len() as u32 - base) / 2;
        for k in 0..sides {
            let (i, j) = (base + 2 * k, base + 2 * ((k + 1) % sides));
            self.indices.extend([i, j, i + 1, i + 1, j, j + 1]);
        }
    }

    /// An ellipsoid: the unit sphere carried by `shape` to `centre`.
    fn blob(&mut self, centre: Vec3, shape: Mat3, detail: u32, colour: [u8; 4]) {
        let (points, faces) = sphere(detail);
        let normals = shape.inverse().transpose();
        let base = self.vertices.len() as u32;
        for p in &points {
            let n = (normals * *p).normalize_or(Vec3::Y);
            self.vertices
                .push(Vertex::new(centre + shape * *p, n, colour));
        }
        self.indices
            .extend(faces.iter().flat_map(|f| f.map(|i| base + i)));
    }

    /// A round blob of radius `r`, squashed to `squash` of its height.
    fn ball(&mut self, centre: Vec3, r: f32, squash: f32, detail: u32, colour: [u8; 4]) {
        let shape = Mat3::from_diagonal(Vec3::new(r, r * squash, r));
        self.blob(centre, shape, detail, colour);
    }

    /// An ellipsoid stretched from `a` to `b`, `r` thick.
    fn pod(&mut self, a: Vec3, b: Vec3, r: f32, detail: u32, colour: [u8; 4]) {
        let axis = b - a;
        let d = axis.normalize_or(Vec3::Y);
        let u = ::mesh::across(d).0;
        // u, d, u x d is right-handed, so the sphere is not turned inside out.
        let v = u.cross(d);
        let shape = Mat3::from_cols(u * r, axis * 0.5, v * r);
        self.blob((a + b) * 0.5, shape, detail, colour);
    }

    /// A grass blade from `at`, `tilt` from upright turned `turn`, arching
    /// over as it grows: a narrowing strip of three segments.
    fn blade(&mut self, at: Vec3, tilt: f32, turn: f32, length: f32, width: f32, colour: [u8; 4]) {
        let side = Vec3::new(-turn.sin(), 0.0, turn.cos());
        let mut points = Vec::new();
        let segments = 3;
        let mut p = at;
        for s in 0..=segments {
            points.push(p);
            let bend = tilt * (1.0 + 1.2 * s as f32 / segments as f32);
            p += leaning(bend, turn) * length / segments as f32;
        }
        let base = self.vertices.len() as u32;
        for (s, (a, b)) in points
            .iter()
            .zip(points.iter().skip(1).chain(points.last()))
            .enumerate()
        {
            let along = (*b - *a).normalize_or(Vec3::Y);
            let normal = side.cross(along).normalize_or(Vec3::Y);
            let half = width * 0.5 * (1.0 - s as f32 / (segments + 1) as f32);
            self.vertices
                .push(Vertex::new(*a - side * half, normal, colour));
            self.vertices
                .push(Vertex::new(*a + side * half, normal, colour));
        }
        for s in 0..segments as u32 {
            let (i, j) = (base + 2 * s, base + 2 * s + 2);
            self.indices.extend([i, i + 1, j, j, i + 1, j + 1]);
        }
    }

    /// A cactus column from `a` to `b`: `ribs` ridges round it, `ra` thick at
    /// the root, `rb` at the top.
    fn ribbed(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, ribs: u32, colour: [u8; 4]) {
        let ridge = |k: usize| if k.is_multiple_of(2) { 1.0 } else { 0.86 };
        self.column(a, b, (ra, rb), ribs * 2, ridge, colour);
    }

    /// A flat strip from `a`, `width` across, narrowing to a point at `b`, facing `out`.
    fn strip(&mut self, a: Vec3, b: Vec3, out: Vec3, width: f32, colour: [u8; 4]) {
        let side = (b - a).cross(out).normalize_or(Vec3::X) * width * 0.5;
        let base = self.vertices.len() as u32;
        for p in [a - side, a + side, b] {
            self.vertices.push(Vertex::new(p, out, colour));
        }
        self.indices.extend([base, base + 1, base + 2]);
    }

    /// A California fan palm's leaf: a stalk `stalk` long from `at` along `dir`, then a round
    /// blade of `radius` folded into pleats, spread over three quarters of a circle and
    /// facing out from the crown, the gap where the stalk comes in. With `tips`, each
    /// segment's split end hangs down from the blade's edge.
    fn fan(&mut self, at: Vec3, dir: Vec3, stalk: f32, radius: f32, tips: bool, colour: [u8; 4]) {
        let hub = at + dir * stalk;
        self.tube(at, hub, 0.004, 0.003, 3, colour);
        let side = Vec3::Y
            .cross(dir)
            .try_normalize()
            .unwrap_or_else(|| ::mesh::across(dir).0);
        // The blade carries on out and up from the stalk, standing more upright than it.
        let up = (dir + Vec3::Y * 0.7).normalize_or(Vec3::Y);
        let face = side.cross(up).normalize_or(dir);
        let segments = 16;
        let edge = |k: u32| {
            let t = (k as f32 / segments as f32 - 0.5) * 4.7;
            let out = up * t.cos() + side * t.sin();
            // Pleats: the blade's edge alternately in front of and behind its plane.
            let pleat = if k.is_multiple_of(2) { 1.0 } else { -1.0 } * radius * 0.07;
            let droop = Vec3::Y * radius * 0.12 * (1.0 - out.y);
            (out, hub + out * radius + face * pleat - droop)
        };
        for k in 0..segments {
            let ((_, p0), (o1, p1)) = (edge(k), edge(k + 1));
            let n = (p0 - hub).cross(p1 - hub).normalize_or(face);
            let base = self.vertices.len() as u32;
            for p in [hub, p0, p1] {
                self.vertices.push(Vertex::new(p, n, colour));
            }
            self.indices.extend([base, base + 1, base + 2]);
            if tips {
                let (o0, _) = edge(k);
                let out = (o0 + o1).normalize_or(up);
                let from = (p0 + p1) * 0.5;
                let to = from + out * radius * 0.25 - Vec3::Y * radius * 0.35;
                self.strip(from, to, face, radius * 0.1, colour);
            }
        }
    }
}

/// A sphere of unit radius: an icosahedron, each face split in four `detail`
/// times.
fn sphere(detail: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..detail {
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        let mut middle = |a: u32, b: u32, points: &mut Vec<Vec3>| {
            let key = (a.min(b), a.max(b));
            *middles.entry(key).or_insert_with(|| {
                let pa = points.get(a as usize).copied().unwrap_or(Vec3::Y);
                let pb = points.get(b as usize).copied().unwrap_or(Vec3::Y);
                points.push((pa + pb).normalize_or(Vec3::Y));
                points.len() as u32 - 1
            })
        };
        faces = faces
            .iter()
            .flat_map(|&[a, b, c]| {
                let ab = middle(a, b, &mut points);
                let bc = middle(b, c, &mut points);
                let ca = middle(c, a, &mut points);
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    (points, faces)
}

/// How freely `form` sways in the wind: grass and thin canes most, a cactus
/// not at all.
fn sway(form: Form) -> f32 {
    match form {
        Form::Grass => 1.0,
        Form::Ocotillo => 0.6,
        Form::Creosote | Form::Bursage | Form::Shrub => 0.35,
        Form::Palm | Form::SmokeTree | Form::PaloVerde => 0.25,
        Form::Evergreen | Form::Beech | Form::Pine | Form::Spruce | Form::Cypress => 0.15,
        Form::Cholla | Form::Barrel => 0.0,
    }
}

/// The mesh of `form`, one metre tall; `near` adds the detail that only
/// shows up close. Colours are the plants' own as seen in the Colorado
/// Desert in the dry season.
fn build(form: Form, near: bool) -> Mesh {
    shaped(form, near, trunk_radius(form))
}

/// The detailed mesh's crown radius per metre of height.
fn mesh_spread(form: Form) -> f32 {
    shaped(form, true, 0.0).spread().max(0.05)
}

/// The radius at the root of a trunk in the mesh of `form`, so that placed at
/// the plant's crown width it is as thick as the world says it is felt.
fn trunk_radius(form: Form) -> f32 {
    form.girth() * mesh_spread(form) / form.crown_share()
}

/// The mesh of `form` with a trunk of radius `trunk` at the root; the trunk is
/// within the crown, so it never sets how wide the mesh is. A plant with stems is what it
/// stands on (a cactus's or tree's trunk) and each of its stems (`stem_piece`), so drawn whole
/// it is the same as drawn stem by stem.
fn shaped(form: Form, near: bool, trunk: f32) -> Mesh {
    let stems = form.stems();
    if stems.is_empty() {
        return solid(form, near, trunk);
    }
    let mut m = Mesh::default();
    base(&mut m, form, near);
    for (i, stem) in stems.iter().enumerate() {
        stem_piece(&mut m, form, i, stem, near);
    }
    m
}

/// Stem `i` of `form` alone, in the stem's own frame: its root at the origin, its line up Y,
/// at the scale of a plant one metre tall.
fn stem_mesh(form: Form, i: usize, near: bool) -> Mesh {
    let mut m = Mesh::default();
    let Some(stem) = form.stems().get(i).copied() else {
        return m;
    };
    stem_piece(&mut m, form, i, &stem, near);
    let turn = stem.turn.inverse();
    for v in &mut m.vertices {
        let [x, y, z, _] = v.normal;
        let n = turn * Vec3::new(f32::from(x), f32::from(y), f32::from(z)) / 127.0;
        *v = Vertex::new(turn * (Vec3::from_array(v.pos) - stem.root), n, v.colour);
    }
    m
}

/// What a plant with stems stands on: the trunk of a cholla or a tree. Bushes have none. It is
/// drawn with the plant's own instance, whole or trampled: its collider never moves.
fn base(m: &mut Mesh, form: Form, near: bool) {
    match form {
        Form::Cholla => m.tube(
            Vec3::ZERO,
            Vec3::Y * 0.45,
            0.07,
            0.06,
            if near { 6 } else { 4 },
            rgb(0.25, 0.21, 0.16),
        ),
        Form::SmokeTree => m.tube(
            Vec3::ZERO,
            Vec3::Y * 0.15,
            0.04,
            0.035,
            if near { 5 } else { 3 },
            rgb(0.45, 0.45, 0.43),
        ),
        Form::PaloVerde => m.tube(
            Vec3::ZERO,
            Vec3::Y * form.trunk_share(),
            0.05,
            0.04,
            if near { 6 } else { 4 },
            rgb(0.47, 0.55, 0.33),
        ),
        _ => {}
    }
}

/// Which way round the upright a direction points.
fn heading(d: Vec3) -> f32 {
    d.z.atan2(d.x)
}

/// Stem `i` of `form`, laid out as `stem`, in the plant's frame: what it carries round its
/// line. Colours are the plants' own as seen in the Colorado Desert in the dry season.
fn stem_piece(m: &mut Mesh, form: Form, i: usize, stem: &borrego_world::Stem, near: bool) {
    let mut rng = Rng::stream(STEM_LEAVES, form as u64, i as u64);
    let detail = u32::from(near);
    let (root, tip) = (stem.root, stem.tip);
    // The wood as thick as the physics has it.
    let wood_r = stem.radius;
    let along = tip - root;
    let dir = along.normalize_or(Vec3::Y);
    let turn = heading(dir);
    match form {
        Form::Creosote => {
            // A thin grey stem with small dark olive leaf clusters along its upper half: an
            // open, airy bush you can see through.
            let leaf = leafy(0.34, 0.36, 0.21);
            let wood = rgb(0.42, 0.38, 0.32);
            if near {
                let bend = root + along * 0.5 + leaning(0.1, turn) * 0.05;
                m.tube(root, bend, wood_r, wood_r * 0.7, 3, wood);
                m.tube(bend, tip, wood_r * 0.7, wood_r * 0.3, 3, wood);
                // A side twig off the bend.
                let side = bend + leaning(dir.y.acos() + 0.5, turn + rng.range(-0.6, 0.6)) * 0.3;
                m.tube(bend, side, wood_r * 0.5, wood_r * 0.2, 3, wood);
                // Leaves in many small tufts strung along the upper stem and twig, so the bush
                // reads as twigs with foliage, not balls on sticks.
                for k in 0..8 {
                    let at = if k < 6 {
                        root + along * rng.range(0.45, 1.0)
                    } else {
                        bend.lerp(side, rng.range(0.4, 1.0))
                    };
                    let off = Vec3::new(
                        rng.range(-0.08, 0.08),
                        rng.range(-0.05, 0.05),
                        rng.range(-0.08, 0.08),
                    );
                    m.ball(at + off, rng.range(0.06, 0.1), 0.6, 1, leaf);
                }
            } else {
                m.tube(root, root + along * 0.6, wood_r * 1.5, wood_r, 3, wood);
                m.ball(root + along * 0.8, rng.range(0.14, 0.2), 0.75, 0, leaf);
            }
        }
        Form::Bursage => {
            // A quarter of a low dome of tight grey-green twigs, densest at the top.
            let leaf = leafy(0.52, 0.54, 0.43);
            let deep = leafy(0.40, 0.41, 0.33);
            m.tube(
                root,
                root + along * 0.6,
                0.015,
                0.008,
                3,
                rgb(0.45, 0.42, 0.36),
            );
            m.ball(root + along * 0.72, 0.3, 0.78, detail, deep);
            let bumps = if near { 3 } else { 1 };
            for _ in 0..bumps {
                let at = root
                    + along * rng.range(0.8, 1.05)
                    + Vec3::new(
                        rng.range(-0.1, 0.1),
                        rng.range(0.0, 0.08),
                        rng.range(-0.1, 0.1),
                    );
                m.ball(at, rng.range(0.2, 0.28), 0.8, 0, leaf);
            }
        }
        Form::Grass => {
            // A clump of thin straw blades arching out from the crown.
            let straw = rgb(0.70, 0.64, 0.45);
            let green = rgb(0.55, 0.55, 0.36);
            let blades = if near { 6 } else { 3 };
            let tilt = dir.y.clamp(-1.0, 1.0).acos();
            for _ in 0..blades {
                let colour = if rng.unit() < 0.3 { green } else { straw };
                m.blade(
                    root + Vec3::new(rng.range(-0.04, 0.04), 0.0, rng.range(-0.04, 0.04)),
                    (tilt + rng.range(-0.25, 0.2)).max(0.05),
                    turn + rng.range(-0.9, 0.9),
                    rng.range(0.75, 1.0),
                    if near { 0.035 } else { 0.07 },
                    colour,
                );
            }
        }
        Form::Shrub => {
            let leaf = leafy(0.30, 0.36, 0.18);
            m.tube(root, tip, wood_r, wood_r * 0.6, 3, rgb(0.35, 0.28, 0.22));
            m.ball(tip, rng.range(0.25, 0.32), 0.8, detail, leaf);
        }
        Form::Ocotillo => {
            // A long grey thorny cane bowing a little outwards, a red flower at the tip.
            let cane = rgb(0.45, 0.42, 0.34);
            let flower = rgb(0.86, 0.26, 0.12);
            let segments = if near { 3 } else { 1 };
            let out = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
            let point = |u: f32| root + along * u + out * 0.03 * (u * std::f32::consts::PI).sin();
            let taper = |u: f32| wood_r * (1.0 - 0.65 * u);
            for s in 0..segments {
                let (u0, u1) = (s as f32 / segments as f32, (s + 1) as f32 / segments as f32);
                m.tube(
                    point(u0),
                    point(u1),
                    taper(u0),
                    taper(u1),
                    if near { 5 } else { 3 },
                    cane,
                );
            }
            if near {
                m.pod(tip - dir * 0.07, tip + dir * 0.02, 0.012, 0, flower);
            }
        }
        Form::Cholla => {
            // A pale golden, spine-covered joint that glows in the sun.
            m.pod(root, tip, stem.radius, detail, rgb(0.84, 0.78, 0.52));
        }
        Form::SmokeTree => {
            // A thin grey limb under a mass of grey-blue twigs: from afar a puff of smoke.
            let bark = rgb(0.45, 0.45, 0.43);
            let haze = leafy(0.56, 0.60, 0.64);
            m.tube(
                root,
                tip,
                wood_r,
                wood_r * 0.35,
                if near { 5 } else { 3 },
                bark,
            );
            let puffs = if near { 5 } else { 2 };
            for _ in 0..puffs {
                let off = Vec3::new(
                    rng.range(-0.18, 0.18),
                    rng.range(-0.1, 0.12),
                    rng.range(-0.18, 0.18),
                );
                let r = if near { rng.range(0.1, 0.17) } else { 0.22 };
                m.ball(root + along * 0.9 + off, r, 0.75, detail, haze);
            }
        }
        Form::PaloVerde => {
            // A green limb forking again and spreading wide, under thin flat drifts of tiny
            // olive-yellow leaves: from afar a broad umbrella you can see the sky through.
            let bark = rgb(0.47, 0.55, 0.33);
            let crown = leafy(0.47, 0.51, 0.28);
            let sides = if near { 6 } else { 4 };
            let fork = root + along * 0.55;
            m.tube(root, fork, wood_r, wood_r * 0.65, sides, bark);
            let twigs = if near { 3 } else { 1 };
            for t in 0..twigs {
                let spread = turn + (t as f32 - 1.0) * 0.5 + rng.range(-0.15, 0.15);
                let twig_tip = fork + leaning(rng.range(1.0, 1.3), spread) * along.length() * 0.5;
                if near {
                    m.tube(fork, twig_tip, 0.016, 0.005, 4, bark);
                }
                let drifts = if near { 3 } else { 2 };
                for _ in 0..drifts {
                    let at = fork.lerp(twig_tip, rng.range(0.45, 1.0));
                    let off = Vec3::new(
                        rng.range(-0.08, 0.08),
                        rng.range(0.0, 0.06),
                        rng.range(-0.08, 0.08),
                    );
                    let r = if near { rng.range(0.13, 0.19) } else { 0.24 };
                    m.ball(at + off, r, 0.32, detail, crown);
                }
            }
        }
        Form::Evergreen
        | Form::Beech
        | Form::Pine
        | Form::Spruce
        | Form::Cypress
        | Form::Palm
        | Form::Barrel => {}
    }
}

/// The mesh of a plant that is one solid (a palm, a forest tree, a barrel cactus), one metre
/// tall, with a trunk of radius `trunk` at the root.
fn solid(form: Form, near: bool, trunk: f32) -> Mesh {
    let mut m = Mesh::default();
    let mut rng = Rng::stream(SOLID, form as u64, 0);
    let detail = u32::from(near);
    match form {
        Form::Barrel => {
            // One fat ribbed column, leaning a little south as they do,
            // crowned with yellow flowers and red spines.
            let body = rgb(0.46, 0.48, 0.32);
            let spines = rgb(0.72, 0.52, 0.30);
            let flower = rgb(0.86, 0.72, 0.25);
            let lean = Vec3::new(0.0, 1.0, 0.12).normalize();
            m.ribbed(
                Vec3::ZERO,
                lean * 0.82,
                0.3,
                0.27,
                if near { 18 } else { 8 },
                body,
            );
            m.ball(lean * 0.82, 0.27, 0.45, detail, spines);
            if near {
                for k in 0..6 {
                    let at = lean * 0.92 + leaning(1.2, k as f32 * TAU / 6.0) * 0.1;
                    m.ball(at, 0.04, 0.8, 0, flower);
                }
            }
        }
        Form::Palm => {
            // California fan palm: a thick grey trunk wearing a long skirt of
            // dead fronds under a crown of green fans.
            let bark = rgb(0.52, 0.48, 0.42);
            let skirt = rgb(0.55, 0.45, 0.30);
            let sides = if near { 8 } else { 5 };
            m.tube(Vec3::ZERO, Vec3::Y * 0.84, trunk, trunk * 0.82, sides, bark);
            if near {
                // The skirt: rows of dead fronds hanging from the trunk, longest at the top,
                // lying close against it. Ragged, and only a little wider than the trunk.
                let rows = 5;
                for row in 0..rows {
                    let share = row as f32 / (rows - 1) as f32;
                    let top = 0.84 - 0.34 * share;
                    let fronds = 14;
                    for k in 0..fronds {
                        let turn = (k as f32 + 0.5 * row as f32) / fronds as f32 * TAU
                            + rng.range(0.0, 0.25);
                        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                        let length = rng.range(0.13, 0.2);
                        let reach = trunk * (0.75 + 0.55 * (1.0 - share)) + rng.range(0.0, 0.012);
                        let shade = rng.range(0.82, 1.1);
                        let tone = rgb(0.55 * shade, 0.45 * shade, 0.30 * shade);
                        m.strip(
                            out * trunk * 0.8 + Vec3::Y * top,
                            out * reach + Vec3::Y * (top - length),
                            out,
                            0.022,
                            tone,
                        );
                    }
                }
            } else {
                m.tube(
                    Vec3::Y * 0.5,
                    Vec3::Y * 0.84,
                    trunk * 1.05,
                    trunk * 1.55,
                    sides,
                    skirt,
                );
            }
            // The head: fans on stalks about as long as their blades, the youngest standing up
            // in the middle, older ones round them spreading out, the oldest hanging down and
            // browning over the skirt. A round head reaching about a fifth of the palm's height
            // from the trunk, stalks included, as the world's crown says.
            let crown = Vec3::Y * 0.82;
            // Far off fewer fans without their hanging tips, so the head keeps its outline.
            let fans = if near { 30 } else { 12 };
            for k in 0..fans {
                let age = (k as f32 + 0.5) / fans as f32;
                let turn = k as f32 * 2.4 + rng.range(0.0, 0.3);
                let tilt = 0.15 + 2.05 * age + rng.range(-0.1, 0.1);
                let shade = rng.range(0.85, 1.1);
                let colour = if age > 0.85 {
                    rgb(0.52 * shade, 0.45 * shade, 0.28 * shade)
                } else {
                    rgb(0.36 * shade, 0.44 * shade, 0.27 * shade)
                };
                let stalk = rng.range(0.08, 0.1);
                let radius = rng.range(0.085, 0.1) * if near { 1.0 } else { 1.15 };
                m.fan(crown, leaning(tilt, turn), stalk, radius, near, colour);
            }
        }
        Form::Evergreen | Form::Beech | Form::Pine => {
            // Broadleaf and pine: a trunk under a rounded or flat crown whose
            // top is the plant's top.
            let bark = rgb(0.35, 0.28, 0.22);
            let (r, squash, leaf) = match form {
                Form::Evergreen => (0.36, 1.0, leafy(0.22, 0.32, 0.15)),
                Form::Beech => (0.3, 1.15, leafy(0.30, 0.42, 0.19)),
                _ => (0.2, 0.5, leafy(0.19, 0.29, 0.15)),
            };
            let centre = Vec3::Y * (1.0 - r * squash);
            m.tube(
                Vec3::ZERO,
                centre,
                trunk,
                trunk * 0.55,
                if near { 6 } else { 4 },
                bark,
            );
            m.ball(centre, r, squash, detail, leaf);
            if near {
                for k in 0..4 {
                    let side = centre + leaning(1.6, k as f32 * 1.6) * r * 0.6
                        - Vec3::Y * r * squash * 0.2;
                    m.ball(side, r * 0.6, squash, detail, leaf);
                }
            }
        }
        Form::Spruce | Form::Cypress => {
            // Conifer spires: stacked cones, or one slim column.
            let leaf = rgb(0.15, 0.25, 0.13);
            m.tube(
                Vec3::ZERO,
                Vec3::Y * 0.1,
                0.022,
                0.02,
                4,
                rgb(0.33, 0.26, 0.2),
            );
            if form == Form::Spruce {
                let tiers = if near { 5 } else { 3 };
                for t in 0..tiers {
                    let y = 0.08 + 0.92 * t as f32 / tiers as f32;
                    let r = 0.17 * (1.0 - t as f32 / tiers as f32) + 0.03;
                    m.tube(
                        Vec3::Y * y,
                        Vec3::Y * (y + 0.3).min(1.0),
                        r,
                        0.005,
                        if near { 8 } else { 5 },
                        leaf,
                    );
                }
            } else {
                m.pod(Vec3::Y * 0.05, Vec3::Y, 0.09, detail, leaf);
            }
        }
        Form::Shrub
        | Form::Creosote
        | Form::Bursage
        | Form::Grass
        | Form::Ocotillo
        | Form::Cholla
        | Form::SmokeTree
        | Form::PaloVerde => {}
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_has_its_slot() {
        for (i, form) in FORMS.iter().enumerate() {
            assert_eq!(slot(*form), i, "{form:?}");
        }
    }

    #[test]
    fn triangles_face_the_way_their_normals_point() {
        // Two-sided lighting flips normals on back faces, so a triangle wound
        // against its normals is lit from the wrong side.
        for form in FORMS {
            for near in [true, false] {
                let m = build(form, near);
                let at = |i: &u32| m.vertices.get(*i as usize).copied();
                for t in m.indices.chunks(3) {
                    let [Some(a), Some(b), Some(c)] =
                        [t.first(), t.get(1), t.get(2)].map(|i| i.and_then(at))
                    else {
                        continue;
                    };
                    let p = |v: Vertex| Vec3::from_array(v.pos);
                    let n = |v: Vertex| {
                        let [x, y, z, _] = v.normal;
                        Vec3::new(f32::from(x), f32::from(y), f32::from(z))
                    };
                    let face = (p(b) - p(a)).cross(p(c) - p(a));
                    let normal = n(a) + n(b) + n(c);
                    // Skip slivers too small to have a direction.
                    if face.length() > 1e-7 {
                        assert!(
                            face.dot(normal) > 0.0,
                            "{form:?} near={near}: a triangle faces inwards"
                        );
                    }
                }
            }
        }
    }

    /// A trunk is drawn as thick at the root as it is felt.
    #[test]
    fn trunks_are_drawn_as_thick_as_they_are_felt() {
        for form in [Form::Palm, Form::Evergreen, Form::Beech, Form::Pine] {
            for near in [true, false] {
                let root = build(form, near)
                    .vertices
                    .iter()
                    .map(|v| v.pos)
                    .filter(|[_, y, _]| y.abs() < 1e-5)
                    .fold(0.0, |r, [x, _, z]| Vec2::new(x, z).length().max(r));
                let drawn = root * form.crown_share() / mesh_spread(form);
                assert!(
                    (drawn - form.girth()).abs() < 0.03 * form.girth(),
                    "{form:?} near={near}: drawn {drawn}, felt {}",
                    form.girth()
                );
            }
        }
    }

    /// A plant drawn trampled, its trunk with its own instance and each stem's mesh in the
    /// stem's frame, is the plant drawn whole, so nothing goes missing or jumps when it is
    /// first touched.
    #[test]
    fn a_plant_drawn_stem_by_stem_is_the_plant_whole() {
        for form in FORMS.into_iter().filter(|f| !f.stems().is_empty()) {
            for near in [true, false] {
                let mut pieces = Mesh::default();
                base(&mut pieces, form, near);
                for (i, stem) in form.stems().iter().enumerate() {
                    for v in stem_mesh(form, i, near).vertices {
                        let at = stem.root + stem.turn * Vec3::from_array(v.pos);
                        pieces.vertices.push(Vertex::new(at, Vec3::Y, v.colour));
                    }
                }
                let whole = build(form, near);
                assert_eq!(pieces.vertices.len(), whole.vertices.len(), "{form:?}");
                for (a, b) in pieces.vertices.iter().zip(&whole.vertices) {
                    let d = Vec3::from_array(a.pos).distance(Vec3::from_array(b.pos));
                    assert!(d < 1e-4, "{form:?} near={near}: a vertex {d} off");
                }
            }
        }
    }

    #[test]
    fn plant_meshes_are_whole_and_about_a_metre_tall() {
        for form in FORMS {
            for near in [true, false] {
                let m = build(form, near);
                let n = m.vertices.len() as u32;
                assert!(
                    !m.indices.is_empty() && m.indices.len().is_multiple_of(3),
                    "{form:?}"
                );
                assert!(m.indices.iter().all(|&i| i < n), "{form:?}");
                let top = m
                    .vertices
                    .iter()
                    .map(|v| v.pos)
                    .fold(0.0, |top, [_, y, _]| y.max(top));
                assert!(
                    (0.6..1.3).contains(&top),
                    "{form:?} near={near} is {top} tall"
                );
            }
        }
    }
}
