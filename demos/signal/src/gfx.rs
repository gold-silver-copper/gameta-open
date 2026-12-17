//! The GPU side: the engine's stars and globe, and SIGNAL's own pipelines
//! over them: the seafloor off Bilbao with the water above it, cables as
//! glowing threads (all of them on the globe, MAREA on the seafloor, the
//! packet's route), points of light (cities, stations, data centres,
//! satellites, marine snow) and the title. The camera, clock and Sun are
//! the engine's view at group 0; each pipeline's settings are group 1.

use bytemuck::{Pod, Zeroable};
use engine::gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, storage_entry, uniform_entry};
use engine::layers::{Globe, GlobeU, SkyU, Stars};
use engine::shader::Shaders;

const LINES: &str = include_str!("shaders/lines.wgsl");
const POINTS: &str = include_str!("shaders/points.wgsl");
const FLOOR: &str = include_str!("shaders/floor.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_U: &str = include_str!("shaders/logo_u.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "SIGNAL";
/// The most points a frame draws.
pub const MAX_POINTS: usize = 40_000;

pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("lines", LINES)
        .with("points", POINTS)
        .with("floor", FLOOR)
        .with("logo_u", LOGO_U)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// A segment of a cable (`Seg` in lines.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Seg {
    pub a: [f32; 4],
    pub b: [f32; 4],
    /// Year, cable index, land (1) or sea, _.
    pub c: [f32; 4],
}

/// How a set of cables looks (`Lines` in lines.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct LineU {
    pub colour: [f32; 4],
    /// Year now, fade years, width px, world width.
    pub p: [f32; 4],
    /// Time, pulse speed km/s, spacing km, pulse gain.
    pub flow: [f32; 4],
    /// Head km (< 0 none), trail km, highlighted cable (< 0 none), others' share.
    pub head: [f32; 4],
    /// Use the per-cable load, land colour share, base glow, _.
    pub more: [f32; 4],
    /// On the seafloor: height scale (0: none), lift per 100 m from the eye,
    /// distance it fades over (0: none).
    pub floor: [f32; 4],
}

impl Default for LineU {
    fn default() -> LineU {
        LineU {
            colour: [0.3, 0.85, 1.0, 1.0],
            p: [3000.0, 1.0, 1.6, 0.0],
            flow: [0.0, 0.0, 1000.0, 0.0],
            head: [-1.0, 1000.0, -1.0, 1.0],
            more: [0.0, 0.0, 1.0, 0.0],
            floor: [0.0; 4],
        }
    }
}

/// A point of light (`Point` in points.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct Point {
    /// Where, and its size in px (negative: metres).
    pub pos: [f32; 4],
    pub colour: [f32; 4],
}

/// The seafloor's look (`Floor` in floor.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct FloorU {
    pub rect: [f32; 4],
    /// Height scale, sediment detail, cells (set by the scene), the fine
    /// patch's half size (m; 0 none).
    pub shape: [f32; 4],
    /// Lamp strength, range, cone cosine, sunlight at the surface.
    pub lamp: [f32; 4],
    /// Camera forward, time.
    pub fwd: [f32; 4],
    /// Visibility (m), exposure, relief view, light shafts.
    pub water: [f32; 4],
    /// A point on the cable near the camera (x, z) and its direction (x, z).
    pub cable: [f32; 4],
    /// Km along the cable there, pulse speed (km/s), spacing (km), gain.
    pub flow: [f32; 4],
    /// The fine patch's centre (x, z), the heights' grid (set by the scene).
    pub near: [f32; 4],
}

/// The title's settings (`O` in logo_u.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct LogoU {
    pub a: [f32; 4],
    pub b: [f32; 4],
}

/// What the frame's one view shows.
pub struct FrameDesc {
    pub stage: Stage,
    pub stars: Option<SkyU>,
    pub globe: Option<GlobeU>,
    /// The seafloor and the water (in the seafloor's local space).
    pub floor: Option<FloorU>,
    /// All the cables on the globe, and each cable's load if they show it.
    pub cables: Option<LineU>,
    pub gains: Option<Vec<f32>>,
    /// MAREA on the seafloor.
    pub floor_cable: Option<LineU>,
    /// The packet's way.
    pub route: Option<LineU>,
    pub points: Vec<Point>,
    pub logo: Option<LogoU>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
}

impl Frame for FrameDesc {
    fn post(&mut self) -> &mut PostU {
        &mut self.post
    }
    fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    fn stage(&self) -> &Stage {
        &self.stage
    }
}

