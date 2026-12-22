//! The town drawn: buildings and the street furniture standing in it, built once on the CPU into
//! chunks of a static mesh, each with a detailed version for near the eye (windows, doors, signs
//! with their names, chain-link fabric, wires) and a plain one for far off and for shadows. A
//! prop that is live in the solver is drawn by the simulation instead: each prop has its own run
//! of its chunk's furniture, and the chunk is drawn round the runs of those hidden, so nothing is
//! rebuilt when the solver takes a prop over or gives it back.
//!
//! Paint on the roads (centre lines, parking bays) is drawn here too, a hair above the ground.

use super::{Kit, Pass, VERTEX_LAYOUT, Vertex, shadow_source};
use crate::sets::borrego::furniture::Design;
use crate::sets::borrego::look::Mesh;
use crate::sets::borrego::mesh;
use ::mesh::Frustum;
use crate::borrego_world::{Block, Building, Covering, DRUM_ROOF, Finish, Shape, Town, Use, World};
use glam::{Mat3, Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;
use vehicles::look::Surface;
use wgpu::util::DeviceExt;

/// Edge of a chunk, metres.
const CHUNK: f32 = 120.0;
/// Chunks nearer the eye than this get the detailed buildings...
const DETAIL: f32 = 180.0;
/// ...and their furniture fine detail; furniture is not drawn at all beyond the next.
const FINE: f32 = 90.0;
const FURNITURE: f32 = 400.0;
/// Furniture casts shadows only this near the eye: farther, its shadows are thinner than a
/// shadow map's texel anyway.
const FURNITURE_SHADOW: f32 = 60.0;

/// How many chunks' far furniture may be built in a frame.
const BUILDS_A_FRAME: usize = 2;

/// What the solver has taken over from the standing drawing (props, then wire spans), and a
/// number that changes whenever that does.
pub type Hidden<'a> = (&'a [bool], &'a [bool], u64);

/// A part of the town's mesh.
struct Chunk {
    lo: Vec3,
    hi: Vec3,
    /// Building vertices in the shared buffer: detailed, then plain.
    detailed: Range<u32>,
    plain: Range<u32>,
    /// Props and spans standing in it, by index.
    props: Vec<usize>,
    spans: Vec<usize>,
    /// Its standing furniture as drawn last, once built.
    furniture: Option<Furniture>,
    /// What was hidden when it was last built.
    hidden: Vec<bool>,
}

/// A chunk's standing furniture: a buffer holding the coarse drawing then the full one, each
/// prop's (then each span's) vertices in a run of their own, and what to draw of each with the
/// hidden ones left out.
struct Furniture {
    buffer: Option<wgpu::Buffer>,
    coarse: Vec<Range<u32>>,
    fine: Vec<Range<u32>>,
    shown_coarse: Vec<Range<u32>>,
    shown_fine: Vec<Range<u32>>,
}

impl Furniture {
    /// What to draw with `hidden` left out: the runs of the props shown, joined where they meet.
    fn show(&mut self, hidden: &[bool]) {
        let runs = |all: &[Range<u32>]| {
            let mut out: Vec<Range<u32>> = Vec::new();
            for (k, r) in all.iter().enumerate() {
                if hidden.get(k).copied().unwrap_or(false) || r.is_empty() {
                    continue;
                }
                match out.last_mut() {
                    Some(last) if last.end == r.start => last.end = r.end,
                    _ => out.push(r.clone()),
                }
            }
            out
        };
        self.shown_coarse = runs(&self.coarse);
        self.shown_fine = runs(&self.fine);
    }
}

pub struct TownDraw {
    pipeline: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    buildings: Option<wgpu::Buffer>,
    chunks: Vec<Chunk>,
    props: Vec<Design>,
    spans: Vec<Design>,
    version: Option<u64>,
    /// Per pass, the chunks to draw: the chunk, whether in detail, and its furniture (none,
    /// coarse or fine).
    draws: Vec<Vec<(usize, bool, Option<bool>)>>,
}

impl TownDraw {
    pub fn new(kit: &Kit, world: &World) -> TownDraw {
        let origin = world
            .town()
            .map_or(Vec3::ZERO, |t| Vec3::new(t.centre().x, 0.0, t.centre().y));
        let scene = format!(
            "{}{}{}",
            include_str!("common.wgsl"),
            include_str!("lit.wgsl"),
            super::dynamic::bodies_shader(origin)
        );
        let pipeline = kit.pipeline(
            "town",
            &scene,
            "vs_main",
            Pass::Scene,
            &[Some(VERTEX_LAYOUT)],
        );
        let shadow = kit.pipeline(
            "town shadow",
            &shadow_source(),
            "vs_terrain",
            Pass::Shadow,
            &[Some(VERTEX_LAYOUT)],
        );
        let mut draw = TownDraw {
            pipeline,
            shadow,
            buildings: None,
            chunks: Vec::new(),
            props: Vec::new(),
            spans: Vec::new(),
            version: None,
            draws: Vec::new(),
        };
        if let Some(town) = world.town() {
            draw.build(kit.device, world, town);
        }
        draw
    }

    fn build(&mut self, device: &wgpu::Device, world: &World, town: &Town) {
        self.props = crate::sets::borrego::furniture::designs(town);
        self.spans = crate::sets::borrego::furniture::span_designs(town);
        let key = |p: Vec2| ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
        let mut keys: Vec<(i32, i32)> = Vec::new();
        let slot =
            |k: (i32, i32), keys: &mut Vec<(i32, i32)>| match keys.iter().position(|c| *c == k) {
                Some(i) => i,
                None => {
                    keys.push(k);
                    keys.len() - 1
                }
            };
        let mut by_chunk: Vec<(Vec<usize>, Vec<usize>, Vec<usize>)> = Vec::new();
        let mut file = |i: usize, which: usize, p: Vec2, keys: &mut Vec<(i32, i32)>| {
            let s = slot(key(p), keys);
            while by_chunk.len() <= s {
                by_chunk.push(Default::default());
            }
            if let Some(entry) = by_chunk.get_mut(s) {
                match which {
                    0 => entry.0.push(i),
                    1 => entry.1.push(i),
                    _ => entry.2.push(i),
                }
            }
        };
        for (i, b) in town.buildings().iter().enumerate() {
            file(i, 0, b.front, &mut keys);
        }
        for (i, d) in self.props.iter().enumerate() {
            file(i, 1, d.frame.pos.as_vec3().xz(), &mut keys);
        }
        for (i, d) in self.spans.iter().enumerate() {
            file(i, 2, d.frame.pos.as_vec3().xz(), &mut keys);
        }
        let mut verts: Vec<Vertex> = Vec::new();
        for (buildings, props, spans) in by_chunk {
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            let mut grow = |m: &Mesh| {
                for p in &m.positions {
                    lo = lo.min(*p);
                    hi = hi.max(*p);
                }
            };
            let mut detailed = Mesh::default();
            let mut plain = Mesh::default();
            for &i in &buildings {
                if let Some(b) = town.buildings().get(i) {
                    building(b, true, &mut detailed);
                    building(b, false, &mut plain);
                }
            }
            grow(&detailed);
            let mut standing = Mesh::default();
            for &i in &props {
                if let Some(d) = self.props.get(i) {
                    d.draw_standing(false, &mut standing);
                }
            }
            for &i in &spans {
                if let Some(d) = self.spans.get(i) {
                    d.draw_standing(false, &mut standing);
                }
            }
            grow(&standing);
            if lo.x > hi.x {
                continue;
            }
            let start = verts.len() as u32;
            push(&detailed, &mut verts);
            let middle = verts.len() as u32;
            push(&plain, &mut verts);
            let end = verts.len() as u32;
            self.chunks.push(Chunk {
                lo,
                hi,
                detailed: start..middle,
                plain: middle..end,
                props,
                spans,
                furniture: None,
                hidden: Vec::new(),
            });
        }
        // The paint is one more chunk, drawn only in detail, so it casts no shadow.
        let paint_start = verts.len() as u32;
        paint(world, town, &mut verts);
        let paint_end = verts.len() as u32;
        if paint_end > paint_start {
            let (lo, hi) = verts
                .iter()
                .skip(paint_start as usize)
                .map(|v| Vec3::from(v.pos))
                .fold(
                    (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                    |(lo, hi), p| (lo.min(p), hi.max(p)),
                );
            self.chunks.push(Chunk {
                lo,
                hi,
                detailed: paint_start..paint_end,
                plain: paint_start..paint_start,
                props: Vec::new(),
                spans: Vec::new(),
                furniture: None,
                hidden: Vec::new(),
            });
        }
        eprintln!(
            "town: {} buildings in {} chunks, {} triangles drawn standing",
            town.buildings().len(),
            self.chunks.len(),
            verts.len() / 3
        );
        if !verts.is_empty() {
            self.buildings = Some(
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("town"),
                    contents: bytemuck::cast_slice(&verts),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            );
        }
    }

    /// Takes in what the solver has taken over, and chooses each pass's chunks: `passes` are
    /// the view's then each cascade's clip planes.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        eye: Vec3,
        passes: &[Frustum],
        hidden: Hidden,
    ) {
        let (props, spans, version) = hidden;
        if self.version != Some(version) {
            self.version = Some(version);
            for chunk in &mut self.chunks {
                let now: Vec<bool> = chunk
                    .props
                    .iter()
                    .map(|&i| props.get(i).copied().unwrap_or(false))
                    .chain(
                        chunk
                            .spans
                            .iter()
                            .map(|&i| spans.get(i).copied().unwrap_or(false)),
                    )
                    .collect();
                if now != chunk.hidden
                    && let Some(f) = &mut chunk.furniture
                {
                    f.show(&now);
                }
                chunk.hidden = now;
            }
        }
        for list in &mut self.draws {
            list.clear();
        }
        if self.draws.len() < passes.len() {
            self.draws.resize_with(passes.len(), Vec::new);
        }
        let mut builds = BUILDS_A_FRAME;
        for (pass, (planes, list)) in passes.iter().zip(&mut self.draws).enumerate() {
            for (i, chunk) in self.chunks.iter_mut().enumerate() {
                if !planes.sees_box(chunk.lo, chunk.hi) {
                    continue;
                }
                let centre = (chunk.lo + chunk.hi) * 0.5;
                let d = (centre - eye).length() - (chunk.hi - chunk.lo).length() * 0.5;
                let near = pass == 0 && d < DETAIL;
                let reach = if pass == 0 {
                    FURNITURE
                } else {
                    FURNITURE_SHADOW
                };
                let shown = d < reach && !(chunk.props.is_empty() && chunk.spans.is_empty());
                // Near the eye at once, so nothing goes missing; far off a few a frame, so a
                // first sight of the town is not one long frame. Built once: what the solver
                // takes over is only left out of the drawing.
                if shown && chunk.furniture.is_none() && (d < FINE || builds > 0) {
                    builds = builds.saturating_sub(1);
                    chunk.furniture = Some(furniture(device, chunk, &self.props, &self.spans));
                }
                list.push((i, near, shown.then_some(pass == 0 && d < FINE)));
            }
        }
    }

    /// Builds at once all the furniture the eye would see, for a first frame with nothing to
    /// come in.
    pub fn settle(&mut self, device: &wgpu::Device, eye: Vec3) {
        for chunk in &mut self.chunks {
            let centre = (chunk.lo + chunk.hi) * 0.5;
            let d = (centre - eye).length() - (chunk.hi - chunk.lo).length() * 0.5;
            if d < FURNITURE
                && chunk.furniture.is_none()
                && !(chunk.props.is_empty() && chunk.spans.is_empty())
            {
                chunk.furniture = Some(furniture(device, chunk, &self.props, &self.spans));
            }
        }
    }

    /// Draws pass `pass` (0 the view, then each cascade) of what `prepare` chose.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, which: usize) {
        let Some(list) = self.draws.get(which) else {
            return;
        };
        pass.set_pipeline(if which == 0 {
            &self.pipeline
        } else {
            &self.shadow
        });
        if let Some(b) = &self.buildings {
            pass.set_vertex_buffer(0, b.slice(..));
            for &(i, near, _) in list {
                if let Some(c) = self.chunks.get(i) {
                    let range = if near {
                        c.detailed.clone()
                    } else {
                        c.plain.clone()
                    };
                    if !range.is_empty() {
                        pass.draw(range, 0..1);
                    }
                }
            }
        }
        for &(i, _, furniture) in list {
            let Some(fine) = furniture else { continue };
            if let Some(f) = self.chunks.get(i).and_then(|c| c.furniture.as_ref())
                && let Some(buffer) = &f.buffer
            {
                let runs = if fine { &f.shown_fine } else { &f.shown_coarse };
                if !runs.is_empty() {
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    for range in runs {
                        pass.draw(range.clone(), 0..1);
                    }
                }
            }
        }
    }
}

