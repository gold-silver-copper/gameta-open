//! The GPU side: the dark relief globe, every river as instanced quads of
//! light (the world map, the close-up's full detail, the simulated rain and
//! the drops' ways to the sea), the close-up's terrain (the engine's
//! terrain layer), the engine's stars, and the title in drops of water.
//! The camera, clock and Sun are the engine's view at group 0; each
//! pipeline's own settings are group 1.

use crate::data::{Region, Seg};
use bytemuck::{Pod, Zeroable};
use engine::assets;
use engine::gfx::{
    Frame, Glyph, Gpu, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, texture_entry,
    uniform_entry,
};
use engine::layers::{SkyU, Stars, Terrain, TerrainU};
use engine::shader::Shaders;
use std::sync::Arc;

const GLOBE: &str = include_str!("shaders/globe.wgsl");
const RIVERS: &str = include_str!("shaders/rivers.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "WATERSHED";

/// The demo's shader modules.
pub fn shaders() -> Shaders {
    Shaders::new()
        .with_logo(TITLE)
        .with("globe", GLOBE)
        .with("rivers", RIVERS)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// How the planet looks (`G` in globe.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GlobeU {
    /// Exposure, Blue Marble wash, relief, atmosphere.
    pub look: [f32; 4],
    /// Land tint and the sea's brightness.
    pub tint: [f32; 4],
}

impl Default for GlobeU {
    fn default() -> GlobeU {
        GlobeU {
            look: [0.32, 0.12, 1.0, 1.0],
            tint: [0.12, 0.12, 0.15, 1.0],
        }
    }
}

/// How a set of rivers looks (`L` in rivers.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LinesU {
    /// Space (0 globe, 1 local), width, smallest discharge, exposure.
    pub a: [f32; 4],
    /// Reveal (km, < 0 all), its edge, pulse speed (km/s), pulse spacing.
    pub b: [f32; 4],
    /// The close-up's Mercator west, north, span, height scale (set by the scene).
    pub c: [f32; 4],
    /// The close-up's rect (set by the scene).
    pub d: [f32; 4],
    /// Endorheic glow, glow of the rest, basin hues, glow in the box.
    pub e: [f32; 4],
    /// The box (lon0, lat0, lon1, lat1).
    pub bx: [f32; 4],
    /// Trail head (< -1e8 none), tail, floor, pulse amount.
    pub f: [f32; 4],
    /// Each basin slot's glow.
    pub slots: [[f32; 4]; 12],
}

impl Default for LinesU {
    fn default() -> LinesU {
        LinesU {
            a: [0.0, 1.0, 1.0, 1.0],
            b: [-1.0, 100.0, 300.0, 600.0],
            c: [0.0; 4],
            d: [0.0; 4],
            e: [0.0, 0.25, 0.0, 0.0],
            bx: [0.0; 4],
            f: [-1e9, 1.0, 0.0, 0.6],
            slots: [[0.0; 4]; 12],
        }
    }
}

impl LinesU {
    /// Sets basin slot `slot` (1-based) to glow `g`.
    pub fn slot(&mut self, slot: usize, g: f32) {
        if let Some(v) = slot
            .checked_sub(1)
            .and_then(|i| self.slots.get_mut(i / 4))
            .and_then(|v| v.get_mut((slot - 1) % 4))
        {
            *v = g;
        }
    }
}

/// The title's settings (`O` in logo.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct LogoU {
    /// Shown, seconds since the drops began, kick, height (dots).
    pub a: [f32; 4],
    /// Width (fraction of the frame), fall time, spread of the landings.
    pub b: [f32; 4],
}

/// Which rivers a draw shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    World,
    Detail,
    Rain,
    Path(usize),
}

pub struct FrameDesc {
    pub stage: Stage,
    pub globe: Option<GlobeU>,
    pub terrain: Option<TerrainU>,
    pub lines: Vec<(Set, LinesU)>,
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

/// A set of river segments on the GPU.
struct LinesGpu {
    segs: wgpu::Buffer,
    count: u32,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
}

pub struct Gfx {
    globe_pipe: wgpu::RenderPipeline,
    globe_buf: wgpu::Buffer,
    globe_group: wgpu::BindGroup,
    line_pipe: wgpu::RenderPipeline,
    world: LinesGpu,
    detail: LinesGpu,
    rain: LinesGpu,
    paths: Vec<LinesGpu>,
    terrain: Terrain,
    /// The close-up's place for the line shader (`c`, `d` of [`LinesU`]).
    local: ([f32; 4], [f32; 4]),
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
    stars: Stars,
    _day: Arc<assets::Texture>,
}

/// Everything the scene is built from.
pub struct Inputs<'a> {
    pub elevation: &'a (Vec<f32>, [u32; 2]),
    pub world: &'a [Seg],
    pub detail: &'a [Seg],
    pub rain: &'a [Seg],
    pub paths: &'a [Vec<Seg>],
    pub region: &'a Region,
    /// The close-up's height exaggeration.
    pub relief: f32,
}

