//! Imagery streamed from a tile pyramid: a window of 4 x 4 tiles round the
//! view's centre at each of six zooms ending at the one the centre needs,
//! filled as tiles arrive (from the shared pyramid, downloading in the
//! background). The layers that use it:
//! - the day imagery: the USGS aerial photographs close up over the US,
//!   Sentinel-2 cloudless elsewhere (EOX, CC BY-NC-SA 4.0; Blue Marble
//!   shows wherever a tile is missing) ([`Streamed::sentinel2`]);
//! - NASA's Black Marble lights at night (VIIRS, 500 m; it takes over from
//!   the coarse DMSP lights of the night layer as its tiles come in, see
//!   [`Streamed::shown`]);
//! - any XYZ raster source, with its own transparency (radar, satellite
//!   imagery): [`Streamed::raster`].

use super::tiles::{Cascade, LevelU, TILE, Want};
use super::{GeoGpu, GeoLayer, Prepare, depth};
use crate::assets::{BLACK_MARBLE, Pyramid, SENTINEL2, imagery_source};
use crate::data::Image;
use crate::gfx::{Gpu, PipeDesc, entries, sampler_entry, uniform_entry};
use bytemuck::{Pod, Zeroable};
use std::any::Any;

const LEVELS: usize = 6;
/// Tiles uploaded a frame at most.
const UPLOADS: usize = 12;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct S2U {
    look: [f32; 4],
    lv: [LevelU; LEVELS],
}

/// The pyramid a window at a zoom round a point takes its tiles from.
type Source = Box<dyn Fn(f64, f64, u32) -> &'static Pyramid<Image> + Send>;

pub struct Streamed {
    source: Source,
    max_zoom: u32,
    /// The zoom the view's centre must need before the layer shows.
    from: u32,
    /// How far it shows (0..1): eased towards the zoom it needs and the
    /// share of its finest window there.
    shown: f32,
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    tiles: Cascade,
    /// The last centre found (seeds the next), lat lon degrees.
    centre: Option<(f64, f64)>,
    /// Exposure.
    pub exposure: f32,
    /// The mesh cells drawn (those that can show).
    cells: super::cells::Cells,
}

impl Streamed {
    /// Sentinel-2 cloudless by day, close up.
    pub fn sentinel2(gpu: &Gpu, geo: &GeoGpu) -> Streamed {
        Self::new(
            gpu,
            geo,
            Box::new(imagery_source),
            SENTINEL2.max_zoom,
            5,
            "fs_raster",
            1.1,
        )
    }

    /// Any XYZ raster source, over the layers before it with the tiles'
    /// own transparency (radar, satellite imagery), from zoom `from` in.
    /// `exposure` scales its colour.
    ///
    /// ```ignore
    /// let radar = Pyramid::xyz("rainviewer_1731600000",
    ///     "https://tilecache.rainviewer.com/v2/radar/1731600000/256/{z}/{x}/{y}/2/1_1.png", 7);
    /// scene.add(Meta::new("radar_tiles", "Rain radar", 40), Box::new(Streamed::raster(gpu, g, radar, 0)));
    /// ```
    pub fn raster(
        gpu: &Gpu,
        geo: &GeoGpu,
        pyramid: &'static Pyramid<Image>,
        from: u32,
    ) -> Streamed {
        Self::new(
            gpu,
            geo,
            Box::new(move |_, _, _| pyramid),
            pyramid.max_zoom,
            from,
            "fs_raster",
            1.0,
        )
    }

    /// A new source for a raster layer (the next radar frame); its windows
    /// fill again as the tiles arrive.
    pub fn set_pyramid(&mut self, pyramid: &'static Pyramid<Image>) {
        self.source = Box::new(move |_, _, _| pyramid);
        self.max_zoom = pyramid.max_zoom;
    }

    /// Black Marble's city lights on the night side, from a few hundred km
    /// across down to the street. `exposure` is the lights' gain.
    pub fn lights(gpu: &Gpu, geo: &GeoGpu) -> Streamed {
        Self::new(
            gpu,
            geo,
            Box::new(|_, _, _| &BLACK_MARBLE),
            BLACK_MARBLE.max_zoom,
            3,
            "fs_lights",
            0.4,
        )
    }

