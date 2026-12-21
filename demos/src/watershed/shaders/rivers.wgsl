// Rivers as light: every stretch of river one instanced quad, drawn on the
// globe (Earth radii, y to the north pole) or on a close-up's terrain
// (local metres, x east, z south), as wide as its discharge, glowing,
// with pulses running downstream along each reach's real distance to the
// sea. The same quads draw a drop's way to the sea and the simulated rain,
// where `dn` holds the kilometre (or second) each point is reached at.

import package::engine::math::{PI, TAU, sat};
import package::engine::view::eng;

struct Lines {
    // Space (0 globe, 1 local), width (px at 1080p), smallest discharge
    // shown (m3/s), exposure.
    a: vec4<f32>,
    // Reveal: furthest-source distance lit so far (km; < 0 all), its soft
    // edge (km), pulse speed (km/s), pulse spacing (km).
    b: vec4<f32>,
    // The close-up's Web Mercator west and north edges, its span, height scale.
    c: vec4<f32>,
    // The close-up's rect in local metres: x, z, w, d.
    d: vec4<f32>,
    // Endorheic glow, glow of the rest, basin hues (0 ice blue, 1 hues),
    // glow inside the box.
    e: vec4<f32>,
    // The box (lon0, lat0, lon1, lat1).
    box: vec4<f32>,
    // A trail: head (km or s; < -1e8 none), tail length, lit floor behind the
    // head, pulse amount.
    f: vec4<f32>,
    // Glow of each of 48 basin slots (slot 1 is .x of the first).
    slots: array<vec4<f32>, 12>,
};

@group(1) @binding(0) var<uniform> L: Lines;
@group(1) @binding(1) var height: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

struct Seg {
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    @location(2) dn: vec2<f32>,
    @location(3) up: vec2<f32>,
    @location(4) q: f32,
    @location(5) info: u32,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    // Along the line from its start and across it (pixels), its length and
    // its half width.
    @location(0) at: vec4<f32>,
    @location(1) colour: vec3<f32>,
};

fn merc_y(lat: f32) -> f32 {
    let l = clamp(lat, -85.05, 85.05) * PI / 180.0;
    return (1.0 - log(tan(PI * 0.25 + l * 0.5)) / PI) * 0.5;
}

// A point of the line in the view's space.
fn place(ll: vec2<f32>) -> vec3<f32> {
    if (L.a.x < 0.5) {
        let lo = ll.x * PI / 180.0;
        let la = ll.y * PI / 180.0;
        return vec3<f32>(cos(la) * sin(lo), sin(la), cos(la) * cos(lo)) * 1.00006;
    }
    let u = ((ll.x + 180.0) / 360.0 - L.c.x) / L.c.z;
    let v = (merc_y(ll.y) - L.c.y) / L.c.z;
    let h = textureSampleLevel(height, smp, vec2<f32>(u, v), 0.0).r;
    return vec3<f32>(L.d.x + u * L.d.z, h * L.c.w + 25.0 * L.c.w, L.d.y + v * L.d.w);
}

fn hue_rgb(h: f32) -> vec3<f32> {
    let k = vec3<f32>(0.0, 0.33, 0.67);
    return 0.5 + 0.5 * cos(TAU * (h + k));
}

fn slot_glow(slot: u32) -> f32 {
    if (slot == 0u || slot > 48u) { return 0.0; }
    let i = slot - 1u;
    return L.slots[i / 4u][i % 4u];
}

