// Shared by every scene shader: the demo's own per-view parameters and
// bindings (group 1 and 2; the camera and clock are the engine's `eng` at
// group 0), noise, colour maps and the shadow lookup.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::view::eng;

// One per view (a dynamic offset picks it).
struct View {
    light_vp: mat4x4<f32>,
    // Unit vector to the Sun, strength: each view's own, as the four
    // cities at once each stand at their own hour.
    sun: vec4<f32>,
    sky: vec4<f32>,     // night, fog density, wetness, exposure
    data: vec4<f32>,    // view (0 none, 1 heights, 2 isochrone, 3 x-ray), mix, minutes shown, clouds
    city: vec4<f32>,    // half side (m), kick, unused, shadow layer
    fx: vec4<f32>,      // logo rise, mirror pass, city index, lead
    arc: vec4<f32>,     // globe arc: lat a, lon a, lat b, lon b (radians)
    globe: vec4<f32>,   // arc progress, unused, unused, markers
    wall: vec4<f32>,    // untagged wall colour, window bay (m)
    roof: vec4<f32>,    // untagged roof colour
    lamp: vec4<f32>,    // street light colour, sparkle
    misc: vec4<f32>,    // street lights on, no ground past the mapped square
};

struct Rose {
    at: vec4<f32>,       // centre px, radius px, alpha
    colour: vec4<f32>,   // colour, growth
    bins: array<vec4<f32>, 9>,
};

struct Overlay {
    roses: array<Rose, 4>,
    res: vec4<f32>,      // screen px, rose count
};

@group(1) @binding(0) var<uniform> V: View;
@group(1) @binding(1) var lin: sampler;
@group(1) @binding(2) var cmp: sampler_comparison;
@group(1) @binding(3) var shadow_map: texture_depth_2d_array;
@group(1) @binding(4) var refl_tex: texture_2d<f32>;
@group(1) @binding(5) var<uniform> O: Overlay;
@group(2) @binding(0) var mask_tex: texture_2d<f32>;


fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm2(p0: vec2<f32>, octaves: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < octaves; i = i + 1) {
        s = s + a * vnoise(p);
        p = vec2<f32>(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + vec2<f32>(5.2, 1.3);
        a = a * 0.5;
    }
    return s;
}

// Turbo, the rainbow colour map (polynomial fit by Mikhailov).
fn turbo(x: f32) -> vec3<f32> {
    let t = sat(x);
    let r = vec4<f32>(0.13572138, 4.61539260, -42.66032258, 132.13108234);
    let g = vec4<f32>(0.09140261, 2.19418839, 4.84296658, -14.18503333);
    let b = vec4<f32>(0.10667330, 12.64194608, -60.58204836, 110.36276771);
    let r2 = vec2<f32>(-152.94239396, 59.28637943);
    let g2 = vec2<f32>(4.27729857, 2.82956604);
    let b2 = vec2<f32>(-89.90310912, 27.34824973);
    let v4 = vec4<f32>(1.0, t, t * t, t * t * t);
    let v2 = v4.zw * v4.z;
    return vec3<f32>(dot(v4, r) + dot(v2, r2), dot(v4, g) + dot(v2, g2), dot(v4, b) + dot(v2, b2));
}

fn lin3(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2)); }

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// The full-screen triangle (each module's own `@vertex` returns it).
fn fullscreen(vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.ndc = vec2<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0);
    return o;
}

fn ray_dir(ndc: vec2<f32>) -> vec3<f32> {
    let far = eng.inv_view_proj * vec4<f32>(ndc, 0.001, 1.0);
    let near = eng.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

// How much of the sun reaches `wpos` (shadow map, 3x3 PCF).
fn shadow_at(wpos: vec3<f32>, n: vec3<f32>) -> f32 {
    if (V.sun.w <= 0.001) { return 0.0; }
    let lp = V.light_vp * vec4<f32>(wpos + n * 0.25, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0 || ndc.z > 1.0) { return 1.0; }
    let layer = i32(V.city.w);
    let texel = 1.0 / 3072.0;
    var s = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let o = vec2<f32>(f32(dx), f32(dy)) * texel * 1.2;
            s = s + textureSampleCompareLevel(shadow_map, cmp, uv + o, layer, ndc.z);
        }
    }
    return s / 9.0;
}

fn unpack_colour(c: f32) -> vec3<f32> {
    let v = u32(max(c, 0.0));
    let s = vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
    return lin3(s);
}
