// A night thunderstorm over METROPOLIS's Manhattan. The city is drawn
// first, offscreen, as METROPOLIS lights it (a late afternoon); this pass
// turns it into night from its colour and depth: positions and normals
// from the depth, lit windows on the facades, sodium light from the
// streets, wet ground reflecting, rain haze, the storm's cloud base glowing
// orange over the city, and the lightning lighting all of it for an
// instant. It writes the city's depth on, so the bolts hide behind towers.
// DEPTH_T is filled in by the scene (multisampled or not).

import package::engine::math::sat;
import package::engine::hash::{hash21, hash13};
import package::engine::view::{eng, ray};

struct Storm {
    // Flash now (0..), the bolt's foot x, z (m), rain (0..1).
    a: vec4<f32>,
    // Clock (s), the rain's lean, windows lit (0..1), exposure.
    b: vec4<f32>,
    // The cloud base (m), city glow, sheet lightning in the cloud (0..),
    // the sheet's x.
    c: vec4<f32>,
};

@group(1) @binding(0) var<uniform> S: Storm;
@group(1) @binding(1) var city: texture_2d<f32>;
@group(1) @binding(2) var city_z: DEPTH_T;
@group(1) @binding(3) var noise_tex: texture_2d<f32>;
@group(1) @binding(4) var smp: sampler;

// Sample 0 of a multisampled depth, or level 0 of a plain one.
fn depth_at(q: vec2<i32>) -> f32 {
    return textureLoad(city_z, q, 0);
}

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_storm(@builtin(vertex_index) vi: u32) -> VOut {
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

fn tn(p: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(noise_tex, smp, p, 1.5);
}

fn size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(city));
}

fn depth(px: vec2<i32>) -> f32 {
    let q = clamp(px, vec2<i32>(0), size() - 1);
    return depth_at(q);
}

fn empty(d: f32) -> bool {
    return abs(d - eng.lens.w) < 1e-7;
}

// The world position of pixel px at depth d.
fn world(px: vec2<i32>, d: f32) -> vec3<f32> {
    let s = vec2<f32>(size());
    let uv = (vec2<f32>(px) + 0.5) / s;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = eng.inv_view_proj * vec4<f32>(ndc, d, 1.0);
    return h.xyz / h.w;
}

// The surface normal at pixel px from its neighbours' positions, the
// nearer of each pair (an edge's far side, or the empty sky, is skipped).
fn normal_at(px: vec2<i32>, p: vec3<f32>, ro: vec3<f32>) -> vec3<f32> {
    var e = vec3<f32>(0.0);
    var s = vec3<f32>(0.0);
    var best_e = 1e9;
    var best_s = 1e9;
    for (var k = 0; k < 4; k = k + 1) {
        let o = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1))[k];
        let d = depth(px + o);
        if (empty(d)) { continue; }
        let q = world(px + o, d) - p;
        let l = length(q);
        if (k < 2 && l < best_e) { best_e = l; e = q * select(-1.0, 1.0, k == 0); }
        if (k >= 2 && l < best_s) { best_s = l; s = q * select(-1.0, 1.0, k == 2); }
    }
    if (best_e > 1e8 || best_s > 1e8) { return vec3<f32>(0.0, 1.0, 0.0); }
    var n = cross(s, e);
    if (length(n) < 1e-9) { return vec3<f32>(0.0, 1.0, 0.0); }
    n = normalize(n);
    if (dot(n, ro - p) < 0.0) { n = -n; }
    return n;
}

// The flash's light at p: the bolt itself, and the cloud lit all over.
fn flash_at(p: vec3<f32>) -> f32 {
    let foot = vec3<f32>(S.a.y, 0.0, S.a.z);
    let near = vec3<f32>(foot.x, clamp(p.y, 0.0, S.c.x), foot.z);
    let d = length(p - near);
    return S.a.x * (0.35 + 2.5 / (1.0 + d * d / 1.2e6)) + S.c.z * 0.25;
}

