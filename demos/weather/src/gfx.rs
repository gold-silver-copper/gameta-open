//! The GPU side: the planet's weather (one traced sphere over the GFS
//! sky, Ian's vortex, the rain, the isobars and the lightning), the winds
//! as particles moved by a compute pass, the eye of the storm as a marched
//! volume, the night thunderstorm over METROPOLIS's Manhattan (the city
//! drawn offscreen and relit) with its bolts, the engine's stars and the
//! title. The camera, clock and Sun are the engine's view at group 0.

use crate::data::{LI, LJ, NI, NJ, Sky, Winds};
use bytemuck::{Pod, Zeroable};
use engine::Demo;
use engine::assets;
use engine::gfx::{Frame, Glyph, Gpu, HDR, PipeDesc, PostU, Scene, Stage, Views, entries, sampler_entry, texture_entry, uniform_entry};
use engine::layers::{SkyU, Stars};
use engine::shader::Shaders;
use metropolis::Metropolis;
use std::sync::Arc;

const WX: &str = include_str!("shaders/wx.wgsl");
const GLOBE: &str = include_str!("shaders/globe.wgsl");
const WINDC: &str = include_str!("shaders/windc.wgsl");
const WIND: &str = include_str!("shaders/wind.wgsl");
const WIND_DRAW: &str = include_str!("shaders/wind_draw.wgsl");
const EYE: &str = include_str!("shaders/eye.wgsl");
const STORM: &str = include_str!("shaders/storm.wgsl");
const BOLT: &str = include_str!("shaders/bolt.wgsl");
const LOGO: &str = include_str!("shaders/logo.wgsl");
const LOGO_U: &str = include_str!("shaders/logo_u.wgsl");
const LOGO_Z: &str = include_str!("shaders/logo_z.wgsl");
pub const TITLE: &str = "WEATHER";
/// Points of the best track the globe draws.
pub const TRACK: usize = 48;
/// Lightning segments a frame.
pub const SEGS: usize = 192;
/// Wind particles.
pub const PARTICLES: u32 = 1 << 16;
/// Segments a particle's streamline draws.
const STREAM: u32 = 7;

/// The demo's shader modules, the storm's depth `multisampled` or not.
pub fn shaders(multisampled: bool) -> Shaders {
    let depth_t = if multisampled { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
    Shaders::new()
        .with_logo(TITLE)
        .with("wx", WX)
        .with("globe", GLOBE)
        .with("windc", WINDC)
        .with("wind", WIND)
        .with("wind_draw", WIND_DRAW)
        .with("eye", EYE)
        .with("storm", STORM.replace("DEPTH_T", depth_t))
        .with("bolt", BOLT)
        .with("logo_u", LOGO_U)
        .with("logo_z", LOGO_Z)
        .with("logo", LOGO)
}

/// The weather's settings (`Wx` in wx.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct WxU {
    pub look: [f32; 4],
    pub sky: [f32; 4],
    pub show: [f32; 4],
    pub storm: [f32; 4],
    pub storm2: [f32; 4],
    pub wind: [f32; 4],
    pub part: [f32; 4],
    pub flash: [f32; 4],
    pub track: [[f32; 4]; TRACK],
}

impl Default for WxU {
    fn default() -> WxU {
        WxU {
            look: [1.0, 1.0, 1.0, 1.0],
            sky: [0.0, 0.0, 0.0, 3.0],
            show: [0.0; 4],
            storm: [26.0, -82.7, 37.0, 140.0],
            storm2: [0.0, 25.0, 0.0, 0.0],
            wind: [0.0, 0.0, 0.0, 0.0],
            part: [0.0, 10800.0, 1.0, 0.0],
            flash: [60.0, 1.0, 0.0, 0.0],
            track: [[0.0; 4]; TRACK],
        }
    }
}

/// The eye's settings (`Eye` in eye.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct EyeU {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
}

/// The night storm's settings (`Storm` in storm.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct StormU {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
}

/// One lightning segment: from (xyz, width m) to (xyz, brightness).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct Seg {
    pub a: [f32; 4],
    pub b: [f32; 4],
}

/// The bolts (`Bolt` in bolt.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BoltU {
    pub k: [f32; 4],
    pub segs: [Seg; SEGS],
}

impl Default for BoltU {
    fn default() -> BoltU {
        BoltU {
            k: [0.0; 4],
            segs: [Seg::default(); SEGS],
        }
    }
}

