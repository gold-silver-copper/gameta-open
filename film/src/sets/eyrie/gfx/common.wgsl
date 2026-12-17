// Shared by every eyrie pass: the frame's uniforms, the land's height maps,
// the sky's colour and the air's haze.

struct U {
    view_proj: mat4x4<f32>,
    // xyz camera position, w seconds.
    cam: vec4<f32>,
    // Camera basis; w of right = tan(half horizontal fov), w of up = aspect (w / h).
    right: vec4<f32>,
    up: vec4<f32>,
    fwd: vec4<f32>,
    // xyz toward the sun, w daylight 0..1.
    sun: vec4<f32>,
    // Linear colours. sun_col.w = exposure.
    sun_col: vec4<f32>,
    ambient: vec4<f32>,
    haze: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    sea_deep: vec4<f32>,
    sea_shallow: vec4<f32>,
    // x, y: target size in pixels; z: radial blur; w: vignette.
    screen: vec4<f32>,
    // x, y: blur centre in uv; z: inside a cloud 0..1; w: dusk.
    fx: vec4<f32>,
    // x: inner map half side (m), y: outer map half side, z: inner texels per side, w: outer texels.
    land: vec4<f32>,
    // xy: wind on the sea (m/s, x and z), z: puff count, w: cloud base (m).
    wind: vec4<f32>,
    shadow_vp: mat4x4<f32>,
    tint: vec4<f32>,
    // x: season (0 spring .. 3 winter), y: motes' strength.
    weather: vec4<f32>,
    // The season's rock (w: how much snow), and sand.
    rock: vec4<f32>,
    sand: vec4<f32>,
    // A sea of cloud: top, relief, cover (0 none), drift.
    deck: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var inner_h: texture_2d<f32>;
@group(0) @binding(2) var outer_h: texture_2d<f32>;
@group(0) @binding(3) var inner_a: texture_2d<f32>;
@group(0) @binding(4) var outer_a: texture_2d<f32>;
@group(0) @binding(5) var smooth_s: sampler;
@group(0) @binding(6) var<storage, read> puffs: array<vec4<f32>>;
@group(0) @binding(7) var shadow_map: texture_depth_2d;
@group(0) @binding(8) var shadow_s: sampler_comparison;
// Cumulus cover in the plane of the cloud base over the valley, 0..1.
@group(0) @binding(9) var cover: texture_2d<f32>;
// Sun past the land itself, baked: the valley and the far country.
@group(0) @binding(10) var inner_sun: texture_2d<f32>;
@group(0) @binding(11) var outer_sun: texture_2d<f32>;

const PI: f32 = 3.14159265;
// The land's ring grid: vertices -N..N a side, the finest cells FINEST m.
const N: f32 = 32.0;
const FINEST: f32 = 8.0;

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let n000 = hash3(i);
    let n100 = hash3(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash3(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash3(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash3(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash3(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash3(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash3(i + vec3<f32>(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, s.x);
    let x10 = mix(n010, n110, s.x);
    let x01 = mix(n001, n101, s.x);
    let x11 = mix(n011, n111, s.x);
    return mix(mix(x00, x10, s.y), mix(x01, x11, s.y), s.z);
}

fn fbm2(p: vec2<f32>) -> f32 {
    var a = 0.5;
    var s = 0.0;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * value_noise(q);
        q = q * 2.03 + vec2<f32>(17.1, 9.2);
        a *= 0.5;
    }
    return s;
}

// Bilinear height from a map of `n` texels a side spanning +-half metres.
fn map_h(t: texture_2d<f32>, half: f32, n: f32, xz: vec2<f32>) -> f32 {
    let g = (xz + vec2<f32>(half)) / (2.0 * half) * (n - 1.0);
    let gc = clamp(g, vec2<f32>(0.0), vec2<f32>(n - 1.001));
    let i = vec2<i32>(floor(gc));
    let f = gc - floor(gc);
    let a = textureLoad(t, i, 0).r;
    let b = textureLoad(t, i + vec2<i32>(1, 0), 0).r;
    let c = textureLoad(t, i + vec2<i32>(0, 1), 0).r;
    let d = textureLoad(t, i + vec2<i32>(1, 1), 0).r;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// How far toward the outer map a point is: 0 well inside the inner one.
fn outerness(xz: vec2<f32>) -> f32 {
    let m = max(abs(xz.x), abs(xz.y));
    return smoothstep(u.land.x * 0.92, u.land.x * 0.995, m);
}

fn height(xz: vec2<f32>) -> f32 {
    let k = outerness(xz);
    var h = 0.0;
    if (k < 1.0) {
        h = map_h(inner_h, u.land.x, u.land.z, xz);
    }
    if (k > 0.0) {
        h = mix(h, map_h(outer_h, u.land.y, u.land.w, xz), k);
    }
    // Past the outer map: open sea.
    let m = max(abs(xz.x), abs(xz.y));
    return mix(h, -60.0, smoothstep(u.land.y * 0.97, u.land.y, m));
}

fn albedo(xz: vec2<f32>) -> vec4<f32> {
    let k = outerness(xz);
    let ui = (xz + vec2<f32>(u.land.x)) / (2.0 * u.land.x);
    let uo = (xz + vec2<f32>(u.land.y)) / (2.0 * u.land.y);
    let a = textureSampleLevel(inner_a, smooth_s, ui, 0.0);
    let b = textureSampleLevel(outer_a, smooth_s, uo, 0.0);
    return mix(a, b, k);
}

fn henyey(c: f32, g: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (4.0 * PI * d * sqrt(max(d, 1e-4)));
}

// The sky's colour in a unit direction (linear), without the sun's disc.
fn sky(d: vec3<f32>) -> vec3<f32> {
    let e = d.y;
    var c: vec3<f32>;
    if (e >= 0.0) {
        c = mix(u.horizon.rgb, u.zenith.rgb, pow(e, 0.45));
    } else {
        c = mix(u.haze.rgb, u.haze.rgb * 0.45, pow(-e, 0.5));
    }
    let cs = clamp(dot(d, u.sun.xyz), -1.0, 1.0);
    let h = 1.0 - min(abs(e), 1.0);
    let g = max(cs, 0.0);
    let glow = henyey(cs, 0.76) * 0.9 + (g * g * 0.42 + g * g * g * g * 0.7) * h;
    let k = 1.0 - exp(-glow * 0.5);
    return mix(c, u.sun_col.rgb, k);
}

// Aerial perspective: per channel, the way air scatters blue first.
fn haze(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let v = p - u.cam.xyz;
    let dist = length(v);
    let mean_h = max(0.5 * (p.y + u.cam.y), 0.0);
    let thin = exp(-mean_h / 2200.0) * dist;
    let scatter = vec3<f32>(5.8 / 33.1, 13.5 / 33.1, 1.0) / 7500.0;
    let t = exp(-scatter * thin);
    let vs = dot(v / max(dist, 1e-3), u.sun.xyz);
    let glow = min(henyey(vs, 0.7) * 1.6, 2.0);
    let inn = u.haze.rgb * (vec3<f32>(0.85) + vec3<f32>(0.25, 0.2, 0.15) * glow * u.sun_col.rgb);
    let aerial = c * t + inn * (vec3<f32>(1.0) - t);
    // Mist lying in the valleys: density falling off with height (60 m
    // scale), integrated along the ray.
    let mist = u.weather.w;
    if (mist <= 0.0) {
        return aerial;
    }
    let scale = 60.0;
    let dy = p.y - u.cam.y;
    var depth: f32;
    let low = exp(-max(u.cam.y, 0.0) / scale);
    if (abs(dy) < 1.0) {
        depth = low * dist;
    } else {
        depth = scale * (low - exp(-max(p.y, 0.0) / scale)) * dist / -dy;
    }
    let m = 1.0 - exp(-max(depth, 0.0) * mist * 0.0015);
    let mist_col = u.ambient.rgb * 1.6 + u.sun_col.rgb * (0.35 + 0.4 * glow);
    return mix(aerial, mist_col, m);
}

// How much of the sun reaches a point past the cumulus overhead.
fn cloud_shade(p: vec3<f32>) -> f32 {
    if (u.sun.y < 0.05 || p.y > u.wind.w) {
        return 1.0;
    }
    let s = (u.wind.w + 60.0 - p.y) / u.sun.y;
    let q = p + u.sun.xyz * s;
    let uv = (q.xz + vec2<f32>(u.land.x)) / (2.0 * u.land.x);
    // The map covers the valley; beyond it, and fading toward its edge,
    // no cloud shadow (rather than the edge texel smeared outward).
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) {
        return 1.0;
    }
    let c = textureSampleLevel(cover, smooth_s, uv, 0.0).r * smoothstep(0.0, 0.02, edge);
    return 1.0 - 0.6 * smoothstep(0.25, 0.75, c);
}

// The land's own shadow: a march toward the sun through the height maps
// out to about 8 km, soft at its edge (the sun is not a point).
// Baked once per world (the sun stands still), for the surface: ground,
// sea, and what stands on them. A point well above the ground (a bird)
// is lifted out of the shadow it would have on the ground below.
fn terrain_shadow(p: vec3<f32>) -> f32 {
    let k = outerness(p.xz);
    let ui = (p.xz + vec2<f32>(u.land.x)) / (2.0 * u.land.x);
    let uo = (p.xz + vec2<f32>(u.land.y)) / (2.0 * u.land.y);
    let a = textureSampleLevel(inner_sun, smooth_s, ui, 0.0).r;
    let b = textureSampleLevel(outer_sun, smooth_s, uo, 0.0).r;
    let lit = mix(a, b, k);
    let above = p.y - max(height(p.xz), 0.0);
    return mix(lit, 1.0, smoothstep(30.0, 300.0, above));
}

// The height the land is drawn at, at `xz`: the triangles of the ring
// that covers it (cells double each ring), so things standing on it (the
// trees) stand where the ground appears to be.
fn drawn_height(xz: vec2<f32>) -> f32 {
    let d = max(abs(xz.x - u.cam.x), abs(xz.y - u.cam.z));
    let level = clamp(ceil(log2(max(d / (24.0 * FINEST), 1.0))), 0.0, 7.0);
    let cell = FINEST * exp2(level);
    let g = xz / cell;
    let i = floor(g);
    let f = g - i;
    let h00 = height(i * cell);
    let h10 = height((i + vec2<f32>(1.0, 0.0)) * cell);
    let h01 = height((i + vec2<f32>(0.0, 1.0)) * cell);
    let h11 = height((i + vec2<f32>(1.0, 1.0)) * cell);
    if (f.x + f.y < 1.0) {
        return h00 + f.x * (h10 - h00) + f.y * (h01 - h00);
    }
    return h11 + (1.0 - f.x) * (h01 - h11) + (1.0 - f.y) * (h10 - h11);
}

// Sun visibility from the shadow map (1 lit, 0 shadowed), with a 3x3 PCF;
// outside the map everything is lit.
fn sun_seen(p: vec3<f32>) -> f32 {
    let c = u.shadow_vp * vec4<f32>(p, 1.0);
    let s = c.xyz / c.w;
    let uv = vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || s.z <= 0.0 || s.z >= 1.0) {
        return 1.0;
    }
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_s, uv + vec2<f32>(f32(x), f32(y)) * texel, s.z - 0.0015);
        }
    }
    let edge = max(abs(s.x), abs(s.y));
    return mix(sum / 9.0, 1.0, smoothstep(0.85, 1.0, edge));
}
