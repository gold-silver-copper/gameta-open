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
        let canvas = bricks::Canvas::of(frame.view, self.size);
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
    let byte = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u32
    };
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
}
