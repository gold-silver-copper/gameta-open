//! The ground every other layer lies on: shaded relief, a sea with depth, a
//! crisp coast, made from the embedded Earth alone. [`Style`] is its whole
//! look. It writes depth, so what is behind the globe is hidden by it.

use crate::earth::{self, Cells, Cover, Path, UNITS, heights};
use crate::shown;
use engine::geo::{self, GeoGpu, GeoLayer, Prepare, cells};
use engine::gfx::{self, Gpu, PipeDesc, halves};
use engine::shader::Shaders;
use std::any::Any;
use std::sync::Arc;

/// How the ground looks. Colours are `0xRRGGBB` as the screen shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Round the map or the globe.
    pub back: u32,
    /// The sea: by the coast, on the shelf, and at 6 km deep.
    pub shore: u32,
    pub shelf: u32,
    pub deep: u32,
    pub lake: u32,
    /// The land: low ground, hills (about 700 m), mountains (2500 m), and
    /// what is over the snow line.
    pub low: u32,
    pub hill: u32,
    pub high: u32,
    pub snow: u32,
    pub coast: u32,
    /// The coast's line, pixels at 1080 rows.
    pub coast_px: f32,
    /// How strongly slopes are shaded, 0 for not at all.
    pub relief: f32,
    /// Lines along the coast out at sea, as an engraver draws water: how
    /// strong.
    pub waterlines: f32,
    /// Paper's or clay's own unevenness.
    pub grain: f32,
    /// A line every so many degrees (0 for none), and how strong.
    pub grid: f32,
    pub grid_ink: f32,
    /// How dark the night side is (0 for the same light everywhere).
    pub night: f32,
    /// The air at the globe's edge.
    pub air: u32,
    pub air_glow: f32,
    /// How much light spills from what is brighter than white, and how dark
    /// the window's corners are.
    pub bloom: f32,
    pub vignette: f32,
}

impl Style {
    /// A staff map by lamplight: dark, for what glows on it.
    pub const NIGHT: Style = Style {
        back: 0x07090d,
        shore: 0x1d3140,
        shelf: 0x162633,
        deep: 0x0b131c,
        lake: 0x1a2d3b,
        low: 0x2f3530,
        hill: 0x3d3f35,
        high: 0x575143,
        snow: 0x8d8d88,
        coast: 0x8fa3a6,
        coast_px: 1.2,
        relief: 0.9,
        waterlines: 0.0,
        grain: 0.10,
        grid: 10.0,
        grid_ink: 0.10,
        night: 0.0,
        air: 0x5d86a8,
        air_glow: 0.35,
        bloom: 0.22,
        vignette: 0.30,
    };
    /// Engraved and hand-tinted, about 1900.
    pub const PAPER: Style = Style {
        back: 0x2a2018,
        shore: 0xc3d2c4,
        shelf: 0xb4c7bd,
        deep: 0x98b1ac,
        lake: 0xb4c7bd,
        low: 0xe9dcb9,
        hill: 0xddc797,
        high: 0xbd9a6b,
        snow: 0xefe8d8,
        coast: 0x4a3524,
        coast_px: 1.3,
        relief: 0.65,
        waterlines: 0.55,
        grain: 0.55,
        grid: 10.0,
        grid_ink: 0.22,
        night: 0.0,
        air: 0xe9d9b0,
        air_glow: 0.10,
        bloom: 0.0,
        vignette: 0.22,
    };
    /// Pressed into wet clay, lapis for the sea.
    pub const CLAY: Style = Style {
        back: 0x1c110b,
        shore: 0x3f6d8f,
        shelf: 0x2f5a80,
        deep: 0x1d3b63,
        lake: 0x3b678a,
        low: 0xb98d62,
        hill: 0xa8764c,
        high: 0x855636,
        snow: 0xcdb395,
        coast: 0x3a2114,
        coast_px: 2.2,
        relief: 1.0,
        waterlines: 0.18,
        grain: 0.8,
        grid: 0.0,
        grid_ink: 0.0,
        night: 0.0,
        air: 0xcaa077,
        air_glow: 0.12,
        bloom: 0.05,
        vignette: 0.35,
    };
    /// As from orbit, with its day and night.
    pub const LIVING: Style = Style {
        back: 0x020308,
        shore: 0x2f7f93,
        shelf: 0x1d5a7c,
        deep: 0x0b2747,
        lake: 0x24607f,
        low: 0x5f7a45,
        hill: 0x8a8152,
        high: 0x8f7a63,
        snow: 0xe8ecef,
        coast: 0x16303a,
        coast_px: 0.8,
        relief: 1.0,
        waterlines: 0.0,
        grain: 0.12,
        grid: 0.0,
        grid_ink: 0.0,
        night: 0.8,
        air: 0x6fb0ff,
        air_glow: 0.6,
        bloom: 0.15,
        vignette: 0.15,
    };
}

