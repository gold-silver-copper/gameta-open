// Shared by the scene shaders: ABYSS's own uniforms and textures (group
// 1; the engine's view is group 0), rays, depth, caustics and the optics
// of sea water.

import package::engine::math::{TAU, sat};
import package::engine::hash::hash21;
import package::engine::view::eng;

const N_SWARM: u32 = 32768u;
const N_SNOW: u32 = 24000u;

// What a shot sets beside the engine's camera, clock and sun.
struct Params {
    hits: vec4<f32>,     // depth below the surface (m), unused, kick, snare
    pulse: vec4<f32>,    // crash, lead, seconds since the sonar ping, pluck
    scene: vec4<f32>,    // seconds into the scene, progress, act, swarm mode
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
    site: vec4<f32>,     // layer, km per pixel, origin pixel x, y
    site2: vec4<f32>,    // vertical exaggeration, scene units per metre, unused x2
    layers: vec4<f32>,   // snow, swarm, argo, logo
    hud: vec4<f32>,      // amount, depth (m)
    e: vec4<f32>,        // a guest: position, amount
    f: vec4<f32>,        // its heading, phase
    g: vec4<f32>,        // chart brightness between pings, distance fog
    notes: array<vec4<f32>, 4>, // the melody: (seconds ago, MIDI) pairs
};

@group(1) @binding(0) var<uniform> P: Params;
@group(1) @binding(1) var site_tex: texture_2d_array<f32>;
@group(1) @binding(2) var world_tex: texture_2d<f32>;
@group(1) @binding(3) var sst_tex: texture_2d<f32>;
@group(1) @binding(4) var lin: sampler;
@group(1) @binding(5) var wrap: sampler;

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

struct SceneOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// The full-screen triangle's corner `vi`.
fn full(vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.ndc = vec2<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0);
    return o;
}

// The view's width over its height.
fn aspect() -> f32 {
    return eng.viewport.x * eng.viewport.w;
}

// The lens's focal length in clip units (1 / tan of half the fov).
fn focal() -> f32 {
    return 1.0 / tan(eng.lens.z * 0.5);
}

fn ray_dir(ndc: vec2<f32>) -> vec3<f32> {
    let a = eng.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let b = eng.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(b.xyz / b.w - a.xyz / a.w);
}

// The depth buffer value of a world point (eng.lens.w is nothing hit).
fn depth_of(p: vec3<f32>) -> f32 {
    let c = eng.view_proj * vec4<f32>(p, 1.0);
    return clamp(c.z / c.w, 0.0, 1.0);
}

fn scene_out(c: vec3<f32>, depth: f32) -> SceneOut {
    var o: SceneOut;
    o.colour = vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
    o.depth = depth;
    return o;
}

// ---------------------------------------------------------------- noise

// A 2D Voronoi edge field (for caustics): distance to the nearest cell
// edge, cells moving with time.
fn voronoi_edge(p: vec2<f32>, t: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var d1 = 8.0;
    var d2 = 8.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let g = vec2<f32>(f32(x), f32(y));
            let h = vec2<f32>(hash21(i + g), hash21(i + g + 17.3));
            let o = 0.5 + 0.5 * sin(t + TAU * h);
            let d = length(g + o - f);
            if (d < d1) { d2 = d1; d1 = d; } else if (d < d2) { d2 = d; }
        }
    }
    return d2 - d1;
}

// Sunlight focused by the waves onto a surface at `p.xz`, `depth` metres
// under the water: two layers of moving cells, sharp where shallow.
fn caustics(xz: vec2<f32>, depth: f32, t: f32) -> f32 {
    let s = 0.55;
    let a = voronoi_edge(xz * s, t * 1.1);
    let b = voronoi_edge(xz * s * 1.37 + vec2<f32>(5.2, 1.3), t * 0.83 + 2.0);
    let sharp = mix(30.0, 6.0, sat(depth / 40.0));
    return exp(-a * sharp) + exp(-b * sharp) * 0.7;
}

// ---------------------------------------------------------------- water

// Pure sea water's attenuation per metre for red, green and blue light
// (absorption after Pope & Fry 1997, plus a little scattering): red is
// gone in the first ten metres, blue reaches hundreds.
const ATTEN: vec3<f32> = vec3<f32>(0.36, 0.07, 0.022);

// What is left of white sunlight after `m` metres of water.
fn transmit(m: f32) -> vec3<f32> {
    return exp(-ATTEN * max(m, 0.0));
}

// The colour of the water itself seen along a ray `dist` metres long at
// `depth` metres: in-scattered daylight that has come down from the
// surface, fading with depth.
fn water_glow(depth: f32) -> vec3<f32> {
    let down = transmit(depth * 0.7);
    return vec3<f32>(0.0, 0.16, 0.30) * down * 1.4 + vec3<f32>(0.0, 0.0015, 0.004);
}

fn fog_water(c: vec3<f32>, dist: f32, depth: f32) -> vec3<f32> {
    let tr = exp(-ATTEN * dist * 1.2 - 0.012 * dist);
    return c * tr + water_glow(depth) * (vec3<f32>(1.0) - tr);
}
