// The weather's settings and data (group 1), shared by the globe, the
// wind particles and their compute pass: the GFS sky and winds through
// the week, the LIS/OTD lightning climatology, the imagery and a tiling
// noise texture for cloud detail.

import package::engine::math::{PI, TAU};

struct Wx {
    // Exposure, night lights, cloud gain, atmosphere.
    look: vec4<f32>,
    // Sky layer a, layer b, their blend, cloud height exaggeration.
    sky: vec4<f32>,
    // Rain radar, isobars, lightning, the Earth dimmed (for the winds).
    show: vec4<f32>,
    // Ian: latitude, longitude (degrees), radius of maximum wind (km),
    // maximum wind (kt).
    storm: vec4<f32>,
    // Ian shown 0..1, eye radius (km), the spin's clock (s), volumetric
    // march (0 or 1).
    storm2: vec4<f32>,
    // Wind layer a, layer b, blend, level (0 the jet at 250 hPa, 1 at 10 m).
    wind: vec4<f32>,
    // Step (s), real seconds a demo second, particle brightness, particles shown.
    part: vec4<f32>,
    // Lightning speed-up (real seconds a demo second), flash gain, the
    // clock (s), track shown up to (hours since 23 Sep).
    flash: vec4<f32>,
    // The best track: lat, lon, wind (kt), hours since 23 Sep 00 UTC.
    track: array<vec4<f32>, 48>,
};

@group(1) @binding(0) var<uniform> W: Wx;
@group(1) @binding(1) var sky_tex: texture_2d_array<f32>;
@group(1) @binding(2) var wind_tex: texture_2d_array<f32>;
@group(1) @binding(3) var flash_tex: texture_2d<f32>;
@group(1) @binding(4) var day_tex: texture_2d<f32>;
@group(1) @binding(5) var night_tex: texture_2d<f32>;
@group(1) @binding(6) var noise_tex: texture_2d<f32>;
@group(1) @binding(7) var smp: sampler;

const EARTH_KM: f32 = 6371.0;

// Latitude and longitude (radians) of a unit vector on the globe.
fn latlon(n: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(asin(clamp(n.y, -1.0, 1.0)), atan2(n.x, n.z));
}

fn unit(lat: f32, lon: f32) -> vec3<f32> {
    return vec3<f32>(cos(lat) * sin(lon), sin(lat), cos(lat) * cos(lon));
}

// The GFS grid's texture coordinates: 720 columns from 0 E, 361 rows
// from 90 N (texel centres on the grid points).
fn gfs_uv(ll: vec2<f32>) -> vec2<f32> {
    let lon = fract(ll.y / TAU + 1.0);
    let row = (0.5 - ll.x / PI) * 360.0;
    return vec2<f32>(lon + 0.5 / 720.0, (row + 0.5) / 361.0);
}

// Cloud, rain (mm/h) and sea-level pressure (hPa) now.
fn sky_at(ll: vec2<f32>) -> vec3<f32> {
    let uv = gfs_uv(ll);
    let a = textureSampleLevel(sky_tex, smp, uv, i32(W.sky.x), 0.0).rgb;
    let b = textureSampleLevel(sky_tex, smp, uv, i32(W.sky.y), 0.0).rgb;
    // Pressure is kept as hPa above 1000 (for half-float precision).
    return mix(a, b, W.sky.z) + vec3<f32>(0.0, 0.0, 1000.0);
}

// The wind now (m/s east, north) at the level shown.
fn wind_at(ll: vec2<f32>) -> vec2<f32> {
    let uv = gfs_uv(ll);
    let a = textureSampleLevel(wind_tex, smp, uv, i32(W.wind.x), 0.0);
    let b = textureSampleLevel(wind_tex, smp, uv, i32(W.wind.y), 0.0);
    let w = mix(a, b, W.wind.z);
    return select(w.xy, w.zw, W.wind.w > 0.5);
}

// Tiling noise 0..1 (four seeds in the four channels) at `p`, one tile
// spanning `unit` of the world where a pixel spans `px`: the mip level
// that keeps it from sparkling.
fn tnoise(p: vec2<f32>, unit: f32, px: f32) -> vec4<f32> {
    let lod = log2(max(px * 256.0 / max(unit, 1e-6), 1.0));
    // Once a tile spans only a few dozen pixels its repeats would show:
    // fade to the mean instead.
    let fade = smoothstep(1.5, 3.5, lod);
    return mix(textureSampleLevel(noise_tex, smp, p, lod), vec4<f32>(0.5), fade);
}
