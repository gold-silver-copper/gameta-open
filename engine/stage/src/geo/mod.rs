//! Geographic scenes: every layer drawn through one shared projection, so
//! a view morphs between the globe and any map with every layer on it.
//!
//! - [`proj`]: the projection on the CPU ([`ProjView`]: the view, its
//!   camera, picking, panning and zooming); `engine::geo` in WGSL is the
//!   same on the GPU.
//! - [`GeoLayer`]: a layer drawn through it. [`GeoScene`] holds the GPU side
//!   of every layer and draws the ones on, in order, faded.
//! - [`Layers`]: the registry the app lists and toggles (ids, names, on or
//!   off, the fades); its fades travel to the scene in each [`GeoFrame`],
//!   with the data that feeds the layers ([`Feed`]).
//! - The layers: [`surface`] (imagery, Sentinel-2, relief, night lights,
//!   graticule, clouds, scalar fields and contours), [`lines`] (polylines,
//!   coastlines, borders, rivers), [`points`] (moving points, pulses),
//!   [`wind`] (particles on a u/v field), [`sky`] (the stars, 3D only) and
//!   [`labels`] (screen-space text that avoids itself, on the CPU).
//! - [`quality`]: MSAA, resolution scale, particle counts, mesh and bloom,
//!   by hand or steered by frame timing.

pub mod aircraft;
pub mod airport;
pub mod cells;
pub mod city;
pub mod clouds;
pub mod labels;
pub mod lines;
pub mod model;
pub mod points;
pub mod proj;
pub mod quality;
pub mod s2;
pub mod shapes;
pub mod sky;
pub mod sun;
pub mod surface;
pub mod terrain;
pub mod tiles;
pub mod wind;

pub use proj::{ProjView, Projection, Side};
pub use quality::Quality;

use crate::gfx::{Gpu, Views, uniform_entry};
use crate::shader::Shaders;
use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DVec3, Mat4};
use std::any::Any;
use std::sync::Arc;

/// The shaders of every geo layer (for a screen's shader test).
pub fn shaders() -> Shaders {
    Shaders::new()
        .with("geo::surface", include_str!("../shaders/geo/surface.wgsl"))
        .with("geo::s2", include_str!("../shaders/geo/s2.wgsl"))
        .with("geo::tiles", include_str!("../shaders/geo/tiles.wgsl"))
        .with("geo::lines", include_str!("../shaders/geo/lines.wgsl"))
        .with("geo::points", include_str!("../shaders/geo/points.wgsl"))
        .with("geo::wind", include_str!("../shaders/geo/wind.wgsl"))
        .with("geo::wind_cs", include_str!("../shaders/geo/wind_cs.wgsl"))
        .with(
            "geo::wind_draw",
            include_str!("../shaders/geo/wind_draw.wgsl"),
        )
        .with("geo::sky", include_str!("../shaders/geo/sky.wgsl"))
        .with("geo::terrain", include_str!("../shaders/geo/terrain.wgsl"))
        .with("geo::model", include_str!("../shaders/geo/model.wgsl"))
        .with("geo::airport", include_str!("../shaders/geo/airport.wgsl"))
        .with("geo::clouds", include_str!("../shaders/geo/clouds.wgsl"))
        .with("geo::shapes", include_str!("../shaders/geo/shapes.wgsl"))
}

/// The modules [`shaders`] adds, for validation.
pub const MODULES: [&str; 12] = [
    "geo::airport",
    "geo::clouds",
    "geo::shapes",
    "geo::model",
    "geo::sky",
    "geo::terrain",
    "geo::surface",
    "geo::s2",
    "geo::lines",
    "geo::points",
    "geo::wind_cs",
    "geo::wind_draw",
];

// ---------------------------------------------------------------- the uniform