/// How far from the coast the distances go, km: in the world's picture, and
/// in the close one's.
const NEAR_KM: f32 = 30.0;
const FINE_KM: f32 = 10.0;

/// Where the coast is, on the GPU, for every layer that ends at it. Bind
/// group 2 of the kit's own pipelines (`package::board::shore` in WGSL).
pub struct Shore {
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
}

impl Shore {
    /// The world's coast; `close` (north, south, west, east degrees) also as
    /// finely as the data has it, for a game played in one part of the world.
    pub fn new(gpu: &Gpu, close: Option<[f64; 4]>) -> Shore {
        let world = Cells::WORLD;
        let near = distances(&world, earth::world_covers(), NEAR_KM);
        let (fine, size, bounds) = match close {
            Some(b) => {
                let c = Cells::over(b, 7000);
                let d = distances(&c, &c.covers(), FINE_KM);
                (d, [c.w as u32, c.h as u32], c.bounds())
            }
            None => (vec![0], [1, 1], [0.0; 4]),
        };
        let r8 = wgpu::TextureFormat::R8Unorm;
        let r16 = wgpu::TextureFormat::R16Float;
        let [hw, hh] = earth::HEIGHTS;
        let metres: Vec<f32> = heights().iter().map(|h| f32::from(*h)).collect();
        let (far, far_size) = far_from_land();
        let pictures = [
            gpu.upload("coast", [world.w as u32, world.h as u32], r8, &near),
            gpu.upload("close coast", size, r8, &fine),
            gpu.upload("heights", [hw as u32, hh as u32], r16, &halves(&metres)),
            gpu.upload("far from land", far_size, r16, &halves(&far)),
        ]
        .map(|t| t.create_view(&Default::default()));
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let picture = |i| gfx::texture_entry(i, vf, wgpu::TextureViewDimension::D2);
        let filter = wgpu::SamplerBindingType::Filtering;
        let layout = gpu::post::layout(
            &gpu.device,
            "shore",
            &[
                gfx::uniform_entry(0, vf, false, 16),
                picture(1),
                picture(2),
                picture(3),
                picture(4),
                gfx::sampler_entry(5, vf, filter),
            ],
        );
        let bounds = gpu.buffer(
            "shore",
            wgpu::BufferUsages::UNIFORM,
            bytemuck::cast_slice(&bounds.map(|v| v as f32)),
            16,
        );
        let sampler = gfx::linear_sampler(gpu, true);
        let [near, fine, metres, far] = &pictures;
        let group = gpu::post::bind(
            &gpu.device,
            "shore",
            &layout,
            &[
                bounds.as_entire_binding(),
                wgpu::BindingResource::TextureView(near),
                wgpu::BindingResource::TextureView(fine),
                wgpu::BindingResource::TextureView(metres),
                wgpu::BindingResource::TextureView(far),
                wgpu::BindingResource::Sampler(&sampler),
            ],
        );
        Shore { layout, group }
    }
}

