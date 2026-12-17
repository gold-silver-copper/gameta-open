//! The GPU side: the planet (one fragment-traced ball that can be cut,
//! peeled or turned to glass, over the mantle's tomography as a 3D
//! texture, the crust and field maps, Blue Marble, the night lights and
//! the aurora), the rays and field lines, the earthquakes' hypocentres,
//! the engine's stars, and the title in blocks of iron. The camera, clock
//! and Sun are the engine's view at group 0; each pipeline's own settings
//! are group 1.

use bytemuck::{Pod, Zeroable};
use engine::assets;
use engine::gfx::{
    Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, storage_entry,
    texture_entry, uniform_entry,
};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;
use std::sync::Arc;

const PLANET: &str = include_str!("shaders/planet.wgsl");
const LINES: &str = include_str!("shaders/lines.wgsl");
const DOTS: &str = include_str!("shaders/dots.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_U: &str = include_str!("shaders/logo_u.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "INSIDE";
/// Line sets (`Lines.sets` in lines.wgsl).
pub const SETS: usize = 8;

/// The demo's shader modules.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("planet", PLANET)
        .with("lines", LINES)
        .with("dots", DOTS)
        .with("logo_u", LOGO_U)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// How the planet looks (`P` in planet.wgsl); see the shader for each.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct PlanetU {
    pub cut_a: [f32; 4],
    pub cut_b: [f32; 4],
    pub look: [f32; 4],
    pub tomo: [f32; 4],
    pub band: [f32; 4],
    pub core: [f32; 4],
    pub sky: [f32; 4],
    pub mark: [f32; 4],
}

impl Default for PlanetU {
    fn default() -> PlanetU {
        PlanetU {
            cut_a: [1.0, 0.0, 0.0, 0.0],
            cut_b: [0.0, 0.0, 1.0, 2.0],
            look: [1.0, 0.0, 0.0, 0.0],
            tomo: [0.0, 1.5, 1.5, 0.0],
            band: [0.0, 1.0, 0.0, 1.0],
            core: [1.0, 0.0, 0.546, 0.0],
            sky: [0.0, 0.0, 1.0, 1.0],
            mark: [0.0, 0.0, 22_000.0, 66_000.0],
        }
    }
}

/// One set of lines (`Set` in lines.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct SetU {
    pub colour: [f32; 4],
    /// Shown from, up to, the head's glow, the tail's fade.
    pub reveal: [f32; 4],
    /// Width (1080p pixels), alpha (0 hides the set), pulse speed, spacing.
    pub style: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct LinesU {
    pub sets: [SetU; SETS],
}

/// The hypocentres' look (`D` in dots.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct DotsU {
    /// Size (1080p pixels), alpha, deepest shown (km), glow.
    pub look: [f32; 4],
    /// Shallowest shown (km), fade towards the limb, unused.
    pub more: [f32; 4],
}

/// The title's settings (`O` in logo_u.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct LogoU {
    /// Shown, kick, spin, lens.
    pub a: [f32; 4],
    /// Height on screen (dots above the centre), heat.
    pub b: [f32; 4],
}

pub struct FrameDesc {
    pub stage: Stage,
    pub planet: PlanetU,
    pub lines: Option<LinesU>,
    pub dots: Option<DotsU>,
    pub stars: Option<SkyU>,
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

/// Everything the scene is built from.
pub struct Inputs<'a> {
    /// The tomography volume: `size` cells of (z-score, percent).
    pub tomo: (&'a [[f32; 2]], [u32; 3]),
    /// One-degree rasters: crust thickness and Moho depth (km), field
    /// strength (nT), aurora chance (percent).
    pub crust: &'a [[f32; 2]],
    pub field: &'a [f32],
    pub aurora: &'a [f32],
    pub raster: [u32; 2],
    /// Line points: (x, y, z, parameter), (line, set, 0, 0).
    pub lines: &'a [[f32; 8]],
    /// Hypocentres: (x, y, z, depth km).
    pub dots: &'a [[f32; 4]],
}

pub struct Gfx {
    planet_pipe: wgpu::RenderPipeline,
    planet_buf: wgpu::Buffer,
    planet_group: wgpu::BindGroup,
    lines_pipe: wgpu::RenderPipeline,
    lines_buf: wgpu::Buffer,
    lines_group: wgpu::BindGroup,
    line_points: u32,
    dots_pipe: wgpu::RenderPipeline,
    dots_buf: wgpu::Buffer,
    dots_group: wgpu::BindGroup,
    dot_count: u32,
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
    stars: Stars,
    _day: Arc<assets::Texture>,
    _night: Arc<assets::Texture>,
}

fn volume(gpu: &Gpu, size: [u32; 3], cells: &[[f32; 2]]) -> wgpu::Texture {
    let extent = wgpu::Extent3d {
        width: size[0].max(1),
        height: size[1].max(1),
        depth_or_array_layers: size[2].max(1),
    };
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tomography"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rg16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let flat: Vec<f32> = cells.iter().flatten().copied().collect();
    gpu.queue.write_texture(
        tex.as_image_copy(),
        &engine::gfx::halves(&flat),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * 4),
            rows_per_image: Some(size[1]),
        },
        extent,
    );
    tex
}

