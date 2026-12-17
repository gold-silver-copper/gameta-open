// Clouds close to a local camera: a stack of sheets between each place's
// cloud base and top (the fed field), each cut into cumulus by a tileable
// 3D noise where there is cover, lit by the sunlight left after the cloud
// towards the Sun, and skylight; hazed with distance. Placed relative to
// the eye like the terrain (exact east-north-up offsets from a centre
// under the camera); the noise lives in geographic metres, so the clouds
// hold still while the camera moves.

import package::engine::math::{PI, sat};
import package::engine::geo::{GEO, EARTH_M, DEG, geo_dir, grid_in, grid_uv};
import package::engine::atmos::{atmos_haze, atmos_skylight, atmos_sunlight};

struct Clouds {
    to_geo: mat4x4<f32>,
    // The centre under the eye relative to it (world), its latitude.
    centre: vec4<f32>,
    // East, north, up there (world); longitude; unused; cos(latitude).
    east: vec4<f32>,
    north: vec4<f32>,
    up: vec4<f32>,
    // The eye from the Earth's centre (geographic m), its height (m).
    eye: vec4<f32>,
    sun: vec4<f32>,
    // Cells across, half the width (m), growth, sheets.
    grid: vec4<f32>,
    // Opacity, exposure, fog inside a cloud, the default base (m).
    look: vec4<f32>,
    bounds: vec4<f32>,
    // Heights given (1) or not.
    field: vec4<f32>,
    drift: vec4<f32>,
};

@group(2) @binding(0) var<uniform> C: Clouds;
@group(2) @binding(1) var noise: texture_3d<f32>;
@group(2) @binding(2) var field: texture_2d<f32>;
@group(2) @binding(3) var smp: sampler;

const SHAPE_M: f32 = 5500.0;
const DETAIL_M: f32 = 900.0;
// Extinction of the densest cloud, per metre.
const SIGMA: f32 = 0.03;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    // From the eye (geographic m).
    @location(0) p: vec3<f32>,
    // Cover, base, top (m), the sheet's height in the deck (0..1).
    @location(1) deck: vec4<f32>,
};

fn spread(u: f32) -> f32 {
    let a = C.grid.z;
    return sign(u) * C.grid.y * (exp(a * abs(u)) - 1.0) / (exp(a) - 1.0);
}

// Cover, base and top (m) at geographic direction `g`.
fn deck_at(g: vec3<f32>) -> vec3<f32> {
    let uv = grid_uv(g, C.bounds);
    let f = textureSampleLevel(field, smp, uv, 0.0);
    let cover = sat(f.x) * grid_in(uv);
    if (C.field.x > 0.5) {
        return vec3<f32>(cover, f.y * 10000.0, max(f.z * 10000.0, f.y * 10000.0 + 50.0));
    }
    let base = C.look.w;
    return vec3<f32>(cover, base, base + 400.0 + 3000.0 * pow(cover, 1.5));
}

@vertex
fn vs_clouds(@builtin(vertex_index) vi: u32, @builtin(instance_index) slice: u32) -> VOut {
    let n = u32(C.grid.x);
    let quad = vi / 6u;
    let corner = vi % 6u;
    let gx = quad % n + ((22u >> corner) & 1u);
    let gy = quad / n + ((52u >> corner) & 1u);
    let east = spread(f32(gx) / f32(n) * 2.0 - 1.0);
    let north = spread(f32(gy) / f32(n) * 2.0 - 1.0);
    let lat0 = C.centre.w;
    let dlat = north / EARTH_M;
    let dlon = east / (EARTH_M * C.up.w);
    let lat = clamp(lat0 + dlat, -1.55, 1.55);
    let d = deck_at(geo_dir(lat, C.east.w + dlon));
    let k01 = (f32(slice) + 0.5) / C.grid.w;
    let h = mix(d.y, d.z, k01);
    let sl = sin(dlon * 0.5);
    let sa = sin(dlat * 0.5);
    let cl = cos(lat);
    let x = cl * sin(dlon);
    let y = sin(dlat) + cl * sin(lat0) * 2.0 * sl * sl;
    let z = -2.0 * sa * sa - cl * cos(lat0) * 2.0 * sl * sl;
    let k = h / EARTH_M;
    let o = vec3<f32>(x, y, z) * (1.0 + k) + vec3<f32>(0.0, 0.0, k);
    let rel = C.centre.xyz + C.east.xyz * o.x + C.north.xyz * o.y + C.up.xyz * o.z;
    var out: VOut;
    out.clip = GEO.rel_vp * vec4<f32>(rel, 1.0);
    // No cover round a vertex: the sheet folds away there.
    out.p = (C.to_geo * vec4<f32>(rel * EARTH_M, 0.0)).xyz;
    out.deck = vec4<f32>(d, k01);
    return out;
}