/// A chunk's standing furniture, every prop and span in it: the coarse drawing, then the full
/// one, in one buffer, each one's vertices a run of their own; shown without what is hidden now.
fn furniture(
    device: &wgpu::Device,
    chunk: &Chunk,
    props: &[Design],
    spans: &[Design],
) -> Furniture {
    let designs: Vec<Option<&Design>> = chunk
        .props
        .iter()
        .map(|&i| props.get(i))
        .chain(chunk.spans.iter().map(|&i| spans.get(i)))
        .collect();
    let mut verts = Vec::new();
    let runs = |fine: bool, verts: &mut Vec<Vertex>| -> Vec<Range<u32>> {
        designs
            .iter()
            .map(|d| {
                let start = verts.len() as u32;
                if let Some(d) = d {
                    let mut m = Mesh::default();
                    d.draw_standing(fine, &mut m);
                    push(&m, verts);
                }
                start..verts.len() as u32
            })
            .collect()
    };
    let coarse = runs(false, &mut verts);
    let fine = runs(true, &mut verts);
    let buffer = (!verts.is_empty()).then(|| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("town furniture"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        })
    });
    let mut f = Furniture {
        buffer,
        coarse,
        fine,
        shown_coarse: Vec::new(),
        shown_fine: Vec::new(),
    };
    f.show(&chunk.hidden);
    f
}

