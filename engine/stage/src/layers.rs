//! The library of world layers, each valid over a range of scale and drawn
//! "from this view" (the engine's view uniform at group 0): the star sky,
//! the globe with its atmosphere, clouds and night lights, and a terrain
//! heightfield (land, or the seafloor). A demo draws them inside its scene
//! pass, beside its own effects. Their textures come from [`crate::assets`],
//! so two layers (or two screens) showing the Earth share one upload.

use crate::assets::{self, Texture};
use crate::gfx::{
    self, Gpu, PipeDesc, Views, entries, sampler_entry, texture_entry, uniform_entry,
};
use crate::shader::Shaders;
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

const GLOBE: &str = include_str!("shaders/layers/globe.wgsl");
const STARS: &str = include_str!("shaders/layers/stars.wgsl");
const TERRAIN: &str = include_str!("shaders/layers/terrain.wgsl");

/// The layers' shader modules (for a screen's shader test).
pub fn shaders() -> Shaders {
    Shaders::new()
        .with("layers::globe", GLOBE)
        .with("layers::stars", STARS)
        .with("layers::terrain", TERRAIN)
}

/// The depth test a layer's pipeline uses: `reversed` for an infinite
/// reversed-Z camera (nearer is greater).
fn depth(write: bool, reversed: bool) -> Option<(bool, wgpu::CompareFunction)> {
    Some((
        write,
        if reversed {
            wgpu::CompareFunction::GreaterEqual
        } else {
            wgpu::CompareFunction::LessEqual
        },
    ))
}

fn uniform_group(
    gpu: &Gpu,
    label: &str,
    size: u64,
    extra: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let mut list = vec![uniform_entry(0, vf, false, size)];
    list.extend_from_slice(extra);
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &list,
        })
}

fn linear(gpu: &Gpu, repeat_u: bool) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: if repeat_u {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        },
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

fn mat(m: glam::Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

// ---------------------------------------------------------------- globe

/// How a globe looks.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlobeU {
    /// The planet's centre in the view's space, and its radius.
    pub centre: [f32; 4],
    /// From the view's space into the planet's own axes (the identity in
    /// [`crate::world::Space::Globe`]).
    pub to_planet: [[f32; 4]; 4],
    /// Exposure, night lights, clouds (0..1), atmosphere strength.
    pub look: [f32; 4],
    /// Ocean glint, cloud drift (radians a second), atmosphere thickness
    /// (in radii), unused.
    pub look2: [f32; 4],
    /// The atmosphere's colour.
    pub sky: [f32; 4],
}

impl Default for GlobeU {
    /// The Earth at the origin of the globe space.
    fn default() -> GlobeU {
        GlobeU {
            centre: [0.0, 0.0, 0.0, 1.0],
            to_planet: mat(glam::Mat4::IDENTITY),
            look: [1.0, 1.0, 0.55, 1.0],
            look2: [1.0, 0.004, 0.025, 0.0],
            sky: [0.25, 0.5, 1.0, 1.0],
        }
    }
}

/// The Earth: Blue Marble by day, the city lights by night, clouds and an
/// atmosphere, valid from the Moon's distance down to a few kilometres up
/// (below that a terrain or a city takes over).
pub struct Globe {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    _day: Arc<Texture>,
    _night: Arc<Texture>,
}

impl Globe {
    /// The Earth with Blue Marble `day_width` pixels wide (2048 or 3840),
    /// for a camera with (`reversed`) or without infinite reversed Z.
    pub fn earth(gpu: &Gpu, day_width: u32, reversed: bool) -> Result<Globe, String> {
        let day = assets::blue_marble_texture(gpu, day_width)?;
        let night = assets::night_lights_texture(gpu)?;
        Ok(Globe::new(gpu, day, night, reversed))
    }

    /// A planet of `day` with `night` lights.
    pub fn new(gpu: &Gpu, day: Arc<Texture>, night: Arc<Texture>, reversed: bool) -> Globe {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let layout = uniform_group(
            gpu,
            "globe",
            std::mem::size_of::<GlobeU>() as u64,
            &[
                texture_entry(1, fs, d2),
                texture_entry(2, fs, d2),
                sampler_entry(3, fs, wgpu::SamplerBindingType::Filtering),
            ],
        );
        let buf = gpu.empty(
            "globe",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<GlobeU>() as u64,
        );
        let sampler = linear(gpu, true);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globe"),
            layout: &layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&day.view),
                wgpu::BindingResource::TextureView(&night.view),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let pl = gpu.layout("globe", &[&layout]);
        let module = shaders().module(gpu, "layers::globe");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(true, reversed),
            ..PipeDesc::scene(gpu, "globe", &pl, &module, "vs_globe", "fs_globe")
        });
        Globe {
            pipe,
            buf,
            group,
            _day: day,
            _night: night,
        }
    }

    /// Sets how it looks this frame (one look for all of a frame's views).
    pub fn set(&self, gpu: &Gpu, u: &GlobeU) {
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(u));
    }

    /// Draws it into view `view` of the frame.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, view: usize) {
        views.bind(pass, view, [0.0, 1.0]);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        crate::gfx::count_draws(1);
    }
}

// ---------------------------------------------------------------- stars

/// How the star sky looks.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SkyU {
    /// From the view's space into the sky's (the galactic plane at y = 0).
    pub to_sky: [[f32; 4]; 4],
    /// Brightness, star density, Milky Way, twinkle.
    pub look: [f32; 4],
}

