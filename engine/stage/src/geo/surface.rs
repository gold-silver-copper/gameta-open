//! The surface layers: the shared surface mesh through the projection,
//! shaded from textures. Imagery (Blue Marble), the night side with the
//! city lights, relief (hillshade of the Terrarium elevation), a graticule,
//! and three fed from a [`Grid`]: clouds (cover 0..1), a scalar field
//! through a colour [`Ramp`] (rain radar, temperature, pressure) and its
//! contours (isobars). Sentinel-2 imagery is its own layer ([`super::s2`]).

use super::{Feed, GeoGpu, GeoLayer, Prepare, depth};
use crate::assets::{self, Texture};
use crate::gfx::{Gpu, PipeDesc, entries, halves, sampler_entry, texture_entry, uniform_entry};
use bytemuck::{Pod, Zeroable};
use std::any::Any;
use std::sync::Arc;

/// Values on an equirectangular grid: `channels` floats a cell, rows
/// north first, covering `bounds` (north, south, west, east degrees).
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub size: [u32; 2],
    /// 1, 2 or 4.
    pub channels: u32,
    pub values: Vec<f32>,
    pub bounds: [f32; 4],
}

impl Grid {
    /// The whole world, west edge at 180 W.
    pub fn world(size: [u32; 2], channels: u32, values: Vec<f32>) -> Grid {
        Grid {
            size,
            channels,
            values,
            bounds: [90.0, -90.0, -180.0, 180.0],
        }
    }

    /// The lowest value and the span (for half floats to keep their
    /// precision, a grid goes up as 0..1 of its range).
    pub fn range(&self) -> (f32, f32) {
        let (lo, hi) = self
            .values
            .iter()
            .filter(|v| v.is_finite())
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        if lo > hi {
            (0.0, 1.0)
        } else {
            (lo, (hi - lo).max(1e-6))
        }
    }

    /// The grid as a half-float texture of 0..1 over its range (decode
    /// with [`Grid::range`]).
    fn upload(&self, gpu: &Gpu, label: &str) -> Result<wgpu::Texture, String> {
        let format = match self.channels {
            1 => wgpu::TextureFormat::R16Float,
            2 => wgpu::TextureFormat::Rg16Float,
            4 => wgpu::TextureFormat::Rgba16Float,
            n => return Err(format!("{label}: a grid of {n} channels (1, 2 or 4)")),
        };
        let want = self.size[0] as usize * self.size[1] as usize * self.channels as usize;
        if self.values.len() != want {
            return Err(format!(
                "{label}: {} values for {}x{}x{}",
                self.values.len(),
                self.size[0],
                self.size[1],
                self.channels
            ));
        }
        let (lo, span) = self.range();
        let unit: Vec<f32> = self.values.iter().map(|v| (v - lo) / span).collect();
        Ok(gpu.upload(label, self.size, format, &halves(&unit)))
    }
}

/// A colour ramp: values and their sRGB colours (alpha too), baked over
/// the first to the last value.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    pub stops: Vec<(f32, [f32; 4])>,
}

impl Ramp {
    pub fn range(&self) -> (f32, f32) {
        let lo = self.stops.first().map(|s| s.0).unwrap_or(0.0);
        let hi = self.stops.last().map(|s| s.0).unwrap_or(1.0);
        (lo, hi)
    }

    /// 256 RGBA8 sRGB texels from the first value to the last.
    pub fn bake(&self) -> Vec<u8> {
        let (lo, hi) = self.range();
        (0..256)
            .flat_map(|i| {
                let v = lo + (hi - lo) * i as f32 / 255.0;
                let c = self.at(v);
                c.map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            })
            .collect()
    }

    fn at(&self, v: f32) -> [f32; 4] {
        let mut prev = match self.stops.first() {
            Some(s) => *s,
            None => return [0.0; 4],
        };
        for s in &self.stops {
            if v <= s.0 {
                let k = if s.0 > prev.0 {
                    (v - prev.0) / (s.0 - prev.0)
                } else {
                    1.0
                };
                let mut c = [0.0; 4];
                for (i, x) in c.iter_mut().enumerate() {
                    let (a, b) = (
                        prev.1.get(i).copied().unwrap_or(0.0),
                        s.1.get(i).copied().unwrap_or(0.0),
                    );
                    *x = a + (b - a) * k.clamp(0.0, 1.0);
                }
                return c;
            }
            prev = *s;
        }
        prev.1
    }

