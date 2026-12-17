//! The GPU side: the engine's stars, the Earth (and the Moon and the Sun)
//! traced in one full-screen pass, and every point of the feeds instanced
//! over it. The camera, clock and Sun are the engine's view at group 0;
//! each pipeline's own settings are group 1.

use bytemuck::{Pod, Zeroable};
use engine::assets;
use engine::gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, texture_entry, uniform_entry};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;
use std::sync::Arc;

const GLOBE: &str = include_str!("shaders/globe.wgsl");
const POINTS: &str = include_str!("shaders/points.wgsl");

pub fn shaders() -> Shaders {
    Shaders::new().with("globe", GLOBE).with("points", POINTS)
}

/// How the globe looks (`G` in globe.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct GlobeU {
    pub look: [f32; 4],
    pub moon: [f32; 4],
    pub moon_look: [f32; 4],
    pub extra: [f32; 4],
}

/// Title dots, two to a slot.
pub const DOT_SLOTS: usize = 32;

/// The points' settings (`P` in points.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PointsU {
    pub time: [f32; 4],
    pub show: [f32; 4],
    pub quake: [f32; 4],
    pub iss: [f32; 4],
    pub focus: [f32; 4],
    pub title: [f32; 4],
    pub t_o: [f32; 4],
    pub t_x: [f32; 4],
    pub t_y: [f32; 4],
    pub dots: [[f32; 4]; DOT_SLOTS],
}

impl Default for PointsU {
    fn default() -> PointsU {
        PointsU {
            time: [0.0, 0.0, 2.0, 1.0],
            show: [0.0; 4],
            quake: [1.0, 0.0, 1.0, 1.0],
            iss: [0.0; 4],
            focus: [0.0, 0.0, 0.0, -2.0],
            title: [0.0; 4],
            t_o: [0.0; 4],
            t_x: [0.0; 4],
            t_y: [0.0; 4],
            dots: [[0.0; 4]; DOT_SLOTS],
        }
    }
}

/// One point (see points.wgsl): a latitude, longitude, altitude (m),
/// kind; b track, speed, report time, value or born; c and d an aircraft's
/// report before (latitude, longitude, altitude, gone; track, speed,
/// report time, when the easing from it starts).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct Point {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
}

/// "Never" for the born, gone and easing times.
pub const NEVER: f32 = 1e9;

pub const FLIGHT: f32 = 0.0;
pub const FIRE: f32 = 1.0;
pub const QUAKE: f32 = 2.0;
pub const TRACK: f32 = 3.0;
pub const ISS: f32 = 4.0;

pub struct FrameDesc {
    pub stage: Stage,
    pub globe: GlobeU,
    pub points: PointsU,
    pub stars: Option<SkyU>,
    pub glyphs: Vec<Glyph>,
    pub post: PostU,
    /// New points to draw from now on.
    pub upload: Option<Arc<Vec<Point>>>,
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

pub struct Gfx {
    globe_pipe: wgpu::RenderPipeline,
    globe_buf: wgpu::Buffer,
    globe_group: wgpu::BindGroup,
    points_pipe: wgpu::RenderPipeline,
    points_buf: wgpu::Buffer,
    points_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    count: u32,
    stars: Stars,
    _day: Arc<assets::Texture>,
    _night: Arc<assets::Texture>,
}

impl Gfx {
    pub fn new(gpu: &Gpu, points: &[Point]) -> Result<Gfx, String> {
        let shaders = shaders();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let reversed = wgpu::CompareFunction::GreaterEqual;

        let globe_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globe"),
            entries: &[
                uniform_entry(0, fs, false, std::mem::size_of::<GlobeU>() as u64),
                texture_entry(1, fs, wgpu::TextureViewDimension::D2),
                texture_entry(2, fs, wgpu::TextureViewDimension::D2),
                sampler_entry(3, fs, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let day = assets::blue_marble_texture(gpu, 3840)?;
        let night = assets::night_lights_texture(gpu)?;
        let globe_buf = gpu.empty("globe", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<GlobeU>() as u64);
        let wrap = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globe_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globe"),
            layout: &globe_layout,
            entries: &entries(&[
                globe_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&day.view),
                wgpu::BindingResource::TextureView(&night.view),
                wgpu::BindingResource::Sampler(&wrap),
            ]),
        });
        let gl = gpu.layout("globe", &[&globe_layout]);
        let module = shaders.module(gpu, "globe");
        let globe_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: Some((true, reversed)),
            ..PipeDesc::scene(gpu, "globe", &gl, &module, "vs_globe", "fs_globe")
        });

        let points_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("points"),
            entries: &[uniform_entry(0, vf, false, std::mem::size_of::<PointsU>() as u64)],
        });
        let points_buf = gpu.empty("points", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<PointsU>() as u64);
        let points_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("points"),
            layout: &points_layout,
            entries: &entries(&[points_buf.as_entire_binding()]),
        });
        let pl = gpu.layout("points", &[&points_layout]);
        let module = shaders.module(gpu, "points");
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Point>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attrs,
        })];
        let points_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: Some((false, reversed)),
            buffers: &buffers,
            ..PipeDesc::scene(gpu, "points", &pl, &module, "vs_points", "fs_points")
        });
        let instances = gpu.buffer("points", wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, bytemuck::cast_slice(points), 64);
        Ok(Gfx {
            globe_pipe,
            globe_buf,
            globe_group,
            points_pipe,
            points_buf,
            points_group,
            instances,
            count: points.len() as u32,
            stars: Stars::new(gpu),
            _day: day,
            _night: night,
        })
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(&mut self, gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        gpu.queue.write_buffer(&self.globe_buf, 0, bytemuck::bytes_of(&frame.globe));
        gpu.queue.write_buffer(&self.points_buf, 0, bytemuck::bytes_of(&frame.points));
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(points) = &frame.upload {
            let bytes: &[u8] = bytemuck::cast_slice(points.as_slice());
            if bytes.len() as u64 > self.instances.size() {
                self.instances = gpu.buffer("points", wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, bytes, bytes.len() as u64 * 3 / 2);
            } else {
                gpu.queue.write_buffer(&self.instances, 0, bytes);
            }
            self.count = points.len() as u32;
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
        pass.set_pipeline(&self.globe_pipe);
        pass.set_bind_group(1, &self.globe_group, &[]);
        pass.draw(0..3, 0..1);
        if self.count > 0 {
            pass.set_pipeline(&self.points_pipe);
            pass.set_bind_group(1, &self.points_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..self.count);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_are_valid() {
        engine::shader::validate(&super::shaders(), &["globe", "points"]).unwrap();
    }
}