/// `Geo` in geo.wgsl: the projection of a frame.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GeoU {
    pub rot_a: [[f32; 4]; 4],
    pub rot_b: [[f32; 4]; 4],
    pub rot_m: [[f32; 4]; 4],
    pub proj: [f32; 4],
    pub fit_a: [f32; 4],
    pub fit_b: [f32; 4],
    pub lcc_a: [f32; 4],
    pub lcc_b: [f32; 4],
    pub sun: [f32; 4],
    pub time: [f32; 4],
    pub view: [f32; 4],
    pub rel_vp: [[f32; 4]; 4],
    /// The surface mesh's cells drawn ([`cells::Cells::uniform`]).
    pub cells: [f32; 4],
}

fn mat(m: DMat3) -> [[f32; 4]; 4] {
    Mat4::from_mat3(m.as_mat3()).to_cols_array_2d()
}

impl GeoU {
    pub fn new(f: &GeoFrame) -> GeoU {
        let v = &f.view;
        let [cut_a, cut_b] = v.cuts();
        let side = |s: &Side, cut: f64| {
            [
                s.scale() as f32,
                s.pan[0] as f32,
                s.pan[1] as f32,
                cut as f32,
            ]
        };
        let cone = |s: &Side| s.cone().map(|x| x as f32);
        let (nx, ny) = f.quality.mesh();
        let sun = f.sun.normalize_or(DVec3::Z).as_vec3();
        GeoU {
            rot_a: mat(v.a.rot()),
            rot_b: mat(v.b.rot()),
            rot_m: mat(v.mesh_rot()),
            proj: [
                v.a.proj.id() as f32,
                v.b.proj.id() as f32,
                v.eased() as f32,
                v.globe_weight() as f32,
            ],
            fit_a: side(&v.a, cut_a),
            fit_b: side(&v.b, cut_b),
            lcc_a: cone(&v.a),
            lcc_b: cone(&v.b),
            sun: [sun.x, sun.y, sun.z, 1.0],
            time: [f.time as f32, v.alt_scale as f32, nx as f32, ny as f32],
            view: [
                v.view_distance() as f32,
                f.size[1] as f32 / 1080.0,
                v.local_weight() as f32,
                0.0,
            ],
            rel_vp: v
                .rel_view_proj(f64::from(f.size[0]) / f64::from(f.size[1].max(1)))
                .to_cols_array_2d(),
            cells: cells::Cells::all((nx, ny)).uniform(),
        }
    }
}

/// How long a frame's layers may spend uploading tiles that arrived (past
/// it each uploads one a frame).
const UPLOAD_TIME: std::time::Duration = std::time::Duration::from_millis(2);

/// The projection on the GPU: its uniform at bind group 1 of every geo
/// pipeline.
pub struct GeoGpu {
    pub layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// Single-uniform bind group layout, buffer and bind group (binding 0, VERTEX_FRAGMENT).
pub(crate) fn uniform_bind(
    gpu: &Gpu,
    label: &str,
    size: u64,
) -> (wgpu::BindGroupLayout, wgpu::Buffer, wgpu::BindGroup) {
    let layout = gpu::post::layout(
        &gpu.device,
        label,
        &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, false, size)],
    );
    let buf = gpu.empty(label, wgpu::BufferUsages::UNIFORM, size);
    let group = gpu::post::bind(&gpu.device, label, &layout, &[buf.as_entire_binding()]);
    (layout, buf, group)
}

impl GeoGpu {
    pub fn new(gpu: &Gpu) -> GeoGpu {
        let size = std::mem::size_of::<GeoU>() as u64;
        let layout = gpu::post::layout(
            &gpu.device,
            "geo",
            &[uniform_entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                false,
                size,
            )],
        );
        let buf = gpu.empty("geo", wgpu::BufferUsages::UNIFORM, size);
        let group = gpu::post::bind(&gpu.device, "geo", &layout, &[buf.as_entire_binding()]);
        GeoGpu { layout, buf, group }
    }

    /// A pipeline layout: the view, the projection, then `own`.
    pub fn pipeline_layout(
        &self,
        gpu: &Gpu,
        label: &str,
        own: &[&wgpu::BindGroupLayout],
    ) -> wgpu::PipelineLayout {
        let mut groups = vec![&self.layout];
        groups.extend_from_slice(own);
        gpu.layout(label, &groups)
    }

    pub fn write(&self, gpu: &Gpu, u: &GeoU) {
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(u));
    }

    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(1, &self.group, &[]);
    }

    pub fn bind_compute(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_bind_group(1, &self.group, &[]);
    }
}

