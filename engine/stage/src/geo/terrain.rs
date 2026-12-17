//! The ground in 3D round a local camera (chase and cockpit views).
//!
//! - **Geometry:** nested square rings (a geometry clipmap) round the point
//!   under the camera, each twice the cell of the one inside it, from
//!   metres under a low camera out past the horizon. Every ring's vertices
//!   sit on a fixed lattice of Web Mercator (the elevation tiles' texel
//!   grid), snapped as the camera moves, so the ground holds still instead
//!   of swimming; a ring's outer cells morph into the next ring's lattice,
//!   so they meet without cracks.
//! - **Elevation:** Terrarium (AWS Open Data: USGS 3DEP 10 m over the US,
//!   SRTM 30 m elsewhere, to zoom 15), streamed in windows of tiles round
//!   the camera.
//! - **Imagery:** the USGS aerial photographs (NAIP) close up over the US,
//!   Sentinel-2 cloudless elsewhere and further out, eight windows of 6 x 6
//!   tiles with mipmaps, filtered along grazing views; Blue Marble past
//!   them.
//! - Lit by the Sun, Black Marble's city lights and street lamps at night,
//!   hazed by the atmosphere with distance.
//!
//! It shows while a local camera does (`ProjView::local_weight`), over the
//! flat surface layers, and writes depth, so clouds, lines and points hide
//! behind mountains.

use super::proj::{EARTH_M, east_north};
use super::tiles::{Cascade, LevelU, Want, merc};
use super::{GeoGpu, GeoLayer, Prepare, depth};
use crate::assets::{self, BLACK_MARBLE, TERRARIUM, imagery_source};
use crate::gfx::{Gpu, PipeDesc, entries, sampler_entry, texture_entry, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::any::Any;
use std::f64::consts::{FRAC_PI_4, PI, TAU};

const HLEVELS: usize = 6;
const ILEVELS: usize = 8;
const LLEVELS: usize = 3;
/// The most rings drawn.
const RINGS: usize = 14;
/// Tiles uploaded a frame at most.
const UPLOADS: usize = 12;
/// The finest elevation zoom.
const HTOP: u32 = 15;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TerrainU {
    centre: [f32; 4],
    east: [f32; 4],
    north: [f32; 4],
    up: [f32; 4],
    grid: [f32; 4],
    sun: [f32; 4],
    eye: [f32; 4],
    rings: [[f32; 4]; RINGS],
    hlv: [LevelU; HLEVELS],
    ilv: [LevelU; ILEVELS],
    llv: [LevelU; LLEVELS],
}

pub struct Terrain {
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    group: wgpu::BindGroup,
    heights: Cascade,
    imagery: Cascade,
    night: Cascade,
    on: bool,
    rings: u32,
    /// Cells across a ring at the highest quality (a multiple of 4).
    pub cells: u32,
    /// Cells across a ring this frame (the quality's share of `cells`).
    drawn: u32,
    pub exposure: f32,
    /// City lights' gain at night.
    pub lights: f32,
}

/// The windows' centres: `ahead` metres from (lat, lon) along `heading`.
fn ahead_of(g: DVec3, heading: f64, ahead: f64) -> (f64, f64) {
    let (e, n) = east_north(g);
    let d = ahead / EARTH_M;
    let dir = n * heading.cos() + e * heading.sin();
    super::proj::geo_latlon(g * d.cos() + dir * d.sin())
}

/// The rings round (lon, merc) radians (Web Mercator, unscaled): for
/// each, its centre relative to the point (snapped to twice its cell, so
/// its even vertices are the next ring's), its cell and the elevation
/// zoom it samples. The first ring's cell is the zoom-15 texel times
/// 2^`first`; rings go out until they reach `reach` radians.
pub fn rings(lon: f64, my: f64, first: u32, cells: u32, reach: f64) -> Vec<[f64; 4]> {
    let texel = TAU / f64::from(1u32 << (HTOP + 8));
    let mut out = Vec::new();
    for r in 0..RINGS as u32 {
        let k = first + r;
        let step = texel * f64::from(1u32 << k.min(30));
        let snap = 2.0 * step;
        let cx = (lon / snap).round() * snap;
        let cy = (my / snap).round() * snap;
        let dx = (cx - lon + PI).rem_euclid(TAU) - PI;
        out.push([dx, cy - my, step, f64::from(HTOP) - f64::from(k)]);
        if step * f64::from(cells / 2) > reach {
            break;
        }
    }
    out
}

impl Terrain {
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Result<Terrain, String> {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let d2a = wgpu::TextureViewDimension::D2Array;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("terrain"),
                entries: &[
                    uniform_entry(0, vf, false, std::mem::size_of::<TerrainU>() as u64),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: vf,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: d2a,
                            multisampled: false,
                        },
                        count: None,
                    },
                    texture_entry(2, vf, d2a),
                    sampler_entry(3, vf, wgpu::SamplerBindingType::Filtering),
                    texture_entry(4, vf, wgpu::TextureViewDimension::D2),
                    texture_entry(5, vf, wgpu::TextureViewDimension::D2),
                    texture_entry(6, vf, d2a),
                ],
            });
        let heights = Cascade::new(
            gpu,
            "terrain heights",
            wgpu::TextureFormat::R32Float,
            4,
            HLEVELS,
            4,
            false,
        );
        let imagery = Cascade::new(
            gpu,
            "terrain imagery",
            wgpu::TextureFormat::Rgba8UnormSrgb,
            4,
            ILEVELS,
            6,
            true,
        );
        let night = Cascade::new(
            gpu,
            "terrain lights",
            wgpu::TextureFormat::Rgba8UnormSrgb,
            4,
            LLEVELS,
            4,
            true,
        );
        let marble = assets::blue_marble_texture(gpu, 3840)?;
        let lights = assets::night_lights_texture(gpu)?;
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            address_mode_u: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let buf = gpu.empty(
            "terrain",
            wgpu::BufferUsages::UNIFORM,
            std::mem::size_of::<TerrainU>() as u64,
        );
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &layout,
            entries: &entries(&[
                buf.as_entire_binding(),
                wgpu::BindingResource::TextureView(&heights.view),
                wgpu::BindingResource::TextureView(&imagery.view),
                wgpu::BindingResource::Sampler(&sampler),
                wgpu::BindingResource::TextureView(&marble.view),
                wgpu::BindingResource::TextureView(&lights.view),
                wgpu::BindingResource::TextureView(&night.view),
            ]),
        });
        let pl = geo.pipeline_layout(gpu, "terrain", &[&layout]);
        let module = super::shaders().module(gpu, "geo::terrain");
        let pipe = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(true),
            ..PipeDesc::scene(gpu, "terrain", &pl, &module, "vs_terrain", "fs_terrain")
        });
        Ok(Terrain {
            pipe,
            buf,
            group,
            heights,
            imagery,
            night,
            on: false,
            rings: 0,
            cells: 64,
            drawn: 64,
            exposure: 1.0,
            lights: 1.0,
        })
    }
}

