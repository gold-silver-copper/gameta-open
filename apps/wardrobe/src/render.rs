//! The picture: the yard and one sprite drawn small (about [`ROWS`] rows),
//! lit and pressed to the palette's 64 colours in the shader, then shown
//! big, each of its pixels a square of `k x k` screen pixels with nothing
//! blended. What is drawn is given whole each frame as a [`Scene`]; this
//! file knows nothing of characters or props.

use bytemuck::{Pod, Zeroable};
use folk::SpriteSurface;
use glam::{Mat4, Vec3};
use gpu::{Dynamic, Gpu, post, wgpu};
use std::sync::Arc;

/// How many rows the small picture has, about.
pub const ROWS: f32 = 300.0;

const SCENE: &str = include_str!("scene.wgsl");
const BLIT: &str = include_str!("blit.wgsl");
const SMALL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// For a window of `size` pixels: how many of them a side of one small
/// pixel takes, and the small picture's size.
pub fn small(size: [u32; 2]) -> (u32, [u32; 2]) {
    let k = ((size[1] as f32 / ROWS).round() as u32).max(1);
    (k, size.map(|side| side.div_ceil(k).max(1)))
}

/// A corner of the yard's mesh, as the shader takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// Where, and how much of the sky it sees (0..=1).
    pub at: [f32; 4],
    /// The way its face looks, and the number of the face's pattern.
    pub facing: [f32; 4],
    /// Ramp, shade, glow, and the pattern's second ramp.
    pub paint: [f32; 4],
}

/// A light at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    /// How far it reaches, metres.
    pub reach: f32,
    /// As linear light; none is no lamp.
    pub colour: Vec3,
}

/// The light a frame is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lights {
    /// Toward the sun.
    pub sun_dir: Vec3,
    pub sun: Vec3,
    pub ambient: Vec3,
    pub lamps: [Lamp; 2],
    /// The colour of where nothing is, sRGB: one of the palette's.
    pub sky: [u8; 3],
}

/// Where a sprite is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Standing in the world: its bottom left corner, the way across and
    /// up it (as long as it is wide and high), and the normal basis.
    World {
        origin: Vec3,
        across: Vec3,
        upward: Vec3,
        basis: glam::Mat3,
    },
    /// Over the picture: its box in clip space (`[left, bottom, right,
    /// top]`), the eye's own right, up and back for its normals, and the
    /// place in the world whose light falls on it.
    Screen {
        rect: [f32; 4],
        right: Vec3,
        up: Vec3,
        out: Vec3,
        lit_at: Vec3,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct SpriteDraw<'a> {
    pub surface: &'a Arc<SpriteSurface>,
    pub place: Place,
    /// How much of the sky it sees.
    pub sky: f32,
}

/// The shader reads the same numbers from `eye.w`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Style {
    Classic,
    Anime,
    Manga,
}

impl Style {
    pub fn next(self) -> Self {
        match self {
            Self::Classic => Self::Anime,
            Self::Anime => Self::Manga,
            Self::Manga => Self::Classic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Anime => "Anime",
            Self::Manga => "Manga",
        }
    }
}

/// Everything one frame shows.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub sheet: bool,
    pub style: Style,
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub lights: Lights,
    /// The shadow under the figure: where on the ground, and its radius
    /// (0: none).
    pub blob: [f32; 4],
    pub mesh: &'a [Vertex],
    pub sprite: Option<SpriteDraw<'a>>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    ambient: [f32; 4],
    lamp_at: [[f32; 4]; 2],
    lamp: [[f32; 4]; 2],
    blob: [f32; 4],
    palette: [[f32; 4]; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpriteUniform {
    origin: [f32; 4],
    across: [f32; 4],
    upward: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    front: [f32; 4],
    lit_at: [f32; 4],
    more: [f32; 4],
}

/// The small picture and what shows it.
struct Small {
    size: [u32; 2],
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
    shown: wgpu::BindGroup,
}

pub struct Renderer {
    mesh: wgpu::RenderPipeline,
    sprite: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_bound: wgpu::BindGroup,
    sprite_layout: wgpu::BindGroupLayout,
    sprite_uniform: wgpu::Buffer,
    /// The sprite on the GPU now, and its bind group.
    sprite_bound: Option<(Arc<SpriteSurface>, wgpu::BindGroup)>,
    blit_layout: wgpu::BindGroupLayout,
    blit_uniform: wgpu::Buffer,
    vertices: Dynamic,
    small: Option<Small>,
    /// The window's format stores what it is given: the last pass encodes.
    plain: bool,
}

/// A uniform both stages read.
fn shared(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ..post::uniform(binding)
    }
}

fn uniform_buffer(device: &wgpu::Device, label: &str, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        size: size as u64,
        label: Some(label),
        mapped_at_creation: false,
    })
}

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