/// Appends a mesh's triangles, three vertices each.
fn push(m: &Mesh, out: &mut Vec<Vertex>) {
    for t in &m.tris {
        for &i in t {
            let i = i as usize;
            if let (Some(p), Some(n), Some(c)) =
                (m.positions.get(i), m.normals.get(i), m.colours.get(i))
            {
                out.push(Vertex::new(*p, *n, *c));
            }
        }
    }
}

fn srgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

/// A colour made of `surface`.
const fn made(c: [u8; 3], surface: Surface) -> [u8; 4] {
    [c[0], c[1], c[2], surface as u8]
}

/// `colour` darkened to `share` of itself, keeping what it is made of: dirt and shade.
fn darker(colour: [u8; 4], share: f32) -> [u8; 4] {
    let d = |v: u8| (f32::from(v) * share).round().clamp(0.0, 255.0) as u8;
    [d(colour[0]), d(colour[1]), d(colour[2]), colour[3]]
}

/// The town's paint colours, as sRGB.
const STUCCO: [[u8; 3]; 8] = [
    [222, 206, 178],
    [236, 230, 216],
    [214, 168, 136],
    [206, 196, 170],
    [190, 150, 120],
    [178, 202, 192],
    [216, 184, 120],
    [196, 196, 200],
];
const METAL: [[u8; 3]; 6] = [
    [232, 232, 228],
    [178, 182, 186],
    [160, 186, 166],
    [150, 190, 196],
    [228, 216, 184],
    [170, 120, 90],
];
/// Sign boards: the board and its lettering.
const BOARD: [([u8; 3], [u8; 3]); 6] = [
    ([178, 34, 30], [245, 240, 225]),
    ([30, 60, 120], [240, 236, 220]),
    ([236, 206, 90], [40, 30, 20]),
    ([40, 100, 60], [240, 236, 220]),
    ([238, 234, 222], [150, 40, 30]),
    ([30, 30, 30], [236, 190, 60]),
];
const ADOBE: [u8; 4] = made([176, 128, 92], Surface::Masonry);
const WOOD: [u8; 4] = made([118, 90, 64], Surface::Timber);
const CONCRETE: [u8; 4] = made([172, 168, 160], Surface::Tar);
const TAR: [u8; 4] = made([104, 100, 94], Surface::Tar);
/// Window glass: dark, and it shows the sky.
const GLASS: [u8; 4] = made([60, 76, 88], Surface::Glass);
/// Painted window and door trim.
const TRIM: [u8; 4] = made([240, 238, 230], Surface::Satin);
/// Aluminium shop-window frames.
const ALUMINIUM: [u8; 4] = made([176, 178, 180], Surface::Metal);
/// A door's paint.
const DOOR: [u8; 4] = made([96, 70, 50], Surface::Satin);
/// The galvanised casing of a swamp cooler on a roof.
const COOLER: [u8; 4] = made([168, 172, 170], Surface::Sheet);