/// Each cell's distance to the coast as 0..255 over -`most`..`most` km, land
/// above 127.
fn distances(c: &Cells, covers: &[u8], most: f32) -> Vec<u8> {
    let km = 111.2 / UNITS as f32;
    let step = c.step as f32;
    let mut near = vec![most * most; c.w * c.h];
    let e = earth::earth();
    let across = 360 * UNITS;
    for path in e.land.iter().chain(&e.lakes) {
        let ring: &Path = path;
        let next = ring.0.iter().cycle().skip(1);
        for (a, b) in ring.0.iter().zip(next) {
            // The rings' cuts at 180 degrees and at the pole are no coast.
            let cut = |v: i32, at: i32, w: i32| v.abs() >= at && v == w;
            if cut(a[0], 180 * UNITS - 2, b[0]) || cut(a[1], 90 * UNITS - 2, b[1]) {
                continue;
            }
            let mid = f64::from(a[1] + b[1]) * 0.5 / f64::from(UNITS);
            let kx = (mid.to_radians().cos() as f32).max(0.05);
            let (rx, ry) = (most / (km * kx), most / km);
            // (Both sides of 180 degrees see it.)
            for shift in [-across, 0, across] {
                let [x0, y0] = [a[0] + shift - c.west, c.north - a[1]].map(|v| v as f32);
                let [x1, y1] = [b[0] + shift - c.west, c.north - b[1]].map(|v| v as f32);
                let span = |lo: f32, hi: f32, r: f32, n: usize| {
                    let from = ((lo - r) / step - 0.5).ceil().max(0.0) as usize;
                    let to = ((hi + r) / step - 0.5).floor().min(n as f32 - 1.0);
                    from..(to + 1.0).max(0.0) as usize
                };
                let cols = span(x0.min(x1), x0.max(x1), rx, c.w);
                if cols.is_empty() {
                    continue;
                }
                let (dx, dy) = ((x1 - x0) * kx * km, (y1 - y0) * km);
                let long = (dx * dx + dy * dy).max(1e-9);
                for row in span(y0.min(y1), y0.max(y1), ry, c.h) {
                    let y = ((row as f32 + 0.5) * step - y0) * km;
                    let Some(cells) = near.get_mut(row * c.w..(row + 1) * c.w) else {
                        continue;
                    };
                    for (col, d) in cells.iter_mut().enumerate().take(cols.end).skip(cols.start) {
                        let x = ((col as f32 + 0.5) * step - x0) * kx * km;
                        let t = ((x * dx + y * dy) / long).clamp(0.0, 1.0);
                        let (ex, ey) = (x - dx * t, y - dy * t);
                        *d = d.min(ex * ex + ey * ey);
                    }
                }
            }
        }
    }
    near.iter()
        .zip(covers)
        .map(|(d, cover)| {
            let d = d.sqrt() / most * 127.0;
            let land = *cover == Cover::Land as u8;
            (if land { 128.0 + d } else { 127.0 - d }) as u8
        })
        .collect()
}

/// Kilometres from land (0 on it) in 1800 x 900 cells of the world, for what
/// fades out to sea: two sweeps, a few per cent off.
fn far_from_land() -> (Vec<f32>, [u32; 2]) {
    let (c, k) = (Cells::WORLD, 4);
    let (w, h) = (c.w / k, c.h / k);
    let covers = earth::world_covers();
    let mut km: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w * k + k / 2, i / w * k + k / 2);
            let land = covers.get(y * c.w + x) == Some(&(Cover::Land as u8));
            if land { 0.0 } else { 1e4 }
        })
        .collect();
    let down = 111.2 * 180.0 / h as f32;
    let mut relax = |x: usize, y: usize, from: [(isize, isize); 4]| {
        let lat = 90.0 - (y as f32 + 0.5) * 180.0 / h as f32;
        let along = down * lat.to_radians().cos().max(0.02);
        let mut best = km.get(y * w + x).copied().unwrap_or(0.0);
        for (dx, dy) in from {
            let Some(oy) = y.checked_add_signed(dy).filter(|v| *v < h) else {
                continue;
            };
            let ox = (x + w).wrapping_add_signed(dx) % w;
            let step = (dx as f32 * along).hypot(dy as f32 * down);
            best = best.min(km.get(oy * w + ox).copied().unwrap_or(0.0) + step);
        }
        if let Some(v) = km.get_mut(y * w + x) {
            *v = best;
        }
    };
    // (Along each row twice, so that it goes round the world.)
    for y in 0..h {
        for x in 0..2 * w {
            relax(x % w, y, [(-1, 0), (0, -1), (-1, -1), (1, -1)]);
        }
    }
    for y in (0..h).rev() {
        for x in (0..2 * w).rev() {
            relax(x % w, y, [(1, 0), (0, 1), (-1, 1), (1, 1)]);
        }
    }
    (km, [w as u32, h as u32])
}