fn view_of(t: &wgpu::Texture, dim: wgpu::TextureViewDimension) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dim),
        ..Default::default()
    })
}

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Inputs) -> Result<Gfx, String> {
        let shaders = shaders();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let d3 = wgpu::TextureViewDimension::D3;
        let filt = wgpu::SamplerBindingType::Filtering;
        let r16 = wgpu::TextureFormat::R16Float;
        let reversed = Some((true, wgpu::CompareFunction::GreaterEqual));
        let tested = Some((false, wgpu::CompareFunction::GreaterEqual));

        // The planet.
        let planet_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("planet"),
                entries: &[
                    uniform_entry(0, fs, false, std::mem::size_of::<PlanetU>() as u64),
                    texture_entry(1, fs, d2),
                    texture_entry(2, fs, d2),
                    texture_entry(3, fs, d2),
                    texture_entry(4, fs, d2),
                    texture_entry(5, fs, d2),
                    texture_entry(6, fs, d3),
                    sampler_entry(7, fs, filt),
                ],
            });
        let day = assets::blue_marble_texture(gpu, 3840)?;
        let night = assets::night_lights_texture(gpu)?;
        let crust_flat: Vec<f32> = data.crust.iter().flatten().copied().collect();
        let crust = gpu.upload(
            "crust",
            data.raster,
            wgpu::TextureFormat::Rg16Float,
            &engine::gfx::halves(&crust_flat),
        );
        let field = gpu.upload("field", data.raster, r16, &engine::gfx::halves(data.field));
        let aurora = gpu.upload(
            "aurora",
            data.raster,
            r16,
            &engine::gfx::halves(data.aurora),
        );
        let tomo = volume(gpu, data.tomo.1, data.tomo.0);
        let planet_buf = gpu.empty(
            "planet",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<PlanetU>() as u64,
        );
        let smp = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (cv, fv, av, tv) = (
            view_of(&crust, d2),
            view_of(&field, d2),
            view_of(&aurora, d2),
            view_of(&tomo, d3),
        );
        let planet_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planet"),
            layout: &planet_layout,
            entries: &entries(&[
                planet_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&day.view),
                wgpu::BindingResource::TextureView(&night.view),
                wgpu::BindingResource::TextureView(&cv),
                wgpu::BindingResource::TextureView(&fv),
                wgpu::BindingResource::TextureView(&av),
                wgpu::BindingResource::TextureView(&tv),
                wgpu::BindingResource::Sampler(&smp),
            ]),
        });
        let pl = gpu.layout("planet", &[&planet_layout]);
        let module = shaders.module(gpu, "planet");
        let planet_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: reversed,
            ..PipeDesc::scene(gpu, "planet", &pl, &module, "vs_planet", "fs_planet")
        });

        // Lines and dots: a storage buffer of points and a uniform each.
        let pair_layout = |label: &str, size: u64| {
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(label),
                    entries: &[
                        storage_entry(0, vf, true),
                        uniform_entry(1, vf, false, size),
                    ],
                })
        };
        let lines_layout = pair_layout("lines", std::mem::size_of::<LinesU>() as u64);
        let line_bytes: &[u8] = bytemuck::cast_slice(data.lines);
        let line_pts = gpu.buffer("line points", wgpu::BufferUsages::STORAGE, line_bytes, 64);
        let lines_buf = gpu.empty(
            "lines",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<LinesU>() as u64,
        );
        let lines_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lines"),
            layout: &lines_layout,
            entries: &entries(&[line_pts.as_entire_binding(), lines_buf.as_entire_binding()]),
        });
        let ll = gpu.layout("lines", &[&lines_layout]);
        let module = shaders.module(gpu, "lines");
        let lines_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: tested,
            ..PipeDesc::scene(gpu, "lines", &ll, &module, "vs_line", "fs_line")
        });

        let dots_layout = pair_layout("dots", std::mem::size_of::<DotsU>() as u64);
        let dot_bytes: &[u8] = bytemuck::cast_slice(data.dots);
        let dot_pts = gpu.buffer("dot points", wgpu::BufferUsages::STORAGE, dot_bytes, 16);
        let dots_buf = gpu.empty(
            "dots",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<DotsU>() as u64,
        );
        let dots_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dots"),
            layout: &dots_layout,
            entries: &entries(&[dot_pts.as_entire_binding(), dots_buf.as_entire_binding()]),
        });
        let dl = gpu.layout("dots", &[&dots_layout]);
        let module = shaders.module(gpu, "dots");
        let dots_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: tested,
            ..PipeDesc::scene(gpu, "dots", &dl, &module, "vs_dot", "fs_dot")
        });

        // The title.
        let logo_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("logo"),
                entries: &[uniform_entry(
                    0,
                    vf,
                    false,
                    std::mem::size_of::<LogoU>() as u64,
                )],
            });
        let logo_buf = gpu.empty(
            "logo",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<LogoU>() as u64,
        );
        let logo_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("logo"),
            layout: &logo_layout,
            entries: &entries(&[logo_buf.as_entire_binding()]),
        });
        let lo = gpu.layout("logo", &[&logo_layout]);
        let module = shaders.module(gpu, "logo");
        let logo_pipe = gpu.pipeline(PipeDesc::scene(
            gpu, "logo", &lo, &module, "vs_logo", "fs_logo",
        ));

        Ok(Gfx {
            planet_pipe,
            planet_buf,
            planet_group,
            lines_pipe,
            lines_buf,
            lines_group,
            line_points: data.lines.len() as u32,
            dots_pipe,
            dots_buf,
            dots_group,
            dot_count: data.dots.len() as u32,
            logo_pipe,
            logo_buf,
            logo_group,
            stars: Stars::new(gpu),
            _day: day,
            _night: night,
        })
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn prepare(
        &mut self,
        gpu: &Gpu,
        _enc: &mut wgpu::CommandEncoder,
        _views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        gpu.queue
            .write_buffer(&self.planet_buf, 0, bytemuck::bytes_of(&frame.planet));
        if let Some(l) = &frame.lines {
            gpu.queue
                .write_buffer(&self.lines_buf, 0, bytemuck::bytes_of(l));
        }
        if let Some(d) = &frame.dots {
            gpu.queue
                .write_buffer(&self.dots_buf, 0, bytemuck::bytes_of(d));
        }
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(l) = &frame.logo {
            gpu.queue
                .write_buffer(&self.logo_buf, 0, bytemuck::bytes_of(l));
        }
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        views: &Views,
        frame: &FrameDesc,
        _size: [u32; 2],
    ) {
        if views.is_empty() {
            return;
        }
        if frame.stars.is_some() {
            self.stars.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0.0, 1.0]);
        pass.set_pipeline(&self.planet_pipe);
        pass.set_bind_group(1, &self.planet_group, &[]);
        pass.draw(0..3, 0..1);
        if frame.dots.is_some_and(|d| d.look[1] > 0.0) && self.dot_count > 0 {
            pass.set_pipeline(&self.dots_pipe);
            pass.set_bind_group(1, &self.dots_group, &[]);
            pass.draw(0..6, 0..self.dot_count);
        }
        if frame.lines.is_some() && self.line_points > 1 {
            pass.set_pipeline(&self.lines_pipe);
            pass.set_bind_group(1, &self.lines_group, &[]);
            pass.draw(0..6, 0..self.line_points - 1);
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
        engine::shader::validate(&super::shaders(), &["planet", "lines", "dots", "logo"]).unwrap();
    }
}