fn finish_colour(f: Finish) -> [u8; 4] {
    let at = |list: &[[u8; 3]], i: u8| list.get(usize::from(i) % list.len()).copied();
    match f {
        Finish::Stucco(i) => at(&STUCCO, i).map_or(TRIM, |c| made(c, Surface::Stucco)),
        Finish::Adobe => ADOBE,
        Finish::Wood => WOOD,
        Finish::Metal(i) => at(&METAL, i).map_or(TRIM, |c| made(c, Surface::Sheet)),
        Finish::Concrete => CONCRETE,
        Finish::Roof(0) => TAR,
        Finish::Roof(1) => made([156, 74, 52], Surface::Tile),
        Finish::Roof(_) => made([98, 82, 66], Surface::Tar),
        Finish::Board(i) => BOARD
            .get(usize::from(i) % BOARD.len())
            .map_or(TRIM, |b| made(b.0, Surface::Satin)),
    }
}

/// A block's own axes, its centre and half extents.
fn axes(b: &Block) -> Mat3 {
    mesh::upright(b.right)
}

/// Appends a building's drawing: each solid as it is, and near the eye the main mass's detail:
/// a dirty plinth, a parapet (a stepped false front on a shop), a cooler on the roof, windows
/// and doors in frames, and signs with the building's name.
fn building(b: &Building, detail: bool, out: &mut Mesh) {
    let main_colour = b.blocks.first().map_or(TRIM, |k| finish_colour(k.finish));
    for (k, block) in b.blocks.iter().enumerate() {
        let colour = finish_colour(block.finish);
        let a = axes(block);
        match block.shape {
            Shape::Box => {
                let flat_roof = k == 0 && !matches!(block.finish, Finish::Metal(_));
                let canopy = b.kind == Use::Station
                    && matches!(block.finish, Finish::Metal(0))
                    && block.half.x > 4.0;
                let fascia = made([190, 36, 30], Surface::Gloss);
                mesh::cuboid_faces(out, block.centre, block.half, a, |axis, s| {
                    match (axis, s > 0.0) {
                        (1, true) if flat_roof => TAR,
                        (0 | 2, _) if canopy => fascia,
                        _ => colour,
                    }
                });
                if k == 0 && detail {
                    plinth(b, block, colour, out);
                }
                if flat_roof && detail {
                    parapet(b, block, colour, out);
                    cooler(b, block, out);
                }
                if let Finish::Board(i) = block.finish
                    && detail
                    && let Some(name) = b.name
                {
                    let ink = BOARD
                        .get(usize::from(i) % BOARD.len())
                        .map_or(GLASS, |p| made(p.1, Surface::Satin));
                    let normal = Vec3::new(b.facing.x, 0.0, b.facing.y);
                    let face = block.centre + normal * block.half.z;
                    let right = normal.cross(Vec3::Y).normalize_or(Vec3::X);
                    // A painted border inset round the board's face.
                    let (w, h) = (block.half.x, block.half.y);
                    let up = Vec3::Y;
                    let edge = (h * 0.12).min(0.08);
                    for (c, half) in [
                        (
                            face + up * (h - edge * 1.5),
                            Vec2::new(w - edge, edge * 0.5),
                        ),
                        (
                            face - up * (h - edge * 1.5),
                            Vec2::new(w - edge, edge * 0.5),
                        ),
                        (
                            face + right * (w - edge * 1.5),
                            Vec2::new(edge * 0.5, h - edge),
                        ),
                        (
                            face - right * (w - edge * 1.5),
                            Vec2::new(edge * 0.5, h - edge),
                        ),
                    ] {
                        let (r, u) = (right * half.x, up * half.y);
                        let band = [c - r - u, c + r - u, c + r + u, c - r + u];
                        mesh::face(out, band.map(|p| ::mesh::lift(p, normal)), ink);
                    }
                    let width = w * 2.0 * 0.8;
                    let chars = name.chars().count().max(1) as f32;
                    let size = (h * 2.0 * 0.55).min(width / (chars * 6.0 / 7.0));
                    mesh::letters(out, name, face, -right, normal, size, ink);
                }
            }
            Shape::Gable => gable(out, block, colour, main_colour, detail),
            Shape::Drum => {
                let foot = block.centre - Vec3::Y * block.half.y;
                mesh::prism(
                    out,
                    foot,
                    (0.0, block.half.y * 2.0),
                    (block.half.x, block.half.x),
                    16,
                    colour,
                );
                mesh::prism(
                    out,
                    foot + Vec3::Y * block.half.y * 2.0,
                    (0.0, DRUM_ROOF.0),
                    (block.half.x, DRUM_ROOF.1),
                    16,
                    colour,
                );
                if detail {
                    // A catwalk ring round the tank's foot.
                    mesh::prism(
                        out,
                        foot - Vec3::Y * 0.1,
                        (0.0, 0.1),
                        (block.half.x + 0.8, block.half.x + 0.8),
                        16,
                        made([90, 92, 92], Surface::Cast),
                    );
                }
            }
        }
        if k == 0 && detail {
            openings(b, block, out);
        }
    }
}

