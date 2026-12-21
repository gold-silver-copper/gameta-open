//! The renderer (`docs/rewrite-contract.md`): each frame it reads a
//! `Frame` (the world and the interface) and draws it into a view: a
//! window's image (engine/gpu's `Surface`) or, headless, its own picture
//! (`gpu::Picture`). The world is drawn by the bricks compute passes into
//! the world image (`bricks`), which is enlarged by a whole number onto
//! the picture; the interface's quads and text go over it (engine/gpu's
//! `Painter`).
//!
//! The device is engine/gpu's: wgpu's errors are kept rather than
//! panicked on, and the next draw returns them, so the game can say it
//! and stop cleanly.

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

mod bricks;
mod bundles;
mod constants;
mod effects;
mod figures;
mod frame;
pub mod inventory;
pub mod layout_ui;
mod look;
mod map;
mod marks;
mod models;
mod moving;
mod orchard;
mod pack;
mod people;
mod pool;
mod still;
mod streetscape;
mod tables;

use std::{fmt, path::Path};

pub use figures::{Figure, Prop, posed};
pub use frame::{Frame, Quad, View, text_width};
pub use gunfight_sim::body::{PARTS, Part};
pub use look::Look;
pub use models::Models;
pub use people::groups;

/// The colour the picture is cleared to (linear RGB), past the world image.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.018,
    g: 0.022,
    b: 0.016,
    a: 1.0,
};
/// The enlarging pass's uniform: eight words.
const UP_BYTES: u64 = 32;

/// Why the renderer could not start or draw.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawError(pub String);

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "draw: {}", self.0)
    }
}

impl std::error::Error for DrawError {}

impl From<gpu::GpuError> for DrawError {
    fn from(e: gpu::GpuError) -> Self {
        Self(e.0)
    }
}

fn error(e: impl fmt::Display) -> DrawError {
    DrawError(e.to_string())
}

/// Gunfight coordinates (metres, +Z up), vertical field of view in radians.
#[derive(Clone, Copy)]
pub struct FirstPerson {
    pub eye: glam::Vec3,
    pub forward: glam::Vec3,
    pub vertical_fov: f32,
}

impl FirstPerson {
    pub const RANGE_M: f32 = 48.0;
}

pub struct Renderer {
    gpu: gpu::Gpu,
    /// Headless: the picture every frame is drawn into.
    picture: Option<gpu::Picture>,
    size: [u32; 2],
    /// The interface over the world.
    painter: gpu::Painter,
    hud_cache: Option<(Vec<Quad>, [u32; 2], gpu::Paint)>,
    upscale: wgpu::RenderPipeline,
    upscale_layout: wgpu::BindGroupLayout,
    upscale_uniform: wgpu::Buffer,
    upscale_cache: Option<(u64, wgpu::BindGroup)>,
    /// The view stores what it is given (it is not an sRGB format): the
    /// enlarging pass encodes for it.
    linear_target: bool,
    bricks: bricks::Bricks,
    timer: gpu::FrameClock,
    /// The last frame's submission, for `finish`.
    last: Option<wgpu::SubmissionIndex>,
}

impl Renderer {
    /// Select the eye for subsequent frames; None returns to the map.
    pub fn first_person(&mut self, eye: Option<FirstPerson>) {
        self.bricks.first = eye;
    }

    /// The device the renderer needs: every limit the adapter has (the
    /// bricks' passes bind nineteen storage buffers), and its timestamps
    /// where it has them.
    pub fn options() -> gpu::Options {
        gpu::Options {
            label: "gunfight",
            limits: gpu::Limits::Adapter,
            optional_features: wgpu::Features::TIMESTAMP_QUERY,
            ..gpu::Options::default()
        }
    }