/// The depth test of a geo pipeline (the view's camera is infinite
/// reversed Z: nearer is greater).
pub fn depth(write: bool) -> Option<(bool, wgpu::CompareFunction)> {
    Some((write, wgpu::CompareFunction::GreaterEqual))
}

// ---------------------------------------------------------------- frames

/// Data a layer is fed with, by its id, in a frame. A layer uploads it
/// when the `Arc` changes (the same `Arc` again costs nothing).
#[derive(Clone)]
pub enum Feed {
    Points(Arc<Vec<points::Point>>),
    Pulses(Arc<Vec<points::Pulse>>),
    Lines(Arc<Vec<lines::Line>>),
    Grid(Arc<surface::Grid>),
    Areas(Arc<Vec<shapes::Area>>),
    Volumes(Arc<Vec<shapes::Volume>>),
}

/// What a geo scene draws in a frame.
#[derive(Clone)]
pub struct GeoFrame {
    pub view: ProjView,
    /// Seconds on the app's clock (points' report times are on it; keep
    /// its epoch recent, the GPU has f32).
    pub time: f64,
    /// The direction to the Sun, geographic ([`sun::direction`]).
    pub sun: DVec3,
    /// The frame's pixels.
    pub size: [u32; 2],
    pub quality: Quality,
    /// Each layer's fade (from [`Layers::fades`]); a layer not listed is off.
    pub fades: Vec<(&'static str, f32)>,
    pub feeds: Vec<(&'static str, Feed)>,
}

impl GeoFrame {
    pub fn fade(&self, id: &str) -> f32 {
        self.fades
            .iter()
            .find(|(i, _)| *i == id)
            .map(|f| f.1)
            .unwrap_or(0.0)
    }

    pub fn feed(&self, id: &str) -> Option<&Feed> {
        self.feeds.iter().find(|(i, _)| *i == id).map(|f| &f.1)
    }
}

// ---------------------------------------------------------------- layers

/// A layer's description in the registry.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    /// Its id (a name in the code: frames carry it without a copy).
    pub id: &'static str,
    pub name: String,
    /// Drawn in increasing order.
    pub order: i32,
    /// Shown on the globe and close up only: it fades out on the maps.
    pub only_3d: bool,
}

impl Meta {
    pub fn new(id: &'static str, name: &str, order: i32) -> Meta {
        Meta {
            id,
            name: name.into(),
            order,
            only_3d: false,
        }
    }

    pub fn only_3d(mut self) -> Meta {
        self.only_3d = true;
        self
    }
}

/// What a layer is given to get ready for a frame.
pub struct Prepare<'a> {
    pub gpu: &'a Gpu,
    pub enc: &'a mut wgpu::CommandEncoder,
    pub views: &'a Views,
    pub geo: &'a GeoGpu,
    pub frame: &'a GeoFrame,
    /// Its fade now (0..1, 3D-only layers already faded on maps).
    pub fade: f32,
    /// Its feed this frame, if any.
    pub feed: Option<&'a Feed>,
    /// Seconds since the last frame (0 after a seek).
    pub dt: f32,
    /// The surface mesh's cells that can show ([`cells::Cells::visible`]).
    pub cells: cells::Cells,
    /// Tiles a layer uploads past this moment wait for the next frame (it
    /// uploads one at least): the frame's share of upload time.
    pub upload_until: std::time::Instant,
}