// The night colour of a surface whose afternoon colour is `c`, at p with
// normal n.
fn night(c: vec3<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let albedo = c / (0.6 + max(max(c.r, c.g), c.b) * 0.6);
    // Sky glow and the streets' sodium light, strongest low down.
    var col = albedo * vec3<f32>(0.008, 0.009, 0.013);
    // Pools of street light, not a wash.
    let pools = smoothstep(0.45, 0.8, tn(p.xz / 120.0).x);
    let street = exp(-max(p.y, 0.0) / 25.0) * S.c.y * (0.04 + 0.2 * pools);
    col = col + albedo * vec3<f32>(1.0, 0.5, 0.2) * street;
    // Windows: facades (normals near level) cut into floors and bays.
    let facade = 1.0 - smoothstep(0.25, 0.5, abs(n.y));
    if (facade > 0.0 && p.y > 5.0) {
        let along = dot(p.xz, normalize(vec2<f32>(-n.z, n.x) + 1e-5));
        let wall = floor(dot(p.xz, n.xz) / 3.0);
        let cell = floor(vec2<f32>(along / 3.1, p.y / 3.7));
        let f = fract(vec2<f32>(along / 3.1, p.y / 3.7));
        let pane = step(0.18, f.x) * step(f.x, 0.82) * step(0.25, f.y) * step(f.y, 0.85);
        let h = hash13(vec3<f32>(cell, wall));
        let lit = step(h, S.b.z * (0.45 + 0.35 * hash21(cell.yy + wall)));
        let warm = mix(vec3<f32>(1.0, 0.72, 0.42), vec3<f32>(0.75, 0.85, 1.0), step(0.75, hash21(cell + 3.1)));
        col = col + warm * pane * lit * facade * (0.6 + 0.8 * hash21(cell * 1.7)) * 1.6;
    }
    // The flash shows the city as it is.
    col = col + albedo * vec3<f32>(0.75, 0.8, 1.0) * flash_at(p) * (0.4 + 0.6 * sat(n.y + 0.5));
    return col;
}

// The cloud base over the city, seen along rd.
fn sky(rd: vec3<f32>, ro: vec3<f32>) -> vec3<f32> {
    let up = max(rd.y, 0.02);
    let t = (S.c.x - ro.y) / up;
    let p = ro + rd * t;
    let q = p.xz / 2600.0 + vec2<f32>(S.b.x * 0.01, 0.0);
    let n = tn(q);
    let m = tn(q * 3.1 + 0.4);
    // Lumpy, dark, lit from below by the city and from inside by lightning.
    let lump = n.x * 0.65 + m.y * 0.35;
    let glow = exp(-t / 9000.0) * S.c.y;
    var c = vec3<f32>(0.008, 0.009, 0.012) + vec3<f32>(0.5, 0.24, 0.1) * glow * (0.3 + 0.7 * lump) * 0.1;
    let f = flash_at(p) + S.c.z * exp(-abs(p.x - S.c.w) / 4000.0);
    c = c + vec3<f32>(0.6, 0.65, 0.85) * f * (0.3 + 0.9 * lump) * 0.5;
    // Toward the horizon the rain closes in.
    let horizon = 1.0 - smoothstep(0.0, 0.25, rd.y);
    return mix(c, vec3<f32>(0.02, 0.02, 0.025) + vec3<f32>(0.3, 0.15, 0.06) * S.c.y * 0.12 + vec3<f32>(0.5, 0.55, 0.7) * S.a.x * 0.3, horizon);
}

// Rain: streaks in three sheets at 25, 70 and 180 m, in front of
// whatever is nearer than them.
fn rain(uv: vec2<f32>, dist: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0);
    let aspect = f32(size().x) / f32(size().y);
    for (var i = 0; i < 3; i = i + 1) {
        let fi = f32(i);
        let at = 25.0 * pow(2.8, fi);
        if (dist < at) { continue; }
        let k = 1.0 / (1.0 + fi);
        let lean = S.b.y * (1.0 - fi * 0.25);
        let q = vec2<f32>((uv.x * aspect + uv.y * lean) * 90.0 * (1.0 + fi), uv.y * 2.0 * (1.0 + fi) - S.b.x * (6.0 - fi));
        let col = floor(q.x);
        let h = hash21(vec2<f32>(col, fi));
        let y = fract(q.y * 0.35 + h * 5.0);
        let streak = smoothstep(0.0, 0.03, y) * (1.0 - smoothstep(0.03, 0.18, y)) * step(h, 0.55 * S.a.w);
        let x = abs(fract(q.x) - 0.5);
        let thin = 1.0 - smoothstep(0.03, 0.12, x);
        let light = 0.05 + S.a.x * 0.9 + 0.08 * S.c.y;
        c = c + vec3<f32>(0.7, 0.75, 0.85) * streak * thin * k * light;
    }
    return c;
}

