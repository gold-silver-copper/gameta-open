// Shared uniform, 6-layer baked stave reader, RNG, noise, 3D Voronoi Kintsugi
// fracture SDF, parametric Carpathian tserkva SDF, and Newgrange chamber SDF.

import package::engine::math::{sat, PI, TAU};

struct U {
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    peye: vec4<f32>,
    pfwd: vec4<f32>,
    pright: vec4<f32>,
    pup: vec4<f32>,
    // Scene (0..4), scene time (s), kintsugi override (-1 auto, 0..2), drum kick.
    scene: vec4<f32>,
    // Bounces, samples a pixel, dispersion (1 on), firefly clamp.
    look: vec4<f32>,
    // Sun direction, irradiance.
    sun: vec4<f32>,
    // Sun colour, cosine of angular radius.
    sun2: vec4<f32>,
    // Rune/ogham glow, hearth/gold glow, eclipse corona/aurora, mote density.
    glow: vec4<f32>,
    // Scene-specific animation channels:
    // x: dawn/beam/fracture progress, y: gold melt front / wave, z: water amp, w: mist density.
    anim: vec4<f32>,
    // x: diamond ring / bell pulse, y: seal glow, z: aurora phase, w: spare.
    anim2: vec4<f32>,
    // Frame number, history cap, reset (1: clear), exposure.
    frame: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var glyphs: texture_2d_array<f32>;

// ---------------------------------------------------------------- RNG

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
    return 0.5 * vnoise(p) + 0.3 * vnoise(p * 2.03 + 5.1) + 0.2 * vnoise(p * 4.13 + 1.7);
}

// ---------------------------------------------------------------- primitives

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

fn sd_disc_z(p: vec3<f32>, r: f32, h: f32, e: f32) -> f32 {
    let d = vec2<f32>(length(p.xy) - r + e, abs(p.z) - h + e);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0))) - e;
}

fn sd_cyl_y(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let d = vec2<f32>(length(p.xz) - r, abs(p.y) - h);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}

fn sd_hex(p: vec2<f32>, r: f32) -> f32 {
    let k = vec3<f32>(-0.866025404, 0.5, 0.577350269);
    var q = abs(p);
    q = q - 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q = q - vec2<f32>(clamp(q.x, -k.z * r, k.z * r), r);
    return length(q) * sign(q.y);
}

// Four-sided pyramid frustum with base half-width `w`, height `h`, top half-width `top_w`.
fn sd_pyramidal_roof(p: vec3<f32>, w: f32, h: f32, top_w: f32) -> f32 {
    let y = clamp(p.y, 0.0, h);
    let r = mix(w, top_w, y / max(h, 0.001));
    let dx = max(abs(p.x), abs(p.z)) - r;
    let dy = max(-p.y, p.y - h);
    let slope = (w - top_w) / sqrt((w - top_w) * (w - top_w) + h * h);
    return max(dx * (1.0 - slope * 0.25), dy);
}

fn un(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return select(a, b, b.x < a.x);
}

// ---------------------------------------------------------------- baked staves

const GRES: i32 = 1024;
const L_VEGVISIR: i32 = 0;
const L_TRISKELE: i32 = 1;
const L_OGHAM: i32 = 2;
const L_FUTHARK: i32 = 3;
const L_AEGIS: i32 = 4;
const L_SEAL: i32 = 5;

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

// ---------------------------------------------------------------- Kintsugi 3D Voronoi F2-F1

// 14 deterministic Fibonacci-sphere Voronoi seeds around the vessel/monolith.
fn kintsugi_site(i: i32) -> vec3<f32> {
    let fi = f32(i);
    let y = 1.0 - (fi + 0.5) * (2.0 / 14.0);
    let r = sqrt(max(0.0, 1.0 - y * y));
    let theta = fi * 2.3999632;
    return vec3<f32>(cos(theta) * r, y, sin(theta) * r) * (0.62 + 0.18 * sin(fi * 3.7));
}

// Returns (nearest_seed.xyz, 0.5 * (F2 - F1)) with organic ceramic crack warp.
fn kintsugi_voronoi(p: vec3<f32>) -> vec4<f32> {
    let x = p + 0.022 * sin(p.yzx * 16.0) + 0.008 * sin(p.zxy * 39.0);
    var near = 40.0;
    var far = 40.0;
    var seed = vec3<f32>(0.0);
    for (var i = 0; i < 14; i++) {
        let v = kintsugi_site(i);
        let d2 = dot(x - v, x - v);
        if (d2 < near) {
            far = near;
            near = d2;
            seed = v;
        } else {
            far = min(far, d2);
        }
    }
    return vec4<f32>(seed, 0.5 * (sqrt(far) - sqrt(near)));
}

// Matte raku ceramic tea bowl lathe SDF (centered at origin, height ~1.0).
fn sd_raku_bowl(p: vec3<f32>) -> f32 {
    let r = length(p.xz) + 0.008 * sin(p.y * 24.0 + p.z * 3.0) + 0.007 * sin(12.0 * p.x + 7.0 * p.z);
    let q = vec2<f32>(r - 0.52, p.y - 0.04);
    let d = length(max(q * vec2<f32>(1.0, -1.0), vec2<f32>(0.0))) - 0.58;
    let lip = p.y - 0.56 + 0.012 * sin(7.0 * p.z + 4.0 * p.x);
    let foot = max(abs(r - 0.44) - 0.055, abs(p.y + 0.62) - 0.068);
    return min(foot, max(abs(d) - 0.062, lip));
}

