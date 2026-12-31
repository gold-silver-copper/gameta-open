// Bloom (bright pass, separable blur) and the final composite: tone
// mapping, chromatic aberration, scanlines, grain, vignette, fades.
// Each screen's look (gfx::Look) is the generated module engine::look: FLARE_RAYS (the
// starburst's sharpness, falloff and gain), WATER (an underwater wobble in
// place of the CRT curve), FLASH_LIFTS (a flash brightens what is there
// instead of washing to white) and VIGNETTE (how dark the corners are).

import package::engine::look::{FLARE_RAYS, WATER, FLASH_LIFTS, VIGNETTE};
import package::engine::wipe::hex_wipe;

struct Post {
    a: vec4<f32>,   // fade, flash, aberration, scanlines
    b: vec4<f32>,   // time, grain, bloom, encode sRGB by hand (1)
    c: vec4<f32>,   // src texel w, h, glitch, crt curve (or water wobble)
    d: vec4<f32>,   // wipe progress, lens flare x, y (uv), flare strength
};

@group(1) @binding(0) var<uniform> P: Post;
@group(1) @binding(1) var src: texture_2d<f32>;
@group(1) @binding(2) var bloom: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;
@group(1) @binding(4) var prev: texture_2d<f32>;

struct FOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> FOut {
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var o: FOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn h12(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs_bright(in: FOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(textureDimensions(src));
    let o = 1.0 / d;
    var c = vec3<f32>(0.0);
    c = c + textureSampleLevel(src, smp, in.uv + vec2<f32>(-o.x, -o.y), 0.0).rgb;
    c = c + textureSampleLevel(src, smp, in.uv + vec2<f32>(o.x, -o.y), 0.0).rgb;
    c = c + textureSampleLevel(src, smp, in.uv + vec2<f32>(-o.x, o.y), 0.0).rgb;
    c = c + textureSampleLevel(src, smp, in.uv + vec2<f32>(o.x, o.y), 0.0).rgb;
    c = c * 0.25;
    // A stray NaN or infinity would bloom into a square: drop it.
    if (any(c != c) || any(abs(c) > vec3<f32>(6.0e4))) { c = vec3<f32>(0.0); }
    let l = max(c.r, max(c.g, c.b));
    let k = max(l - 1.0, 0.0) / max(l, 1e-4);
    return vec4<f32>(min(c * k, vec3<f32>(40.0)), 1.0);
}

fn blur(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
    let o = dir / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, smp, uv, 0.0).rgb * 0.227;
    c = c + (textureSampleLevel(src, smp, uv + o * 1.385, 0.0).rgb + textureSampleLevel(src, smp, uv - o * 1.385, 0.0).rgb) * 0.316;
    c = c + (textureSampleLevel(src, smp, uv + o * 3.231, 0.0).rgb + textureSampleLevel(src, smp, uv - o * 3.231, 0.0).rgb) * 0.070;
    return vec4<f32>(c, 1.0);
}

@fragment
fn fs_blur_h(in: FOut) -> @location(0) vec4<f32> { return blur(in.uv, vec2<f32>(1.6, 0.0)); }

@fragment
fn fs_blur_v(in: FOut) -> @location(0) vec4<f32> { return blur(in.uv, vec2<f32>(0.0, 1.6)); }

fn aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn encode(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_composite(in: FOut) -> @location(0) vec4<f32> {
    let t = P.b.x;
    var uv = in.uv;
    // CRT curvature, or the water's wobble.
    let cc = uv * 2.0 - 1.0;
    if (WATER) {
        uv = uv + vec2<f32>(sin(uv.y * 23.0 + t * 1.7), cos(uv.x * 19.0 + t * 1.3)) * 0.0025 * P.c.w;
    } else {
        uv = uv + cc * dot(cc, cc) * P.c.w * 0.04;
    }
    // Glitch: horizontal slices shift.
    let gl = P.c.z;
    if (gl > 0.0) {
        let row = floor(uv.y * 40.0);
        let r = h12(vec2<f32>(row, floor(t * 20.0)));
        if (r > 1.0 - gl * 0.5) {
            uv.x = uv.x + (h12(vec2<f32>(row, t)) - 0.5) * 0.08 * gl;
        }
    }
    let ab = P.a.z;
    let off = (uv - 0.5) * ab * 0.012;
    var col = vec3<f32>(
        textureSampleLevel(src, smp, uv + off, 0.0).r,
        textureSampleLevel(src, smp, uv, 0.0).g,
        textureSampleLevel(src, smp, uv - off, 0.0).b);
    // Hexagon wipe from the last frame of the previous scene.
    let wp = P.d.x;
    // The new scene's glow shows only where it does (the old frame's own
    // glow is already in its picture).
    var shown = 1.0;
    if (wp > 0.0 && wp < 1.0) {
        let dims = vec2<f32>(textureDimensions(src));
        let w = hex_wipe(uv, dims.x / dims.y, wp);
        let old = textureSampleLevel(prev, smp, uv, 0.0).rgb;
        col = mix(old, col, w.x) + vec3<f32>(0.3, 0.9, 1.6) * w.y * 2.0;
        shown = w.x;
    }
    col = col + textureSampleLevel(bloom, smp, uv, 0.0).rgb * P.b.z * shown;
    if (FLASH_LIFTS) {
        // A flash brightens what is there (a dark scene stays dark), and
        // only a strong one goes white.
        col = col * (1.0 + 4.0 * P.a.y) + vec3<f32>(0.004, 0.008, 0.012) * P.a.y;
        col = mix(col, vec3<f32>(1.0), sat1(P.a.y - 0.25) * 1.3);
    }
    // Lens flare: ghosts on the line through the centre, a halo and a starburst.
    let fl = P.d.w;
    if (fl > 0.0) {
        let sp = P.d.yz;
        let dims = vec2<f32>(textureDimensions(src));
        let asp = vec2<f32>(dims.x / dims.y, 1.0);
        let to_c = vec2<f32>(0.5) - sp;
        var flare = vec3<f32>(0.0);
        let ghosts = array<vec4<f32>, 5>(
            vec4<f32>(0.4, 0.05, 1.0, 0.6),
            vec4<f32>(0.75, 0.03, 0.6, 1.0),
            vec4<f32>(1.2, 0.08, 0.4, 0.9),
            vec4<f32>(1.6, 0.04, 1.0, 0.5),
            vec4<f32>(2.1, 0.12, 0.5, 0.7));
        for (var i = 0; i < 5; i = i + 1) {
            let gh = ghosts[i];
            let c = sp + to_c * gh.x;
            let d = length((uv - c) * asp);
            let disk = smoothstep(gh.y, gh.y * 0.7, d);
            flare = flare + disk * vec3<f32>(gh.z, 0.6, gh.w) * 0.08;
        }
        let ds = (uv - sp) * asp;
        let r = length(ds);
        let ang = atan2(ds.y, ds.x);
        let burst = pow(abs(cos(ang * 6.0)), FLARE_RAYS.x) * exp(-r * FLARE_RAYS.y) * FLARE_RAYS.z + exp(-r * 18.0) * 0.8;
        let halo = exp(-pow((r - 0.28) / 0.015, 2.0)) * 0.06;
        flare = flare + vec3<f32>(1.0, 0.9, 0.75) * burst + vec3<f32>(0.5, 0.7, 1.0) * halo;
        col = col + flare * fl * shown;
    }
    col = aces(col * 1.05);
    // Scanlines.
    let sl = P.a.w;
    if (sl > 0.0) {
        let s = 0.5 + 0.5 * sin(in.pos.y * 3.14159 * 0.5);
        col = col * (1.0 - sl * 0.35 * (1.0 - s));
    }
    // Vignette.
    let v = 1.0 - VIGNETTE * pow(length(cc) * 0.75, 2.5);
    col = col * v;
    // Grain.
    let n = h12(in.pos.xy + fract(t * 7.13) * 917.0) - 0.5;
    col = col + n * P.b.y * 0.06;
    // Flash and fade.
    if (!FLASH_LIFTS) {
        col = mix(col, vec3<f32>(1.0), sat1(P.a.y));
    }
    col = col * P.a.x;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { col = vec3<f32>(0.0); }
    col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    if (P.b.w > 0.5) { col = encode(col); }
    return vec4<f32>(col, 1.0);
}


fn sat1(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