    /// How far the layer shows now (0..1). The night layer's DMSP lights
    /// fade out by as much.
    pub fn shown(&self) -> f32 {
        self.shown
    }

    fn new(
        gpu: &Gpu,
        geo: &GeoGpu,
        source: Source,
        max_zoom: u32,
        from: u32,
        fs: &str,
        exposure: f32,
    ) -> Streamed {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("s2"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<S2U>() as u64),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: vf,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    sampler_entry(2, vf, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let tiles = Cascade::new(
            gpu,
            "s2 tiles",
            wgpu::TextureFormat::Rgba8UnormSrgb,
            4,
            LEVELS,
            4,
            true,
        );
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let buf = gpu.empty(
            "s2",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<S2U>() as u64,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("s2"),
            layout: &layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&tiles.view),
                wgpu::BindingResource::Sampler(&sampler),
            ]),
        });
        let pl = geo.pipeline_layout(gpu, "s2", &[&layout]);
        let module = super::shaders().module(gpu, "geo::s2");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(false),
            ..PipeDesc::scene(gpu, "s2", &pl, &module, "vs_s2", fs)
        });
        Streamed {
            source,
            max_zoom,
            from,
            shown: 0.0,
            pipe,
            buf,
            group,
            tiles,
            centre: None,
            exposure,
            cells: super::cells::Cells::all((0, 0)),
        }
    }

    /// The zoom the view's centre needs and the centre (lat, lon).
    fn need(&mut self, f: &super::GeoFrame) -> Option<(u32, f64, f64)> {
        let size = f.size;
        let mid = [size[0] as f32 * 0.5, size[1] as f32 * 0.5];
        let view = &f.view;
        let centre = match self.centre {
            Some(seed) => view
                .refine(size, mid, seed)
                .or_else(|| view.pick(size, mid)),
            None => view.pick(size, mid),
        };
        self.centre = centre;
        let (lat, lon) = centre?;
        let (lat2, lon2) = view.refine(size, [mid[0] + 10.0, mid[1]], (lat, lon))?;
        let a = glam::DVec3::from_array(super::proj::geo_dir(lat, lon));
        let b = glam::DVec3::from_array(super::proj::geo_dir(lat2, lon2));
        let rad = a.angle_between(b).max(1e-12);
        let ppr = 10.0 / rad;
        let z = (std::f64::consts::TAU * lat.to_radians().cos().max(0.05) * ppr / f64::from(TILE))
            .log2();
        Some((
            z.floor().clamp(0.0, f64::from(self.max_zoom)) as u32,
            lat,
            lon,
        ))
    }
}

impl GeoLayer for Streamed {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.cells = cx.cells;
        let mut u = S2U {
            look: [cx.fade, 5e-5, self.exposure, self.from as f32 - 1.0],
            lv: [LevelU::NONE; LEVELS],
        };
        let need = self.need(cx.frame);
        let want: Vec<Option<Want<Image>>> = match need.filter(|n| n.0 >= self.from) {
            Some((top, lat, lon)) => (0..LEVELS)
                .map(|i| {
                    (top + i as u32 + 1)
                        .checked_sub(LEVELS as u32)
                        .filter(|z| *z >= 3)
                        .map(|zoom| Want {
                            pyramid: (self.source)(lat, lon, zoom),
                            lat,
                            lon,
                            zoom,
                        })
                })
                .collect(),
            None => vec![None; LEVELS],
        };
        let mut budget = UPLOADS;
        let lv = self
            .tiles
            .update(cx.gpu, &want, &mut budget, cx.upload_until);
        // The finest window's share of its tiles, past the zoom it starts at.
        let finest = lv
            .iter()
            .rev()
            .find(|v| v.a[0] >= 0.0)
            .map_or(0.0, LevelU::filled);
        let deep = need.map_or(0.0, |n| {
            (n.0 as f32 - self.from as f32 + 1.0).clamp(0.0, 1.0)
        });
        let target = finest * deep * cx.fade;
        let rate = if crate::assets::blocking() {
            1.0
        } else {
            (cx.dt * 2.0).clamp(0.0, 1.0)
        };
        self.shown += (target - self.shown) * rate;
        for (l, v) in u.lv.iter_mut().zip(lv) {
            *l = v;
        }
        cx.gpu
            .queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.tiles.is_empty() {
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