fn view_of(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

impl Gfx {
    pub fn new(gpu: &Gpu, d: &Inputs) -> Result<Gfx, String> {
        let shaders = shaders();
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let filt = wgpu::SamplerBindingType::Filtering;
        let r16 = wgpu::TextureFormat::R16Float;
        let reversed = wgpu::CompareFunction::GreaterEqual;
        let linear = |repeat: bool| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: if repeat {
                    wgpu::AddressMode::Repeat
                } else {
                    wgpu::AddressMode::ClampToEdge
                },
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };

        // The globe.
        let globe_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("globe"),
                entries: &[
                    uniform_entry(0, fs, false, std::mem::size_of::<GlobeU>() as u64),
                    texture_entry(1, fs, d2),
                    texture_entry(2, fs, d2),
                    sampler_entry(3, fs, filt),
                ],
            });
        let (elev, esize) = d.elevation;
        let elev = gpu.upload("elevation", *esize, r16, &engine::gfx::halves(elev));
        let day = assets::blue_marble_texture(gpu, 3840)?;
        let globe_buf = gpu.empty(
            "globe",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<GlobeU>() as u64,
        );
        let ev = view_of(&elev);
        let wrap = linear(true);
        let globe_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globe"),
            layout: &globe_layout,
            entries: &entries(&[
                globe_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&ev),
                wgpu::BindingResource::TextureView(&day.view),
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

        // The rivers.
        let line_layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("rivers"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<LinesU>() as u64),
                    texture_entry(1, vf, d2),
                    sampler_entry(2, vf, filt),
                ],
            });
        let r = d.region;
        let heights = gpu.upload(
            "close-up heights",
            r.size,
            r16,
            &engine::gfx::halves(&r.heights),
        );
        let hv = view_of(&heights);
        let clamp = linear(false);
        let make = |label: &str, segs: &[Seg]| -> LinesGpu {
            let bytes: &[u8] = bytemuck::cast_slice(segs);
            let seg_buf = gpu.buffer(label, wgpu::BufferUsages::VERTEX, bytes, 64);
            let buf = gpu.empty(
                label,
                wgpu::BufferUsages::UNIFORM,
                std::mem::size_of::<LinesU>() as u64,
            );
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &line_layout,
                entries: &entries(&[
                    buf.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&hv),
                    wgpu::BindingResource::Sampler(&clamp),
                ]),
            });
            LinesGpu {
                segs: seg_buf,
                count: segs.len() as u32,
                buf,
                group,
            }
        };
        let world = make("world rivers", d.world);
        let detail = make("detailed rivers", d.detail);
        let rain = make("rain", d.rain);
        let paths = d.paths.iter().map(|p| make("a drop's way", p)).collect();
        let attrs = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2, 4 => Float32, 5 => Uint32
        ];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Seg>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &attrs,
        })];
        let ll = gpu.layout("rivers", &[&line_layout]);
        let module = shaders.module(gpu, "rivers");
        let line_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: Some((false, reversed)),
            buffers: &buffers,
            ..PipeDesc::scene(gpu, "rivers", &ll, &module, "vs_line", "fs_line")
        });
        let w = r.extent_m[0];
        let local = (
            [
                r.merc[0] as f32,
                r.merc[1] as f32,
                r.merc[2] as f32,
                d.relief,
            ],
            [-w * 0.5, -r.extent_m[1] * 0.5, w, r.extent_m[1]],
        );
        let terrain = Terrain::new(
            gpu,
            &r.heights,
            r.size,
            r.drape.as_ref().map(|(b, s)| (b.as_slice(), *s)),
            768,
            true,
        );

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
        let logo_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            ..PipeDesc::scene(gpu, "logo", &lo, &module, "vs_logo", "fs_logo")
        });

        Ok(Gfx {
            globe_pipe,
            globe_buf,
            globe_group,
            line_pipe,
            world,
            detail,
            rain,
            paths,
            terrain,
            local,
            logo_pipe,
            logo_buf,
            logo_group,
            stars: Stars::new(gpu),
            _day: day,
        })
    }

    fn set(&self, s: Set) -> Option<&LinesGpu> {
        match s {
            Set::World => Some(&self.world),
            Set::Detail => Some(&self.detail),
            Set::Rain => Some(&self.rain),
            Set::Path(i) => self.paths.get(i),
        }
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
        if let Some(g) = &frame.globe {
            gpu.queue
                .write_buffer(&self.globe_buf, 0, bytemuck::bytes_of(g));
        }
        if let Some(t) = &frame.terrain {
            self.terrain.set(gpu, t);
        }
        for (s, u) in &frame.lines {
            if let Some(l) = self.set(*s) {
                let mut u = *u;
                u.c = self.local.0;
                u.d = self.local.1;
                gpu.queue.write_buffer(&l.buf, 0, bytemuck::bytes_of(&u));
            }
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
        if frame.globe.is_some() {
            views.bind(pass, 0, [0.0, 1.0]);
            pass.set_pipeline(&self.globe_pipe);
            pass.set_bind_group(1, &self.globe_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if frame.terrain.is_some() {
            self.terrain.draw(pass, views, 0);
        }
        views.bind(pass, 0, [0.0, 1.0]);
        pass.set_pipeline(&self.line_pipe);
        for (s, _) in &frame.lines {
            if let Some(l) = self.set(*s)
                && l.count > 0
            {
                pass.set_bind_group(1, &l.group, &[]);
                pass.set_vertex_buffer(0, l.segs.slice(..));
                pass.draw(0..6, 0..l.count);
            }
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
        engine::shader::validate(&super::shaders(), &["globe", "rivers", "logo"]).unwrap();
    }
}