// The cloud's density (0..1) at `p` (geographic m from the Earth's
// centre, drifted), `k01` up the deck of `cover`.
fn density(p: vec3<f32>, k01: f32, cover: f32) -> f32 {
    let n = textureSampleLevel(noise, smp, p / SHAPE_M, 0.0);
    // Flat bases, rounded tops: higher up only the lumps' cores reach.
    let bottom = smoothstep(0.0, 0.1, k01);
    let top = 1.0 - smoothstep(0.35, 1.0, k01) * (1.0 - n.z * 0.6);
    let shape = sat((n.x * top - (1.0 - cover) * 0.9) / max(cover * 0.5, 0.06)) * bottom;
    if (shape <= 0.0) { return 0.0; }
    let detail = textureSampleLevel(noise, smp, p / DETAIL_M, 0.0).y;
    return sat(shape - (1.0 - shape * 0.7) * detail * 0.7);
}

fn hg(c: f32, g: f32) -> f32 {
    return (1.0 - g * g) / (4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * c, 1e-4), 1.5));
}

@fragment
fn fs_clouds(in: VOut) -> @location(0) vec4<f32> {
    let cover = in.deck.x;
    if (cover < 0.02) { discard; }
    let world = C.eye.xyz + in.p;
    let p = world + C.drift.xyz;
    let k01 = in.deck.w;
    let d = density(p, k01, cover);
    if (d < 0.004) { discard; }
    let dist = length(in.p);
    let v = in.p / max(dist, 1e-3);
    let up = normalize(world);
    let thick = max(in.deck.z - in.deck.y, 50.0);
    // The path through this sheet's share of the deck along the view.
    let path = min(thick / C.grid.w / max(abs(dot(v, up)), 0.08), 2500.0);
    // Close to the eye a sheet fades (no wall of it flat across the view).
    let near = smoothstep(thick / C.grid.w * 0.5, thick / C.grid.w * 3.0, dist);
    let alpha = (1.0 - exp(-d * SIGMA * path)) * near;
    // Towards the Sun: the cloud in the way, from two samples.
    let sun = C.sun.xyz;
    let su = dot(sun, up);
    var od = 0.0;
    for (var i = 1; i <= 2; i = i + 1) {
        let s = f32(i * i) * 180.0;
        let ks = k01 + su * s / thick;
        if (ks < 1.0) {
            od += density(p + sun * s, sat(ks), cover) * s * 0.6;
        }
    }
    let through = exp(-od * SIGMA);
    // Light scattered more than once: the cloud's own glow, brighter
    // where it is thin (powder at the edges, against the Sun).
    let powder = 1.0 - exp(-d * 4.0);
    let c = dot(v, sun);
    let phase = mix(hg(c, 0.65), hg(c, -0.15), 0.4) * 4.0 * PI;
    let eye_up = normalize(C.eye.xyz);
    let sunlight = atmos_sunlight(eye_up, sun, in.deck.y) * 1.3;
    let sky = atmos_skylight(eye_up, sun, in.deck.y) * (0.3 + 0.9 * k01);
    let lit = sunlight * (through * phase * mix(0.6, 1.0, powder) + 0.12 * through) + sky * 1.4;
    let col = atmos_haze(lit * 0.92 * C.look.y, dist, v, eye_up, sun, C.eye.w);
    let a = alpha * C.look.x;
    return vec4<f32>(col * a, a);
}

struct FOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_fog(@builtin(vertex_index) vi: u32) -> FOut {
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    var o: FOut;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    return o;
}

// Inside a cloud: everything greys out into it.
@fragment
fn fs_fog(in: FOut) -> @location(0) vec4<f32> {
    let eye_up = normalize(C.eye.xyz);
    let sun = C.sun.xyz;
    let c = atmos_skylight(eye_up, sun, C.eye.w) * 1.6 + atmos_sunlight(eye_up, sun, C.eye.w) * 0.35;
    let a = C.look.z * C.look.x;
    return vec4<f32>(c * C.look.y * a, a);
}