@fragment
fn fs_storm(in: VOut) -> FOut {
    let px = vec2<i32>(in.pos.xy);
    let d = depth(px);
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let uv = in.pos.xy / vec2<f32>(size());
    var o: FOut;
    o.depth = d;
    var col: vec3<f32>;
    var dist = 1e9;
    if (empty(d) && rd.y < -0.002) {
        // Beyond the mapped city: the harbour, dark water catching the
        // city's glow and the flash.
        let w = ro + rd * (-ro.y / rd.y);
        let r = tn(w.xz / 40.0 + S.b.x * 0.2);
        let fres = pow(1.0 - sat(-rd.y), 4.0);
        col = vec3<f32>(0.01, 0.012, 0.016) + sky(reflect(rd, vec3<f32>(0.0, 1.0, 0.0)), w) * fres * (0.5 + 0.3 * r.x);
        dist = length(w - ro);
        let haze = 1.0 - exp(-dist / 2200.0);
        col = mix(col, vec3<f32>(0.03, 0.03, 0.04) + vec3<f32>(0.55, 0.6, 0.8) * S.a.x * 0.35, haze * 0.8);
    } else if (empty(d)) {
        col = sky(rd, ro);
    } else {
        let p = world(px, d);
        dist = length(p - ro);
        let n = normal_at(px, p, ro);
        let c = textureLoad(city, px, 0).rgb;
        col = night(c, p, n);
        // Wet ground: a mirror of the lit windows and the flash.
        if (n.y > 0.8 && p.y < 3.0) {
            let r = reflect(rd, n);
            var hitc = sky(r, p) * 0.4;
            var q = p;
            for (var i = 0; i < 14; i = i + 1) {
                q = q + r * (6.0 + f32(i) * f32(i) * 2.0);
                let clip = eng.view_proj * vec4<f32>(q, 1.0);
                let s = clip.xy / clip.w;
                if (abs(s.x) > 1.0 || abs(s.y) > 1.0) { break; }
                let spx = vec2<i32>(vec2<f32>((s.x * 0.5 + 0.5), (0.5 - s.y * 0.5)) * vec2<f32>(size()));
                let sd = depth(spx);
                if (!empty(sd) && sd > clip.z / clip.w) {
                    let sp = world(spx, sd);
                    hitc = night(textureLoad(city, spx, 0).rgb, sp, vec3<f32>(r.x, 0.0, r.z) * -1.0);
                    break;
                }
            }
            let fres = 0.25 + 0.6 * pow(1.0 - sat(dot(-rd, n)), 3.0);
            let ripple = 0.7 + 0.3 * tn(p.xz / 3.0 + S.b.x * 0.3).x;
            col = mix(col, hitc * ripple, fres * 0.7 * S.a.w);
        }
        // The rain's haze.
        let haze = 1.0 - exp(-dist / 2200.0);
        let air = vec3<f32>(0.012, 0.012, 0.016) + vec3<f32>(0.35, 0.17, 0.07) * S.c.y * 0.06 + vec3<f32>(0.55, 0.6, 0.8) * S.a.x * 0.35;
        col = mix(col, air, haze * (0.5 + 0.5 * S.a.w));
    }
    col = col + rain(uv, dist);
    // Nothing infinite or undefined reaches the bloom.
    col = clamp(col, vec3<f32>(0.0), vec3<f32>(60.0));
    o.colour = vec4<f32>(col * S.b.w, 1.0);
    return o;
}