/// Where the coast is, in WGSL: `package::board::shore`.
const SHORE: &str = r"
import package::engine::math::sat;
import package::engine::geo::{grid_uv};

@group(2) @binding(0) var<uniform> CLOSE: vec4<f32>;
@group(2) @binding(1) var near_t: texture_2d<f32>;
@group(2) @binding(2) var fine_t: texture_2d<f32>;
@group(2) @binding(3) var metres_t: texture_2d<f32>;
@group(2) @binding(4) var far_t: texture_2d<f32>;
@group(2) @binding(5) var shore_s: sampler;

const WORLD: vec4<f32> = vec4<f32>(90.0, -90.0, -180.0, 180.0);

// Kilometres on the ground in a pixel here. (Ask before any discard.)
fn km_per_px(g: vec3<f32>) -> f32 {
    return max(length(vec2<f32>(length(dpdx(g)), length(dpdy(g)))) * 0.7071 * 6371.0, 1e-4);
}

// Kilometres to the coast, land positive, no further than 30.
fn coast_km(g: vec3<f32>) -> f32 {
    let far = (textureSampleLevel(near_t, shore_s, grid_uv(g, WORLD), 0.0).r - 0.5) * 60.0;
    if (CLOSE.x <= CLOSE.y) { return far; }
    let uv = grid_uv(g, CLOSE);
    if (any(uv < vec2<f32>(0.001)) || any(uv > vec2<f32>(0.999))) { return far; }
    let d = (textureSampleLevel(fine_t, shore_s, uv, 0.0).r - 0.5) * 20.0;
    return mix(d, far, smoothstep(8.0, 9.5, abs(d)));
}

// How much of a pixel is land.
fn land(g: vec3<f32>, km_px: f32) -> f32 {
    return sat(coast_km(g) / km_px + 0.5);
}

// Kilometres out from land over the open sea.
fn far_km(g: vec3<f32>) -> f32 {
    return textureSampleLevel(far_t, shore_s, grid_uv(g, WORLD), 0.0).r;
}

fn metres(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(metres_t, shore_s, uv, 0.0).r;
}

// A smooth surface through the cells of `t` (a cubic B-spline by four reads).
fn smooth_at(t: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    let n = vec2<f32>(textureDimensions(t));
    let p = uv * n - 0.5;
    let i = floor(p);
    let f = p - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let a = w0 + w1;
    let b = w2 + w3;
    let lo = (i - 0.5 + w1 / a) / n;
    let hi = (i + 1.5 + w3 / b) / n;
    return (textureSampleLevel(t, shore_s, lo, 0.0) * a.x + textureSampleLevel(t, shore_s, vec2<f32>(hi.x, lo.y), 0.0) * b.x) * a.y
         + (textureSampleLevel(t, shore_s, vec2<f32>(lo.x, hi.y), 0.0) * a.x + textureSampleLevel(t, shore_s, hi, 0.0) * b.x) * b.y;
}
";