/// The walls of a box: outward normal, the way along the wall, its half length, and how far the
/// wall stands from the centre.
fn walls(block: &Block) -> [(Vec3, Vec3, f32, f32); 4] {
    let a = axes(block);
    [
        (a.z_axis, a.x_axis, block.half.x, block.half.z),
        (-a.z_axis, a.x_axis, block.half.x, block.half.z),
        (a.x_axis, a.z_axis, block.half.z, block.half.x),
        (-a.x_axis, a.z_axis, block.half.z, block.half.x),
    ]
}

/// An upright board `half` (along, up, out) on the wall with outward `normal`, centred at `c`.
fn slab(out: &mut Mesh, c: Vec3, normal: Vec3, half: Vec3, colour: [u8; 4]) {
    let along = Vec3::Y.cross(normal).normalize_or(Vec3::X);
    mesh::cuboid(
        out,
        c,
        half,
        Mat3::from_cols(along, Vec3::Y, normal),
        colour,
    );
}

/// A band round a main mass's foot, standing a little proud and darker: the slab's edge and
/// footing, with splashed dirt where the rare rain throws it up. It stops at the floor, so it
/// passes under every door.
fn plinth(b: &Building, block: &Block, colour: [u8; 4], out: &mut Mesh) {
    if matches!(b.kind, Use::Tower) {
        return;
    }
    let (low, high) = (b.floor - 0.4, b.floor);
    let c = Vec3::new(block.centre.x, (low + high) * 0.5, block.centre.z);
    let half = Vec3::new(block.half.x + 0.03, (high - low) * 0.5, block.half.z + 0.03);
    mesh::cuboid(out, c, half, axes(block), darker(colour, 0.84));
}

/// A flat roof's parapet: a low wall round the edge with a coping on top. A shop's front rises
/// higher in the middle, a false front stepped or flat as the building's own number says.
fn parapet(b: &Building, block: &Block, colour: [u8; 4], out: &mut Mesh) {
    let facing = Vec3::new(b.facing.x, 0.0, b.facing.y);
    let top = block.centre.y + block.half.y;
    let shop = matches!(b.kind, Use::Shop | Use::Station);
    let rise = if shop { 0.45 + 0.4 * b.variety } else { 0.22 };
    let thick = 0.12;
    let coping = if b.variety > 0.5 {
        TRIM
    } else {
        darker(colour, 0.85)
    };
    for (normal, _, half_len, depth) in walls(block) {
        let base = block.centre + normal * (depth - thick * 0.5);
        let at = Vec3::new(base.x, top + rise * 0.5, base.z);
        let half = Vec3::new(half_len, rise * 0.5, thick * 0.5);
        slab(out, at, normal, half, colour);
        let cap = Vec3::new(at.x, top + rise + 0.03, at.z) + normal * 0.02;
        slab(
            out,
            cap,
            normal,
            Vec3::new(half_len + 0.04, 0.03, thick * 0.5 + 0.04),
            coping,
        );
        if shop && normal.dot(facing) > 0.7 {
            // The false front: a raised middle, in two steps on some.
            let steps = if b.variety > 0.35 { 2 } else { 1 };
            for k in 0..steps {
                let w = half_len * (0.55 - 0.2 * k as f32);
                let h0 = top + rise + 0.06 + 0.5 * k as f32;
                let h1 = h0 + 0.5;
                let c = Vec3::new(base.x, (h0 + h1) * 0.5, base.z);
                slab(out, c, normal, Vec3::new(w, 0.25, thick * 0.5), colour);
                let cap = Vec3::new(c.x, h1 + 0.03, c.z) + normal * 0.02;
                slab(
                    out,
                    cap,
                    normal,
                    Vec3::new(w + 0.04, 0.03, thick * 0.5 + 0.04),
                    coping,
                );
            }
        }
    }
}

/// A swamp cooler on a house's or shop's flat roof, as most in the desert have: a louvred box
/// on a short stand, with its duct going down into the roof.
fn cooler(b: &Building, block: &Block, out: &mut Mesh) {
    if !matches!(b.kind, Use::House | Use::Shop | Use::Motel) || b.variety < 0.2 {
        return;
    }
    let a = axes(block);
    let top = block.centre.y + block.half.y;
    let off = a.x_axis * block.half.x * (b.variety - 0.6) + a.z_axis * block.half.z * 0.3;
    let c = Vec3::new(block.centre.x, top, block.centre.z) + off;
    mesh::cuboid(
        out,
        c + Vec3::Y * 0.12,
        Vec3::new(0.5, 0.12, 0.5),
        a,
        darker(COOLER, 0.6),
    );
    mesh::cuboid(
        out,
        c + Vec3::Y * 0.7,
        Vec3::new(0.48, 0.46, 0.48),
        a,
        COOLER,
    );
    // Louvres, dark slots, on two opposite sides only: half the triangles of all four,
    // and from the street a cooler shows one or two of its sides anyway.
    for normal in [a.x_axis, -a.x_axis] {
        for row in 0..4 {
            let p = c + Vec3::Y * (0.4 + row as f32 * 0.17) + normal * 0.485;
            slab(
                out,
                p,
                normal,
                Vec3::new(0.38, 0.025, 0.01),
                darker(COOLER, 0.45),
            );
        }
    }
    mesh::cuboid(
        out,
        c + Vec3::Y * 0.5 - a.z_axis * 0.7,
        Vec3::new(0.25, 0.12, 0.3),
        a,
        darker(COOLER, 0.85),
    );
}