    /// Radar reflectivity, dBZ: nothing under 10, greens, yellows, reds,
    /// magenta in hail.
    pub fn radar() -> Ramp {
        Ramp {
            stops: vec![
                (5.0, [0.0, 0.9, 0.9, 0.0]),
                (10.0, [0.1, 0.8, 0.9, 0.5]),
                (20.0, [0.1, 0.75, 0.2, 0.75]),
                (30.0, [0.05, 0.55, 0.05, 0.85]),
                (40.0, [1.0, 0.9, 0.0, 0.9]),
                (50.0, [1.0, 0.45, 0.0, 0.95]),
                (60.0, [0.85, 0.0, 0.05, 1.0]),
                (70.0, [0.9, 0.2, 0.9, 1.0]),
            ],
        }
    }

    /// Temperature, degrees C.
    pub fn temperature() -> Ramp {
        Ramp {
            stops: vec![
                (-40.0, [0.55, 0.25, 0.7, 0.8]),
                (-20.0, [0.2, 0.35, 0.85, 0.8]),
                (0.0, [0.45, 0.8, 0.95, 0.8]),
                (10.0, [0.45, 0.85, 0.45, 0.8]),
                (20.0, [0.98, 0.9, 0.35, 0.8]),
                (30.0, [0.98, 0.5, 0.15, 0.8]),
                (45.0, [0.7, 0.05, 0.1, 0.8]),
            ],
        }
    }

    /// Sea-level pressure, hPa: lows blue, highs red.
    pub fn pressure() -> Ramp {
        Ramp {
            stops: vec![
                (960.0, [0.2, 0.2, 0.7, 0.6]),
                (1000.0, [0.5, 0.7, 0.95, 0.4]),
                (1013.0, [0.9, 0.9, 0.9, 0.15]),
                (1025.0, [0.95, 0.7, 0.5, 0.4]),
                (1050.0, [0.75, 0.2, 0.2, 0.6]),
            ],
        }
    }
}

/// `Surface` in surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SurfaceU {
    /// Fade (set by the layer), lift (share of the camera's distance),
    /// exposure, height (metres, on the globe).
    pub look: [f32; 4],
    pub bounds: [f32; 4],
    /// The kind's own: see surface.wgsl.
    pub p: [f32; 4],
    pub colour: [f32; 4],
    /// A grid's lowest value and span (its texels are 0..1 of it).
    pub decode: [f32; 4],
}

/// Which surface layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Imagery,
    Night,
    Relief,
    Graticule,
    Clouds,
    Scalar,
    Contours,
}

impl Kind {
    fn entry(self) -> &'static str {
        match self {
            Kind::Imagery => "fs_imagery",
            Kind::Night => "fs_night",
            Kind::Relief => "fs_relief",
            Kind::Graticule => "fs_graticule",
            Kind::Clouds => "fs_clouds",
            Kind::Scalar => "fs_scalar",
            Kind::Contours => "fs_contours",
        }
    }
}

/// A surface layer.
pub struct Surface {
    pub kind: Kind,
    /// How it looks (its fade is set each frame).
    pub u: SurfaceU,
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    sampler: wgpu::Sampler,
    group: wgpu::BindGroup,
    t0: Arc<Texture>,
    t1: Arc<Texture>,
    fed: Option<Arc<Grid>>,
    /// The mesh's vertex count, from the frame's quality.
    /// The mesh cells drawn (those that can show).
    cells: super::cells::Cells,
}

fn own(
    gpu: &Gpu,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    bytes: &[u8],
) -> Arc<Texture> {
    let texture = gpu.upload(label, size, format, bytes);
    let view = texture.create_view(&Default::default());
    Arc::new(Texture {
        texture,
        view,
        size,
    })
}

