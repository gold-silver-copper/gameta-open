// The swarm, one thread per animal. Mode 0: a fish school milling in a
// torus round its centre, as real schools do. Mode 1: a cloud of glowing
// animals in a curl-noise current, held round the centre, thrown out by
// crashes and drawn into a spiral as the scene builds.

import package::engine::hash::hash11;
import package::engine::noise::{hash33, gnoise};
import package::engine::view::eng;
import package::vents::{chimney, mound_base};

struct Sim {
    a: vec4<f32>,      // dt, mode, kick, reset (1 to scatter afresh)
    centre: vec4<f32>, // xyz, radius
    b: vec4<f32>,      // spiral morph, pluck, crash, unused
    threat: vec4<f32>, // a predator: xyz, radius of fear
};

struct Fish {
    pos: vec4<f32>,
    vel: vec4<f32>,
};

@group(1) @binding(0) var<storage, read_write> fish: array<Fish>;
@group(1) @binding(1) var<uniform> S: Sim;

fn vnoise(p: vec3<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash33(i), hash33(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
                   mix(hash33(i + vec3<f32>(0.0, 1.0, 0.0)), hash33(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y),
               mix(mix(hash33(i + vec3<f32>(0.0, 0.0, 1.0)), hash33(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
                   mix(hash33(i + vec3<f32>(0.0, 1.0, 1.0)), hash33(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y), u.z);
}

// A divergence-free current: the curl of a noise field.
fn curl(p: vec3<f32>) -> vec3<f32> {
    let e = 0.1;
    let dx = vec3<f32>(e, 0.0, 0.0);
    let dy = vec3<f32>(0.0, e, 0.0);
    let dz = vec3<f32>(0.0, 0.0, e);
    let px = (vnoise(p + dx) - vnoise(p - dx)) / (2.0 * e);
    let py = (vnoise(p + dy) - vnoise(p - dy)) / (2.0 * e);
    let pz = (vnoise(p + dz) - vnoise(p - dz)) / (2.0 * e);
    return vec3<f32>(py.z - pz.y, pz.x - px.z, px.y - py.x);
}

// ---- shrimp on the chimneys (mode 3): the chimneys and bumps of vents.wgsl

// Where shrimp `fi` sits at time t: on the wall of a chimney, in one of a
// dozen swarms per chimney, crawling and jostling; a kick shivers them.
// Real Rimicaris swarms pack the warm walls near the orifices.
fn shrimp(fi: f32, t: f32, kick: f32) -> vec3<f32> {
    let u = hash11(fi * 0.731 + 0.17);
    // Most on the big chimney.
    var k = 0;
    if (u > 0.45) { k = 1 + i32(floor((u - 0.45) / 0.55 * 4.0)); }
    k = min(k, 4);
    let ch = chimney(k);
    let base = vec3<f32>(ch.x, mound_base(ch.xy) - 0.5, ch.y);
    // The swarm it belongs to: a swarm_id on the wall.
    let swarm_id = floor(hash11(fi * 1.913 + 3.1) * 7.0);
    let pa = hash11(swarm_id * 7.31 + f32(k) * 3.7) * 6.2831853;
    let py = mix(0.3, 0.88, hash11(swarm_id * 2.17 + f32(k) * 1.3));
    // Spread round the swarm_id centre, denser in the middle.
    let g = vec2<f32>(hash11(fi * 3.7 + 0.9) + hash11(fi * 5.1 + 0.2) - 1.0, hash11(fi * 6.3 + 0.4) + hash11(fi * 2.9 + 0.7) - 1.0);
    let wander = vec2<f32>(sin(t * (0.3 + hash11(fi * 9.1) * 0.5) + fi), cos(t * (0.25 + hash11(fi * 4.3) * 0.4) + fi * 1.7));
    let ang = pa + g.x * 0.9 + wander.x * 0.08;
    let y = clamp(py + g.y * 0.13 + wander.y * 0.012, 0.03, 0.97);
    let hh = ch.z;
    var r = mix(ch.w, ch.w * 0.32, y);
    let q = vec3<f32>(cos(ang) * r, y * hh, sin(ang) * r);
    // On the knobs, not inside them (the same bumps as the chimney's SDF).
    let knob = gnoise(q * 1.8 + f32(k) * 7.0) * 0.18 + gnoise(q * 5.0) * 0.05;
    let flange = smoothstep(0.08, 0.0, abs(fract(q.y * 0.42 + f32(k) * 0.3) - 0.5) - 0.42) * 0.25 * (1.0 - y);
    r = r + max(knob + flange, 0.0) + 0.05 + kick * 0.05 * hash11(fi * 8.8);
    return base + vec3<f32>(cos(ang) * r, y * hh, sin(ang) * r);
}

@compute @workgroup_size(64)
fn cs_sim(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= arrayLength(&fish)) { return; }
    let fi = f32(i);
    var f = fish[i];
    let c = S.centre.xyz;
    let r = S.centre.w;
    let dt = S.a.x;
    let t = eng.clock.x;
    let mode = S.a.y;
    if (mode > 2.5) {
        let p = shrimp(fi, t, S.a.z);
        let v = shrimp(fi, t + 0.25, 0.0) - shrimp(fi, t - 0.25, 0.0);
        fish[i].pos = vec4<f32>(p, 0.001 + hash11(fi * 5.3));
        fish[i].vel = vec4<f32>(v, 0.0);
        return;
    }
    if (mode > 1.5) { return; }
    // Scatter afresh after a jump, or if it has strayed far.
    if (S.a.w > 0.5 || f.pos.w == 0.0 || length(f.pos.xyz - c) > r * 6.0) {
        let u = vec3<f32>(hash11(fi * 1.7 + 0.3), hash11(fi * 2.9 + 1.1), hash11(fi * 0.37 + 4.2));
        let th = u.x * 6.2831853;
        let ph = acos(u.y * 2.0 - 1.0);
        let rr = r * pow(u.z, 0.33);
        f.pos = vec4<f32>(c + vec3<f32>(sin(ph) * cos(th), cos(ph) * 0.9, sin(ph) * sin(th)) * rr, 0.001 + hash11(fi * 5.3));
        f.vel = vec4<f32>(0.0);
    }
    var p = f.pos.xyz;
    var v = f.vel.xyz;
    let rel = p - c;
    let seed = f.pos.w;
    if (mode < 0.5) {
        // Mill: swim round the y axis on a torus of radius r, keeping to it.
        let horiz = vec2<f32>(rel.x, rel.z);
        let fr = max(length(horiz), 1e-3);
        let tang = vec3<f32>(-rel.z, 0.0, rel.x) / fr;
        let ring = r * (0.75 + 0.5 * fract(seed * 7.0));
        // b.x lets the school stand taller (a shrimp swarm up a chimney).
        let dy = rel.y - clamp(rel.y, -S.b.x, S.b.x);
        let to_ring = vec3<f32>(rel.x / fr * (ring - fr), -dy * 1.5, rel.z / fr * (ring - fr));
        let speed = (0.6 + 0.25 * r) * (1.0 + 0.3 * fract(seed * 3.0));
        let want = tang * speed + to_ring * 0.8 + vnoise(p * (0.9 / r) + t * 0.2) * speed * 0.4;
        v = v + (want - v) * min(dt * 2.5, 1.0);
        // A crash startles them outward.
        v = v + normalize(rel + vec3<f32>(1e-3)) * S.b.z * 8.0 * dt;
        // A predator passing: each fish darts away from it when it comes
        // within its fear radius, and the school splits round it.
        if (S.threat.w > 0.0) {
            let away = p - S.threat.xyz;
            let dd = length(away);
            let fear = clamp(1.0 - dd / S.threat.w, 0.0, 1.0);
            v = v + away / max(dd, 1e-3) * fear * fear * 40.0 * dt;
        }
    } else {
        // Drift in the current, held loosely round the centre.
        let flow = curl(p * 0.12 + vec3<f32>(0.0, t * 0.05, 0.0)) * 0.9;
        var want = flow - rel * 0.06;
        // The build: drawn into a slowly turning spiral of arms.
        let morph = S.b.x;
        if (morph > 0.0) {
            let k = fract(seed * 17.0);
            let arm = floor(fract(seed * 5.0) * 3.0);
            let ang = k * 9.0 + arm * 2.094 + t * 0.25;
            let rad = r * (0.15 + k * 1.1);
            let goal = c + vec3<f32>(cos(ang) * rad, (fract(seed * 23.0) - 0.5) * r * 0.45 + sin(k * 12.0 + t) * 1.2, sin(ang) * rad);
            want = mix(want, (goal - p) * 0.9, morph);
        }
        v = v + (want - v) * min(dt * 1.5, 1.0);
        // A crash throws them out; a kick shivers them.
        v = v + normalize(rel + vec3<f32>(1e-3)) * (S.b.z * 10.0 + S.a.z * 0.8) * dt;
    }
    p = p + v * dt;
    // Each animal's own flash after a pluck decays.
    var flash = f.vel.w * exp(-dt * 6.0);
    if (S.b.y > 0.9 && hash11(seed * 91.0 + floor(t * 8.0)) < 0.08) { flash = 2.0; }
    fish[i].pos = vec4<f32>(p, seed);
    fish[i].vel = vec4<f32>(v, flash);
}