/// A gable roof over `block`: two sloping faces of roof `colour` and two gable ends of the
/// walls' colour; near the eye, fascia boards along the eaves and a ridge cap.
fn gable(out: &mut Mesh, block: &Block, colour: [u8; 4], walls: [u8; 4], detail: bool) {
    let a = axes(block);
    let c = block.centre;
    let (x, y, z) = (
        a.x_axis * block.half.x,
        a.y_axis * block.half.y,
        a.z_axis * block.half.z,
    );
    let (r0, r1) = (c - x + y, c + x + y);
    let (f0, f1) = (c - x - y - z, c + x - y - z);
    let (b0, b1) = (c - x - y + z, c + x - y + z);
    mesh::face(out, [f0, f1, r1, r0], colour);
    mesh::face(out, [b1, b0, r0, r1], colour);
    mesh::face(out, [b0, f0, r0], walls);
    mesh::face(out, [f1, b1, r1], walls);
    if detail {
        let board = made([226, 222, 210], Surface::Timber);
        for side in [-1.0f32, 1.0] {
            let eave = c - y + z * side - a.z_axis * side * 0.02;
            let at = eave - Vec3::Y * 0.09;
            mesh::cuboid(
                out,
                at,
                Vec3::new(block.half.x + 0.02, 0.09, 0.025),
                a,
                board,
            );
        }
        mesh::cuboid(
            out,
            c + y,
            Vec3::new(block.half.x + 0.02, 0.05, 0.12),
            a,
            darker(colour, 0.85),
        );
    }
}

/// A window: glass in a frame standing proud of the wall, a sill below, and (on a house) a
/// cross of glazing bars.
struct Window {
    frame: [u8; 4],
    bars: bool,
    sill: bool,
}

