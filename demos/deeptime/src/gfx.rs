//! The GPU side: the planet through time (one fragment-traced sphere over
//! the PaleoDEM frames, today's elevation and imagery, the ice and the
//! lights), regions close up (real elevation with the sea at any level),
//! the flood over METROPOLIS's Manhattan, the engine's stars, and the
//! title in blocks of rock. The camera, clock and Sun are the engine's view
//! at group 0; each pipeline's own settings are group 1.

use crate::data::{Ice, Paleo, Region};
use bytemuck::{Pod, Zeroable};
use engine::assets;
use engine::gfx::{Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, texture_entry, uniform_entry};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;
use std::sync::Arc;

const GLOBE: &str = include_str!("shaders/globe.wgsl");
const LAND: &str = include_str!("shaders/land.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_U: &str = include_str!("shaders/logo_u.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "DEEP TIME";
/// First cities the globe can light.
pub const MARKS: usize = 32;

/// The demo's shader modules.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("globe", GLOBE)
        .with("land", LAND)
        .with("logo_u", LOGO_U)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// How the planet looks (`G` in globe.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlobeU {
    /// Paleo frame a, frame b, their blend, paleo (1) or today (0).
    pub paleo: [f32; 4],
    /// Sea level (m), ice layer a, ice layer b, ice blend.
    pub sea: [f32; 4],
    /// Ice shown, today's night lights, first-city lights, the age (ka)
    /// the cities are lit at.
    pub life: [f32; 4],
    /// Exposure, atmosphere, relief, new-water glow.
    pub look: [f32; 4],
    /// First cities: lat, lon, founded (ka), brightness.
    pub marks: [[f32; 4]; MARKS],
}

impl Default for GlobeU {
    fn default() -> GlobeU {
        GlobeU {
            paleo: [0.0; 4],
            sea: [0.0; 4],
            life: [0.0, 0.0, 0.0, 0.0],
            look: [1.0, 1.0, 1.0, 0.0],
            marks: [[0.0; 4]; MARKS],
        }
    }
}

/// A region's look (`L` in land.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct LandU {
    /// West-north corner (x, z) and size (w, d), metres.
    pub rect: [f32; 4],
    /// Height scale, sea level (m), grid cells (set by the scene), drape.
    pub shape: [f32; 4],
    /// Mode (0 land, 1 flood), exposure, haze distance, new-water glow.
    pub mode: [f32; 4],
    /// Haze colour.
    pub haze: [f32; 4],
    /// Where the flood may stand: x0, z0, x1, z1 (metres).
    pub clip: [f32; 4],
}

/// The title's settings (`O` in logo_u.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct LogoU {
    /// Shown, kick, spin, lens.
    pub a: [f32; 4],
    /// Height on screen (dots above the centre).
    pub b: [f32; 4],
}

/// What the frame's one view shows.
#[derive(Clone, Copy)]
pub enum Show {
    Globe(GlobeU),
    /// Region `usize` of [`Gfx::regions`].
    Land(usize, LandU),
    /// The water over Manhattan (the city itself is METROPOLIS's layer).
    Flood(LandU),
}

pub struct FrameDesc {
    pub stage: Stage,
    pub show: Show,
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

/// A region on the GPU: its uniform, heights and drape.
struct LandGpu {
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    cells: u32,
}

pub struct Gfx {
    globe_pipe: wgpu::RenderPipeline,
    globe_buf: wgpu::Buffer,
    globe_group: wgpu::BindGroup,
    land_pipe: wgpu::RenderPipeline,
    regions: Vec<LandGpu>,
    flood: LandGpu,
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
    stars: Stars,
    _day: Arc<assets::Texture>,
    _night: Arc<assets::Texture>,
}

fn sampler(gpu: &Gpu, repeat_u: bool) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: if repeat_u { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge },
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

fn view_of(t: &wgpu::Texture, dim: wgpu::TextureViewDimension) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dim),
        ..Default::default()
    })
}