/// The title's settings (`O` in logo_u.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub struct LogoU {
    pub a: [f32; 4],
    pub b: [f32; 4],
}

pub type CityFrame = <<Metropolis as Demo>::Scene as Scene>::Frame;

/// What the frame shows.
pub enum Show {
    /// The planet (with the winds when `particles`).
    Globe { particles: bool },
    /// Inside the eye.
    Eye(EyeU),
    /// The storm over METROPOLIS's city.
    City(Box<CityFrame>, StormU, BoltU),
    /// The storm before the city's frame is put under it (the demo does).
    Pending(StormU, BoltU),
}

pub struct FrameDesc {
    pub stage: Stage,
    pub show: Show,
    pub wx: WxU,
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

/// METROPOLIS's city drawn offscreen at one size, and the storm's group
/// reading it.
struct CityTargets {
    size: [u32; 2],
    msaa: Option<wgpu::TextureView>,
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

pub struct Gfx {
    wx_buf: wgpu::Buffer,
    wx_group: wgpu::BindGroup,
    globe_pipe: wgpu::RenderPipeline,
    wind_cs: wgpu::ComputePipeline,
    wind_pipe: wgpu::RenderPipeline,
    parts: wgpu::Buffer,
    parts_rw: wgpu::BindGroup,
    parts_ro: wgpu::BindGroup,
    reset: bool,
    dt: f32,
    eye_pipe: wgpu::RenderPipeline,
    eye_buf: wgpu::Buffer,
    eye_group: wgpu::BindGroup,
    storm_pipe: wgpu::RenderPipeline,
    storm_layout: wgpu::BindGroupLayout,
    storm_buf: wgpu::Buffer,
    bolt_pipe: wgpu::RenderPipeline,
    bolt_buf: wgpu::Buffer,
    bolt_group: wgpu::BindGroup,
    logo_pipe: wgpu::RenderPipeline,
    logo_buf: wgpu::Buffer,
    logo_group: wgpu::BindGroup,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    stars: Stars,
    city: <Metropolis as Demo>::Scene,
    targets: Option<CityTargets>,
    samples: u32,
    _day: Arc<assets::Texture>,
    _night: Arc<assets::Texture>,
}

/// A tiling noise texture, 256 x 256: gradient noise summed over
/// octaves (each turned and shifted, so no lattice lines up), a different
/// seed in each channel.
pub fn noise_texture() -> Vec<u8> {
    const N: usize = 256;
    let grad = |x: u32, y: u32, s: u32| -> (f32, f32) {
        let h = engine::hud::hash(x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263), s);
        let a = (h & 0xffff) as f32 / 65535.0 * std::f32::consts::TAU;
        (a.cos(), a.sin())
    };
    let gradient = |x: f32, y: f32, cells: u32, s: u32| -> f32 {
        let (xi, yi) = (x.floor(), y.floor());
        let (fx, fy) = (x - xi, y - yi);
        let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (ux, uy) = (fade(fx), fade(fy));
        let (xi, yi) = (xi as i64, yi as i64);
        let c = i64::from(cells);
        let dot = |i: i64, j: i64, dx: f32, dy: f32| {
            let (gx, gy) = grad((xi + i).rem_euclid(c) as u32, (yi + j).rem_euclid(c) as u32, s);
            gx * dx + gy * dy
        };
        let a = dot(0, 0, fx, fy) + (dot(1, 0, fx - 1.0, fy) - dot(0, 0, fx, fy)) * ux;
        let b = dot(0, 1, fx, fy - 1.0) + (dot(1, 1, fx - 1.0, fy - 1.0) - dot(0, 1, fx, fy - 1.0)) * ux;
        a + (b - a) * uy
    };
    let mut out = vec![0u8; N * N * 4];
    for (i, px) in out.chunks_mut(4).enumerate() {
        let (x, y) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
        for (c, v) in px.iter_mut().enumerate() {
            let mut sum = 0.0;
            let mut amp = 0.5;
            let mut norm = 0.0;
            for o in 0..5u32 {
                let cells = 4u32 << o;
                // A whole-cell shift per octave keeps the tiling.
                let shift = (o * 7 + c as u32 * 3) as f32;
                sum += amp * gradient(x * cells as f32 + shift, y * cells as f32 + shift * 0.5, cells, c as u32 * 31 + o);
                norm += amp;
                amp *= 0.5;
            }
            let s = (sum / norm * 1.6 + 0.5).clamp(0.0, 1.0);
            *v = (s * 255.0).round() as u8;
        }
    }
    out
}

/// The cloud cover of every time softened by a 5 x 5 binomial blur (the
/// longitudes wrapping): the analysis's total cloud often alternates
/// between clear and overcast from one 0.5 degree cell to the next, which
/// filtered on the GPU shows as a plaid.
fn soften_cover(cells: &[[f32; 3]]) -> Vec<f32> {
    let per = NI * NJ;
    let k = [1.0f32, 4.0, 6.0, 4.0, 1.0];
    let mut out = Vec::with_capacity(cells.len());
    for layer in cells.chunks(per) {
        let at = |i: usize, j: usize| layer.get(j * NI + i).map_or(0.0, |c| c[0]);
        let mut rows = vec![0f32; per];
        for j in 0..NJ {
            for i in 0..NI {
                let s: f32 = k.iter().enumerate().map(|(d, w)| w * at((i + NI + d - 2) % NI, j)).sum();
                if let Some(r) = rows.get_mut(j * NI + i) {
                    *r = s / 16.0;
                }
            }
        }
        for j in 0..NJ {
            for i in 0..NI {
                let s: f32 = k
                    .iter()
                    .enumerate()
                    .map(|(d, w)| w * rows.get((j + d).saturating_sub(2).min(NJ - 1) * NI + i).copied().unwrap_or(0.0))
                    .sum();
                out.push(s / 16.0);
            }
        }
    }
    out
}

/// The halves of a tiling RGBA texture `n` texels a side: each texel the
/// mean of the four under it.
fn half_size(src: &[u8], n: usize) -> Vec<u8> {
    let h = (n / 2).max(1);
    let mut out = vec![0u8; h * h * 4];
    for y in 0..h {
        for x in 0..h {
            for c in 0..4 {
                let at = |xx: usize, yy: usize| u32::from(src.get(((yy % n) * n + xx % n) * 4 + c).copied().unwrap_or(0));
                let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
                if let Some(d) = out.get_mut((y * h + x) * 4 + c) {
                    *d = ((sum + 2) / 4) as u8;
                }
            }
        }
    }
    out
}

/// A 256 x 256 RGBA texture with its whole mip chain.
fn mipped(gpu: &Gpu, label: &str, base: &[u8]) -> wgpu::Texture {
    let levels = 9;
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut level = base.to_vec();
    let mut n = 256usize;
    for mip in 0..levels {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &level,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n as u32 * 4),
                rows_per_image: Some(n as u32),
            },
            wgpu::Extent3d {
                width: n as u32,
                height: n as u32,
                depth_or_array_layers: 1,
            },
        );
        level = half_size(&level, n);
        n = (n / 2).max(1);
    }
    tex
}

