//! Drawing: the world's ground, buildings and lamps (streamed in cells
//! round the eye, with each tile's far version beyond: `stream.rs`), over
//! a sky, through one lit pipeline into a multisampled image. The depth
//! runs backwards (1 near, 0 far). The night it is drawn as (`View::mode`)
//! picks the city's look: its own neon, the blackout under the Blitz, or
//! the lights back on on VE night.

mod far;
pub mod mesh;
mod post;
pub mod stream;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use gpu::{Gpu, texture, wgpu};
use mesh::Instance;
use wgpu::util::DeviceExt;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// The world is drawn in full no further than this; beyond, its far version.
const FAR: f32 = 900.0;
/// The scene's shader.
pub const SHADER: &str = concat!(include_str!("glyphs.wgsl"), include_str!("scene.wgsl"));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameU {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    fog: [f32; 4],
    tone: [f32; 4],
    counts: [f32; 4],
    lamps: [[[f32; 4]; 2]; LAMPS],
}

/// The fires (or other lights) the shader lights the street by, at most.
pub const LAMPS: usize = 24;

/// A light: where, its colour, how far it reaches (metres).
#[derive(Clone, Copy, Default)]
pub struct Light {
    pub at: Vec3,
    pub colour: Vec3,
    pub reach: f32,
    /// How high it burns (world y).
    pub high: f32,
}

impl Light {
    fn packed(&self) -> [[f32; 4]; 2] {
        [self.at.extend(self.reach).into(), self.colour.extend(self.high).into()]
    }
}

/// The night being drawn (the shader reads its number; 0 is the city's own neon).
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Blitz = 1,
    Victory = 2,
    /// Berlin, 1 September 1939: lit, then blacked out district by district.
    Blackout = 3,
    /// Hamburg, July 1943: the firestorm.
    Storm = 4,
    /// Berlin, April 1945: ruins, fires, the guns on the horizon.
    Fall = 5,
}

/// The eye and the night round it.
pub struct View<'a> {
    pub eye: view::Eye,
    pub fov: f32,
    pub time: f32,
    pub mode: Mode,
    /// The haze's colour and density.
    pub fog: [f32; 4],
    /// How bright the street lamps are (0: dark).
    pub lamps: f32,
    /// Where the searchlights stand round (the skyline's middle).
    pub anchor: Vec3,
    /// The fires burning (or lights shining) near the eye.
    pub fires: &'a [Light],
    /// Exposure.
    pub exposure: f32,
    /// Under `Mode::Blackout`, how far from the eye the lights are still on (metres).
    pub sweep: f32,
}

struct Targets {
    size: [u32; 2],
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    scene: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    stream: stream::Stream,
    /// The world's one place (it is where it is).
    instances: wgpu::Buffer,
    hdr: wgpu::TextureFormat,
    post: post::Post,
    targets: Option<Targets>,
    clock: gpu::FrameClock,
}

impl Renderer {
    /// `seed`: the world's, whose tiles are drawn as the eye comes near.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, seed: u32) -> Renderer {
        let device = &gpu.device;
        let hdr = if device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) {
            wgpu::TextureFormat::Rg11b10Ufloat
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let shader = gpu::wgsl::module(device, "scene", &[SHADER]);
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
        let small = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float16x4, 3 => Float16x4, 4 => Float16x4, 5 => Float16x4];
        let placed = wgpu::vertex_attr_array![6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4];
        let pipeline = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], write, compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(hdr.into())],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let instance = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &placed,
        });
        let scene = pipeline(
            "vs",
            "fs",
            &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<mesh::Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                }),
                instance.clone(),
            ],
            true,
            wgpu::CompareFunction::Greater,
        );
        let far = pipeline(
            "vs",
            "fs",
            &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<mesh::FarVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &small,
                }),
                instance,
            ],
            true,
            wgpu::CompareFunction::Greater,
        );
        // The sky is at the far plane: drawn only where nothing is yet.
        let sky = pipeline("sky_vs", "sky_fs", &[], false, wgpu::CompareFunction::GreaterEqual);
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
        });
        let instances = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instances"),
            contents: bytemuck::bytes_of(&Instance::at(Mat4::IDENTITY)),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Renderer {
            scene,
            far,
            sky,
            buf,
            bind,
            stream: stream::Stream::new(seed),
            instances,
            hdr,
            post: post::Post::new(gpu, hdr, format),
            targets: None,
            clock: gpu::FrameClock::new(&gpu.device, &gpu.queue),
        }
    }

    /// Every cell near `at` built and sent at once.
    pub fn settle(&mut self, gpu: &Gpu, at: glam::DVec2) {
        self.stream.settle(gpu, at, std::time::Duration::from_secs(60));
    }

    /// The tiles the map has made now: their cells are drawn in full as
    /// the eye comes near.
    pub fn offer(&mut self, map: &crate::sets::nightline::map::Map) {
        self.stream.offer(map);
    }

    /// Draws the frame into `target` (`size` pixels).
    pub fn draw(&mut self, gpu: &Gpu, (target, size): (&wgpu::TextureView, [u32; 2]), view: &View) {
        let pos = view.eye.pos;
        self.stream.update(gpu, glam::DVec2::new(pos.x.into(), pos.z.into()));
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            self.targets = Some(Targets {
                size,
                colour: texture(&gpu.device, "colour", size, SAMPLES, self.hdr, usage),
                depth: texture(&gpu.device, "depth", size, SAMPLES, DEPTH, usage),
            });
        }
        let Some(t) = &self.targets else { return };
        let aspect = size[0].max(1) as f32 / size[1].max(1) as f32;
        let (fwd, up, right) = (view.eye.forward(), view.eye.up(), view.eye.rotation() * Vec3::X);
        let tan = (view.fov * 0.5).tan();
        let proj = gpu::depth::projection(view.fov, aspect, 0.06);
        let mut lamps = [[[0.0; 4]; 2]; LAMPS];
        for (slot, l) in lamps.iter_mut().zip(view.fires) {
            *slot = l.packed();
        }
        let u = FrameU {
            view_proj: (proj * view.eye.view()).to_cols_array_2d(),
            eye: pos.extend(view.time).into(),
            right: right.extend(tan * aspect).into(),
            up: up.extend(tan).into(),
            fwd: fwd.extend(0.0).into(),
            fog: view.fog,
            tone: [view.sweep, view.lamps, 1.0, view.mode as u32 as f32],
            counts: [
                view.fires.len().min(LAMPS) as f32,
                view.anchor.x,
                view.anchor.y,
                view.anchor.z,
            ],
            lamps,
        };
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
        let wide = (tan * tan * (1.0 + aspect * aspect)).sqrt().atan();
        let cone = (fwd, wide.sin(), wide.cos());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.clock.begin(&gpu.device, &mut encoder);
        {
            let Some(picture) = self.post.scene(gpu, size) else { return };
            let desc = wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.colour,
                    depth_slice: None,
                    resolve_target: Some(picture),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            };
            let mut pass = self.clock.render_pass(&mut encoder, "scene", &desc);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.scene);
            let cut = (FAR + (pos.y - 40.0).clamp(0.0, 160.0) * 4.0).min(stream::LOAD as f32 - 120.0);
            self.stream.draw(&mut pass, pos, cone, cut, Some(&self.far));
        }
        self.post.run(gpu, (&mut encoder, &mut self.clock), target, view.exposure);
        self.clock.submit(gpu, encoder);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_compile() -> Result<(), String> {
        for src in [super::SHADER, super::post::SHADER] {
            gpu::wgsl::check(&gpu::wgsl::join(&[src]))?;
        }
        Ok(())
    }
}
