// Glowing points: marine snow (and bubbles) round the camera, the swarm
// the compute pass moves, and the Argo floats on the globe.

import package::engine::math::{PI, sat};
import package::engine::hash::hash11;
import package::engine::view::eng;
import package::base::{P, ray_dir, transmit, aspect, focal};
import package::vents::{N_CHIMNEYS, chimney, vent_top, lamps};

struct Fish {
    pos: vec4<f32>,  // xyz, seed
    vel: vec4<f32>,  // xyz, flash
};

@group(1) @binding(6) var<storage, read> swarm: array<Fish>;
@group(1) @binding(7) var<storage, read> floats: array<vec4<f32>>;

struct DotOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

@fragment
fn fs_dot(in: DotOut) -> @location(0) vec4<f32> {
    let r = length(in.local);
    let core = exp(-r * r * 9.0);
    let halo = exp(-r * 3.0) * 0.25;
    let a = (core + halo * in.colour.a) * (1.0 - smoothstep(0.85, 1.0, r));
    return vec4<f32>(in.colour.rgb * a, 0.0);
}

fn off_dot() -> DotOut {
    var o: DotOut;
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.local = vec2<f32>(0.0);
    o.colour = vec4<f32>(0.0);
    return o;
}

// A camera-facing quad of half-size `size` (world units) at `p`, at least
// `min_px` pixels across so far points still twinkle.
fn billboard(p: vec3<f32>, size: f32, vi: u32, colour: vec4<f32>) -> DotOut {
    return oriented(p, size, vi, colour, vec2<f32>(1.0, 0.0));
}

// A billboard turned so its local x runs along screen direction `axis`.
fn oriented(p: vec3<f32>, size: f32, vi: u32, colour: vec4<f32>, axis: vec2<f32>) -> DotOut {
    let corner = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    var cs = corner;
    let k0 = cs[vi % 6u];
    let ax = axis / max(length(axis), 1e-6);
    let k = vec2<f32>(k0.x * ax.x - k0.y * ax.y, k0.x * ax.y + k0.y * ax.x);
    let clip = eng.view_proj * vec4<f32>(p, 1.0);
    if (clip.w <= 0.0) { return off_dot(); }
    // Size in clip space, with
    // a floor of about a pixel and a half.
    var s = size * focal();
    let min_s = 0.0035 * clip.w;
    var fade = 1.0;
    if (s < min_s) {
        fade = s / min_s;
        s = min_s;
    }
    var o: DotOut;
    o.clip = clip + vec4<f32>(k.x * s / aspect(), k.y * s, 0.0, 0.0);
    o.local = k0;
    o.colour = vec4<f32>(colour.rgb * fade * fade, colour.a);
    return o;
}

@vertex
fn vs_snow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> DotOut {
    let fi = f32(ii);
    // Scene units per metre (km scenes are 0.001).
    var unit = P.site2.y;
    if (unit <= 0.0) { unit = 1.0; }
    let box = vec3<f32>(36.0, 24.0, 36.0) * unit;
    let cam = eng.eye.xyz;
    let t = eng.clock.x;
    let h = vec3<f32>(hash11(fi * 1.31 + 0.1), hash11(fi * 2.17 + 0.7), hash11(fi * 0.73 + 2.3));
    let bubbles = P.b.y;
    // Marine snow sinks and drifts; bubbles race up and wobble.
    var drift = vec3<f32>(sin(t * 0.3 + fi) * 0.05, -0.04, 0.02) * t;
    if (bubbles > 0.0 && h.x < bubbles) {
        drift = vec3<f32>(sin(t * 3.0 + fi) * 0.08, 1.6 + h.y * 0.8, 0.0) * t;
    }
    let rel = fract((h * box + drift * unit - cam) / box) - 0.5;
    let p = cam + rel * box;
    let dist = length(rel * box) / unit;
    // Seen by the daylight above or by the submersible's own lamps.
    let day = transmit(P.hits.x) * eng.sun.w;
    let lamp = exp(-dist * 0.12) * P.a.w;
    let edge = 1.0 - smoothstep(0.35, 0.5, max(abs(rel.x), max(abs(rel.y), abs(rel.z))));
    var col = (day * 0.12 + vec3<f32>(0.55, 0.6, 0.65) * lamp * 0.8 + vec3<f32>(0.02, 0.05, 0.08)) * edge * P.layers.x;
    var size = (0.008 + 0.012 * h.y) * unit;
    if (bubbles > 0.0 && h.x < bubbles) {
        col = vec3<f32>(0.8, 0.95, 1.0) * edge * 1.4 * (0.4 + day);
        size = (0.01 + 0.03 * h.z) * unit;
    }
    return billboard(p, size, vi, vec4<f32>(col, 0.2));
}