// ---------------------------------------------------------------- Carpathian Tserkva SDF

// One Boyko/Hutsul log frame (`zrub`) + overhanging skirt (`opasannia`) + stepped pyramid tiers (`makivky`) + gilded sun-cross.
fn sd_tserkva_tower(p: vec3<f32>, w: f32, wall_h: f32, tiers: i32, tier_h: f32) -> vec2<f32> {
    // Log walls with subtle horizontal log-course grooves.
    let log_wave = 0.016 * sin(p.y * 28.0);
    let wall = sd_box(p - vec3<f32>(0.0, wall_h * 0.5, 0.0), vec3<f32>(w + log_wave, wall_h * 0.5, w + log_wave));
    // Overhanging skirt roof (opasannia).
    let skirt = sd_pyramidal_roof(p - vec3<f32>(0.0, wall_h * 0.72, 0.0), w * 1.42, 0.58, w * 1.02);
    var timber = min(wall, skirt);
    var y = wall_h;
    var cur_w = w * 1.12;
    for (var i = 0; i < tiers; i++) {
        let top_w = cur_w * 0.56;
        let roof = sd_pyramidal_roof(p - vec3<f32>(0.0, y, 0.0), cur_w, tier_h, top_w);
        timber = min(timber, roof);
        y = y + tier_h;
        if (i + 1 < tiers) {
            let neck = sd_box(p - vec3<f32>(0.0, y + 0.16, 0.0), vec3<f32>(top_w * 0.96, 0.18, top_w * 0.96));
            timber = min(timber, neck);
            y = y + 0.30;
            cur_w = top_w * 1.08;
        } else {
            cur_w = top_w;
        }
    }
    // Gilded onion cupola + sun-cross finial (material id 3.0 = gold).
    let bulb = length((p - vec3<f32>(0.0, y + 0.24, 0.0)) * vec3<f32>(1.15, 0.85, 1.15)) - max(0.16, cur_w * 0.55);
    let stem = sd_box(p - vec3<f32>(0.0, y + 0.78, 0.0), vec3<f32>(0.032, 0.42, 0.032));
    let bar = sd_box(p - vec3<f32>(0.0, y + 0.92, 0.0), vec3<f32>(0.24, 0.032, 0.032));
    let ring = length(vec2<f32>(length((p - vec3<f32>(0.0, y + 0.92, 0.0)).xy) - 0.13, p.z)) - 0.022;
    let cross_d = min(bulb, min(min(stem, bar), ring));
    return un(vec2<f32>(timber, 6.0), vec2<f32>(cross_d, 3.0));
}

// Complete three-part Carpathian tserkva (nave + west narthex + east sanctuary).
fn sd_tserkva(p: vec3<f32>) -> vec2<f32> {
    let nave = sd_tserkva_tower(p, 1.25, 1.9, 3, 0.95);
    let west = sd_tserkva_tower(p - vec3<f32>(-2.15, 0.0, 0.0), 0.92, 1.55, 2, 0.78);
    let east = sd_tserkva_tower(p - vec3<f32>(2.15, 0.0, 0.0), 0.92, 1.55, 2, 0.78);
    // Stone foundation plinth.
    let plinth = vec2<f32>(sd_rbox(p - vec3<f32>(0.0, -0.22, 0.0), vec3<f32>(3.45, 0.26, 1.75), 0.08), 2.0);
    return un(plinth, un(nave, un(west, east)));
}

// ---------------------------------------------------------------- Newgrange Solstice Chamber

// Positive inside the corbelled chamber & passage, negative inside solid dry-stone masonry.
fn sd_newgrange_chamber(p: vec3<f32>) -> f32 {
    let radius = max(max(abs(p.x), abs(p.z)), 0.72 * (abs(p.x) + abs(p.z)));
    var d = min(3.15 - radius, 4.85 - p.y);
    for (var j = 0; j < 7; j++) {
        let fj = f32(j);
        d = min(d, max(2.85 - 0.29 * fj - radius, 2.05 + fj * 0.34 - p.y));
    }
    let gallery = min(min(1.05 - abs(p.x), 2.45 - p.y), min(p.z + 2.5, 6.2 - p.z));
    // Roof-box solstice aperture at z = 5.4..6.4, y ~ 1.95.
    let aperture = min(min(0.46 - abs(p.x), 0.22 - abs(p.y - 1.98)), p.z - 5.25);
    return min(p.y, max(d, max(gallery, aperture)));
}

// Volumetric solstice sunbeam density piercing the roof-box to the triple-spiral backstone.
fn solstice_beam(p: vec3<f32>, dawn: f32) -> f32 {
    if (p.z < -3.1 || p.z > 6.5 || p.y < 0.0) { return 0.0; }
    let dz = 5.8 - p.z;
    let cx = dz * (1.0 - dawn) * 0.06;
    let cy = 1.98 - dz * mix(0.06, 0.145, dawn);
    let q = abs(p.xy - vec2<f32>(cx, cy));
    let w = 0.30 + dz * 0.015;
    let h = 0.14 + dz * 0.011;
    let core = 1.0 - smoothstep(-0.02, 0.11, max(q.x - w, q.y - h));
    return core * core * smoothstep(0.0, 0.25, dawn);
}