impl Renderer {
    /// For frames drawn into views of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Renderer {
        let device = &gpu.device;
        let scene = gpu::wgsl::module(device, "wardrobe scene", &[SCENE]);
        let globals_layout = layout(device, "globals", &[shared(0)]);
        let sprite_layout = layout(
            device,
            "sprite",
            &[shared(0), post::picture(1, false), post::picture(2, false)],
        );
        let globals = uniform_buffer(device, "globals", size_of::<Globals>());
        let globals_bound = post::bind(
            device,
            "globals",
            &globals_layout,
            &[globals.as_entire_binding()],
        );
        let drawn = |label: &str,
                     stages: (&str, &str),
                     groups: &[Option<&wgpu::BindGroupLayout>],
                     strip: bool| {
            let attributes =
                wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
            let corners = wgpu::VertexBufferLayout {
                step_mode: wgpu::VertexStepMode::Vertex,
                array_stride: size_of::<Vertex>() as u64,
                attributes: &attributes,
            };
            let (topology, buffers) = match strip {
                true => (wgpu::PrimitiveTopology::TriangleStrip, vec![]),
                false => (wgpu::PrimitiveTopology::TriangleList, vec![Some(corners)]),
            };
            let reads = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                immediate_size: 0,
                bind_group_layouts: groups,
                label: Some(label),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                cache: None,
                multiview_mask: None,
                label: Some(label),
                layout: Some(&reads),
                depth_stencil: Some(gpu::depth::state(true, gpu::depth::NEARER)),
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                vertex: wgpu::VertexState {
                    entry_point: Some(stages.0),
                    module: &scene,
                    buffers: &buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    entry_point: Some(stages.1),
                    module: &scene,
                    targets: &[Some(SMALL_FORMAT.into())],
                    compilation_options: Default::default(),
                }),
                multisample: Default::default(),
            })
        };
        let mesh = drawn(
            "yard",
            ("mesh_vs", "mesh_fs"),
            &[Some(&globals_layout)],
            false,
        );
        let both = [Some(&globals_layout), Some(&sprite_layout)];
        let sprite = drawn("sprite", ("sprite_vs", "sprite_fs"), &both, true);
        let blit_layout = layout(device, "blit", &[post::uniform(0), post::picture(1, false)]);
        let shown = gpu::wgsl::module(device, "wardrobe blit", &[BLIT]);
        let blit = post::pipeline(device, "blit", &blit_layout, &shown, "fs", format.into());
        Renderer {
            mesh,
            sprite,
            blit,
            globals,
            globals_bound,
            sprite_uniform: uniform_buffer(device, "sprite", size_of::<SpriteUniform>()),
            sprite_layout,
            sprite_bound: None,
            blit_uniform: uniform_buffer(device, "blit", 16),
            blit_layout,
            vertices: Dynamic::new("yard", wgpu::BufferUsages::VERTEX),
            small: None,
            plain: !format.is_srgb(),
        }
    }

    /// The small picture for a target of `size`, made anew when its size
    /// changes.
    fn fit_small(&mut self, gpu: &Gpu, small_size: [u32; 2]) {
        if self.small.as_ref().is_none_or(|s| s.size != small_size) {
            let usage =
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let colour = gpu::texture(&gpu.device, "small", small_size, 1, SMALL_FORMAT, usage);
            let shown = post::bind(
                &gpu.device,
                "blit",
                &self.blit_layout,
                &[
                    self.blit_uniform.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&colour),
                ],
            );
            self.small = Some(Small {
                size: small_size,
                depth: gpu::depth::texture(
                    &gpu.device,
                    small_size,
                    1,
                    wgpu::TextureUsages::empty(),
                ),
                colour,
                shown,
            });
        }
    }

    /// Puts `sprite` on the GPU unless it is the one there already.
    fn bind_sprite(&mut self, gpu: &Gpu, sprite: &Arc<SpriteSurface>) -> Result<(), String> {
        if self
            .sprite_bound
            .as_ref()
            .is_some_and(|(held, _)| Arc::ptr_eq(held, sprite) || held == sprite)
        {
            return Ok(());
        }
        let size = [sprite.width, sprite.height];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let albedo = gpu::texture_with(gpu, "sprite albedo", size, format, sprite.albedo_bytes())?;
        let normal = gpu::texture_with(gpu, "sprite normal", size, format, sprite.normal_bytes())?;
        let bound = post::bind(
            &gpu.device,
            "sprite",
            &self.sprite_layout,
            &[
                self.sprite_uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(&albedo),
                wgpu::BindingResource::TextureView(&normal),
            ],
        );
        self.sprite_bound = Some((sprite.clone(), bound));
        Ok(())
    }

    /// Records drawing `scene` into `view` (`size` pixels): the small
    /// picture first, then that shown big.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (view, size): (&wgpu::TextureView, [u32; 2]),
        scene: &Scene,
    ) -> Result<(), String> {
        let w = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let lights = &scene.lights;
        let globals = Globals {
            view_proj: scene.view_proj.to_cols_array_2d(),
            eye: w(scene.eye, scene.style as u8 as f32),
            sun_dir: w(lights.sun_dir.normalize_or(Vec3::Y), 0.0),
            sun: w(lights.sun, 0.0),
            ambient: w(lights.ambient, 0.0),
            lamp_at: lights.lamps.map(|l| w(l.at, l.reach.max(0.01))),
            lamp: lights.lamps.map(|l| w(l.colour, 0.0)),
            blob: scene.blob,
            palette: folk::palette::table(),
        };
        gpu.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.vertices.write(gpu, bytemuck::cast_slice(scene.mesh));
        if let Some(sprite) = &scene.sprite {
            self.bind_sprite(gpu, sprite.surface)?;
            let texels = [sprite.surface.width as f32, sprite.surface.height as f32];
            let uniform = match sprite.place {
                Place::World {
                    origin,
                    across,
                    upward,
                    basis,
                } => SpriteUniform {
                    origin: w(origin, 1.0),
                    across: w(across, 0.0),
                    upward: w(upward, 0.0),
                    right: w(basis.x_axis, 0.0),
                    up: w(basis.y_axis, 0.0),
                    front: w(basis.z_axis, 0.0),
                    lit_at: [0.0; 4],
                    more: [sprite.sky, texels[0], texels[1], 0.0],
                },
                Place::Screen {
                    rect: [left, bottom, right_edge, top],
                    right,
                    up,
                    out,
                    lit_at,
                } => SpriteUniform {
                    origin: [left, bottom, 0.0, 1.0],
                    across: [right_edge - left, 0.0, 0.0, 0.0],
                    upward: [0.0, top - bottom, 0.0, 0.0],
                    right: w(right, 0.0),
                    up: w(up, 0.0),
                    front: w(out, 0.0),
                    lit_at: w(lit_at, 1.0),
                    more: [sprite.sky, texels[0], texels[1], 0.0],
                },
            };
            gpu.queue
                .write_buffer(&self.sprite_uniform, 0, bytemuck::bytes_of(&uniform));
        }
        let plain = if self.plain { 1.0 } else { 0.0 };
        let (k, small_size) = if scene.sheet { (1, size) } else { small(size) };
        gpu.queue.write_buffer(
            &self.blit_uniform,
            0,
            bytemuck::bytes_of(&[k as f32, plain, 0.0, 0.0]),
        );
        self.fit_small(gpu, small_size);
        let Some(small) = &self.small else {
            return Err("the small picture could not be made".into());
        };
        let [r, g, b] = lights.sky.map(|v| f64::from(linear(v)));
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("small"),
                depth_stencil_attachment: Some(gpu::depth::cleared(&small.depth)),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    ops: wgpu::Operations {
                        store: wgpu::StoreOp::Store,
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                    },
                    view: &small.colour,
                    resolve_target: None,
                    depth_slice: None,
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.globals_bound, &[]);
            if let (Some(buffer), false) = (self.vertices.buffer(), scene.mesh.is_empty()) {
                pass.set_pipeline(&self.mesh);
                pass.set_vertex_buffer(0, buffer.slice(..self.vertices.len()));
                pass.draw(0..scene.mesh.len() as u32, 0..1);
            }
            if let (Some(_), Some((_, bound))) = (&scene.sprite, &self.sprite_bound) {
                pass.set_pipeline(&self.sprite);
                pass.set_bind_group(1, bound, &[]);
                pass.draw(0..4, 0..1);
            }
        }
        let mut pass = post::pass(encoder, "blit", view, None);
        pass.set_pipeline(&self.blit);
        pass.set_bind_group(0, &small.shown, &[]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

/// An sRGB byte as linear light.
fn linear(byte: u8) -> f32 {
    let v = f32::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_valid() {
        assert_eq!(gpu::wgsl::check(&gpu::wgsl::join(&[SCENE])), Ok(()));
        assert_eq!(gpu::wgsl::check(&gpu::wgsl::join(&[BLIT])), Ok(()));
    }

    /// LOOK.md's own sizes: a whole number of screen pixels to a pixel,
    /// about 300 rows.
    #[test]
    fn the_small_picture_is_a_whole_number_of_times_smaller() {
        assert_eq!(small([1920, 1080]), (4, [480, 270]));
        assert_eq!(small([1280, 720]), (2, [640, 360]));
        assert_eq!(small([3024, 1964]), (7, [432, 281]));
        assert_eq!(small([320, 200]), (1, [320, 200]));
        assert_eq!(small([1, 1]), (1, [1, 1]));
        for h in 1..3000u32 {
            let (k, [_, rows]) = small([h * 16 / 9 + 1, h]);
            assert!(
                k >= 1 && rows * k >= h && (rows - 1) * k < h,
                "{h}: {k} x {rows}"
            );
            assert!(
                h < 450 || (200..=450).contains(&rows),
                "{h} rows shown as {rows}"
            );
        }
    }

    #[test]
    fn the_uniforms_are_the_size_the_shader_reads() {
        assert_eq!(size_of::<Globals>(), 64 + 16 * 9 + 64 * 16);
        assert_eq!(size_of::<SpriteUniform>(), 128);
        assert_eq!(size_of::<Vertex>(), 48);
    }
}