/// Windows and doors on a building's main mass: what kind and how many by what it is.
fn openings(b: &Building, block: &Block, out: &mut Mesh) {
    let facing = Vec3::new(b.facing.x, 0.0, b.facing.y);
    let floor = b.floor;
    let top = block.centre.y + block.half.y;
    let house = Window {
        frame: TRIM,
        bars: true,
        sill: true,
    };
    let shopfront = Window {
        frame: ALUMINIUM,
        bars: false,
        sill: false,
    };
    let plain = Window {
        frame: ALUMINIUM,
        bars: false,
        sill: true,
    };
    for (normal, along, half_len, depth) in walls(block) {
        let front = normal.dot(facing) > 0.7;
        let wall = block.centre + normal * depth;
        let right = normal.cross(Vec3::Y).normalize_or(along);
        let at = |s: f32, y: f32| Vec3::new(wall.x, floor + y, wall.z) + along * s;
        let window = |out: &mut Mesh, s: f32, y0: f32, w: f32, h: f32, kind: &Window| {
            let c = at(s, y0 + h * 0.5);
            let glass_at = c + normal * 0.012;
            let (r, u) = (right * (w * 0.5), Vec3::Y * (h * 0.5));
            mesh::face(
                out,
                [
                    glass_at - r - u,
                    glass_at - r + u,
                    glass_at + r + u,
                    glass_at + r - u,
                ],
                GLASS,
            );
            let f = 0.05;
            for (p, half) in [
                (c + u, Vec3::new(w * 0.5 + f, f, 0.04)),
                (c - u, Vec3::new(w * 0.5 + f, f, 0.04)),
                (c + r, Vec3::new(f, h * 0.5, 0.04)),
                (c - r, Vec3::new(f, h * 0.5, 0.04)),
            ] {
                slab(out, p, normal, half, kind.frame);
            }
            if kind.bars {
                slab(out, c, normal, Vec3::new(w * 0.5, 0.02, 0.025), kind.frame);
                slab(out, c, normal, Vec3::new(0.02, h * 0.5, 0.025), kind.frame);
            } else if w > 2.5 {
                // A big pane is glazed in panels.
                let n = (w / 1.8).ceil() as i32;
                for k in 1..n {
                    let p = c - r + right * (w * k as f32 / n as f32);
                    slab(out, p, normal, Vec3::new(0.03, h * 0.5, 0.035), kind.frame);
                }
            }
            if kind.sill {
                let p = c - u - Vec3::Y * (f + 0.03) + normal * 0.05;
                slab(
                    out,
                    p,
                    normal,
                    Vec3::new(w * 0.5 + 0.12, 0.03, 0.08),
                    darker(TRIM, 0.9),
                );
            }
        };
        let door = |out: &mut Mesh, s: f32, w: f32, h: f32, paint: [u8; 4], glazed: bool| {
            let c = at(s, h * 0.5);
            let (r, u) = (right * (w * 0.5), Vec3::Y * (h * 0.5));
            let leaf = c + normal * 0.012;
            mesh::face(
                out,
                [leaf - r - u, leaf - r + u, leaf + r + u, leaf + r - u],
                paint,
            );
            let f = 0.06;
            for (p, half) in [
                (c + u, Vec3::new(w * 0.5 + f, f, 0.05)),
                (c + r, Vec3::new(f, h * 0.5, 0.05)),
                (c - r, Vec3::new(f, h * 0.5, 0.05)),
            ] {
                slab(out, p, normal, half, TRIM);
            }
            if glazed {
                let g = c + Vec3::Y * 0.25 + normal * 0.016;
                let (r, u) = (right * (w * 0.35), Vec3::Y * (h * 0.3));
                mesh::face(out, [g - r - u, g - r + u, g + r + u, g + r - u], GLASS);
            }
            // The handle, and a threshold strip at the sill: thin, as there is no collider to
            // climb a step.
            let knob = at(s + w * 0.36, 1.0) + normal * 0.05;
            slab(out, knob, normal, Vec3::new(0.03, 0.03, 0.04), ALUMINIUM);
            let sill = at(s, 0.0) + normal * 0.08;
            slab(
                out,
                sill,
                normal,
                Vec3::new(w * 0.5 + 0.1, 0.015, 0.08),
                CONCRETE,
            );
        };
        let height = top - floor;
        match (b.kind, front) {
            (Use::Shop, true) | (Use::Station, true) => {
                // A storefront: glass across most of it, on a low kick wall, a glazed door in it.
                let w = half_len * 2.0 * 0.8;
                let door_at = half_len * 0.45;
                let glass_h = 2.3_f32.min(height - 1.2);
                for (s0, s1) in [(-w * 0.5, door_at - 0.65), (door_at + 0.65, w * 0.5)] {
                    if s1 - s0 > 0.5 {
                        window(
                            out,
                            (s0 + s1) * 0.5,
                            0.45,
                            s1 - s0,
                            glass_h - 0.1,
                            &shopfront,
                        );
                    }
                }
                door(out, door_at, 1.0, 2.2, ALUMINIUM, true);
            }
            (Use::Motel, true) | (Use::School, true) => {
                let rooms = ((half_len * 2.0) / 4.2).floor().max(1.0) as i32;
                for r in 0..rooms {
                    let s = -half_len + (r as f32 + 0.5) * half_len * 2.0 / rooms as f32;
                    door(
                        out,
                        s - 0.9,
                        0.9,
                        2.1,
                        made([60, 100, 110], Surface::Satin),
                        false,
                    );
                    window(out, s + 0.6, 0.9, 1.4, 1.1, &plain);
                }
            }
            (Use::House, true) | (Use::Church, true) => {
                door(
                    out,
                    0.0,
                    1.0,
                    2.1,
                    darker(DOOR, 0.6 + 0.6 * b.variety),
                    b.variety > 0.7,
                );
                let n = ((half_len * 2.0) / 3.5).floor() as i32;
                for k in 0..n {
                    let s = -half_len + 1.5 + k as f32 * 3.5;
                    if s.abs() > 1.2 && s < half_len - 1.0 {
                        window(out, s, 0.9, 1.2, 1.1, &house);
                    }
                }
            }
            (Use::Trailer, _) if half_len > 4.0 => {
                // A mobile home's long sides: a row of windows, and a door near one end.
                let n = ((half_len * 2.0) / 3.0).floor() as i32;
                for k in 0..n {
                    let s = -half_len + 1.5 + k as f32 * 3.0;
                    if s < half_len - 1.0 {
                        window(out, s, 1.0, 1.0, 0.8, &plain);
                    }
                }
                if normal.dot(facing.cross(Vec3::Y)) > 0.0 {
                    door(
                        out,
                        half_len - 3.0,
                        0.85,
                        1.95,
                        made([222, 220, 210], Surface::Sheet),
                        false,
                    );
                }
            }
            (Use::House | Use::Shop | Use::Motel | Use::School | Use::Church, false) => {
                let n = ((half_len * 2.0) / 4.0).floor() as i32;
                let kind = if b.kind == Use::House { &house } else { &plain };
                for k in 0..n {
                    let s = -half_len + 2.0 + k as f32 * 4.0;
                    if s < half_len - 1.0 {
                        window(out, s, 1.0, 1.0, 1.0, kind);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The ground's own colour at a point, as the terrain is coloured: bytes by
/// the 2.2 power the terrain's vertices use, so the two match.
fn ground_colour(world: &World, p: Vec2) -> [u8; 4] {
    let c = world
        .ground(p.x, p.y)
        .surface
        .colour
        .max(Vec3::ZERO)
        .powf(1.0 / 2.2);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(c.x), byte(c.y), byte(c.z), 255]
}

/// A band along `a` to `b` across from offset `across[0]` to the last, following the ground at
/// each offset given (so it climbs a curb where the ground does), `lift` above it.
fn band(world: &World, m: &mut Mesh, a: Vec2, b: Vec2, across: &[f32], lift: f32, colour: [u8; 4]) {
    let along = (b - a).normalize_or(Vec2::X);
    let side = along.perp();
    let corner = |v: Vec2| Vec3::new(v.x, world.height(v.x, v.y) + lift, v.y);
    // A long band follows the ground in pieces of a few metres.
    let pieces = (a.distance(b) / 3.0).ceil().max(1.0) as i32;
    for k in 0..pieces {
        let (u, v) = (
            a.lerp(b, k as f32 / pieces as f32),
            a.lerp(b, (k + 1) as f32 / pieces as f32),
        );
        for pair in across.windows(2) {
            let &[o0, o1] = pair else { continue };
            mesh::face(
                m,
                [
                    corner(u + side * o0),
                    corner(v + side * o0),
                    corner(v + side * o1),
                    corner(u + side * o1),
                ],
                colour,
            );
        }
    }
}

/// The streets' surfaces drawn crisp over the ground (whose own mesh is too coarse far off for
/// a street's edge), in the ground's own colours, and paint on the paved ones: a double yellow
/// centre line on the wide streets, white edge lines and parking bays. Each kind lies a hair
/// higher than the one it covers: gravel, then concrete, asphalt, paint.
fn paint(world: &World, town: &Town, out: &mut Vec<Vertex>) {
    let mut m = Mesh::default();
    let (gravel, concrete, asphalt, lines) = (0.012, 0.016, 0.02, 0.026);
    let ramp = 1.0;
    for s in town.streets() {
        let mid = (s.a + s.b) * 0.5;
        let lift = if s.paved { asphalt } else { gravel };
        let h = s.half;
        band(
            world,
            &mut m,
            s.a,
            s.b,
            &[-h, -h * 0.5, 0.0, h * 0.5, h],
            lift,
            ground_colour(world, mid),
        );
        if s.walk > 0.0 {
            let side = (s.b - s.a).normalize_or(Vec2::X).perp();
            let colour = ground_colour(world, mid + side * (h + s.walk * 0.5 + 0.5));
            for sign in [-1.0f32, 1.0] {
                let offsets: Vec<f32> = [h, h + ramp * 0.5, h + ramp, h + s.walk]
                    .iter()
                    .map(|o| o * sign)
                    .collect();
                band(world, &mut m, s.a, s.b, &offsets, concrete, colour);
            }
        }
    }
    for pad in town.pads() {
        let lift = match pad.cover {
            Covering::Asphalt => asphalt,
            Covering::Concrete => concrete,
            Covering::Gravel | Covering::Lawn => gravel,
        };
        let colour = ground_colour(world, pad.centre);
        let a = pad.centre - pad.right * pad.half.x;
        let b = pad.centre + pad.right * pad.half.x;
        let n = (pad.half.y * 2.0 / 3.0).ceil().max(1.0) as i32;
        let offsets: Vec<f32> = (0..=n)
            .map(|k| -pad.half.y + k as f32 * pad.half.y * 2.0 / n as f32)
            .collect();
        band(world, &mut m, a, b, &offsets, lift, colour);
    }
    let strip = |m: &mut Mesh, a: Vec2, b: Vec2, offset: f32, width: f32, colour: [u8; 4]| {
        band(
            world,
            m,
            a,
            b,
            &[offset - width * 0.5, offset + width * 0.5],
            lines,
            colour,
        );
    };
    let yellow = srgb(214, 170, 40);
    let white = srgb(226, 224, 216);
    for s in town.streets() {
        if !s.paved || s.half < 5.5 {
            continue;
        }
        let near_centre = town.local(s.a).length() < 60.0 || town.local(s.b).length() < 60.0;
        if near_centre {
            continue;
        }
        for off in [-0.12f32, 0.12] {
            strip(&mut m, s.a, s.b, off, 0.1, yellow);
        }
        if s.walk > 0.0 {
            // Parking along the curb: bay lines every 6 m.
            for side in [-1.0f32, 1.0] {
                strip(&mut m, s.a, s.b, side * (s.half - 2.6), 0.1, white);
            }
        } else {
            for side in [-1.0f32, 1.0] {
                strip(&mut m, s.a, s.b, side * (s.half - 0.4), 0.1, white);
            }
        }
    }
    for pad in town.pads().iter().filter(|p| p.cover == Covering::Asphalt) {
        let across = pad.right.perp();
        let bays = (pad.half.x * 2.0 / 2.8).floor() as i32;
        for k in 0..=bays {
            let x = -pad.half.x + k as f32 * pad.half.x * 2.0 / bays.max(1) as f32;
            let a = pad.centre + pad.right * x + across * (pad.half.y - 5.5);
            let b = pad.centre + pad.right * x + across * (pad.half.y - 0.6);
            strip(&mut m, a, b, 0.0, 0.1, white);
        }
    }
    push(&m, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prop_the_solver_takes_over_is_left_out_and_the_rest_drawn_whole() {
        let runs = vec![0..3, 3..9, 9..12, 12..12, 12..18];
        let mut f = Furniture {
            buffer: None,
            coarse: runs.clone(),
            fine: runs.iter().map(|r| r.start + 18..r.end + 18).collect(),
            shown_coarse: Vec::new(),
            shown_fine: Vec::new(),
        };
        f.show(&[false; 5]);
        assert_eq!(f.shown_coarse, vec![0..18]);
        assert_eq!(f.shown_fine, vec![18..36]);
        f.show(&[false, true, false, false, true]);
        assert_eq!(f.shown_coarse, vec![0..3, 9..12]);
        assert_eq!(f.shown_fine, vec![18..21, 27..30]);
        // Given back, it is drawn again.
        f.show(&[]);
        assert_eq!(f.shown_coarse, vec![0..18]);
    }
}