fn halves4(cells: &[[f32; 4]]) -> Vec<u8> {
    let flat: Vec<f32> = cells.iter().flat_map(|c| *c).collect();
    engine::gfx::halves(&flat)
}

/// Everything the scene is built from.
pub struct Inputs<'a> {
    pub sky: &'a Sky,
    pub winds: &'a Winds,
    pub lightning: &'a [f32],
}

fn view_of(t: &wgpu::Texture, dim: wgpu::TextureViewDimension) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dim),
        ..Default::default()
    })
}

impl Gfx {
    pub fn new(gpu: &Gpu, data: &Inputs, city: <Metropolis as Demo>::Scene) -> Result<Gfx, String> {
        let samples = gpu.samples;
        let shaders = shaders(samples > 1);
        let all = wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let fs = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let arr = wgpu::TextureViewDimension::D2Array;
        let filt = wgpu::SamplerBindingType::Filtering;
        let f16x4 = wgpu::TextureFormat::Rgba16Float;
        let reversed = Some((true, wgpu::CompareFunction::GreaterEqual));
        let test_only = Some((false, wgpu::CompareFunction::GreaterEqual));

        // The weather's data and settings.
        let wx_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wx"),
            entries: &[
                uniform_entry(0, all, false, std::mem::size_of::<WxU>() as u64),
                texture_entry(1, all, arr),
                texture_entry(2, all, arr),
                texture_entry(3, all, d2),
                texture_entry(4, all, d2),
                texture_entry(5, all, d2),
                texture_entry(6, all, d2),
                sampler_entry(7, all, filt),
            ],
        });
        let cover = soften_cover(&data.sky.cells);
        let sky_cells: Vec<[f32; 4]> = data.sky.cells.iter().zip(&cover).map(|(c, k)| [*k, c[1], c[2] - 1000.0, 0.0]).collect();
        // Pressure goes up as hPa above 1000, for half-float precision.
        let sky = gpu.upload_layers("gfs sky", [NI as u32, NJ as u32], data.sky.times.len() as u32, f16x4, &halves4(&sky_cells));
        let winds = gpu.upload_layers("gfs winds", [NI as u32, NJ as u32], data.winds.times.len() as u32, f16x4, &halves4(&data.winds.cells));
        let flash = gpu.upload("lis/otd", [LI as u32, LJ as u32], wgpu::TextureFormat::R16Float, &engine::gfx::halves(data.lightning));
        let noise_t = mipped(gpu, "noise", &noise_texture());
        let day = assets::blue_marble_texture(gpu, 3840)?;
        let night = assets::night_lights_texture(gpu)?;
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let noise = view_of(&noise_t, d2);
        let wx_buf = gpu.empty("wx", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<WxU>() as u64);
        let (sv, wv, fv) = (view_of(&sky, arr), view_of(&winds, arr), view_of(&flash, d2));
        let wx_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wx"),
            layout: &wx_layout,
            entries: &entries(&[
                wx_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&sv),
                wgpu::BindingResource::TextureView(&wv),
                wgpu::BindingResource::TextureView(&fv),
                wgpu::BindingResource::TextureView(&day.view),
                wgpu::BindingResource::TextureView(&night.view),
                wgpu::BindingResource::TextureView(&noise),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let gl = gpu.layout("globe", &[&wx_layout]);
        let module = shaders.module(gpu, "globe");
        let globe_pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: reversed,
            ..PipeDesc::scene(gpu, "globe", &gl, &module, "vs_globe", "fs_globe")
        });

        // The winds.
        let storage = |rw: bool, vis| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: vis,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: !rw },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let rw_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles rw"),
            entries: &[storage(true, wgpu::ShaderStages::COMPUTE)],
        });
        let ro_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles ro"),
            entries: &[storage(false, wgpu::ShaderStages::VERTEX)],
        });
        let parts = gpu.empty("particles", wgpu::BufferUsages::STORAGE, u64::from(PARTICLES) * 16);
        let group = |layout: &wgpu::BindGroupLayout| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("particles"),
                layout,
                entries: &entries(&[parts.as_entire_binding()]),
            })
        };
        let (parts_rw, parts_ro) = (group(&rw_layout), group(&ro_layout));
        let cl = gpu.layout("wind cs", &[&wx_layout, &rw_layout]);
        let module = shaders.module(gpu, "wind");
        let wind_cs = gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("wind cs"),
            layout: Some(&cl),
            module: &module,
            entry_point: Some("cs_wind"),
            compilation_options: Default::default(),
            cache: None,
        });
        let dl = gpu.layout("wind", &[&wx_layout, &ro_layout]);
        let module = shaders.module(gpu, "wind_draw");
        let wind_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: test_only,
            topology: wgpu::PrimitiveTopology::LineList,
            ..PipeDesc::scene(gpu, "wind", &dl, &module, "vs_wind", "fs_wind")
        });

        // The eye.
        let eye_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eye"),
            entries: &[uniform_entry(0, fs, false, std::mem::size_of::<EyeU>() as u64), texture_entry(1, fs, d2), sampler_entry(2, fs, filt)],
        });
        let eye_buf = gpu.empty("eye", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<EyeU>() as u64);
        let eye_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eye"),
            layout: &eye_layout,
            entries: &entries(&[
                eye_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&noise),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let el = gpu.layout("eye", &[&eye_layout]);
        let module = shaders.module(gpu, "eye");
        let eye_pipe = gpu.pipeline(PipeDesc::scene(gpu, "eye", &el, &module, "vs_eye", "fs_eye"));

        // The storm over the city, and its bolts.
        let storm_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("storm"),
            entries: &[
                uniform_entry(0, fs, false, std::mem::size_of::<StormU>() as u64),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: d2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: d2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
                texture_entry(3, fs, d2),
                sampler_entry(4, fs, filt),
            ],
        });
        let storm_buf = gpu.empty("storm", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<StormU>() as u64);
        let sl = gpu.layout("storm", &[&storm_layout]);
        let module = shaders.module(gpu, "storm");
        let storm_pipe = gpu.pipeline(PipeDesc {
            depth: Some((true, wgpu::CompareFunction::Always)),
            ..PipeDesc::scene(gpu, "storm", &sl, &module, "vs_storm", "fs_storm")
        });
        let bolt_layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bolt"),
            entries: &[uniform_entry(0, vf, false, std::mem::size_of::<BoltU>() as u64)],
        });
        let bolt_buf = gpu.empty("bolt", wgpu::BufferUsages::UNIFORM, std::mem::size_of::<BoltU>() as u64);
        let bolt_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bolt"),
            layout: &bolt_layout,
            entries: &entries(&[bolt_buf.as_entire_binding()]),
        });
        let bl = gpu.layout("bolt", &[&bolt_layout]);
        let module = shaders.module(gpu, "bolt");
        let bolt_pipe = gpu.pipeline(PipeDesc {
            blend: engine::gfx::additive(),
            depth: test_only,
            ..PipeDesc::scene(gpu, "bolt", &bl, &module, "vs_bolt", "fs_bolt")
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
            wx_buf,
            wx_group,
            globe_pipe,
            wind_cs,
            wind_pipe,
            parts,
            parts_rw,
            parts_ro,
            reset: true,
            dt: 0.0,
            eye_pipe,
            eye_buf,
            eye_group,
            storm_pipe,
            storm_layout,
            storm_buf,
            bolt_pipe,
            bolt_buf,
            bolt_group,
            logo_pipe,
            logo_buf,
            logo_group,
            noise,
            sampler,
            stars: Stars::new(gpu),
            city,
            targets: None,
            samples,
            _day: day,
            _night: night,
        })
    }

    /// The city's offscreen targets at `size`.
    fn targets(&mut self, gpu: &Gpu, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let tb = wgpu::TextureUsages::TEXTURE_BINDING;
        let msaa = (self.samples > 1).then(|| gpu.texture("city msaa", size, HDR, self.samples, rt).create_view(&Default::default()));
        let colour = gpu.texture("city colour", size, HDR, 1, rt | tb).create_view(&Default::default());
        let depth = gpu.texture("city depth", size, engine::gfx::DEPTH, self.samples, rt | tb).create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("storm"),
            layout: &self.storm_layout,
            entries: &entries(&[
                self.storm_buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&colour),
                wgpu::BindingResource::TextureView(&depth),
                wgpu::BindingResource::TextureView(&self.noise),
                wgpu::BindingResource::Sampler(&self.sampler),
            ]),
        });
        self.targets = Some(CityTargets {
            size,
            msaa,
            colour,
            depth,
            group,
        });
    }

    /// Particles spread evenly over the sphere, of every age.
    fn seed_particles(&self, gpu: &Gpu) {
        let mut bytes = Vec::with_capacity(PARTICLES as usize * 16);
        for i in 0..PARTICLES {
            let h = |k: u32| (engine::hud::hash(i, k) & 0xffff) as f32 / 65535.0;
            let life = 1.5 + h(3) * 2.5;
            let p = [(h(1) * 2.0 - 1.0).asin(), (h(2) * 2.0 - 1.0) * std::f32::consts::PI, h(4) * life, life];
            bytes.extend_from_slice(bytemuck::bytes_of(&p));
        }
        gpu.queue.write_buffer(&self.parts, 0, &bytes);
    }
}