impl GeoLayer for Terrain {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        let view = &cx.frame.view;
        let w = view.local_weight();
        self.on = w > 0.0 && cx.fade > 0.0;
        if !self.on {
            return;
        }
        let rot = view.globe_rot();
        let eye_w = view.camera().eye;
        let eye = rot * eye_w;
        let g = eye.normalize_or(DVec3::Z);
        let (lat, lon) = super::proj::geo_latlon(g);
        let height = ((eye.length() - 1.0) * EARTH_M).max(1.0);
        // Where the camera looks, level: the windows reach further that way.
        let fwd = rot * view.camera().target - eye;
        let (e, n) = east_north(g);
        let heading = fwd.dot(e).atan2(fwd.dot(n));
        let latr = lat.to_radians();
        let coslat = latr.cos().max(1e-3);
        let tile_m = |z: u32| TAU * EARTH_M * coslat / f64::from(1u32 << z);
        // The finest ring's cell: about a sixtieth of the height, at least
        // the finest elevation texel.
        let texel_m = tile_m(HTOP) / 256.0;
        let first = (height / (60.0 * texel_m)).log2().round().clamp(0.0, 10.0) as u32;
        let top = HTOP.saturating_sub(first).max(5);
        let hwant: Vec<Option<Want<Vec<f32>>>> = (0..HLEVELS as u32)
            .map(|i| {
                let z = top.saturating_sub(2 * i);
                (z >= 3).then(|| {
                    let (la, lo) = ahead_of(g, heading, tile_m(z) * 0.9);
                    Want {
                        pyramid: &TERRARIUM,
                        lat: la,
                        lon: lo,
                        zoom: z,
                    }
                })
            })
            .collect();
        // Imagery: about a texel a pixel straight down at the finest.
        let itop = (16.0 - 0.5 * (height.max(400.0) / 400.0).log2())
            .round()
            .clamp(10.0, 16.0) as u32;
        let iwant: Vec<Option<Want<_>>> = (0..ILEVELS as u32)
            .map(|i| {
                let z = itop.saturating_sub(i);
                (z >= 3).then(|| {
                    let (la, lo) = ahead_of(g, heading, tile_m(z) * 1.4);
                    Want {
                        pyramid: imagery_source(la, lo, z),
                        lat: la,
                        lon: lo,
                        zoom: z,
                    }
                })
            })
            .collect();
        // The lights at their finest (zoom 8, about 500 m) round the
        // camera, and two coarser windows out to the horizon.
        let lwant: Vec<Option<Want<_>>> = (0..LLEVELS as u32)
            .map(|i| {
                let z = BLACK_MARBLE.max_zoom - 2 * i;
                let (la, lo) = ahead_of(g, heading, tile_m(z) * 0.9);
                Some(Want {
                    pyramid: &BLACK_MARBLE,
                    lat: la,
                    lon: lo,
                    zoom: z,
                })
            })
            .collect();
        let mut budget = UPLOADS;
        let until = cx.upload_until;
        let hlv = self.heights.update(cx.gpu, &hwant, &mut budget, until);
        let llv = self.night.update(cx.gpu, &lwant, &mut budget, until);
        let ilv = self.imagery.update(cx.gpu, &iwant, &mut budget, until);
        // The rings: to past the horizon over mountains.
        let horizon = (2.0 * EARTH_M * height).sqrt() + (2.0 * EARTH_M * 3000.0).sqrt();
        let reach = horizon * 1.1 / (EARTH_M * coslat);
        let lonr = lon.to_radians();
        let my = (FRAC_PI_4 + latr / 2.0).tan().ln();
        let full = self.cells as f32 * cx.frame.quality.terrain();
        let cells = (full as u32 / 4).max(2) * 4;
        self.drawn = cells;
        let rings = rings(lonr, my, first, cells, reach);
        self.rings = rings.len() as u32;
        let world = |v: DVec3| rot.transpose() * v;
        let centre = view.globe_world(g, 0.0) - eye_w;
        let up = world(g);
        let (ew, nw) = (world(e), world(n));
        let sun = cx.frame.sun.normalize_or(DVec3::Z);
        let sun_enu = DVec3::new(sun.dot(e), sun.dot(n), sun.dot(g));
        let (lx, ly) = merc(lat, lon, 22);
        let lamp = (lx.rem_euclid(4096.0) as f32, ly.rem_euclid(4096.0) as f32);
        let mut u = TerrainU {
            centre: [
                centre.x as f32,
                centre.y as f32,
                centre.z as f32,
                latr as f32,
            ],
            east: [ew.x as f32, ew.y as f32, ew.z as f32, lonr as f32],
            north: [nw.x as f32, nw.y as f32, nw.z as f32, my as f32],
            up: [up.x as f32, up.y as f32, up.z as f32, coslat as f32],
            grid: [cells as f32, self.rings as f32, 0.0, cx.fade * w as f32],
            sun: [
                sun_enu.x as f32,
                sun_enu.y as f32,
                sun_enu.z as f32,
                self.exposure,
            ],
            eye: [height as f32, self.lights, lamp.0, lamp.1],
            rings: [[0.0; 4]; RINGS],
            hlv: [LevelU::NONE; HLEVELS],
            ilv: [LevelU::NONE; ILEVELS],
            llv: [LevelU::NONE; LLEVELS],
        };
        for (slot, r) in u.rings.iter_mut().zip(&rings) {
            *slot = r.map(|v| v as f32);
        }
        for (slot, v) in u.hlv.iter_mut().zip(hlv) {
            *slot = v.centred(lat, lon);
        }
        for (slot, v) in u.ilv.iter_mut().zip(ilv) {
            *slot = v.centred(lat, lon);
        }
        for (slot, v) in u.llv.iter_mut().zip(llv) {
            *slot = v.centred(lat, lon);
        }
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
        pass.draw(0..self.drawn * self.drawn * 6, 0..self.rings);
        crate::gfx::count_draws(1);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each ring's centre is on its own lattice (twice its cell), so the
    /// ring's vertices stay put as the camera moves within a cell; each
    /// ring lies inside the next; they reach the horizon asked for.
    #[test]
    fn rings_snap_and_nest() {
        let (lon, my) = (-2.0448_f64, 0.6043_f64);
        let reach = 0.05;
        let r = rings(lon, my, 1, 64, reach);
        assert!(r.len() >= 3 && r.len() <= RINGS);
        for w in r.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!((b[2] / a[2] - 2.0).abs() < 1e-12, "cells double");
            assert_eq!(b[3], a[3] - 1.0, "a zoom coarser");
            // Ring a inside ring b.
            let (ha, hb) = (a[2] * 32.0, b[2] * 32.0);
            assert!((a[0] - b[0]).abs() + ha <= hb + 1e-12);
            assert!((a[1] - b[1]).abs() + ha <= hb + 1e-12);
        }
        for ring in &r {
            let snap = 2.0 * ring[2];
            let cx = lon + ring[0];
            assert!(((cx / snap) - (cx / snap).round()).abs() < 1e-6);
        }
        let last = r[r.len() - 1];
        assert!(last[2] * 32.0 > reach);
        // A small move keeps every ring's centre.
        let moved = rings(lon + r[0][2] * 0.1, my, 1, 64, reach);
        let same = r
            .iter()
            .zip(&moved)
            .filter(|(a, b)| ((lon + a[0]) - (lon + r[0][2] * 0.1 + b[0])).abs() < 1e-12)
            .count();
        assert!(same + 1 >= r.len(), "{same} of {} kept", r.len());
    }
}
