// The sky for the sun where it really is: day blue, the orange of a low
// sun, twilight, night with stars and the city's glow; a thin cloud
// layer; fog that takes the sky's colour.

import package::engine::math::sat;
import package::engine::hash::hash13;
import package::engine::view::eng;
import package::common::{V, FOut, fullscreen, fbm2, ray_dir};

fn sun_colour() -> vec3<f32> {
    let e = V.sun.y;
    let c = mix(vec3<f32>(1.6, 0.42, 0.12), vec3<f32>(1.0, 0.95, 0.88), smoothstep(-0.02, 0.4, e));
    return c * smoothstep(-0.04, 0.03, e) * V.sun.w;
}

fn sky_base(rd: vec3<f32>) -> vec3<f32> {
    let s = V.sun.xyz;
    let e = s.y;
    let up = max(rd.y, 0.0);
    let h = 1.0 - up;
    let c = dot(rd, s);
    let toward = pow(sat(c * 0.5 + 0.5), 3.0);
    let day = mix(vec3<f32>(0.09, 0.22, 0.58), vec3<f32>(0.55, 0.66, 0.82), pow(h, 3.0));
    let dusk_h = mix(vec3<f32>(0.30, 0.20, 0.38), vec3<f32>(1.7, 0.62, 0.22), toward);
    let dusk = mix(vec3<f32>(0.05, 0.08, 0.24), dusk_h, pow(h, 2.4));
    let glow = V.lamp.rgb * 0.02 * V.sky.x * pow(h, 6.0);
    let night = mix(vec3<f32>(0.0015, 0.002, 0.006), vec3<f32>(0.008, 0.008, 0.012), pow(h, 4.0)) + glow;
    var col = mix(night, dusk, smoothstep(-0.2, -0.03, e));
    col = mix(col, day, smoothstep(0.03, 0.35, e));
    // Haze about the sun.
    col = col + sun_colour() * (pow(sat(c), 10.0) * 0.35 + pow(sat(c), 64.0) * 0.6) * smoothstep(-0.05, 0.05, rd.y + 0.02);
    return col;
}

fn clouds(rd: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let cover = V.data.w;
    if (cover <= 0.0 || rd.y <= 0.01) { return base; }
    let p = rd.xz / (rd.y + 0.12) * 9.0 + vec2<f32>(eng.clock.x * 0.02, eng.clock.x * 0.008);
    let d = fbm2(p, 6);
    let a = smoothstep(0.75 - cover * 0.35, 0.9 - cover * 0.3, d) * smoothstep(0.01, 0.12, rd.y) * 0.8;
    let lit = sun_colour() * (0.55 + 0.6 * pow(sat(dot(rd, V.sun.xyz) * 0.5 + 0.5), 2.0));
    let dark = sky_base(vec3<f32>(rd.x, 0.9, rd.z)) * 0.5;
    let night = vec3<f32>(0.004, 0.004, 0.006) + V.lamp.rgb * 0.004 * V.sky.x;
    let cc = mix(night, dark + lit * 0.5, smoothstep(-0.15, 0.05, V.sun.y));
    return mix(base, cc, a * 0.85);
}

fn stars(rd: vec3<f32>) -> vec3<f32> {
    let q = rd * 220.0;
    let i = floor(q);
    let r = hash13(i);
    let f = fract(q) - 0.5;
    let star = step(0.985, r) * smoothstep(0.25, 0.0, length(f)) * (0.5 + 2.5 * hash13(i + 7.0));
    let tw = 0.7 + 0.3 * sin(eng.clock.x * 3.0 + r * 40.0);
    return vec3<f32>(0.9, 0.95, 1.1) * star * tw * smoothstep(-0.05, -0.2, V.sun.y) * smoothstep(0.0, 0.15, rd.y);
}

fn sky_full(rd: vec3<f32>) -> vec3<f32> {
    var col = sky_base(rd) + stars(rd);
    // The disc.
    let c = dot(rd, V.sun.xyz);
    col = col + sun_colour() * smoothstep(0.99965, 0.99985, c) * 40.0 * step(-0.005, rd.y);
    col = clouds(rd, col);
    if (rd.y < 0.0) {
        col = mix(col, sky_base(vec3<f32>(rd.x, 0.0, rd.z)) * 0.6, sat(-rd.y * 8.0));
    }
    return col;
}

// Light from the whole sky, by the direction a surface faces.
fn ambient(n: vec3<f32>) -> vec3<f32> {
    let skyc = sky_base(normalize(vec3<f32>(n.x * 0.5, 1.0, n.z * 0.5)));
    let ground = vec3<f32>(0.18, 0.16, 0.14) * (sun_colour() * 0.25 + skyc * 0.6);
    return mix(ground, skyc, n.y * 0.5 + 0.5) * 0.5;
}

fn fog(c: vec3<f32>, wpos: vec3<f32>) -> vec3<f32> {
    let d = wpos - eng.eye.xyz;
    let dist = length(d);
    let rd = d / max(dist, 1e-3);
    // Thicker near the ground.
    var k = V.sky.y * (0.35 + 0.65 * exp(-max(min(wpos.y, eng.eye.y), 0.0) / 250.0));
    // Data views see through the haze.
    k = k * (1.0 - 0.8 * V.data.y * step(0.5, V.data.x));
    let f = 1.0 - exp(-dist * k);
    let fc = sky_base(normalize(vec3<f32>(rd.x, max(rd.y, 0.0) * 0.3 + 0.01, rd.z)));
    return mix(c, fc, f);
}

fn expose(c: vec3<f32>) -> vec4<f32> {
    // Nothing in the scene is brighter than this (a stray hot pixel would
    // bloom into a square).
    return vec4<f32>(min(c * V.sky.w, vec3<f32>(30.0)), 1.0);
}

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> FOut {
    return fullscreen(vi);
}

@fragment
fn fs_sky(in: FOut) -> @location(0) vec4<f32> {
    let rd = ray_dir(in.ndc);
    return expose(sky_full(rd));
}