/// A layer of a geographic scene: drawn through the shared projection
/// (`package::engine::geo` at bind group 1, the view at 0).
pub trait GeoLayer: Send {
    /// Uploads, compute passes and its fade, before the scene pass.
    fn prepare(&mut self, cx: &mut Prepare<'_>);
    /// Draws into the scene pass; groups 0 and 1 are bound.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
    /// For the app to reach the layer's own API.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// The registry the app keeps: each layer's description, whether it is on,
/// and its fade.
#[derive(Clone, Debug, Default)]
pub struct Layers {
    entries: Vec<(Meta, bool, f32)>,
    /// Seconds a fade takes.
    pub fade_s: f32,
}

impl Layers {
    pub fn new() -> Layers {
        Layers {
            entries: Vec::new(),
            fade_s: 0.4,
        }
    }

    /// Adds (or replaces) a layer's entry.
    pub fn add(&mut self, meta: Meta, on: bool) {
        self.entries.retain(|e| e.0.id != meta.id);
        self.entries.push((meta, on, if on { 1.0 } else { 0.0 }));
        self.entries.sort_by_key(|e| e.0.order);
    }

    /// Every layer in draw order: its description, on, its fade.
    pub fn list(&self) -> impl Iterator<Item = (&Meta, bool, f32)> {
        self.entries.iter().map(|(m, on, f)| (m, *on, *f))
    }

    pub fn is_on(&self, id: &str) -> bool {
        self.entries.iter().any(|e| e.0.id == id && e.1)
    }

    /// Turns a layer on or off (it fades); false if there is no such layer.
    pub fn set(&mut self, id: &str, on: bool) -> bool {
        let mut found = false;
        for e in self.entries.iter_mut().filter(|e| e.0.id == id) {
            e.1 = on;
            found = true;
        }
        found
    }

    pub fn toggle(&mut self, id: &str) -> bool {
        let on = !self.is_on(id);
        self.set(id, on)
    }

    /// Runs the fades on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let k = dt / self.fade_s.max(1e-3);
        for (_, on, f) in &mut self.entries {
            *f = if *on {
                (*f + k).min(1.0)
            } else {
                (*f - k).max(0.0)
            };
        }
    }

    /// Jumps every fade to its end (headless shots, a seek).
    pub fn settle(&mut self) {
        for (_, on, f) in &mut self.entries {
            *f = if *on { 1.0 } else { 0.0 };
        }
    }

    /// Each layer's fade as seen in `view` (3D-only ones fade on maps).
    pub fn fades(&self, view: &ProjView) -> Vec<(&'static str, f32)> {
        let globe = view.globe_weight() as f32;
        self.entries
            .iter()
            .map(|(m, _, f)| (m.id, if m.only_3d { f * globe } else { *f }))
            .collect()
    }
}

/// The GPU side of a geographic scene: the projection's uniform and every
/// layer's pipelines, drawn in order.
pub struct GeoScene {
    pub geo: GeoGpu,
    layers: Vec<(Meta, Box<dyn GeoLayer>, f32)>,
    /// Each layer's last prepare, CPU milliseconds (0 when it was off).
    prepare_ms: Vec<f32>,
    /// The mesh cells that can show, and the view they were found for.
    cells: Option<(GeoU, [u32; 2], cells::Cells)>,
}

impl GeoScene {
    pub fn new(gpu: &Gpu) -> GeoScene {
        GeoScene {
            geo: GeoGpu::new(gpu),
            layers: Vec::new(),
            prepare_ms: Vec::new(),
            cells: None,
        }
    }

    /// Adds a layer (replacing one with its id); returns its registry
    /// entry for the app's [`Layers`].
    pub fn add(&mut self, meta: Meta, layer: Box<dyn GeoLayer>) -> Meta {
        self.layers.retain(|l| l.0.id != meta.id);
        self.layers.push((meta.clone(), layer, 0.0));
        self.layers.sort_by_key(|l| l.0.order);
        meta
    }

