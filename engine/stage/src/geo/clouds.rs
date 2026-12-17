//! Clouds you can fly through, close to a local camera: a stack of
//! sheets (2.5D slices) between each place's cloud base and top, each
//! cut into cumulus by a tileable 3D noise (baked once) where the fed
//! cover says there is cloud, lit by sunlight that has come through the
//! cloud above towards the Sun (silver edges against the Sun, dark bases),
//! skylight, and hazed into the sky with distance. Inside a cloud the view
//! fogs over. It draws while a local camera does; from afar the flat
//! cloud layer ([`super::surface::Surface::clouds`]) shows the same cover.
//!
//! Fed a [`Grid`] (by [`Feed::Grid`] under its id, or [`Clouds::set_field`]):
//! - one channel: cover 0..1 (satellite imagery); the deck's base is
//!   [`Clouds::base_m`] and thicker cloud reaches higher;
//! - four channels: cover 0..1, base and top (metres above sea level), and
//!   a fourth unused (HRRR or GFS cloud cover with heights).

use super::proj::{EARTH_M, east_north, geo_latlon};
use super::surface::Grid;
use super::{Feed, GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, halves, sampler_entry, texture_entry, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3};
use std::any::Any;
use std::sync::Arc;

/// The noise's texels across (it tiles).
const NOISE: usize = 96;
/// Metres the noise's base shape spans before it repeats.
const SHAPE_M: f64 = 5500.0;
/// The most sheets.
pub const MAX_SLICES: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CloudU {
    to_geo: [[f32; 4]; 4],
    centre: [f32; 4],
    east: [f32; 4],
    north: [f32; 4],
    up: [f32; 4],
    /// The eye from the Earth's centre (geographic, metres; the noise's
    /// frame), its height.
    eye: [f32; 4],
    sun: [f32; 4],
    /// Cells across, half the width (m), growth, sheets.
    grid: [f32; 4],
    /// Opacity, exposure, fog inside a cloud (0..1), the default base (m).
    look: [f32; 4],
    /// The field's bounds (north, south, west, east degrees).
    bounds: [f32; 4],
    /// The field's decode: heights given (1) or not, unused.
    field: [f32; 4],
    /// The wind's drift of the noise (geographic metres), unused.
    drift: [f32; 4],
}

pub struct Clouds {
    pipe: wgpu::RenderPipeline,
    fog: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
    field: wgpu::Texture,
    grid: Option<Arc<Grid>>,
    shape: Arc<Vec<u8>>,
    order: Vec<u32>,
    fogged: bool,
    on: bool,
    /// Sheets in the stack (to [`MAX_SLICES`]): fewer is cheaper.
    pub slices: u32,
    /// Cells across a sheet.
    pub cells: u32,
    /// How far the sheets reach (m).
    pub reach_m: f64,
    /// The base of a deck fed only cover (m above sea level).
    pub base_m: f32,
    pub exposure: f32,
    /// The wind moving the clouds (east, north metres a second).
    pub wind: [f64; 2],
}