    /// A renderer on `gpu` drawing `size`-pixel views of `format`.
    pub fn new(
        gpu: &gpu::Gpu,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Self, DrawError> {
        let device = &gpu.device;
        let painter = gpu::Painter::new(device, format);
        let (upscale, upscale_layout) = upscale_pipeline(device, format);
        let upscale_uniform = gpu::post::uniform_buffer(device, "upscale", UP_BYTES);
        let bricks = bricks::Bricks::new(device)?;
        let timer = gpu::FrameClock::new(device, &gpu.queue);
        gpu.check()?;
        Ok(Self {
            gpu: gpu.clone(),
            picture: None,
            size: size.map(|v| v.max(1)),
            painter,
            hud_cache: None,
            upscale,
            upscale_layout,
            upscale_uniform,
            upscale_cache: None,
            linear_target: !format.is_srgb(),
            bricks,
            timer,
            last: None,
        })
    }

    /// A renderer with no window, drawing `size`-pixel pictures.
    pub fn headless(size: [u32; 2]) -> Result<Self, DrawError> {
        let gpu = gpu::Gpu::headless(&Self::options())?;
        let picture = gpu::Picture::new(&gpu, size);
        let mut renderer = Self::new(&gpu, picture.format(), picture.size())?;
        renderer.picture = Some(picture);
        Ok(renderer)
    }

    /// The picture's size (pixels).
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The step just taken seen (its shots, strikes and wounds kept as
    /// effects to draw): called after each step, so a frame that steps
    /// twice misses none.
    pub fn saw(&mut self, world: &gunfight_sim::World) {
        self.bricks.saw(world);
    }

    /// Clears world-lifetime caches and state while retaining GPU pipelines,
    /// layouts, painter and immutable models across retries, stairs and day swaps.
    pub fn reset_world(&mut self) {
        self.hud_cache = None;
        self.bricks.reset_world();
    }

    /// The authored models and looks.
    pub fn models(&self) -> &Models {
        self.bricks.models()
    }

    /// People and things drawn from fixed transforms over the world, every
    /// frame until replaced (a picture of the models with no fight).
    pub fn lineup(&mut self, figures: Vec<Figure>, props: Vec<Prop>) {
        self.bricks.lineup = (figures, props);
    }

    /// The last frame's GPU time read back (ms): from the world's first
    /// pass to the interface's end. None where the adapter has no
    /// timestamps, or none has landed yet.
    pub fn gpu_ms(&self) -> Option<f32> {
        self.timer.frame_ms()
    }

    /// The last frame's per-pass GPU times read back (ms).
    pub fn gpu_spans_ms(&self) -> &[(&'static str, f32)] {
        self.timer.spans_ms()
    }

    /// Waits until the GPU has done the last frame submitted (headless, so
    /// a frame's time is its whole work); a failure to wait is returned.
    pub fn finish(&self) -> Result<(), DrawError> {
        let Some(index) = self.last.clone() else {
            return Ok(());
        };
        self.gpu
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            })
            .map(|_| ())
            .map_err(error)
    }

    /// The views drawn into are now `size` (headless: a new picture).
    pub fn resize(&mut self, size: [u32; 2]) {
        self.size = size.map(|v| v.max(1));
        if let Some(picture) = &mut self.picture {
            *picture = gpu::Picture::new(&self.gpu, self.size);
        }
    }

    /// Draws `frame` into `view` (the renderer's size and format).
    pub fn draw(&mut self, frame: &Frame, view: &wgpu::TextureView) -> Result<(), DrawError> {
        self.gpu.check()?;
        let commands = self.encode(view, frame)?;
        self.last = Some(self.gpu.queue.submit([commands]));
        self.timer.after();
        Ok(self.gpu.check()?)
    }

    /// Headless: draws `frame` into the picture.
    pub fn offscreen(&mut self, frame: &Frame) -> Result<(), DrawError> {
        let view = self.picture.as_ref().map(|p| p.view.clone());
        let view = view.ok_or_else(|| DrawError("pictures are taken headless".into()))?;
        self.draw(frame, &view)
    }

    /// Headless: draws `frame` into the picture and writes it to `path` as a PNG.
    pub fn picture(&mut self, frame: &Frame, path: &Path) -> Result<(), DrawError> {
        self.offscreen(frame)?;
        let picture = self
            .picture
            .as_ref()
            .ok_or_else(|| DrawError("no picture".into()))?;
        let rgba = picture.pixels(&self.gpu)?;
        write_png(path, self.size, &rgba)
    }

    /// The commands drawing `frame` into `view`: the world's passes into
    /// the world image, then the image enlarged onto the picture and the
    /// quads over it.
    fn encode(
        &mut self,
        view: &wgpu::TextureView,
        frame: &Frame,
    ) -> Result<wgpu::CommandBuffer, DrawError> {
        let mut canvas = bricks::Canvas::of(frame.view, self.size);
        if self.bricks.first.is_some() {
            // The perspective projection is centred on the screen, not
            // snapped to the fractional position of the eye on the map.
            canvas.offset = ((canvas.size * canvas.enlarge - glam::UVec2::from(self.size)) / 2).as_ivec2();
        }
        let (shown, image_gen, work) = self.bricks.prepare(
            (&self.gpu.device, &self.gpu.queue),
            frame.world,
            (frame.view, canvas, frame.blend),
            frame.sky,
            frame.outline,
        )?;
        let up = up_words(canvas, self.linear_target);
        self.gpu
            .queue
            .write_buffer(&self.upscale_uniform, 0, bytemuck::cast_slice(&up));
        let upscale = match &self.upscale_cache {
            Some((g, bg)) if *g == image_gen => bg.clone(),
            _ => {
                let bg = upscale_bound(
                    &self.gpu.device,
                    &self.upscale_layout,
                    &shown,
                    &self.upscale_uniform,
                );
                self.upscale_cache = Some((image_gen, bg.clone()));
                bg
            }
        };
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.timer.begin(&self.gpu.device, &mut encoder);
        self.bricks.dispatch(&mut encoder, &mut self.timer, &work);
        {
            let desc = wgpu::RenderPassDescriptor {
                label: Some("upscale"),
                color_attachments: &[Some(gpu::post::color(view, Some(CLEAR)))],
                ..Default::default()
            };
            let mut pass = self.timer.render_pass(&mut encoder, "upscale", &desc);
            pass.set_pipeline(&self.upscale);
            pass.set_bind_group(0, &upscale, &[]);
            pass.draw(0..3, 0..1);
        }
        if !frame.quads.is_empty() {
            let hit = self
                .hud_cache
                .as_ref()
                .is_some_and(|(q, s, _)| *s == self.size && q.as_slice() == frame.quads);
            if !hit {
                let paint = interface(frame.quads, self.size);
                self.hud_cache = Some((frame.quads.to_vec(), self.size, paint));
            }
            if let Some((_, _, paint)) = &self.hud_cache {
                self.painter
                    .draw(&self.gpu, &mut encoder, (view, self.size), None, &[paint]);
            }
        }
        self.timer.end(&mut encoder);
        Ok(encoder.finish())
    }
}

fn upscale_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let module = gpu::wgsl::module(device, "upscale", &[UPSCALE]);
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("upscale"),
        entries: &[gpu::post::picture(0, false), gpu::post::uniform(1)],
    });
    let pipeline = gpu::post::pipeline(device, "upscale", &layout, &module, "fs", format.into());
    (pipeline, layout)
}