/// A set of segments on the GPU and its look.
struct LineSet {
    buf: wgpu::Buffer,
    gains: wgpu::Buffer,
    group: wgpu::BindGroup,
    count: u32,
}

/// Everything the scene is built from.
pub struct Inputs<'a> {
    pub cables: &'a [Seg],
    pub cable_count: usize,
    pub floor_cable: &'a [Seg],
    pub route: &'a [Seg],
    /// The seafloor's heights (metres, rows north first) and size.
    pub floor: (&'a [f32], [u32; 2]),
}

pub struct Gfx {
    stars: Stars,
    globe: Globe,
    line_pipe: wgpu::RenderPipeline,
    cables: LineSet,
    floor_cable: LineSet,
    route: LineSet,
    point_pipe: wgpu::RenderPipeline,
    point_buf: wgpu::Buffer,
    point_group: wgpu::BindGroup,
    points: u32,
    floor_pipe: wgpu::RenderPipeline,
    water_pipe: wgpu::RenderPipeline,
    floor_buf: wgpu::Buffer,
    floor_group: wgpu::BindGroup,
    floor_cells: u32,
    floor_size: [u32; 2],
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
}

const REVERSED: Option<(bool, wgpu::CompareFunction)> = Some((false, wgpu::CompareFunction::GreaterEqual));

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Inputs) -> Result<Gfx, String> {
        let shaders = shaders();
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let size_of = |n: usize| n as u64;
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let uniform = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;

        // Lines.
        let line_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lines"),
            entries: &[
                uniform_entry(0, vf, false, size_of(std::mem::size_of::<LineU>())),
                storage_entry(1, vf, true),
                storage_entry(2, vf, true),
            ],
        });
        let set = |label: &str, segs: &[Seg], cables: usize| -> LineSet {
            let buf = gpu.empty(label, uniform, std::mem::size_of::<LineU>() as u64);
            let seg_buf = gpu.buffer(label, storage, bytemuck::cast_slice(segs), std::mem::size_of::<Seg>() as u64);
            let ones = vec![1.0f32; cables.max(1)];
            let gains = gpu.buffer(label, storage, bytemuck::cast_slice(&ones), 4);
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &line_layout,
                entries: &entries(&[buf.as_entire_binding(), seg_buf.as_entire_binding(), gains.as_entire_binding()]),
            });
            LineSet {
                buf,
                gains,
                group,
                count: segs.len() as u32,
            }
        };
        let cables = set("cables", data.cables, data.cable_count);
        let floor_cable = set("floor cable", data.floor_cable, 1);
        let route = set("route", data.route, 1);
        let ll = gpu.layout("lines", &[&line_layout]);
        let module = shaders.module(gpu, "lines");
        let line_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: REVERSED,
            ..PipeDesc::scene(gpu, "lines", &ll, &module, "vs_line", "fs_line")
        });

        // Points.
        let point_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("points"),
            entries: &[storage_entry(0, vf, true)],
        });
        let point_buf = gpu.empty("points", storage, (MAX_POINTS * std::mem::size_of::<Point>()) as u64);
        let point_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("points"),
            layout: &point_layout,
            entries: &entries(&[point_buf.as_entire_binding()]),
        });
        let pl = gpu.layout("points", &[&point_layout]);
        let module = shaders.module(gpu, "points");
        let point_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: REVERSED,
            ..PipeDesc::scene(gpu, "points", &pl, &module, "vs_point", "fs_point")
        });

        // The seafloor and the water.
        let floor_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("floor"),
            entries: &[
                uniform_entry(0, vf, false, std::mem::size_of::<FloorU>() as u64),
                storage_entry(1, vf, true),
            ],
        });
        // Full precision: half floats step by 4 m at abyssal depths, and
        // the cable is placed on the CPU's own reading of these heights.
        let (heights, fsize) = data.floor;
        let height_buf = gpu.buffer("seafloor", storage, bytemuck::cast_slice(heights), 4);
        let floor_buf = gpu.empty("floor", uniform, std::mem::size_of::<FloorU>() as u64);
        let floor_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("floor"),
            layout: &floor_layout,
            entries: &entries(&[
                floor_buf.as_entire_binding(),
                height_buf.as_entire_binding(),
            ]),
        });
        let fl = gpu.layout("floor", &[&floor_layout]);
        let module = shaders.module(gpu, "floor");
        let floor_pipe = gpu.pipeline(PipeDesc {
            depth: Some((true, wgpu::CompareFunction::GreaterEqual)),
            ..PipeDesc::scene(gpu, "floor", &fl, &module, "vs_floor", "fs_floor")
        });
        let water_pipe = gpu.pipeline(PipeDesc::scene(gpu, "water", &fl, &module, "vs_water", "fs_water"));

        // The title.
        let logo_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("logo"),
            entries: &[uniform_entry(0, vf, false, std::mem::size_of::<LogoU>() as u64)],
        });
        let logo_buf = gpu.empty("logo", uniform, std::mem::size_of::<LogoU>() as u64);
        let logo_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("logo"),
            layout: &logo_layout,
            entries: &entries(&[logo_buf.as_entire_binding()]),
        });
        let lo = gpu.layout("logo", &[&logo_layout]);
        let module = shaders.module(gpu, "logo");
        let logo_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            ..PipeDesc::scene(gpu, "logo", &lo, &module, "vs_logo", "fs_logo")
        });

        Ok(Gfx {
            stars: Stars::new(gpu),
            globe: Globe::earth(gpu, 3840, true)?,
            line_pipe,
            cables,
            floor_cable,
            route,
            point_pipe,
            point_buf,
            point_group,
            points: 0,
            floor_pipe,
            water_pipe,
            floor_buf,
            floor_group,
            floor_cells: fsize[0].clamp(64, 1024),
            floor_size: fsize,
            logo_pipe,
            logo_buf,
            logo_group,
        })
    }

    fn lines(&self, pass: &mut wgpu::RenderPass<'_>, set: &LineSet) {
        if set.count == 0 {
            return;
        }
        pass.set_pipeline(&self.line_pipe);
        pass.set_bind_group(1, &set.group, &[]);
        pass.draw(0..6, 0..set.count);
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(&mut self, gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        let q = &gpu.queue;
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(g) = &frame.globe {
            self.globe.set(gpu, g);
        }
        if let Some(f) = &frame.floor {
            let mut f = *f;
            f.shape[2] = self.floor_cells as f32;
            f.near[2] = self.floor_size[0] as f32;
            f.near[3] = self.floor_size[1] as f32;
            q.write_buffer(&self.floor_buf, 0, bytemuck::bytes_of(&f));
        }
        for (set, u) in [(&self.cables, &frame.cables), (&self.floor_cable, &frame.floor_cable), (&self.route, &frame.route)] {
            if let Some(u) = u {
                q.write_buffer(&set.buf, 0, bytemuck::bytes_of(u));
            }
        }
        if let Some(g) = &frame.gains {
            let n = (self.cables.gains.size() / 4) as usize;
            let g: Vec<f32> = g.iter().copied().take(n).collect();
            q.write_buffer(&self.cables.gains, 0, bytemuck::cast_slice(&g));
        }
        let n = frame.points.len().min(MAX_POINTS);
        if let Some(pts) = frame.points.get(..n)
            && n > 0
        {
            q.write_buffer(&self.point_buf, 0, bytemuck::cast_slice(pts));
        }
        self.points = n as u32;
        if let Some(l) = &frame.logo {
            q.write_buffer(&self.logo_buf, 0, bytemuck::bytes_of(l));
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        if views.is_empty() {
            return;
        }
        if frame.stars.is_some() {
            self.stars.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0.0, 1.0]);
        if frame.floor.is_some() {
            pass.set_pipeline(&self.water_pipe);
            pass.set_bind_group(1, &self.floor_group, &[]);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.floor_pipe);
            // The whole block, then the fine patch round the camera.
            pass.draw(0..self.floor_cells * self.floor_cells * 6, 0..2);
        }
        if frame.globe.is_some() {
            self.globe.draw(pass, views, 0);
            views.bind(pass, 0, [0.0, 1.0]);
        }
        if frame.cables.is_some() {
            self.lines(pass, &self.cables);
        }
        if frame.floor_cable.is_some() {
            self.lines(pass, &self.floor_cable);
        }
        if frame.route.is_some() {
            self.lines(pass, &self.route);
        }
        if self.points > 0 {
            pass.set_pipeline(&self.point_pipe);
            pass.set_bind_group(1, &self.point_group, &[]);
            pass.draw(0..6, 0..self.points);
        }
        if frame.logo.is_some_and(|l| l.a[0] > 0.0) {
            views.bind_frame(pass);
            pass.set_pipeline(&self.logo_pipe);
            pass.set_bind_group(1, &self.logo_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&super::shaders(), &["lines", "points", "floor", "logo"]).unwrap_or_else(|e| panic!("{e}"));
    }
}