    /// A layer's own API, by id.
    pub fn get_mut<T: 'static>(&mut self, id: &str) -> Option<&mut T> {
        self.layers
            .iter_mut()
            .find(|l| l.0.id == id)
            .and_then(|l| l.1.as_any_mut().downcast_mut::<T>())
    }

    /// Gets every layer ready for `frame` (before the scene pass).
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        enc: &mut wgpu::CommandEncoder,
        views: &Views,
        frame: &GeoFrame,
        dt: f32,
    ) {
        let mut u = GeoU::new(frame);
        // The visible cells follow the view (and the frame's size and mesh),
        // not the clock: found again only when those change.
        let mut key = u;
        key.sun = [0.0; 4];
        key.time[0] = 0.0;
        let upload_until = std::time::Instant::now() + UPLOAD_TIME;
        let cells = match &self.cells {
            Some((k, size, c))
                if bytemuck::bytes_of(k) == bytemuck::bytes_of(&key) && *size == frame.size =>
            {
                *c
            }
            _ => {
                let c = cells::Cells::visible(&frame.view, frame.size, frame.quality.mesh());
                self.cells = Some((key, frame.size, c));
                c
            }
        };
        u.cells = cells.uniform();
        self.geo.write(gpu, &u);
        self.prepare_ms.resize(self.layers.len(), 0.0);
        for ((meta, layer, fade), ms) in self.layers.iter_mut().zip(&mut self.prepare_ms) {
            *ms = 0.0;
            *fade = frame.fade(meta.id);
            if *fade <= 0.0 {
                continue;
            }
            let t0 = std::time::Instant::now();
            let mut cx = Prepare {
                gpu,
                enc: &mut *enc,
                views,
                geo: &self.geo,
                frame,
                fade: *fade,
                feed: frame.feed(meta.id),
                dt,
                cells,
                upload_until,
            };
            layer.prepare(&mut cx);
            *ms = t0.elapsed().as_secs_f32() * 1000.0;
        }
    }

    /// Each layer's id and its last prepare's CPU milliseconds.
    pub fn prepare_ms(&self) -> impl Iterator<Item = (&str, f32)> {
        self.layers
            .iter()
            .zip(&self.prepare_ms)
            .map(|(l, ms)| (l.0.id, *ms))
    }

    /// Draws every layer that shows into view `view` of the scene pass.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, view: usize) {
        views.bind(pass, view, [0.0, 1.0]);
        for (_, layer, fade) in &self.layers {
            if *fade > 0.0 {
                // A layer may bind its own group 1 (the stars do).
                self.geo.bind(pass);
                layer.draw(pass);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geo_shaders_are_valid() {
        crate::shader::validate(&shaders(), &MODULES).unwrap();
    }

    #[test]
    fn the_uniform_matches_the_shader() {
        // 4 matrices and 9 vectors, as `Geo` in geo.wgsl.
        assert_eq!(std::mem::size_of::<GeoU>(), 4 * 64 + 9 * 16);
    }

    #[test]
    fn layers_toggle_and_fade() {
        let mut l = Layers::new();
        l.add(Meta::new("planes", "Aircraft", 50), true);
        l.add(Meta::new("sky", "Stars", 0).only_3d(), true);
        l.add(Meta::new("radar", "Rain radar", 20), false);
        assert_eq!(
            l.list().map(|e| e.0.id).collect::<Vec<_>>(),
            ["sky", "radar", "planes"]
        );
        assert!(l.toggle("radar") && l.is_on("radar"));
        assert!(!l.set("nothing", true));
        l.step(0.2);
        let view = ProjView::new(Side::new(Projection::Mollweide, 0.0, 0.0));
        let f = l.fades(&view);
        let get = |id: &str| f.iter().find(|e| e.0 == id).map(|e| e.1).unwrap_or(-1.0);
        assert!(get("radar") > 0.0 && get("radar") < 1.0, "fading in");
        assert_eq!(get("sky"), 0.0, "3D only: hidden on a map");
        assert_eq!(get("planes"), 1.0);
    }
}