/// The enlarging pass's uniform (`Up` in `upscale.wgsl`): the canvas, and
/// whether the view is not sRGB.
fn up_words(canvas: bricks::Canvas, linear_target: bool) -> [i32; 8] {
    [
        canvas.enlarge as i32,
        canvas.offset.x,
        canvas.offset.y,
        canvas.size.x as i32,
        canvas.size.y as i32,
        i32::from(linear_target),
        0,
        0,
    ]
}

/// The enlarging pass's bind group: the world image and the uniform.
fn upscale_bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    image: &wgpu::TextureView,
    uniform: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let resources = [
        wgpu::BindingResource::TextureView(image),
        uniform.as_entire_binding(),
    ];
    gpu::post::bind(device, "upscale", layout, &resources)
}

/// The interface's quads in order: each rectangle, each line of text.
pub fn interface(quads: &[Quad], [width, height]: [u32; 2]) -> gpu::Paint {
    let screen = gpu::Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut paint = gpu::Paint::new(screen, 1.0);
    for quad in quads {
        let colour = encoded(quad.colour);
        match &quad.text {
            Some(line) => {
                let dot = quad.size.y / frame::CAPS;
                paint.dot = dot;
                // The font's line starts a dot above its capitals.
                paint.text(quad.at.x, quad.at.y - dot, line, colour);
            }
            None => paint.rect(
                gpu::Rect::new(quad.at.x, quad.at.y, quad.size.x, quad.size.y),
                colour,
            ),
        }
    }
    paint
}