/// The kit's shader modules, for a layer of a game's own: beside the
/// engine's there is `package::board::shore` (`land(g, km_per_px(g))` and
/// more), read through [`Shore`]'s bind group 2.
pub fn shaders() -> Shaders {
    geo::shaders().with("board::shore", SHORE)
}

const BASE: &str = r"
import package::engine::math::sat;
import package::engine::noise::fbm;
import package::engine::view::{eng, ray};
import package::engine::geo::{DEG, EARTH_M, GEO, Surf, geo_lat, geo_lon, geo_sun, grid_uv, surface};
import package::board::shore::{WORLD, coast_km, far_km, km_per_px, metres, metres_t, smooth_at};

struct Style {
    back: vec4<f32>,
    // Each colour's fourth is a number of its own: see Base::uniform.
    shore: vec4<f32>,
    shelf: vec4<f32>,
    deep: vec4<f32>,
    lake: vec4<f32>,
    low: vec4<f32>,
    hill: vec4<f32>,
    high: vec4<f32>,
    snow: vec4<f32>,
    coast: vec4<f32>,
    air: vec4<f32>,
};
@group(3) @binding(0) var<uniform> S: Style;

struct Full { @builtin(position) pos: vec4<f32>, @location(0) at: vec2<f32> };

@vertex fn vs_back(@builtin(vertex_index) i: u32) -> Full {
    var o: Full;
    o.at = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    o.pos = vec4<f32>(o.at, 0.0, 1.0);
    return o;
}

// What is round the map; round the globe, its air.
@fragment fn fs_back(in: Full) -> @location(0) vec4<f32> {
    let closest = length(cross(eng.eye.xyz, ray(in.at)));
    let glow = exp(-max(closest - 1.0, 0.0) * 45.0) * step(1.0, closest) * GEO.proj.w * S.air.w;
    return vec4<f32>(S.back.rgb + S.air.rgb * glow * 0.6, 1.0);
}

@vertex fn vs_base(@builtin(vertex_index) vi: u32) -> Surf { return surface(vi, 0.0); }