@vertex
fn vs_line(@builtin(vertex_index) vi: u32, s: Seg) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(0.0, 0.0, -2.0, 1.0);
    o.at = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    o.colour = vec3<f32>(0.0);
    let corner = vi % 6u;
    var along = array<f32, 6>(0.0, 1.0, 0.0, 0.0, 1.0, 1.0);
    var side = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let t = along[corner];
    let dn = mix(s.dn.x, s.dn.y, t);
    let up = mix(s.up.x, s.up.y, t);
    // How bright: by discharge, the reveal, the trail, basins and the box.
    // Strength by discharge: a trickle faint, a great river full.
    let w = sat(log(1.0 + s.q) / log(1.0 + 100000.0));
    var lit = 0.06 + 0.94 * w * sqrt(w);
    if (L.a.z > 0.0) {
        if (s.q < L.a.z * 0.25) { return o; }
        lit = lit * sat(s.q / L.a.z);
    }
    if (L.b.x >= 0.0) {
        lit = lit * sat((L.b.x - up) / max(L.b.y, 1e-3) + 0.5);
    }
    var trail = 1.0;
    if (L.f.x > -1e8) {
        if (dn > L.f.x) { return o; }
        trail = L.f.z + exp(-(L.f.x - dn) / max(L.f.y, 1e-4)) * (1.0 - L.f.z);
        lit = 1.0;
    }
    let slot = s.info & 0xffu;
    let hue = f32((s.info >> 8u) & 0xffu) / 255.0;
    let endo = (s.info & (1u << 20u)) != 0u;
    let mid = mix(s.a, s.b, 0.5);
    let in_box = mid.x > L.box.x && mid.x < L.box.z && mid.y > L.box.y && mid.y < L.box.w;
    let glow = slot_glow(slot);
    var base = select(L.e.y, L.e.x, endo) * (1.0 - sat(glow) * 0.5) + glow * 0.3;
    if (in_box) { base = base + L.e.w * select(0.25, 1.0, endo); }
    let pulse_phase = (dn + eng.clock.x * L.b.z) / max(L.b.w, 1e-3);
    let pulse = pow(0.5 + 0.5 * sin(TAU * pulse_phase), 6.0);
    var bright = lit * trail * base * (1.0 + L.f.w * pulse);
    if (bright < 1e-4) { return o; }
    // Colour: small streams deep blue, great rivers ice white; basins in
    // their hues; inland rivers amber.
    let big = sat(log(1.0 + s.q) / log(1.0 + 50000.0));
    var c = mix(vec3<f32>(0.08, 0.32, 1.0), vec3<f32>(0.55, 0.9, 1.0), big);
    c = mix(c, mix(hue_rgb(hue), vec3<f32>(0.6, 0.8, 1.0), 0.45), L.e.z);
    c = mix(c, vec3<f32>(1.0, 0.75, 0.45), sat(glow * 0.6));
    if (endo) { c = mix(c, vec3<f32>(1.0, 0.5, 0.12) * 1.3, sat(L.e.x * 4.0)); }
    // A drop's own way: warm white.
    if ((s.info & (1u << 21u)) != 0u) { c = vec3<f32>(1.0, 0.85, 0.6) * 1.6; }
    // On the globe, rivers seen edge-on at the limb fade (they would pile up).
    if (L.a.x < 0.5) {
        let pm = place(mid);
        bright = bright * sat(dot(normalize(pm), normalize(eng.eye.xyz - pm)) * 4.0);
    }
    // Over a close-up, the haze takes the far rivers.
    if (L.a.x > 0.5) {
        bright = bright * exp(-length(place(mid) - eng.eye.xyz) / 45000.0);
    }
    // The quad, in pixels.
    let pa = eng.view_proj * vec4<f32>(place(s.a), 1.0);
    let pb = eng.view_proj * vec4<f32>(place(s.b), 1.0);
    if (pa.w <= 1e-6 || pb.w <= 1e-6) { return o; }
    let px = eng.viewport.xy * 0.5;
    let sa = pa.xy / pa.w * px;
    let sb = pb.xy / pb.w * px;
    var dir = sb - sa;
    let len = length(dir);
    dir = select(vec2<f32>(1.0, 0.0), dir / max(len, 1e-4), len > 1e-4);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let unit = eng.viewport.y / 1080.0;
    let half = L.a.y * unit * (0.35 + 0.85 * sqrt(sat(log(1.0 + s.q) / log(1.0 + 200000.0))) * 3.0);
    let reach = half * 1.8 + 1.0 * unit;
    let p = select(pa, pb, t > 0.5);
    let sp = select(sa, sb, t > 0.5) + dir * (t * 2.0 - 1.0) * reach + nrm * side[corner] * reach;
    o.pos = vec4<f32>(sp / px * p.w, p.z, p.w);
    o.at = vec4<f32>(t * len + (t * 2.0 - 1.0) * reach, side[corner] * reach, len, half);
    o.colour = c * bright * L.a.w * 0.5;
    return o;
}

@fragment
fn fs_line(in: VOut) -> @location(0) vec4<f32> {
    // The distance to the segment: a capsule, so joints do not double up.
    let x = in.at.x - clamp(in.at.x, 0.0, in.at.z);
    let d = length(vec2<f32>(x, in.at.y));
    let half = max(in.at.w, 0.3);
    let core = sat(1.0 - d / half);
    let halo = exp(-d * d / max(half * half * 1.5, 0.5));
    return vec4<f32>(in.colour * (core * 0.8 + halo * 0.6), 0.0);
}