fn blank(gpu: &Gpu) -> Arc<Texture> {
    own(
        gpu,
        "blank",
        [1, 1],
        wgpu::TextureFormat::Rgba8Unorm,
        &[0; 4],
    )
}

impl Surface {
    fn new(
        gpu: &Gpu,
        geo: &GeoGpu,
        kind: Kind,
        u: SurfaceU,
        t0: Arc<Texture>,
        t1: Arc<Texture>,
    ) -> Surface {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("surface"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<SurfaceU>() as u64),
                    texture_entry(1, vf, d2),
                    texture_entry(2, vf, d2),
                    sampler_entry(3, vf, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let buf = gpu.empty(
            "surface",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<SurfaceU>() as u64,
        );
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pl = geo.pipeline_layout(gpu, "surface", &[&layout]);
        let module = super::shaders().module(gpu, "geo::surface");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(kind == Kind::Imagery),
            ..PipeDesc::scene(gpu, "surface", &pl, &module, "vs_surface", kind.entry())
        });
        let group = Self::group(gpu, &layout, &buf, &t0, &t1, &sampler);
        Surface {
            kind,
            u,
            pipe,
            layout,
            buf,
            sampler,
            group,
            t0,
            t1,
            fed: None,
            cells: super::cells::Cells::all((0, 0)),
        }
    }

    fn group(
        gpu: &Gpu,
        layout: &wgpu::BindGroupLayout,
        buf: &wgpu::Buffer,
        t0: &Texture,
        t1: &Texture,
        s: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("surface"),
            layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&t0.view),
                wgpu::BindingResource::TextureView(&t1.view),
                wgpu::BindingResource::Sampler(s),
            ]),
        })
    }

    fn look(lift: f32, exposure: f32, height_m: f32) -> SurfaceU {
        SurfaceU {
            look: [1.0, lift, exposure, height_m],
            bounds: [90.0, -90.0, -180.0, 180.0],
            p: [0.0; 4],
            colour: [1.0; 4],
            decode: [0.0, 1.0, 0.0, 0.0],
        }
    }

    /// Blue Marble, 3840 pixels wide: the base every other layer lies on
    /// (it writes depth).
    pub fn imagery(gpu: &Gpu, geo: &GeoGpu) -> Result<Surface, String> {
        let day = assets::blue_marble_texture(gpu, 3840)?;
        Ok(Surface::new(
            gpu,
            geo,
            Kind::Imagery,
            Self::look(0.0, 1.0, 0.0),
            day,
            blank(gpu),
        ))
    }

    /// The night side by the frame's Sun, with the city lights (DMSP).
    pub fn night(gpu: &Gpu, geo: &GeoGpu) -> Result<Surface, String> {
        let lights = assets::night_lights_texture(gpu)?;
        let mut u = Self::look(4e-5, 1.0, 0.0);
        u.p = [0.82, 1.0, 0.35, 0.0];
        Ok(Surface::new(gpu, geo, Kind::Night, u, lights, blank(gpu)))
    }

    /// Hillshade of the world's elevation (Terrarium at zoom 4).
    pub fn relief(gpu: &Gpu, geo: &GeoGpu) -> Result<Surface, String> {
        let grid = assets::world_elevation()?;
        let tex = grid.upload(gpu, "elevation")?;
        let view = tex.create_view(&Default::default());
        let t0 = Arc::new(Texture {
            texture: tex,
            view,
            size: grid.size,
        });
        let mut u = Self::look(2e-5, 1.0, 0.0);
        u.bounds = grid.bounds;
        let (lo, span) = grid.range();
        u.decode = [lo, span, 0.0, 0.0];
        u.p = [0.55, 6.0, 0.0, 0.0];
        Ok(Surface::new(gpu, geo, Kind::Relief, u, t0, blank(gpu)))
    }

    /// Lines every `step` degrees, a bolder one every `major`-th.
    pub fn graticule(gpu: &Gpu, geo: &GeoGpu, step: f32, major: f32) -> Surface {
        let mut u = Self::look(8e-5, 1.0, 0.0);
        u.p = [step, major, 0.8, 0.0];
        u.colour = [0.7, 0.8, 1.0, 0.22];
        Surface::new(gpu, geo, Kind::Graticule, u, blank(gpu), blank(gpu))
    }

    /// Clouds from a fed grid of cover (0..1, first channel), `height_m`
    /// up on the globe.
    pub fn clouds(gpu: &Gpu, geo: &GeoGpu, height_m: f32) -> Surface {
        let mut u = Self::look(1e-4, 1.0, height_m);
        u.p = [0.9, 0.06, 0.0, 0.0];
        Surface::new(gpu, geo, Kind::Clouds, u, blank(gpu), blank(gpu))
    }

    /// The clouds fade out close to a local camera (where the 3D clouds,
    /// [`super::clouds::Clouds`], show the same cover).
    pub fn far_only(mut self) -> Surface {
        self.u.p[2] = 1.0;
        self
    }

    /// A fed scalar field through `ramp`.
    pub fn scalar(gpu: &Gpu, geo: &GeoGpu, ramp: &Ramp) -> Surface {
        let (lo, hi) = ramp.range();
        let mut u = Self::look(6e-5, 1.0, 0.0);
        u.p = [lo, hi, 1.0, 0.0];
        let t1 = own(
            gpu,
            "ramp",
            [256, 1],
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &ramp.bake(),
        );
        Surface::new(gpu, geo, Kind::Scalar, u, blank(gpu), t1)
    }

    /// Contours of a fed field every `interval` from `base`, a bolder one
    /// every `major`-th, in `colour` (linear RGBA).
    pub fn contours(
        gpu: &Gpu,
        geo: &GeoGpu,
        interval: f32,
        base: f32,
        major: f32,
        colour: [f32; 4],
    ) -> Surface {
        let mut u = Self::look(9e-5, 1.0, 0.0);
        u.p = [interval, base, 1.0, major];
        u.colour = colour;
        Surface::new(gpu, geo, Kind::Contours, u, blank(gpu), blank(gpu))
    }

    /// Feeds it a grid (clouds, a scalar field, contours).
    pub fn set_grid(&mut self, gpu: &Gpu, grid: &Grid) -> Result<(), String> {
        let tex = grid.upload(gpu, "grid")?;
        let view = tex.create_view(&Default::default());
        self.t0 = Arc::new(Texture {
            texture: tex,
            view,
            size: grid.size,
        });
        self.u.bounds = grid.bounds;
        let (lo, span) = grid.range();
        self.u.decode = [lo, span, 0.0, 0.0];
        self.group = Self::group(
            gpu,
            &self.layout,
            &self.buf,
            &self.t0,
            &self.t1,
            &self.sampler,
        );
        Ok(())
    }

    /// A new ramp for a scalar field.
    pub fn set_ramp(&mut self, gpu: &Gpu, ramp: &Ramp) {
        let (lo, hi) = ramp.range();
        self.u.p[0] = lo;
        self.u.p[1] = hi;
        self.t1 = own(
            gpu,
            "ramp",
            [256, 1],
            wgpu::TextureFormat::Rgba8UnormSrgb,
            &ramp.bake(),
        );
        self.group = Self::group(
            gpu,
            &self.layout,
            &self.buf,
            &self.t0,
            &self.t1,
            &self.sampler,
        );
    }
}

impl GeoLayer for Surface {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Grid(g)) = cx.feed
            && self.fed.as_ref().is_none_or(|f| !Arc::ptr_eq(f, g))
        {
            if let Err(e) = self.set_grid(cx.gpu, g) {
                eprintln!("{e}");
            }
            self.fed = Some(g.clone());
        }
        self.cells = cx.cells;
        let mut u = self.u;
        u.look[0] = cx.fade;
        cx.gpu
            .queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        // A fed layer with nothing fed draws nothing.
        let fed_kind = matches!(self.kind, Kind::Clouds | Kind::Scalar | Kind::Contours);
        if fed_kind && self.t0.size == [1, 1] {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.group, &[]);
        pass.draw(0..self.cells.count() * 6, 0..1);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