@fragment fn fs_base(in: Surf) -> @location(0) vec4<f32> {
    let kpp = km_per_px(in.g);
    if (in.valid < 0.0) { discard; }
    let g = normalize(in.g);
    let uv = grid_uv(g, WORLD);
    let lat = geo_lat(g);
    let coast = coast_km(g);
    let dry = sat(coast / kpp + 0.5);
    let h = smooth_at(metres_t, uv).r;

    // Slopes, over a cell or a pixel, whichever is wider, lit from the north-west.
    let cell = max(9.8, kpp);
    let across = cell / (111.2 * 360.0 * max(cos(lat), 0.05));
    let down = cell / (111.2 * 180.0);
    let east = smooth_at(metres_t, uv + vec2<f32>(across, 0.0)).r - smooth_at(metres_t, uv - vec2<f32>(across, 0.0)).r;
    let north = smooth_at(metres_t, uv - vec2<f32>(0.0, down)).r - smooth_at(metres_t, uv + vec2<f32>(0.0, down)).r;
    // (From afar only the great ranges are steep: they are raised.)
    let steep = vec2<f32>(east, north) / (cell * 2000.0) * 14.0 * pow(cell / 9.8, 0.5);
    let n = normalize(vec3<f32>(-steep, 1.0));
    let light = normalize(vec3<f32>(-0.62, 0.62, 0.62));
    // (By the poles the grid's cells are slivers and its slopes are none.)
    let shade = (dot(n, light) - light.z) * S.high.w * (1.0 - smoothstep(1.36, 1.46, abs(lat)));

    let grain = (fbm(g * 90.0, 4) * 0.6 + fbm(g * 700.0, 3) * 0.4 * (1.0 - smoothstep(2.0, 8.0, kpp))) * S.snow.w;

    // The sea.
    let depth = max(-h, 0.0);
    var sea = mix(S.shelf.rgb, S.deep.rgb, sat(sqrt(depth / 6000.0) * 1.1 - 0.1));
    let out = far_km(g);
    sea = mix(S.shore.rgb, sea, smoothstep(0.0, 90.0, out));
    sea = sea * (1.0 + clamp(shade, -0.5, 0.5) * 0.35 + grain * 0.10);
    let lines = S.shelf.w;
    if (lines > 0.0) {
        // Drawn closer by the coast, dying away; as far apart on the screen at any height.
        let apart = max(kpp * 7.0, 6.0);
        var off = -coast;
        if (off > 22.0) { off = max(out, 22.0); }
        let k = sqrt(max(off, 0.0) / apart) * 2.0;
        let w = max(fwidth(k), 1e-4);
        let d = abs(fract(k + 0.5) - 0.5) / w;
        let fade = exp(-off / (apart * 5.0)) * step(0.5, k) * (1.0 - sat(w * 1.6 - 0.4));
        sea = mix(sea, S.coast.rgb, (1.0 - smoothstep(0.2, 1.1, d)) * fade * lines);
    }
    let inland = smoothstep(-3.0, 4.0, h - 2.0) * step(-28.0, coast) * step(out, 8.0);
    sea = mix(sea, S.lake.rgb, inland * 0.6);

    // The land.
    var ground = mix(S.low.rgb, S.hill.rgb, smoothstep(60.0, 900.0, h + grain * 260.0));
    ground = mix(ground, S.high.rgb, smoothstep(700.0, 3000.0, h + grain * 500.0));
    // (The snow line: 5 km at the equator, 3 in the Alps, 1 at 65 degrees, the sea by the pole.)
    let line = 5200.0 * (1.0 - smoothstep(0.35, 1.45, abs(lat))) - 60.0;
    ground = mix(ground, S.snow.rgb, smoothstep(line - 250.0, line + 700.0, h + grain * 600.0) * 0.85);
    let dark = max(-shade, 0.0);
    let bright = max(shade, 0.0);
    ground = ground * exp(-dark * 1.7) * (1.0 + bright * 0.55) * (1.0 + grain * 0.16);

    var c = mix(sea, ground, dry);
    // The coast's own line, thinner from afar.
    let wide = S.shore.w * GEO.view.y * mix(1.0, 0.55, smoothstep(6.0, 22.0, kpp));
    let edge = 1.0 - smoothstep(wide * 0.5 - 0.5, wide * 0.5 + 0.7, abs(coast) / kpp);
    c = mix(c, S.coast.rgb, edge * min(wide, 1.0) * 0.9);

    if (S.lake.w > 0.0) {
        let at = vec2<f32>(lat, geo_lon(g)) / DEG / S.lake.w;
        // (Longitude jumps at 180: there its width is latitude's.)
        var w = max(fwidth(at), vec2<f32>(1e-5));
        if (w.y > 0.5) { w.y = w.x; }
        let d = abs(fract(at + 0.5) - 0.5) / w;
        let polar = step(abs(lat), 1.5);
        let ink = max(1.0 - smoothstep(0.0, 1.0, d.x), (1.0 - smoothstep(0.0, 1.0, d.y)) * polar);
        c = mix(c, S.coast.rgb, ink * S.low.w);
    }

    // Night, and the air at the globe's edge.
    let sun = geo_sun(g);
    let shadow = smoothstep(0.08, -0.16, sun) * S.hill.w;
    c = mix(c, c * vec3<f32>(0.10, 0.14, 0.26), shadow);
    c = c + vec3<f32>(0.35, 0.13, 0.03) * exp(-pow(sun / 0.07, 2.0)) * S.hill.w * 0.25;
    let edge_on = 1.0 - sat(dot(in.up, normalize(eng.eye.xyz - in.up)));
    c = mix(c, S.air.rgb, pow(edge_on, 5.0) * GEO.proj.w * S.air.w * (1.0 - shadow * 0.8));
    return vec4<f32>(c, 1.0);
}
";

/// The ground, as a layer. [`crate::run`] adds it as `"base"`.
pub struct Base {
    pub style: Style,
    back: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    shore: Arc<Shore>,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    cells: cells::Cells,
}