/// A tileable noise of `NOISE`^3 texels, two channels: the base shape
/// (Perlin and Worley: billowing lumps) and finer Worley detail to erode
/// their edges.
fn bake() -> Vec<u8> {
    let n = NOISE;
    let mut out = vec![0u8; n * n * n * 4];
    let hash = |x: i64, y: i64, z: i64, s: u32| -> [f32; 3] {
        let mut h = (x.wrapping_mul(73_856_093)
            ^ y.wrapping_mul(19_349_663)
            ^ z.wrapping_mul(83_492_791)) as u64
            ^ u64::from(s).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = || {
            h ^= h << 13;
            h ^= h >> 7;
            h ^= h << 17;
            (h % 10_000) as f32 / 10_000.0
        };
        [next(), next(), next()]
    };
    // Worley: 1 - the distance to the nearest of one point a cell, cells
    // a period of `cells`.
    let worley = |p: [f32; 3], cells: i64, s: u32| -> f32 {
        let q = p.map(|c| c * cells as f32);
        let i = q.map(|c| c.floor() as i64);
        let mut best = 9.0f32;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let c = [i[0] + dx, i[1] + dy, i[2] + dz];
                    let w = c.map(|v| v.rem_euclid(cells));
                    let j = hash(w[0], w[1], w[2], s);
                    let d = [
                        c[0] as f32 + j[0] - q[0],
                        c[1] as f32 + j[1] - q[1],
                        c[2] as f32 + j[2] - q[2],
                    ];
                    best = best.min(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
                }
            }
        }
        (1.0 - best.sqrt()).clamp(0.0, 1.0)
    };
    // Value noise with a period of `cells`, smoothed.
    let value = |p: [f32; 3], cells: i64, s: u32| -> f32 {
        let q = p.map(|c| c * cells as f32);
        let i = q.map(|c| c.floor() as i64);
        let f = [q[0] - i[0] as f32, q[1] - i[1] as f32, q[2] - i[2] as f32]
            .map(|t| t * t * (3.0 - 2.0 * t));
        let at = |dx: i64, dy: i64, dz: i64| {
            hash(
                (i[0] + dx).rem_euclid(cells),
                (i[1] + dy).rem_euclid(cells),
                (i[2] + dz).rem_euclid(cells),
                s,
            )[0]
        };
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        l(
            l(
                l(at(0, 0, 0), at(1, 0, 0), f[0]),
                l(at(0, 1, 0), at(1, 1, 0), f[0]),
                f[1],
            ),
            l(
                l(at(0, 0, 1), at(1, 0, 1), f[0]),
                l(at(0, 1, 1), at(1, 1, 1), f[0]),
                f[1],
            ),
            f[2],
        )
    };
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let p = [x, y, z].map(|c| c as f32 / n as f32);
                let v = value(p, 4, 1) * 0.5 + value(p, 8, 2) * 0.3 + value(p, 16, 3) * 0.2;
                let w = worley(p, 3, 4) * 0.625 + worley(p, 6, 5) * 0.25 + worley(p, 12, 6) * 0.125;
                // Perlin-Worley: the lumps' outline from the value noise,
                // billowed by the Worley cells.
                let shape = (v - (1.0 - w) * 0.5).clamp(0.0, 1.0) / 0.5;
                let detail =
                    worley(p, 8, 7) * 0.625 + worley(p, 16, 8) * 0.25 + worley(p, 24, 9) * 0.125;
                let i = ((z * n + y) * n + x) * 4;
                if let Some(px) = out.get_mut(i..i + 4) {
                    px.copy_from_slice(&[
                        (shape.clamp(0.0, 1.0) * 255.0) as u8,
                        (detail * 255.0) as u8,
                        (w * 255.0) as u8,
                        255,
                    ]);
                }
            }
        }
    }
    out
}

/// The noise's base shape at geographic `p` metres (wrapped), as the
/// shader reads it (nearest texel), for the fog inside a cloud.
fn shape_at(noise: &[u8], p: DVec3) -> f32 {
    let n = NOISE as f64;
    let q = (p / SHAPE_M)
        .to_array()
        .map(|c| (c.rem_euclid(1.0) * n) as usize % NOISE);
    noise
        .get(((q[2] * NOISE + q[1]) * NOISE + q[0]) * 4)
        .map_or(0.0, |v| f32::from(*v) / 255.0)
}

/// A field's cover, base and top at (lat, lon) degrees (nearest cell), for
/// the camera's own place; heights from `base_m` when only cover is given.
fn sample(grid: &Grid, lat: f64, lon: f64, base_m: f32) -> Option<(f32, f32, f32)> {
    let [n, s, w, e] = grid.bounds.map(f64::from);
    let u = ((lon - w).rem_euclid(360.0)) / (e - w).max(1e-6);
    let v = (n - lat) / (n - s).max(1e-6);
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    let x = (u * f64::from(grid.size[0])) as usize;
    let y = (v * f64::from(grid.size[1])) as usize;
    let c = grid.channels as usize;
    let i = (y * grid.size[0] as usize + x) * c;
    let cover = grid.values.get(i).copied()?.clamp(0.0, 1.0);
    if c >= 4 {
        Some((cover, *grid.values.get(i + 1)?, *grid.values.get(i + 2)?))
    } else {
        Some((cover, base_m, base_m + deck(cover)))
    }
}

/// How thick a deck of `cover` is when no heights are given (m): thin
/// fair-weather cumulus to towering cloud where it is overcast.
pub fn deck(cover: f32) -> f32 {
    400.0 + 3000.0 * cover.clamp(0.0, 1.0).powf(1.5)
}