impl Scene for Gfx {
    type Frame = FrameDesc;

    fn warmup(&self) -> f64 {
        self.city.warmup().max(2.0)
    }

    fn seek(&mut self, t: f64) {
        self.reset = true;
        self.city.seek(t);
    }

    fn advance(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, views: &Views, frame: &FrameDesc, dt: f32) {
        self.dt = dt;
        match &frame.show {
            Show::Globe { particles: true } => {
                if std::mem::take(&mut self.reset) {
                    self.seed_particles(gpu);
                }
                let mut u = frame.wx;
                u.part[0] = dt;
                gpu.queue.write_buffer(&self.wx_buf, 0, bytemuck::bytes_of(&u));
                let mut pass = enc.begin_compute_pass(&Default::default());
                views.bind_compute(&mut pass, Some(0));
                pass.set_pipeline(&self.wind_cs);
                pass.set_bind_group(1, &self.wx_group, &[]);
                pass.set_bind_group(2, &self.parts_rw, &[]);
                pass.dispatch_workgroups(PARTICLES.div_ceil(64), 1, 1);
            }
            Show::City(cf, ..) => self.city.advance(gpu, enc, views, cf, dt),
            _ => {}
        }
    }

    fn prepare(&mut self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, views: &Views, frame: &FrameDesc, size: [u32; 2]) {
        let mut u = frame.wx;
        u.part[0] = self.dt;
        gpu.queue.write_buffer(&self.wx_buf, 0, bytemuck::bytes_of(&u));
        if matches!(frame.show, Show::Globe { particles: true }) && std::mem::take(&mut self.reset) {
            self.seed_particles(gpu);
        }
        if let Some(s) = &frame.stars {
            self.stars.set(gpu, s);
        }
        if let Some(l) = &frame.logo {
            gpu.queue.write_buffer(&self.logo_buf, 0, bytemuck::bytes_of(l));
        }
        match &frame.show {
            Show::Eye(e) => gpu.queue.write_buffer(&self.eye_buf, 0, bytemuck::bytes_of(e)),
            Show::City(cf, storm, bolt) => {
                gpu.queue.write_buffer(&self.storm_buf, 0, bytemuck::bytes_of(storm));
                gpu.queue.write_buffer(&self.bolt_buf, 0, bytemuck::bytes_of(bolt));
                self.targets(gpu, size);
                self.city.prepare(gpu, enc, views, cf, size);
                let Some(t) = &self.targets else { return };
                let (view, resolve) = match &t.msaa {
                    Some(m) => (m, Some(&t.colour)),
                    None => (&t.colour, None),
                };
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("city"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: resolve,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(cf.depth_clear()),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                self.city.draw(&mut pass, views, cf, size);
            }
            Show::Globe { .. } | Show::Pending(..) => {}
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
        match &frame.show {
            Show::Globe { particles } => {
                pass.set_pipeline(&self.globe_pipe);
                pass.set_bind_group(1, &self.wx_group, &[]);
                pass.draw(0..3, 0..1);
                if *particles && frame.wx.part[3] > 0.0 {
                    pass.set_pipeline(&self.wind_pipe);
                    pass.set_bind_group(1, &self.wx_group, &[]);
                    pass.set_bind_group(2, &self.parts_ro, &[]);
                    pass.draw(0..STREAM * 2, 0..PARTICLES);
                }
            }
            Show::Eye(_) => {
                pass.set_pipeline(&self.eye_pipe);
                pass.set_bind_group(1, &self.eye_group, &[]);
                pass.draw(0..3, 0..1);
            }
            Show::City(_, _, bolt) => {
                if let Some(t) = &self.targets {
                    pass.set_pipeline(&self.storm_pipe);
                    pass.set_bind_group(1, &t.group, &[]);
                    pass.draw(0..3, 0..1);
                }
                let n = bolt.k[1] as u32;
                if n > 0 && bolt.k[0] > 0.0 {
                    pass.set_pipeline(&self.bolt_pipe);
                    pass.set_bind_group(1, &self.bolt_group, &[]);
                    pass.draw(0..6, 0..n.min(SEGS as u32));
                }
            }
            Show::Pending(..) => {}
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
        for ms in [false, true] {
            engine::shader::validate(&super::shaders(ms), &["globe", "wind", "wind_draw", "eye", "storm", "bolt", "logo"]).unwrap();
        }
    }

    #[test]
    fn noise_tiles_and_spreads() {
        let n = super::noise_texture();
        assert_eq!(n.len(), 256 * 256 * 4);
        let (lo, hi) = n.iter().fold((255u8, 0u8), |(a, b), &v| (a.min(v), b.max(v)));
        assert!(lo < 40 && hi > 215, "{lo}..{hi}");
        // The left and right edges meet.
        let at = |x: usize, y: usize| i32::from(n[(y * 256 + x) * 4]);
        let seam: i32 = (0..256).map(|y| (at(0, y) - at(255, y)).abs()).max().unwrap_or(0);
        assert!(seam < 24, "seam {seam}");
    }
}