/// A linear colour and opacity as the sRGB colour the painter takes.
fn encoded([r, g, b, a]: [f32; 4]) -> gpu::Color {
    let byte = |c: f32| (seed::num::linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u32;
    gpu::rgb((byte(r) << 16) | (byte(g) << 8) | byte(b)).with_alpha(a)
}

/// Writes `rgba` (`width` by `height`, rows top first) to `path` as a PNG.
pub fn write_png(path: &Path, [width, height]: [u32; 2], rgba: &[u8]) -> Result<(), DrawError> {
    let file = window::png::encode(width, height, rgba).map_err(error)?;
    std::fs::write(path, file).map_err(|e| error(format!("{}: {e}", path.display())))
}

/// The enlarging pass's shader, after engine/gpu's prelude.
const UPSCALE: &str = include_str!("upscale.wgsl");

#[cfg(test)]
mod tests {
    /// The enlarging shader is valid WGSL after the prelude, as the device
    /// will build it.
    #[test]
    fn the_upscale_shader_compiles() {
        let source = gpu::wgsl::join(&[super::UPSCALE]);
        if let Err(e) = gpu::wgsl::check(&source) {
            panic!("upscale.wgsl: {e}");
        }
    }

    /// A picture that is not sRGB is given the bytes an sRGB one stores.
    #[test]
    fn the_image_is_encoded_for_a_linear_picture() {
        let Ok(gpu) = gpu::Gpu::headless(&gpu::Options {
            label: "gunfight-upscale-test",
            ..gpu::Options::default()
        }) else {
            return;
        };
        let texel = [115, 77, 46, 255];
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let image = gpu::texture_with(&gpu, "image", [4, 4], format, &texel.repeat(16))
            .expect("the image is made");
        let canvas = super::bricks::Canvas {
            origin: glam::IVec2::ZERO,
            size: glam::UVec2::new(4, 4),
            stride: 1,
            enlarge: 1,
            offset: glam::IVec2::ZERO,
        };
        let shown = |format: wgpu::TextureFormat| {
            let up = super::up_words(canvas, !format.is_srgb());
            let uniform = gpu::post::uniform_buffer(&gpu.device, "upscale", super::UP_BYTES);
            gpu.queue
                .write_buffer(&uniform, 0, bytemuck::cast_slice(&up));
            let (pipeline, layout) = super::upscale_pipeline(&gpu.device, format);
            let bound = super::upscale_bound(&gpu.device, &layout, &image, &uniform);
            let enlarged = gpu::Picture::drawn(&gpu, [4, 4], format, |pass| {
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bound, &[]);
                pass.draw(0..3, 0..1);
            });
            enlarged.expect("the image is enlarged")
        };
        let srgb = shown(wgpu::TextureFormat::Rgba8UnormSrgb);
        let linear = shown(wgpu::TextureFormat::Rgba8Unorm);
        assert_eq!(srgb.len(), linear.len());
        assert_eq!(srgb.get(..4), Some(&texel[..]));
        assert!(
            srgb.iter().zip(&linear).all(|(&a, &b)| a.abs_diff(b) <= 1),
            "srgb={srgb:?} linear={linear:?}"
        );
    }

    /// The interface's colours come out as the sRGB they encode to.
    #[test]
    fn linear_colours_are_encoded_for_the_painter() {
        assert_eq!(
            super::encoded([0.0, 1.0, 0.5, 0.25]),
            gpu::rgb(0x00FFBC).with_alpha(0.25)
        );
    }

    /// Resetting a renderer across A -> B -> A worlds preserves pipelines and
    /// renders A identically after B with no leaked still/effect/mark state.
    #[test]
    fn reset_world_switches_between_distinct_worlds_cleanly() {
        let Ok(mut renderer) = super::Renderer::headless([128, 128]) else {
            return;
        };
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).expect("content"));
        let make_world = |mat_name: &str| {
            let mat = content.materials.id(mat_name).expect("material");
            let mut still = voxphys_matter::Object::new(gunfight_sim::map::VOXEL_M);
            for x in -32..32 {
                for y in -32..32 {
                    still.set(
                        glam::IVec3::new(x, y, -1),
                        Some(voxphys_matter::Voxel::new(mat, 0)),
                    );
                }
            }
            for z in 0..32 {
                for x in -8..8 {
                    still.set(
                        glam::IVec3::new(x, 0, z),
                        Some(voxphys_matter::Voxel::new(mat, 0)),
                    );
                }
            }
            let physics = voxphys::Physics::new(
                content.materials.clone(),
                content.surfaces.clone(),
                (voxphys::Owner::Still, still),
            );
            gunfight_sim::World::new(content.clone(), physics)
        };
        let world_a = make_world("brick");
        let world_b = make_world("concrete");
        let draw_pixels = |r: &mut super::Renderer, w: &gunfight_sim::World| {
            let frame = super::Frame {
                world: w,
                blend: 0.0,
                view: super::View {
                    centre: glam::Vec2::ZERO,
                    pixels_per_m: 16.0,
                },
                quads: &[],
                sky: None,
                outline: None,
            };
            r.offscreen(&frame).expect("offscreen draw");
            r.finish().expect("gpu finish");
            r.picture
                .as_ref()
                .expect("headless picture")
                .pixels(&r.gpu)
                .expect("readback")
        };
        let a1 = draw_pixels(&mut renderer, &world_a);
        renderer.reset_world();
        let b = draw_pixels(&mut renderer, &world_b);
        renderer.reset_world();
        let a2 = draw_pixels(&mut renderer, &world_a);
        assert_ne!(a1, b, "distinct worlds must render differently");
        assert_eq!(a1, a2, "A -> B -> A reset_world must reproduce A cleanly");
    }

    /// Local lamps and volumetric smoke/dust clouds execute cleanly on the GPU,
    /// modulate visible pixels without clipping to pure white, and keep unseen
    /// areas unchanged.
    #[test]
    fn lamps_and_volumetric_smoke_render_cleanly_on_gpu() {
        let Ok(mut renderer) = super::Renderer::headless([128, 128]) else {
            return;
        };
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(gunfight_sim::Content::load(&data).expect("content"));
        let concrete = content.materials.id("concrete").expect("concrete");
        let drywall = content.materials.id("drywall").expect("drywall");
        let mut still = voxphys_matter::Object::new(gunfight_sim::map::VOXEL_M);
        for x in -96..96 {
            for y in -96..96 {
                still.set(
                    glam::IVec3::new(x, y, -1),
                    Some(voxphys_matter::Voxel::new(concrete, 0)),
                );
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (voxphys::Owner::Still, still),
        );
        let mut world = gunfight_sim::World::new(content, physics);
        let player = gunfight_sim::body::spawn(&mut world, glam::Vec3::new(0.0, -2.0, 0.0), std::f32::consts::FRAC_PI_2);
        world.player = Some(player);
        let dim_sky = Some(gunfight_sim::calendar::Weather {
            fog: 0.0,
            daylight: 0.35,
            cloud: 0.5,
            rain: 0.6,
            snow: 0.0,
            outside_c: 10.0,
            warmth: 0.0,
            green: 0.0,
        });
        let render_rgba = |r: &mut super::Renderer, w: &gunfight_sim::World| {
            let frame = super::Frame {
                world: w,
                blend: 0.0,
                view: super::View {
                    centre: glam::Vec2::ZERO,
                    pixels_per_m: 16.0,
                },
                quads: &[],
                sky: dim_sky,
                outline: None,
            };
            r.offscreen(&frame).expect("offscreen draw");
            r.finish().expect("gpu finish");
            r.picture
                .as_ref()
                .expect("headless picture")
                .pixels(&r.gpu)
                .expect("readback")
        };
        let base = render_rgba(&mut renderer, &world);
        // Add an interior room (derives overhead lamp) and reset world cache.
        world.run.rooms.push(gunfight_sim::run::Room {
            min: glam::Vec2::new(-3.0, -3.0),
            max: glam::Vec2::new(3.0, 3.0),
            door: None,
            hostiles: Vec::new(),
            cleared: None,
        });
        renderer.reset_world();
        let lit = render_rgba(&mut renderer, &world);
        assert_ne!(base, lit, "overhead room lamp must visibly illuminate seen ground");
        let mean_luma = |px: &[u8]| -> f64 {
            let sum: u64 = px
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[r, g, b, _]| u64::from(r) + u64::from(g) + u64::from(b))
                .sum();
            sum as f64 / (px.len() as f64 / 4.0 * 3.0)
        };
        let base_l = mean_luma(&base);
        let lit_l = mean_luma(&lit);
        assert!(lit_l > base_l, "lamp increases scene luminance ({lit_l:.1} vs {base_l:.1})");
        assert!(lit_l < 220.0, "lamp does not blow out scene ({lit_l:.1})");

        // Trigger a plaster break to spawn a volumetric dust cloud and verify air_pass.
        world.steps = 2;
        world.events.push(gunfight_sim::Event::Broke {
            at: glam::Vec3::new(0.0, 0.5, 1.0),
            material: drywall,
            voxels: 16,
            impulse: glam::Vec3::Y,
        });
        renderer.saw(&world);
        let smoky = render_rgba(&mut renderer, &world);
        assert_ne!(lit, smoky, "volumetric dust cloud and debris must visibly render via air_pass");
    }

    #[test]
    fn baked_sky_occlusion_and_per_lamp_rgb_render_cleanly_on_gpu() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(
            gunfight_sim::Content::load(&data).expect("load content"),
        );
        let concrete = content.materials.id("concrete").expect("concrete");
        let brick = content.materials.id("brick").expect("brick");
        let mut still = voxphys_matter::Object::new(gunfight_sim::map::VOXEL_M);
        for y in -160..160 {
            for x in -160..160 {
                still.set(glam::IVec3::new(x, y, -1), Some(voxphys_matter::Voxel::new(concrete, 0)));
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (gunfight_sim::Owner::Still, still),
        );
        let mut world = gunfight_sim::World::new(content, physics);
        let me = gunfight_sim::body::spawn(&mut world, glam::Vec3::new(0.0, -0.5, 0.0), 0.0);
        world.player = Some(me);
        gunfight_sim::body::walk::place(&mut world);
        let mut renderer = super::Renderer::headless([160, 160]).expect("headless renderer");
        let dim_sky = Some(gunfight_sim::calendar::Weather {
            fog: 0.0,
            daylight: 0.30,
            cloud: 0.6,
            rain: 0.0,
            snow: 0.0,
            outside_c: 12.0,
            warmth: 0.0,
            green: 0.0,
        });
        let render_rgba = |r: &mut super::Renderer, w: &gunfight_sim::World| {
            let frame = super::Frame {
                world: w,
                blend: 0.0,
                view: super::View {
                    centre: glam::Vec2::ZERO,
                    pixels_per_m: 32.0,
                },
                quads: &[],
                sky: dim_sky,
                outline: None,
            };
            r.offscreen(&frame).expect("offscreen draw");
            r.finish().expect("gpu finish");
            r.picture
                .as_ref()
                .expect("headless picture")
                .pixels(&r.gpu)
                .expect("readback")
        };
        let channel_means = |px: &[u8]| -> [f64; 3] {
            let mut sums = [0u64; 3];
            let mut n = 0u64;
            for &[r, g, b, _] in px.as_chunks::<4>().0 {
                sums[0] += u64::from(r);
                sums[1] += u64::from(g);
                sums[2] += u64::from(b);
                n += 1;
            }
            let denom = n.max(1) as f64;
            [sums[0] as f64 / denom, sums[1] as f64 / denom, sums[2] as f64 / denom]
        };
        // 1. Compare Warm vs Cool vs Beacon RGB tinting on the same floor.
        world.lamps = vec![gunfight_sim::Lamp {
            at: glam::Vec3::new(0.0, 0.5, 2.25),
            kind: gunfight_sim::LampKind::Warm,
            half_angle: 1.0,
            intensity: 1.2,
            alive: true,
        }];
        let warm = channel_means(&render_rgba(&mut renderer, &world));
        world.lamps[0].kind = gunfight_sim::LampKind::Cool;
        let cool = channel_means(&render_rgba(&mut renderer, &world));
        world.lamps[0].kind = gunfight_sim::LampKind::Beacon;
        let beacon = channel_means(&render_rgba(&mut renderer, &world));
        assert!(
            warm[0] / warm[2].max(1.0) > cool[0] / cool[2].max(1.0),
            "warm lamp R/B ({:.3}) must exceed cool lamp R/B ({:.3})",
            warm[0] / warm[2].max(1.0),
            cool[0] / cool[2].max(1.0)
        );
        assert!(
            beacon[0] / beacon[2].max(1.0) > warm[0] / warm[2].max(1.0),
            "beacon lamp R/B ({:.3}) must exceed warm lamp R/B ({:.3})",
            beacon[0] / beacon[2].max(1.0),
            warm[0] / warm[2].max(1.0)
        );
        // Shooting out the lamp drops scene luminance.
        world.lamps[0].alive = false;
        let off = channel_means(&render_rgba(&mut renderer, &world));
        let luma = |c: [f64; 3]| (c[0] + c[1] + c[2]) / 3.0;
        assert!(
            luma(off) < luma(warm),
            "extinguished lamp must lower luminance ({:.2} vs {:.2})",
            luma(off),
            luma(warm)
        );

        // 2. Baked sky occlusion: enclosing walls darken floor ambient light.
        let open_luma = luma(off);
        if let Some(obj) = world.physics.object_mut(gunfight_sim::Owner::Still) {
            let v = voxphys_matter::Voxel::new(brick, 0);
            for z in 0..76 {
                for x in -56..=56 {
                    for dy in 0..4 {
                        obj.set(glam::IVec3::new(x, 52 + dy, z), Some(v));
                        obj.set(glam::IVec3::new(x, -56 + dy, z), Some(v));
                    }
                }
                for y in -56..=56 {
                    for dx in 0..4 {
                        obj.set(glam::IVec3::new(52 + dx, y, z), Some(v));
                        obj.set(glam::IVec3::new(-56 + dx, y, z), Some(v));
                    }
                }
            }
        }
        renderer.reset_world();
        let boxed_luma = luma(channel_means(&render_rgba(&mut renderer, &world)));
        assert!(
            boxed_luma < open_luma,
            "enclosed brick walls must reduce ambient sky luminance ({boxed_luma:.2} vs {open_luma:.2})"
        );
    }

    #[test]
    fn directional_torch_illuminates_forward_cone_without_lighting_rear() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(
            gunfight_sim::Content::load(&data).expect("load content"),
        );
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = voxphys_matter::Object::new(gunfight_sim::map::VOXEL_M);
        for y in -192..192 {
            for x in -192..192 {
                still.set(glam::IVec3::new(x, y, -1), Some(voxphys_matter::Voxel::new(concrete, 0)));
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (gunfight_sim::Owner::Still, still),
        );
        let mut world = gunfight_sim::World::new(content, physics);
        // Player at origin facing +X (east, right side of frame).
        let me = gunfight_sim::body::spawn(&mut world, glam::Vec3::ZERO, 0.0);
        world.player = Some(me);
        gunfight_sim::body::walk::place(&mut world);
        let mut renderer = super::Renderer::headless([160, 120]).expect("headless renderer");
        let night = Some(gunfight_sim::calendar::Weather {
            fog: 0.0,
            daylight: 0.15,
            cloud: 0.5,
            rain: 0.0,
            snow: 0.0,
            outside_c: 8.0,
            warmth: 0.0,
            green: 0.0,
        });
        let render = |r: &mut super::Renderer, w: &gunfight_sim::World| {
            let frame = super::Frame {
                world: w,
                blend: 0.0,
                view: super::View {
                    centre: glam::Vec2::ZERO,
                    pixels_per_m: 16.0,
                },
                quads: &[],
                sky: night,
                outline: None,
            };
            r.offscreen(&frame).expect("offscreen draw");
            r.finish().expect("gpu finish");
            r.picture.as_ref().expect("pic").pixels(&r.gpu).expect("readback")
        };
        let half_luma = |px: &[u8], right: bool| -> f64 {
            let mut sum = 0u64;
            let mut n = 0u64;
            for (i, &[r, g, b, _]) in px.as_chunks::<4>().0.iter().enumerate() {
                let x = i % 160;
                if (x >= 90) == right && !(70..90).contains(&x) {
                    sum += u64::from(r) + u64::from(g) + u64::from(b);
                    n += 1;
                }
            }
            sum as f64 / (n.max(1) as f64 * 3.0)
        };
        let dark = render(&mut renderer, &world);
        let dark_front = half_luma(&dark, true);
        let dark_back = half_luma(&dark, false);
        world.people.get_mut(me).expect("player").torch = true;
        let lit = render(&mut renderer, &world);
        let lit_front = half_luma(&lit, true);
        let lit_back = half_luma(&lit, false);
        assert!(
            lit_front > dark_front + 5.0,
            "torch must brighten forward cone ({lit_front:.2} vs {dark_front:.2})"
        );
        assert!(
            (lit_back - dark_back).abs() < 2.0,
            "directional torch must not brighten rear hemisphere ({lit_back:.2} vs {dark_back:.2})"
        );
    }

    #[test]
    fn blood_coats_rain_gloss_and_smoke_grenade_render_cleanly_on_gpu() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = std::sync::Arc::new(
            gunfight_sim::Content::load(&data).expect("load content"),
        );
        let asphalt = content.materials.id("asphalt").expect("asphalt");
        let blood = content.materials.id("blood").expect("blood");
        let concrete = content.materials.id("concrete").expect("concrete");
        let mut still = voxphys_matter::Object::new(gunfight_sim::map::VOXEL_M);
        for y in -96..96 {
            for x in -96..96 {
                let p = glam::IVec3::new(x, y, -1);
                still.set(p, Some(voxphys_matter::Voxel::new(asphalt, 0)));
                if x * x + y * y <= 256 {
                    still.lay_coat(p, blood, 0.03);
                }
            }
        }
        for z in 0..48 {
            for y in -16..16 {
                let p = glam::IVec3::new(40, y, z);
                still.set(p, Some(voxphys_matter::Voxel::new(concrete, 0)));
                if (12..28).contains(&z) && (-4..4).contains(&y) {
                    still.lay_coat(p, blood, 0.03);
                }
            }
        }
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (gunfight_sim::Owner::Still, still),
        );
        let mut world = gunfight_sim::World::new(content, physics);
        world.lamps.push(gunfight_sim::Lamp {
            at: glam::Vec3::new(0.0, 0.0, 2.25),
            kind: gunfight_sim::LampKind::Warm,
            half_angle: 0.95,
            intensity: 1.5,
            alive: true,
        });
        world.add_smoke(glam::Vec3::new(-1.5, 0.0, 0.2), 2.8, 600);
        world.steps = 90;
        let mut renderer = super::Renderer::headless([128, 96]).expect("headless renderer");
        let rainy_dusk = Some(gunfight_sim::calendar::Weather {
            fog: 0.0,
            daylight: 0.4,
            cloud: 0.9,
            rain: 0.85,
            snow: 0.0,
            outside_c: 9.0,
            warmth: 0.0,
            green: 0.0,
        });
        let frame = super::Frame {
            world: &world,
            blend: 0.0,
            view: super::View {
                centre: glam::Vec2::ZERO,
                pixels_per_m: 16.0,
            },
            quads: &[],
            sky: rainy_dusk,
            outline: None,
        };
        renderer.offscreen(&frame).expect("rainy blood+smoke frame");
        renderer.finish().expect("gpu finish");
        let px = renderer
            .picture
            .as_ref()
            .expect("picture")
            .pixels(&renderer.gpu)
            .expect("readback");
        assert!(
            px.as_chunks::<4>().0.iter().any(|&[r, g, b, _]| r > 30 || g > 30 || b > 30),
            "rendered rainy blood+smoke frame must produce lit non-black pixels"
        );
        let snowy = Some(gunfight_sim::calendar::Weather {
            fog: 0.0,
            daylight: 0.85,
            cloud: 0.75,
            rain: 0.0,
            snow: 0.9,
            outside_c: -4.0,
            warmth: -0.8,
            green: -0.5,
        });
        let snow_frame = super::Frame {
            world: &world,
            blend: 0.0,
            view: super::View {
                centre: glam::Vec2::ZERO,
                pixels_per_m: 16.0,
            },
            quads: &[],
            sky: snowy,
            outline: None,
        };
        renderer.offscreen(&snow_frame).expect("snowy dusting frame");
        renderer.finish().expect("gpu finish snow");
        let snow_px = renderer
            .picture
            .as_ref()
            .expect("picture")
            .pixels(&renderer.gpu)
            .expect("readback snow");
        assert!(
            snow_px.as_chunks::<4>().0.iter().any(|&[r, g, b, _]| r > 80 && g > 80 && b > 80),
            "rendered snowy outdoor frame must show snow-dusted ground"
        );
    }
}