impl Clouds {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Result<Clouds, String> {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("clouds"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<CloudU>() as u64),
                    texture_entry(1, vf, wgpu::TextureViewDimension::D3),
                    texture_entry(2, vf, wgpu::TextureViewDimension::D2),
                    sampler_entry(3, vf, wgpu::SamplerBindingType::Filtering),
                ],
            });
        let shape = crate::assets::shared("cloud noise", || Ok(bake()))?;
        let size = NOISE as u32;
        let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cloud noise"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: size,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            tex.as_image_copy(),
            &shape,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: size,
            },
        );
        let noise = tex.create_view(&Default::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let field = gpu.upload(
            "cloud field",
            [1, 1],
            wgpu::TextureFormat::Rgba16Float,
            &halves(&[0.0; 4]),
        );
        let buf = gpu.empty(
            "clouds",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<CloudU>() as u64,
        );
        let group = Self::group(gpu, &layout, &buf, &noise, &field, &sampler);
        let pl = geo.pipeline_layout(gpu, "clouds", &[&layout]);
        let module = super::shaders().module(gpu, "geo::clouds");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(false),
            ..PipeDesc::scene(gpu, "clouds", &pl, &module, "vs_clouds", "fs_clouds")
        });
        let fog = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ..PipeDesc::scene(gpu, "cloud fog", &pl, &module, "vs_fog", "fs_fog")
        });
        Ok(Clouds {
            pipe,
            fog,
            layout,
            buf,
            group,
            noise,
            sampler,
            field,
            grid: None,
            shape,
            order: Vec::new(),
            fogged: false,
            on: false,
            slices: 10,
            cells: 72,
            reach_m: 90_000.0,
            base_m: 1500.0,
            exposure: 1.0,
            wind: [6.0, 2.0],
        })
    }

    fn group(
        gpu: &Gpu,
        layout: &wgpu::BindGroupLayout,
        buf: &wgpu::Buffer,
        noise: &wgpu::TextureView,
        field: &wgpu::Texture,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let fv = field.create_view(&Default::default());
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds"),
            layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(noise),
                wgpu::BindingResource::TextureView(&fv),
                wgpu::BindingResource::Sampler(sampler),
            ]),
        })
    }

    /// The cloud field: cover (one channel), or cover, base and top (four).
    pub fn set_field(&mut self, gpu: &Gpu, grid: Arc<Grid>) -> Result<(), String> {
        let c = grid.channels as usize;
        let cells = grid.size[0] as usize * grid.size[1] as usize;
        if !(c == 1 || c == 4) || grid.values.len() != cells * c {
            return Err(format!(
                "clouds: a field of {} values, {c} channels, for {}x{} (1 or 4 channels)",
                grid.values.len(),
                grid.size[0],
                grid.size[1]
            ));
        }
        // Cover 0..1 and heights in units of 10 km, as half floats.
        let mut texels = Vec::with_capacity(cells * 4);
        for v in grid.values.chunks(c) {
            let cover = v.first().copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let (base, top) = if c == 4 {
                (
                    v.get(1).copied().unwrap_or(0.0),
                    v.get(2).copied().unwrap_or(0.0),
                )
            } else {
                (-1.0, -1.0)
            };
            texels.extend([cover, base / 10_000.0, top / 10_000.0, 0.0]);
        }
        self.field = gpu.upload(
            "cloud field",
            grid.size,
            wgpu::TextureFormat::Rgba16Float,
            &halves(&texels),
        );
        self.group = Self::group(
            gpu,
            &self.layout,
            &self.buf,
            &self.noise,
            &self.field,
            &self.sampler,
        );
        self.grid = Some(grid);
        Ok(())
    }
}

