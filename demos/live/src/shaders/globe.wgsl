// The Earth at a moment, traced per pixel from the engine's view: Blue
// Marble by day, the city lights where the Sun is down, the twilight band
// between, the air lit by the Sun; the Moon at its real place, lit by the
// same Sun (so its phase is its own), and the Sun's disc.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::view::{eng, ray};
import package::engine::noise::fbm;

struct Globe {
    // Exposure, atmosphere, night lights, the terminator's glow.
    look: vec4<f32>,
    // The Moon's centre (globe space, Earth radii) and radius.
    moon: vec4<f32>,
    // The Moon shown, its exposure, earthshine, the Sun's disc shown.
    moon_look: vec4<f32>,
    // The Earth shown (0..1), the ocean's glint, unused, unused.
    extra: vec4<f32>,
};

@group(1) @binding(0) var<uniform> G: Globe;
@group(1) @binding(1) var day: texture_2d<f32>;
@group(1) @binding(2) var night: texture_2d<f32>;
@group(1) @binding(3) var smp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_globe(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn uv_of(n: vec3<f32>) -> vec2<f32> {
    let lon = atan2(n.x, n.z);
    let lat = asin(clamp(n.y, -1.0, 1.0));
    return vec2<f32>(lon / TAU + 0.5, 0.5 - lat / PI);
}

fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, t_end: f32, sun: vec3<f32>) -> vec4<f32> {
    let top = 1.025;
    let hit = rsi(ro, rd, top);
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let dt = (t1 - t0) / 8.0;
    var light = vec3<f32>(0.0);
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + 0.5));
        let hh = sat((length(p) - 1.0) / (top - 1.0));
        let dens = exp(-hh * 6.0);
        depth = depth + dens * dt;
        let mu = dot(normalize(p), sun);
        // Sunlit air is blue; air at the terminator, lit through the long
        // path, goes orange; air in the Earth's shadow is dark.
        let lit = sat(mu * 3.0 + 0.3);
        let tint = mix(vec3<f32>(1.0, 0.45, 0.15), vec3<f32>(0.3, 0.55, 1.0), sat(mu * 4.0 + 0.4));
        light = light + tint * dens * lit * exp(-depth * 4.0) * dt;
    }
    let mu = dot(rd, sun);
    let phase = 0.75 * (1.0 + mu * mu) + 0.6 * pow(sat(mu), 12.0);
    return vec4<f32>(light * phase * 9.0 * G.look.y, sat(1.0 - exp(-depth * 3.0)));
}

fn earth(n: vec3<f32>, rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let uv = uv_of(n);
    let img = textureSampleLevel(day, smp, uv, 0.0).rgb;
    let mu = dot(n, sun);
    let lit = smoothstep(-0.06, 0.3, mu) * (0.25 + 0.75 * sat(mu * 1.2 + 0.1));
    // The low Sun reddens what it lights.
    let warm = mix(vec3<f32>(1.0, 0.62, 0.38), vec3<f32>(1.0), sat(mu * 5.0));
    var col = img * lit * warm;
    // The sea's glint.
    let water = sat((img.b - img.r) * 6.0) * sat(1.0 - length(img) * 1.6);
    let hv = normalize(sun - rd);
    col = col + vec3<f32>(1.0, 0.92, 0.78) * pow(sat(dot(n, hv)), 1200.0) * water * 0.12 * G.extra.y * sat(mu * 4.0);
    // The city lights (DMSP), where the Sun is down.
    let lights = textureSampleLevel(night, smp, uv, 0.0).rgb;
    let dark = smoothstep(0.02, -0.14, mu);
    col = col + lights * lights * vec3<f32>(1.25, 0.82, 0.45) * 2.2 * dark * G.look.z;
    // The terminator, drawn as a thin glow.
    col = col + vec3<f32>(1.0, 0.55, 0.25) * exp(-pow(mu / 0.004, 2.0)) * G.look.w;
    return col;
}

fn moon_surface(n: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    // Maria and highlands: noise (the Moon's face here is not mapped).
    let maria = smoothstep(0.05, 0.25, fbm(n * 2.2, 4));
    let albedo = mix(0.2, 0.09, maria) * (0.85 + 0.3 * fbm(n * 14.0, 3));
    let lit = sat(dot(n, sun));
    return vec3<f32>(albedo) * vec3<f32>(1.0, 0.97, 0.92) * (lit * 6.0 + G.moon_look.z) * G.moon_look.y;
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn depth_of(p: vec3<f32>) -> f32 {
    let clip = eng.view_proj * vec4<f32>(p, 1.0);
    return clamp(clip.z / clip.w, 0.0, 1.0);
}

@fragment
fn fs_globe(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    var o: FOut;
    o.depth = eng.lens.w;
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    var t_end = 1e30;
    let hit = rsi(ro, rd, 1.0);
    if (G.extra.x > 0.0 && hit.x < hit.y && hit.y > 0.0) {
        let t = max(hit.x, 0.0);
        let p = ro + rd * t;
        col = earth(normalize(p), rd, sun);
        alpha = G.extra.x;
        t_end = t;
        o.depth = depth_of(p);
    }
    if (G.moon_look.x > 0.0) {
        let mh = rsi(ro - G.moon.xyz, rd, G.moon.w);
        if (mh.x < mh.y && mh.x > 0.0 && mh.x < t_end) {
            let p = ro + rd * mh.x;
            col = moon_surface(normalize(p - G.moon.xyz), sun) * G.moon_look.x;
            alpha = G.moon_look.x;
            t_end = mh.x;
            o.depth = depth_of(p);
        }
    }
    if (t_end > 1e29 && G.moon_look.w > 0.0) {
        // The Sun's disc, half a degree across, and its glare.
        let c = dot(rd, sun);
        let a = acos(clamp(c, -1.0, 1.0));
        col = col + vec3<f32>(1.0, 0.95, 0.85) * (smoothstep(0.0052, 0.0042, a) * 60.0 + exp(-a * 60.0) * 1.5) * G.moon_look.w;
    }
    let air = atmosphere(ro, rd, t_end, sun) * G.extra.x;
    if (alpha <= 0.0 && air.a <= 0.0 && dot(col, col) <= 0.0) { discard; }
    col = col * (1.0 - air.a * 0.25) + air.rgb;
    alpha = max(alpha, air.a);
    o.colour = vec4<f32>(col * G.look.x * eng.sun.w * max(G.extra.x, G.moon_look.x), alpha);
    return o;
}
