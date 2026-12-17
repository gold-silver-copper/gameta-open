// The globe layer: the Earth (or any planet) as a sphere traced per pixel
// from the view at group 0: day imagery, night lights on the dark side,
// drifting clouds, the ocean's glint and a scattering atmosphere, writing
// its true depth so other layers can be composed with it.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::noise::fbm;
import package::engine::view::{eng, ray};

struct Globe {
    // The planet's centre (view space units) and radius.
    centre: vec4<f32>,
    // From the view's space into the planet's own (globe) axes.
    to_planet: mat4x4<f32>,
    // Exposure, night lights gain, clouds (0..1), atmosphere strength.
    look: vec4<f32>,
    // Ocean glint, cloud drift speed, atmosphere thickness (radii), _.
    look2: vec4<f32>,
    // The atmosphere's colour.
    sky: vec4<f32>,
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

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn surface(n: vec3<f32>, sun: vec3<f32>, view_dir: vec3<f32>) -> vec3<f32> {
    let p = normalize((G.to_planet * vec4<f32>(n, 0.0)).xyz);
    let lon = atan2(p.x, p.z);
    let lat = asin(clamp(p.y, -1.0, 1.0));
    let uv = vec2<f32>(lon / TAU + 0.5, 0.5 - lat / PI);
    let albedo = textureSampleLevel(day, smp, uv, 0.0).rgb;
    let lights = textureSampleLevel(night, smp, uv, 0.0).rgb;
    let ndl = dot(n, sun);
    let lit = sat(ndl * 1.2 + 0.08);
    // Oceans: dark and blue in the imagery; a glint from the Sun.
    let water = sat((albedo.b - albedo.r) * 6.0) * sat(1.0 - length(albedo) * 1.6);
    let h = normalize(sun - view_dir);
    let glint = pow(max(dot(n, h), 0.0), 120.0) * water * G.look2.x * sat(ndl * 4.0);
    // Clouds drift west to east.
    let drift = eng.clock.x * G.look2.y;
    let q = vec3<f32>(p.x * cos(drift) - p.z * sin(drift), p.y, p.x * sin(drift) + p.z * cos(drift));
    let c = sat((fbm(q * 4.0, 5) * 0.5 + 0.5 - (1.0 - G.look.z)) * 2.5) * G.look.z;
    var col = albedo * lit * (1.0 - c * 0.85) + vec3<f32>(1.0) * c * lit;
    col = col + vec3<f32>(1.0, 0.9, 0.7) * glint;
    let dark = sat(-ndl * 4.0 + 0.2);
    col = col + lights * lights * vec3<f32>(1.0, 0.75, 0.45) * dark * (1.0 - c) * G.look.y;
    return col;
}

// The light the atmosphere scatters towards the eye along the ray from
// `ro` (relative to the centre) over the shell, in eight steps.
fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, t_end: f32, sun: vec3<f32>) -> vec4<f32> {
    let r = G.centre.w;
    let top = r * (1.0 + G.look2.z);
    let hit = rsi(ro, rd, top);
    if (hit.x > hit.y) { return vec4<f32>(0.0); }
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0) { return vec4<f32>(0.0); }
    let dt = (t1 - t0) / 8.0;
    var light = vec3<f32>(0.0);
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + 0.5));
        let h = sat((length(p) - r) / (top - r));
        let dens = exp(-h * 6.0);
        depth = depth + dens * dt / r;
        let up = normalize(p);
        let day_side = sat(dot(up, sun) * 2.5 + 0.35);
        light = light + dens * day_side * exp(-depth * 4.0) * dt / r;
    }
    let mu = dot(rd, sun);
    let phase = 0.75 * (1.0 + mu * mu) + 0.6 * pow(sat(mu), 12.0);
    return vec4<f32>(G.sky.rgb * light * phase * 30.0 * G.look.w, sat(1.0 - exp(-depth * 3.0)));
}

@fragment
fn fs_globe(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz - G.centre.xyz;
    let sun = normalize(eng.sun.xyz);
    let r = G.centre.w;
    let hit = rsi(ro, rd, r);
    var o: FOut;
    var col = vec3<f32>(0.0);
    var t_end = 1e30;
    o.depth = eng.lens.w;
    if (hit.x < hit.y && hit.y > 0.0) {
        let t = max(hit.x, 0.0);
        let p = ro + rd * t;
        let n = normalize(p);
        col = surface(n, sun, rd);
        t_end = t;
        let clip = eng.view_proj * vec4<f32>(p + G.centre.xyz, 1.0);
        o.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    }
    let air = atmosphere(ro, rd, t_end, sun);
    let ground = t_end < 1e29;
    if (!ground && air.a <= 0.0) { discard; }
    col = col * (1.0 - air.a * 0.6) + air.rgb;
    // Premultiplied: over the planet it is opaque; the halo alone lets
    // what is behind it (the stars) through by how thin the air is.
    let alpha = select(air.a, 1.0, ground);
    o.colour = vec4<f32>(col * G.look.x * eng.sun.w, alpha);
    return o;
}