impl GeoLayer for Clouds {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        if let Some(Feed::Grid(g)) = cx.feed
            && self.grid.as_ref().is_none_or(|f| !Arc::ptr_eq(f, g))
            && let Err(e) = self.set_field(cx.gpu, g.clone())
        {
            eprintln!("{e}");
        }
        let view = &cx.frame.view;
        let w = view.local_weight();
        let Some(grid) = self.grid.clone().filter(|_| w > 0.0 && cx.fade > 0.0) else {
            self.on = false;
            return;
        };
        self.on = true;
        let rot = view.globe_rot();
        let eye_w = view.camera().eye;
        let eye = rot * eye_w;
        let g = eye.normalize_or(DVec3::Z);
        let (lat, lon) = geo_latlon(g);
        let height = (eye.length() - 1.0) * EARTH_M;
        let (e, n) = east_north(g);
        let world = |v: DVec3| rot.transpose() * v;
        let centre = view.globe_world(g, 0.0) - eye_w;
        let up = world(g);
        let (ew, nw) = (world(e), world(n));
        let sun = cx.frame.sun.normalize_or(DVec3::Z);
        // The noise drifts with the wind (geographic metres).
        let t = cx.frame.time;
        let drift = -(e * self.wind[0] + n * self.wind[1]) * t;
        let eye_m = g * (EARTH_M + height);
        // Sheets from the farthest to the nearest: above the eye top
        // down, below it bottom up; inside a cloud, fog.
        let slices = self.slices.clamp(2, MAX_SLICES);
        let here = sample(&grid, lat, lon, self.base_m);
        let (cover, base, top) = here.unwrap_or((0.0, self.base_m, self.base_m + 1000.0));
        let at = |i: u32| base + (top - base) * (i as f32 + 0.5) / slices as f32;
        let h = height as f32;
        let above: Vec<u32> = (0..slices).rev().filter(|&i| at(i) > h).collect();
        let below: Vec<u32> = (0..slices).filter(|&i| at(i) <= h).collect();
        self.order = above.into_iter().chain(below).collect();
        let inside = h > base && h < top;
        // Inside a cloud: what about 150 m of it at the eye's density lets
        // through (the shader's density, from the nearest texel).
        let fog = if inside {
            let p = eye_m + drift;
            let s = shape_at(&self.shape, p);
            let k = ((h - base) / (top - base).max(1.0)).clamp(0.0, 1.0);
            let prof = (k / 0.1).min(1.0) * (1.0 - ((k - 0.35) / 0.65).clamp(0.0, 1.0) * 0.6);
            let d = ((s * prof - (1.0 - cover) * 0.9) / (cover * 0.5).max(0.06)).clamp(0.0, 1.0);
            1.0 - (-d * 0.03 * 150.0).exp()
        } else {
            0.0
        };
        self.fogged = fog > 0.01;
        let f = |v: DVec3| [v.x as f32, v.y as f32, v.z as f32];
        let [c0, c1, c2] = f(centre);
        let [e0, e1, e2] = f(ew);
        let [n0, n1, n2] = f(nw);
        let [u0, u1, u2] = f(up);
        let [m0, m1, m2] = f(eye_m);
        let [s0, s1, s2] = f(sun);
        let [d0, d1, d2] = f(drift);
        let u = CloudU {
            to_geo: DMat4::from_mat3(rot).as_mat4().to_cols_array_2d(),
            centre: [c0, c1, c2, lat.to_radians() as f32],
            east: [e0, e1, e2, lon.to_radians() as f32],
            north: [n0, n1, n2, 0.0],
            up: [u0, u1, u2, lat.to_radians().cos() as f32],
            eye: [m0, m1, m2, h],
            sun: [s0, s1, s2, 0.0],
            grid: [self.cells as f32, self.reach_m as f32, 4.0, slices as f32],
            look: [cx.fade * w as f32, self.exposure, fog, self.base_m],
            bounds: grid.bounds,
            field: [if grid.channels >= 4 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            drift: [d0, d1, d2, 0.0],
        };
        cx.gpu
            .queue
            .write_buffer(&self.buf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.on {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(2, &self.group, &[]);
        let n = self.cells * self.cells * 6;
        for &s in &self.order {
            pass.draw(0..n, s..s + 1);
            crate::gfx::count_draws(1);
        }
        if self.fogged {
            pass.set_pipeline(&self.fog);
            pass.draw(0..3, 0..1);
            crate::gfx::count_draws(1);
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The noise tiles: its two faces match across each axis (sampled
    /// one period apart, the same texel).
    #[test]
    fn the_noise_tiles_and_has_cloud_and_gaps() {
        let n = bake();
        let at = |x: usize, y: usize, z: usize| n[((z * NOISE + y) * NOISE + x) * 4];
        let mut lit = 0;
        for i in 0..NOISE {
            if at(i, 7, 9) > 100 {
                lit += 1;
            }
        }
        assert!(lit > 0 && lit < NOISE, "shapes and gaps along a row: {lit}");
        let p = DVec3::new(1234.0, -555.0, 7777.0);
        assert_eq!(shape_at(&n, p), shape_at(&n, p + DVec3::splat(SHAPE_M)));
    }

    #[test]
    fn fields_give_heights() {
        let one = Grid::world([2, 1], 1, vec![0.5, 1.0]);
        let (c, b, t) = sample(&one, 10.0, 100.0, 1500.0).unwrap();
        assert_eq!((c, b), (1.0, 1500.0));
        assert_eq!(t, 1500.0 + deck(1.0));
        let four = Grid::world([1, 1], 4, vec![0.7, 800.0, 2400.0, 0.0]);
        assert_eq!(sample(&four, 0.0, 0.0, 1500.0), Some((0.7, 800.0, 2400.0)));
        assert!(deck(0.1) < deck(0.9));
    }
}