// The swarm: silver glints of a fish school in daylight (scene.w 0), or a
// bioluminescent cloud (1) that flashes on the plucks and ripples on the kick.
@vertex
fn vs_swarm(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> DotOut {
    let f = swarm[ii];
    let p = f.pos.xyz;
    let seed = f.pos.w;
    let t = eng.clock.x;
    let amt = P.layers.y;
    if (P.scene.w > 2.5) {
        // A vent shrimp on a chimney wall: a pale sliver along its crawl,
        // seen by the submersible's lamps, rosy near the hot orifices.
        let fwd = ray_dir(vec2<f32>(0.0, 0.0));
        let to_eye = normalize(eng.eye.xyz - p);
        var n = vec3<f32>(0.0, 0.0, 0.0);
        var near_top = 0.0;
        var best = 1e9;
        for (var k = 0; k < N_CHIMNEYS; k = k + 1) {
            let ch = chimney(k);
            let d = length(p.xz - ch.xy);
            if (d < best) {
                best = d;
                n = normalize(vec3<f32>(p.x - ch.x, 0.15, p.z - ch.y));
                near_top = exp(-length(p - vent_top(k)) * 0.5);
            }
        }
        let lit = lamps(p, n, eng.eye.xyz, fwd) + vec3<f32>(0.01, 0.02, 0.03);
        let tint = mix(vec3<f32>(0.55, 0.45, 0.42), vec3<f32>(0.8, 0.42, 0.3), near_top);
        let rim = 0.35 + 0.65 * sat(dot(n, to_eye) + 0.3);
        let col = (tint * lit * rim + vec3<f32>(1.0, 0.3, 0.06) * near_top * 0.25) * amt;
        let v = normalize(f.vel.xyz + vec3<f32>(1e-4, 2e-4, 3e-4));
        let c0 = eng.view_proj * vec4<f32>(p, 1.0);
        let c1 = eng.view_proj * vec4<f32>(p + v * 0.05, 1.0);
        let axis = (c1.xy / max(c1.w, 1e-4) - c0.xy / max(c0.w, 1e-4)) * vec2<f32>(aspect(), 1.0);
        return oriented(p, 0.035 * (0.8 + 0.4 * fract(seed * 7.0)), vi, vec4<f32>(col, 0.1), axis + vec2<f32>(1e-5, 0.0));
    }
    if (P.scene.w < 0.5) {
        // A fish: a sliver that flashes silver when its flank turns to the sun.
        let v = normalize(f.vel.xyz + vec3<f32>(1e-4, 2e-4, 3e-4));
        let side = normalize(cross(v, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-4, 0.0, 0.0));
        let sun = normalize(eng.sun.xyz);
        let view = normalize(eng.eye.xyz - p);
        let glint = pow(sat(abs(dot(reflect(-sun, side), view))), 12.0);
        let day = transmit(P.hits.x + 5.0) * eng.sun.w;
        let lamp = vec3<f32>(0.9, 0.6, 0.5) * P.a.w * 4.0 / (1.0 + dot(p - eng.eye.xyz, p - eng.eye.xyz) * 0.02);
        let col = (vec3<f32>(0.02, 0.03, 0.035) + day * (0.25 + glint * 3.0) + lamp * (0.3 + glint)) * amt;
        // Lengthwise along its swimming, on screen.
        let c0 = eng.view_proj * vec4<f32>(p, 1.0);
        let c1 = eng.view_proj * vec4<f32>(p + v * 0.2, 1.0);
        let axis = (c1.xy / max(c1.w, 1e-4) - c0.xy / max(c0.w, 1e-4)) * vec2<f32>(aspect(), 1.0);
        return oriented(p, P.d.x * (0.8 + 0.4 * fract(seed * 7.0)), vi, vec4<f32>(col, 0.1), axis + vec2<f32>(1e-5, 0.0));
    }
    // A glowing animal: a slow breath of its own, a flash on the plucks for
    // a third of them, and a ripple from the centre on the kick.
    let d = length(p - eng.eye.xyz);
    let breath = 0.25 + 0.25 * sin(t * (0.7 + fract(seed * 13.0)) + seed * 40.0);
    let flash = P.pulse.w * step(fract(seed * 31.0), 0.33) * 3.0;
    let r = length(p - P.c.xyz);
    let ripple = exp(-pow(r - (1.0 - P.hits.z) * 14.0, 2.0) * 0.4) * P.hits.z * 2.0;
    let hue = fract(seed * 3.0);
    let base = mix(vec3<f32>(0.1, 0.6, 1.0), vec3<f32>(0.2, 1.0, 0.6), hue);
    let col = base * (breath + flash + ripple + f.vel.w) * amt * exp(-d * 0.015);
    return billboard(p, 0.035 + 0.03 * fract(seed * 5.0), vi, vec4<f32>(col, 1.0));
}

// A fish against the light: an opaque sliver, its flank flashing silver.
@fragment
fn fs_fish(in: DotOut) -> @location(0) vec4<f32> {
    let r = length(in.local * vec2<f32>(1.0, 3.2));
    let a = (1.0 - smoothstep(0.6, 1.0, r)) * 0.85;
    return vec4<f32>(in.colour.rgb * a, a);
}

@vertex
fn vs_argo(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> DotOut {
    let f = floats[ii];
    let lat = f.x * PI / 180.0;
    let lon = f.y * PI / 180.0;
    let c = cos(lat);
    let g = vec3<f32>(c * sin(lon), sin(lat), c * cos(lon));
    // Each float rises in turn, newest last, as the scene reveals them.
    let order = fract(f32(ii) * 0.6180339);
    let show = sat((P.layers.z * 1.3 - order) * 4.0);
    if (show <= 0.0) { return off_dot(); }
    // Behind the globe: hidden by its depth anyway; skip the work.
    if (dot(g, normalize(eng.eye.xyz)) < -0.1) { return off_dot(); }
    let fresh = exp(-f.z * 0.15);
    let pulse = 1.0 + P.hits.z * 0.6;
    let col = mix(vec3<f32>(0.4, 1.0, 1.4), vec3<f32>(1.6, 1.6, 1.4), fresh) * show * pulse * 1.3;
    return billboard(g * 1.004, 0.0035, vi, vec4<f32>(col, 0.6));
}