/// Everything the scene is built from.
pub struct Inputs<'a> {
    pub paleo: &'a Paleo,
    pub ice: &'a Ice,
    pub elevation: &'a (Vec<f32>, [u32; 2]),
    pub regions: &'a [Region],
    pub flood: &'a Region,
}

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Inputs) -> Result<Gfx, String> {
        let shaders = shaders();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let arr = wgpu::TextureViewDimension::D2Array;
        let filt = wgpu::SamplerBindingType::Filtering;
        let r16 = wgpu::TextureFormat::R16Float;
        let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
        let reversed = Some((true, wgpu::CompareFunction::GreaterEqual));

        // The planet.
        let globe_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globe"),
            entries: &[
                uniform_entry(0, fs, false, std::mem::size_of::<GlobeU>() as u64),
                texture_entry(1, fs, arr),
                texture_entry(2, fs, d2),
                texture_entry(3, fs, d2),
                texture_entry(4, fs, d2),
                texture_entry(5, fs, arr),
                sampler_entry(6, fs, filt),
            ],
        });
        let p = data.paleo;
        let layers = p.ages.len() as u32;
        let paleo = gpu.upload_layers("paleo", p.size, layers, r16, &engine::gfx::halves(&p.elev));
        let ice = gpu.upload_layers("ice", data.ice.size, data.ice.ages.len() as u32, r16, &engine::gfx::halves(&data.ice.thickness));
        let (elev, esize) = data.elevation;
        let elev = gpu.upload("elevation", *esize, r16, &engine::gfx::halves(elev));
        let day = assets::blue_marble_texture(gpu, 3840)?;
        let night = assets::night_lights_texture(gpu)?;
        let globe_buf = gpu.empty("globe", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<GlobeU>() as u64);
        let (pv, iv, ev) = (view_of(&paleo, arr), view_of(&ice, arr), view_of(&elev, d2));
        let wrap = sampler(gpu, true);
        let globe_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globe"),
            layout: &globe_layout,
            entries: &entries(&[
                globe_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&pv),
                wgpu::BindingResource::TextureView(&ev),
                wgpu::BindingResource::TextureView(&day.view),
                wgpu::BindingResource::TextureView(&night.view),
                wgpu::BindingResource::TextureView(&iv),
                wgpu::BindingResource::Sampler(&wrap),
            ]),
        });
        let gl = gpu.layout("globe", &[&globe_layout]);
        let module = shaders.module(gpu, "globe");
        let globe_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: reversed,
            ..PipeDesc::scene(gpu, "globe", &gl, &module, "vs_globe", "fs_globe")
        });

        // Regions, and the flood.
        let land_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("land"),
            entries: &[
                uniform_entry(0, vf, false, std::mem::size_of::<LandU>() as u64),
                texture_entry(1, vf, d2),
                texture_entry(2, vf, d2),
                sampler_entry(3, vf, filt),
            ],
        });
        let clamp = sampler(gpu, false);
        let make = |label: &str, r: &Region| -> LandGpu {
            let heights = gpu.upload(label, r.size, r16, &engine::gfx::halves(&r.heights));
            let (bytes, dsize) = r.drape.clone().unwrap_or((vec![255; 4], [1, 1]));
            let drape = gpu.upload(label, dsize, srgb, &bytes);
            let buf = gpu.empty(label, wgpu::BufferUsages::UNIFORM, std::mem::size_of::<LandU>() as u64);
            let (hv, dv) = (view_of(&heights, d2), view_of(&drape, d2));
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &land_layout,
                entries: &entries(&[
                    buf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&hv),
                    wgpu::BindingResource::TextureView(&dv),
                    wgpu::BindingResource::Sampler(&clamp),
                ]),
            });
            LandGpu {
                buf,
                group,
                cells: r.size[0].clamp(64, 768),
            }
        };
        let regions = data.regions.iter().map(|r| make("region", r)).collect();
        let flood = make("flood", data.flood);
        let ll = gpu.layout("land", &[&land_layout]);
        let module = shaders.module(gpu, "land");
        let land_pipe = gpu.pipeline(PipeDesc {
            depth: reversed,
            ..PipeDesc::scene(gpu, "land", &ll, &module, "vs_land", "fs_land")
        });

        // The title.
        let logo_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("logo"),
            entries: &[uniform_entry(0, vf, false, std::mem::size_of::<LogoU>() as u64)],
        });
        let logo_buf = gpu.empty("logo", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<LogoU>() as u64);
        let logo_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("logo"),
            layout: &logo_layout,
            entries: &entries(&[logo_buf.as_entire_binding()]),
        });
        let lo = gpu.layout("logo", &[&logo_layout]);
        let module = shaders.module(gpu, "logo");
        let logo_pipe = gpu.pipeline(PipeDesc::scene(gpu, "logo", &lo, &module, "vs_logo", "fs_logo"));

        Ok(Gfx {
            globe_pipe,
            globe_buf,
            globe_group,
            land_pipe,
            regions,
            flood,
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

    fn prepare(&mut self, gpu: &Gpu, _enc: &mut wgpu::CommandEncoder, _views: &Views, frame: &FrameDesc, _size: [u32; 2]) {
        match &frame.show {
            Show::Globe(u) => gpu.queue.write_buffer(&self.globe_buf, 0, bytemuck::bytes_of(u)),
            Show::Land(i, u) => {
                if let Some(r) = self.regions.get(*i) {
                    let mut u = *u;
                    u.shape[2] = r.cells as f32;
                    gpu.queue.write_buffer(&r.buf, 0, bytemuck::bytes_of(&u));
                }
            }
            Show::Flood(u) => {
                let mut u = *u;
                u.shape[2] = self.flood.cells as f32;
                u.mode[0] = 1.0;
                gpu.queue.write_buffer(&self.flood.buf, 0, bytemuck::bytes_of(&u));
            }
        }
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(l) = &frame.logo {
            gpu.queue.write_buffer(&self.logo_buf, 0, bytemuck::bytes_of(l));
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
        let grid = |pass: &mut wgpu::RenderPass<'_>, r: &LandGpu, pipe: &wgpu::RenderPipeline| {
            pass.set_pipeline(pipe);
            pass.set_bind_group(1, &r.group, &[]);
            pass.draw(0..r.cells * r.cells * 6, 0..1);
        };
        match &frame.show {
            Show::Globe(_) => {
                pass.set_pipeline(&self.globe_pipe);
                pass.set_bind_group(1, &self.globe_group, &[]);
                pass.draw(0..3, 0..1);
            }
            Show::Land(i, _) => {
                if let Some(r) = self.regions.get(*i) {
                    grid(pass, r, &self.land_pipe);
                }
            }
            Show::Flood(_) => grid(pass, &self.flood, &self.land_pipe),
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
        engine::shader::validate(&super::shaders(), &["globe", "land", "logo"]).unwrap();
    }
}