const COLOURS: usize = 11;

impl Base {
    pub fn new(gpu: &Gpu, geo: &GeoGpu, shore: Arc<Shore>, style: Style) -> Base {
        let size = (COLOURS * 16) as u64;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let own = gpu::post::layout(
            &gpu.device,
            "ground",
            &[gfx::uniform_entry(0, vf, false, size)],
        );
        let uniform = gpu.empty("ground", wgpu::BufferUsages::UNIFORM, size);
        let group = gpu::post::bind(&gpu.device, "ground", &own, &[uniform.as_entire_binding()]);
        let pl = geo.pipeline_layout(gpu, "ground", &[&shore.layout, &own]);
        let module = shaders().with("base", BASE).module(gpu, "base");
        let ground = gpu.pipeline(PipeDesc {
            depth: geo::depth(true),
            ..PipeDesc::scene(gpu, "ground", &pl, &module, "vs_base", "fs_base")
        });
        let back = gpu.pipeline(PipeDesc::scene(
            gpu,
            "round the map",
            &pl,
            &module,
            "vs_back",
            "fs_back",
        ));
        Base {
            style,
            back,
            ground,
            shore,
            uniform,
            group,
            cells: cells::Cells::all((0, 0)),
        }
    }

    fn uniform(&self) -> [[f32; 4]; COLOURS] {
        let s = &self.style;
        [
            shown(s.back, 0.0),
            shown(s.shore, s.coast_px),
            shown(s.shelf, s.waterlines),
            shown(s.deep, 0.0),
            shown(s.lake, s.grid),
            shown(s.low, s.grid_ink),
            shown(s.hill, s.night),
            shown(s.high, s.relief),
            shown(s.snow, s.grain),
            shown(s.coast, 0.0),
            shown(s.air, s.air_glow),
        ]
    }
}

impl GeoLayer for Base {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.cells = cx.cells;
        let u = self.uniform();
        cx.gpu
            .queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(2, &self.shore.group, &[]);
        pass.set_bind_group(3, &self.group, &[]);
        pass.set_pipeline(&self.back);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.ground);
        pass.draw(0..self.cells.count() * 6, 0..1);
        gfx::count_draws(2);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_shader_is_valid() {
        engine::shader::validate(&shaders().with("base", BASE), &["base"]).unwrap();
    }

    #[test]
    fn distances_change_sign_at_the_coast_and_are_true() {
        let c = Cells::over([51.5, 50.5, 0.0, 3.0], 4096);
        let d = distances(&c, &c.covers(), 10.0);
        let km = |lat: f64, lon: f64| {
            let x = (lon / 3.0 * c.w as f64) as usize;
            let y = ((51.5 - lat) * c.h as f64) as usize;
            (f32::from(d[y * c.w + x]) - 127.5) / 127.0 * 10.0
        };
        assert!(km(51.0, 0.5) > 9.0, "Kent");
        assert!(km(50.6, 1.0) < -9.0, "the Channel");
        // Across Dover it falls by no more than a cell's 1.1 km from cell to cell.
        let line: Vec<f32> = (0..60)
            .map(|i| km(51.2 - f64::from(i) * 0.005, 1.25))
            .collect();
        for w in line.windows(2) {
            assert!((w[0] - w[1]).abs() < 1.25, "{w:?}");
        }
    }

    #[test]
    fn the_open_sea_is_far_from_land() {
        let (km, [w, h]) = far_from_land();
        let at = |lat: f64, lon: f64| {
            let x = ((lon + 180.0) / 360.0 * f64::from(w)) as usize;
            let y = ((90.0 - lat) / 180.0 * f64::from(h)) as usize;
            km[y * w as usize + x]
        };
        assert_eq!(at(48.0, 2.0), 0.0);
        let nemo = at(-48.9, -123.4);
        assert!((2300.0..3200.0).contains(&nemo), "{nemo} km at Point Nemo");
    }
}