impl Default for SkyU {
    fn default() -> SkyU {
        SkyU {
            to_sky: mat(glam::Mat4::from_rotation_x(1.05)),
            look: [1.0, 1.0, 1.0, 0.0],
        }
    }
}

/// Stars and the Milky Way at infinity: behind every scale.
pub struct Stars {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Stars {
    pub fn new(gpu: &Gpu) -> Stars {
        let layout = uniform_group(gpu, "stars", std::mem::size_of::<SkyU>() as u64, &[]);
        let buf = gpu.empty(
            "stars",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<SkyU>() as u64,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("stars"),
            layout: &layout,
            entries: &entries(&[buf.as_entire_binding()]),
        });
        let pl = gpu.layout("stars", &[&layout]);
        let module = shaders().module(gpu, "layers::stars");
        let pipe = gpu.pipeline(PipeDesc {
            blend: gfx::additive(),
            ..PipeDesc::scene(gpu, "stars", &pl, &module, "vs_sky", "fs_sky")
        });
        Stars { pipe, buf, group }
    }

    pub fn set(&self, gpu: &Gpu, u: &SkyU) {
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(u));
    }

    /// Draws it into view `view`: first, under everything.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, view: usize) {
        views.bind(pass, view, [0.0, 1.0]);
        self.draw_bound(pass);
    }

    /// Draws it into the view already bound at group 0.
    pub fn draw_bound(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
        crate::gfx::count_draws(1);
    }
}

// ---------------------------------------------------------------- terrain

/// How a terrain looks and where it lies.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TerrainU {
    /// The west-north corner (x, z) and the size (w, d), metres of the
    /// view's local space.
    pub rect: [f32; 4],
    /// Height scale, height offset, grid cells a side (set by the layer),
    /// drape (1) or ramp (0).
    pub shape: [f32; 4],
    pub low: [f32; 4],
    pub mid: [f32; 4],
    pub high: [f32; 4],
    /// The haze's colour, and the distance it thickens over (metres).
    pub haze: [f32; 4],
    /// The ramp's heights (low, mid, high, metres), exposure.
    pub stops: [f32; 4],
}

impl Default for TerrainU {
    fn default() -> TerrainU {
        TerrainU {
            rect: [-5000.0, -5000.0, 10000.0, 10000.0],
            shape: [1.0, 0.0, 0.0, 0.0],
            low: [0.12, 0.2, 0.08, 1.0],
            mid: [0.35, 0.3, 0.22, 1.0],
            high: [0.95, 0.95, 1.0, 1.0],
            haze: [0.55, 0.65, 0.8, 20000.0],
            stops: [0.0, 1500.0, 4000.0, 1.0],
        }
    }
}

/// A heightfield of metres on a grid (land, or the seafloor), lit by the
/// Sun: valid from tens of kilometres up to the ground.
pub struct Terrain {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    cells: u32,
}

impl Terrain {
    /// The field `heights` (metres, `size` texels, rows north first) drawn
    /// as a `cells` x `cells` grid, coloured by `drape` (sRGB RGBA, any
    /// size) or by the ramp when there is none.
    pub fn new(
        gpu: &Gpu,
        heights: &[f32],
        size: [u32; 2],
        drape: Option<(&[u8], [u32; 2])>,
        cells: u32,
        reversed: bool,
    ) -> Terrain {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let layout = uniform_group(
            gpu,
            "terrain",
            std::mem::size_of::<TerrainU>() as u64,
            &[
                texture_entry(1, vf, d2),
                texture_entry(2, vf, d2),
                sampler_entry(3, vf, wgpu::SamplerBindingType::Filtering),
            ],
        );
        let height = gpu.upload(
            "terrain height",
            size,
            wgpu::TextureFormat::R16Float,
            &gfx::halves(heights),
        );
        let (bytes, dsize) = drape
            .map(|(b, s)| (b.to_vec(), s))
            .unwrap_or((vec![255; 4], [1, 1]));
        let drape_tex = gpu.upload(
            "terrain drape",
            dsize,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &bytes,
        );
        let buf = gpu.empty(
            "terrain",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<TerrainU>() as u64,
        );
        let sampler = linear(gpu, false);
        let hv = height.create_view(&Default::default());
        let dv = drape_tex.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&hv),
                wgpu::BindingResource::TextureView(&dv),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let pl = gpu.layout("terrain", &[&layout]);
        let module = shaders().module(gpu, "layers::terrain");
        let pipe = gpu.pipeline(PipeDesc {
            depth: depth(true, reversed),
            cull: None,
            ..PipeDesc::scene(gpu, "terrain", &pl, &module, "vs_terrain", "fs_terrain")
        });
        Terrain {
            pipe,
            buf,
            group,
            cells: cells.clamp(2, 1024),
        }
    }

    /// Sets how it looks this frame (`shape[2]` is the layer's own).
    pub fn set(&self, gpu: &Gpu, u: &TerrainU) {
        let mut u = *u;
        u.shape[2] = self.cells as f32;
        gpu.queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, views: &Views, view: usize) {
        views.bind(pass, view, [0.0, 1.0]);
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..self.cells * self.cells * 6, 0..1);
        crate::gfx::count_draws(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn layer_shaders_are_valid() {
        crate::shader::validate(
            &super::shaders(),
            &["layers::globe", "layers::stars", "layers::terrain"],
        )
        .unwrap();
    }
}
