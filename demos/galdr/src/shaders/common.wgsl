// What the tracer and its scenes share: the frame's uniform, the baked
// stave layers, random numbers, noise and the distance primitives.

import package::engine::math::{sat, PI, TAU};

struct U {
    // The camera: eye (w: tan of half the vertical fov), forward (w: aspect),
    // right, up; then the previous frame's, for the reprojection.
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    peye: vec4<f32>,
    pfwd: vec4<f32>,
    pright: vec4<f32>,
    pup: vec4<f32>,
    // Scene (0..4), scene time (s), focal stave layer, drum kick.
    scene: vec4<f32>,
    // Bounces, samples a pixel this frame, dispersion (1 on), firefly clamp.
    look: vec4<f32>,
    // The direction to the sun (or moon, or key light) and its irradiance.
    sun: vec4<f32>,
    // Its colour, and the cosine of its angular radius.
    sun2: vec4<f32>,
    // Rune glow, hearth, corona, embers.
    glow: vec4<f32>,
    // Scene parameters (see each scene).
    anim: vec4<f32>,
    anim2: vec4<f32>,
    // Frame number, history cap (samples), reset (1: no history), exposure.
    frame: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var glyphs: texture_2d_array<f32>;

// ---------------------------------------------------------------- random

var<private> rng: u32;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn rnd() -> f32 {
    rng = pcg(rng);
    return f32(rng >> 8u) / 16777216.0;
}

fn rnd2() -> vec2<f32> {
    let a = rnd();
    return vec2<f32>(a, rnd());
}

// ---------------------------------------------------------------- noise

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn hash1(x: f32) -> f32 {
    return hash3(vec3<f32>(x, x * 1.31 + 7.7, x * 0.71 + 3.3));
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), w.x);
    let b = mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), w.x);
    let c = mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), w.x);
    let d = mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, d, w.y), w.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    return 0.5 * vnoise(p) + 0.3 * vnoise(p * 2.03 + 5.1) + 0.2 * vnoise(p * 4.1 + 1.7);
}

// ---------------------------------------------------------------- shapes

fn rot2(v: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(c * v.x - s * v.y, s * v.x + c * v.y);
}

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

fn sd_rbox(p: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    return sd_box(p, b - vec3<f32>(r)) - r;
}

fn sd_box2(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// A disc of radius r, half-thickness h along z, edges rounded by e.
fn sd_disc_z(p: vec3<f32>, r: f32, h: f32, e: f32) -> f32 {
    let d = vec2<f32>(length(p.xy) - r + e, abs(p.z) - h + e);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0))) - e;
}

// A post of radius r, from y = 0 to y = h.
fn sd_post(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let d = vec2<f32>(length(p.xz) - r, abs(p.y - h * 0.5) - h * 0.5);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}

fn sd_torus_z(p: vec3<f32>, r: f32, t: f32) -> f32 {
    return length(vec2<f32>(length(p.xy) - r, p.z)) - t;
}

fn sd_capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = sat(dot(pa, ba) / dot(ba, ba));
    return length(pa - ba * h) - r;
}

// A hexagonal column's cross-section of inradius r.
fn sd_hex(p: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.866025404, 0.5, 0.577350269);
    var q = abs(p);
    q = q - 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q = q - vec2<f32>(clamp(q.x, -k.z * r, k.z * r), r);
    return length(q) * sign(q.y);
}

fn un(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return select(a, b, b.x < a.x);
}

// ---------------------------------------------------------------- staves

const GRES: i32 = 1024;
const L_VEGVISIR: i32 = 0;
const L_AEGIS: i32 = 1;
const L_VALKNUT: i32 = 2;
const L_RING: i32 = 3;
const L_GRID: i32 = 4;

// The distance (layer units, negative inside a stroke) from `q` in the
// square [-1, 1]² to layer `layer`'s strokes, read bilinearly.
fn glyph(layer: i32, q: vec2<f32>) -> f32 {
    let uv = (q * 0.5 + 0.5) * f32(GRES) - 0.5;
    let c = clamp(uv, vec2<f32>(0.0), vec2<f32>(f32(GRES - 1)));
    let i = vec2<i32>(floor(c));
    let f = c - floor(c);
    let j = min(i + vec2<i32>(1), vec2<i32>(GRES - 1));
    let a = textureLoad(glyphs, i, layer, 0).x;
    let b = textureLoad(glyphs, vec2<i32>(j.x, i.y), layer, 0).x;
    let d = textureLoad(glyphs, vec2<i32>(i.x, j.y), layer, 0).x;
    let e = textureLoad(glyphs, j, layer, 0).x;
    let v = mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
    return v + length(max(abs(q) - vec2<f32>(1.0), vec2<f32>(0.0)));
}

// Rune `k` of the Futhark (0 fehu .. 23 othala) at `uv` in rune units
// (the rune 1 high, centred): its distance in rune units.
fn rune(k: i32, uv: vec2<f32>) -> f32 {
    let col = f32(k % 6);
    let row = f32(k / 6);
    let cell = vec2<f32>(-1.0 + (col + 0.5) / 3.0, 1.0 - (row + 0.5) * 0.5);
    let inside = clamp(uv, vec2<f32>(-0.45), vec2<f32>(0.45));
    let out = length(uv - inside);
    return glyph(L_GRID, cell + inside * 0.36) / 0.36 + out;
}
