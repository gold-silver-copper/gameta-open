// The Earth, traced per pixel from the engine's view, inside and out.
//
// Opaque, it is a ball that can be cut: a wedge or a half removed by
// planes through the centre, or everything outside a radius peeled away.
// The faces show the layers at their PREM radii (crust from CRUST1.0
// above its Moho, olivine mantle, the transition zone, bridgmanite, D'',
// the liquid outer core, the solid inner core), glowing at an estimated
// temperature, tinted by the TX2019slab shear-wave anomalies.
//
// As glass, the mantle is clear and the tomography stands in it as
// surfaces: slow (hot) material in red, fast (cold) slabs in blue, over
// a core that glows. Over either: the crust's thickness or the field's
// strength as maps, the night lights, the air and the aurora.

import package::engine::math::{PI, TAU, sat, rsi};
import package::engine::view::{eng, ray};
import package::engine::noise::{gnoise, fbm};
import package::engine::hash::hash13;

struct Planet {
    // Plane A's normal, cut mode (0 none, 1 wedge, 2 half).
    cut_a: vec4<f32>,
    // Plane B's normal, peel radius (everything outside it is gone).
    cut_b: vec4<f32>,
    // Exposure, glass (0 opaque, 1 glass), crust map, field map.
    look: vec4<f32>,
    // Tint of the faces by the tomography, slow threshold, fast threshold
    // (standard deviations), iso surfaces shown.
    tomo: vec4<f32>,
    // Radii the slow surfaces show between, and the fast ones.
    band: vec4<f32>,
    // Heat glow, layer lines, opaque radius in glass (the core's or the
    // inner core's), the flow's time.
    core: vec4<f32>,
    // Aurora, night lights, atmosphere, the aurora's peak chance.
    sky: vec4<f32>,
    // A ring at this radius, its strength, the field map's low and high (nT).
    mark: vec4<f32>,
};

@group(1) @binding(0) var<uniform> P: Planet;
@group(1) @binding(1) var day: texture_2d<f32>;
@group(1) @binding(2) var night: texture_2d<f32>;
@group(1) @binding(3) var crust: texture_2d<f32>;
@group(1) @binding(4) var field: texture_2d<f32>;
@group(1) @binding(5) var aur: texture_2d<f32>;
@group(1) @binding(6) var tomo: texture_3d<f32>;
@group(1) @binding(7) var smp: sampler;

const RC: f32 = 0.546225;
const RI: f32 = 0.191728;
const R400: f32 = 0.937216;
const R670: f32 = 0.894836;
const RDPP: f32 = 0.569769;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_planet(@builtin(vertex_index) vi: u32) -> VOut {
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

fn tomo_at(p: vec3<f32>) -> vec2<f32> {
    let r = length(p);
    let w = (r - RC) / (1.0 - RC);
    let uv = uv_of(p / max(r, 1e-5));
    return textureSampleLevel(tomo, smp, vec3<f32>(uv, w), 0.0).rg;
}

// The crust at `n`: its thickness (km), and the Moho's depth below sea
// level (km).
fn crust_at(n: vec3<f32>) -> vec2<f32> {
    return textureSampleLevel(crust, smp, uv_of(n), 0.0).rg;
}

fn removed(p: vec3<f32>) -> bool {
    if (length(p) > P.cut_b.w) { return true; }
    let m = P.cut_a.w;
    if (m > 1.5) { return dot(p, P.cut_a.xyz) > 0.0; }
    if (m > 0.5) { return dot(p, P.cut_a.xyz) > 0.0 && dot(p, P.cut_b.xyz) > 0.0; }
    return false;
}

fn solid(p: vec3<f32>) -> bool {
    return length(p) <= 1.0001 && !removed(p);
}

// A ramp through five colours by k 0..1.
fn ramp(k: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>, e: vec3<f32>) -> vec3<f32> {
    let x = sat(k) * 4.0;
    if (x < 1.0) { return mix(a, b, x); }
    if (x < 2.0) { return mix(b, c, x - 1.0); }
    if (x < 3.0) { return mix(c, d, x - 2.0); }
    return mix(d, e, x - 3.0);
}

fn crust_colour(km: f32) -> vec3<f32> {
    return ramp(km / 70.0, vec3<f32>(0.08, 0.04, 0.3), vec3<f32>(0.05, 0.3, 0.85), vec3<f32>(0.1, 0.75, 0.55),
        vec3<f32>(1.0, 0.8, 0.15), vec3<f32>(1.0, 0.25, 0.08));
}

fn field_colour(nt: f32) -> vec3<f32> {
    let k = (nt - P.mark.z) / max(P.mark.w - P.mark.z, 1.0);
    return ramp(sqrt(sat(k)), vec3<f32>(0.25, 0.02, 0.3), vec3<f32>(0.05, 0.12, 0.55), vec3<f32>(0.05, 0.45, 0.6),
        vec3<f32>(0.6, 0.75, 0.3), vec3<f32>(0.95, 0.6, 0.2));
}

// Incandescence at an estimated temperature (deg C), as the eye would
// see hot rock: nothing below about 500 C, dull red, orange, yellow-white.
fn glow(tc: f32) -> vec3<f32> {
    let k = sat((tc - 500.0) / 5000.0);
    let c = mix(vec3<f32>(0.6, 0.06, 0.01), vec3<f32>(1.0, 0.45, 0.12), sat(k * 2.0));
    return mix(c, vec3<f32>(1.0, 0.9, 0.7), sat(k * 2.0 - 1.0)) * k * k * 3.0;
}

// The estimated geotherm (prem::temperature) in the shader.
fn temperature(d: f32) -> f32 {
    if (d < 35.0) { return mix(15.0, 500.0, d / 35.0); }
    if (d < 100.0) { return mix(500.0, 1300.0, (d - 35.0) / 65.0); }
    if (d < 410.0) { return mix(1300.0, 1500.0, (d - 100.0) / 310.0); }
    if (d < 660.0) { return mix(1500.0, 1650.0, (d - 410.0) / 250.0); }
    if (d < 2700.0) { return mix(1650.0, 2500.0, (d - 660.0) / 2040.0); }
    if (d < 2891.0) { return mix(2500.0, 3800.0, (d - 2700.0) / 191.0); }
    if (d < 5150.0) { return mix(3800.0, 5300.0, (d - 2891.0) / 2259.0); }
    return mix(5300.0, 5500.0, sat((d - 5150.0) / 1221.0));
}

// The liquid outer core's churning: columns round the spin axis, warped.
fn flow(p: vec3<f32>) -> f32 {
    let t = P.core.w;
    let s = length(p.xz);
    let phi = atan2(p.x, p.z);
    let warp = fbm(p * 5.0 + vec3<f32>(0.0, t * 0.15, 0.0), 3);
    let cols = (sin(phi * 9.0 + s * 14.0 - t * 0.4 + warp * 3.0) * 0.5 + 0.5) * sat(s * 5.0);
    return sat(cols * 0.6 + 0.5 * fbm(p * 11.0 + vec3<f32>(t * 0.1, 0.0, t * 0.07) + warp, 4) + 0.2);
}

// The inner core's crystals: the distance to the nearest of a cloud of
// seed points, and to the second nearest.
fn cells(p: vec3<f32>) -> vec2<f32> {
    let q = p * 26.0;
    let i = floor(q);
    var d1 = 9.0;
    var d2 = 9.0;
    for (var z = -1; z <= 1; z = z + 1) {
        for (var y = -1; y <= 1; y = y + 1) {
            for (var x = -1; x <= 1; x = x + 1) {
                let c = i + vec3<f32>(f32(x), f32(y), f32(z));
                let o = vec3<f32>(hash13(c), hash13(c + 17.0), hash13(c + 41.0));
                let d = length(c + o - q);
                if (d < d1) { d2 = d1; d1 = d; } else if (d < d2) { d2 = d; }
            }
        }
    }
    return vec2<f32>(d1, d2);
}

fn line_at(r: f32, at: f32, px: f32) -> f32 {
    return exp(-pow((r - at) / px, 2.0));
}

// A face inside the planet at `p`, facing `n`, seen along `rd`.
fn interior(p: vec3<f32>, n: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let r = length(p);
    let q = p / max(r, 1e-5);
    let d = (1.0 - r) * 6371.0;
    let lit = 0.3 + 0.7 * sat(dot(n, -rd));
    let ck = crust_at(q).y;
    var base = vec3<f32>(0.0);
    var emit = vec3<f32>(0.0);
    // Fine grain only where the eye is close enough to see it.
    let near = length(p - eng.eye.xyz);
    let grain = 0.85 + 0.25 * gnoise(p * 700.0) * sat(0.4 / near) + 0.15 * gnoise(p * 5000.0) * sat(0.04 / near);
    if (d < ck) {
        // Crust: sediments, granite, gabbro, in beds.
        let beds = 0.88 + 0.12 * sin(d * 0.7 + gnoise(p * 300.0) * 3.0);
        base = mix(vec3<f32>(0.5, 0.42, 0.34), vec3<f32>(0.3, 0.3, 0.32), sat(d / max(ck, 1.0))) * beds;
    } else if (r > R400) {
        base = vec3<f32>(0.26, 0.32, 0.12); // olivine: peridotite is green
    } else if (r > R670) {
        base = vec3<f32>(0.12, 0.2, 0.36); // wadsleyite and ringwoodite: blue
    } else if (r > RDPP) {
        base = vec3<f32>(0.34, 0.2, 0.12); // bridgmanite and ferropericlase
    } else if (r > RC) {
        base = vec3<f32>(0.3, 0.1, 0.06); // D''
    } else if (r > RI) {
        let f = flow(p);
        emit = vec3<f32>(0.8, 0.2, 0.025) * (0.05 + 1.4 * f * f * f) * (0.6 + 0.4 * P.core.x);
    } else {
        let c = cells(p);
        let facet = sat((c.y - c.x) * 4.0);
        // Iron crystals, each its own shade, darker at the grain edges.
        let shade = 0.6 + 0.4 * hash13(floor(p * 26.0));
        emit = mix(vec3<f32>(0.25, 0.18, 0.1), vec3<f32>(0.95, 0.78, 0.5) * shade, facet) * (0.8 + 0.2 * lit);
    }
    var c = base * grain * lit * 0.65;
    if (r > RC && d >= ck) {
        // The mantle glows at its temperature, and with its anomalies.
        let tc = temperature(d);
        c = c + glow(tc) * P.core.x * 0.35;
        let z = tomo_at(p).x * P.tomo.x;
        c = c + vec3<f32>(0.8, 0.12, 0.02) * sat(-z * 0.5) * (0.4 + 0.6 * P.core.x);
        c = mix(c, c * 0.5 + vec3<f32>(0.0, 0.04, 0.16), sat(z * 0.5));
    }
    // The boundaries as fine bright lines.
    let px = 0.0018;
    let lines = line_at(r, R400, px) + line_at(r, R670, px) + line_at(r, RC, px * 1.5) + line_at(r, RI, px * 1.5)
        + line_at(d, ck, 2.0) * 0.8;
    c = c + vec3<f32>(1.0, 0.85, 0.6) * lines * P.core.y;
    c = c + vec3<f32>(0.6, 1.0, 1.4) * line_at(r, P.mark.x, 0.0004) * P.mark.y;
    return c + emit;
}

// The surface at `n`, lit by `sun`.
fn surface(n: vec3<f32>, sun: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let uv = uv_of(n);
    var albedo = textureSampleLevel(day, smp, uv, 0.0).rgb;
    let ck = crust_at(n).x;
    albedo = mix(albedo, crust_colour(ck) * (0.75 + 0.25 * length(albedo)), P.look.z);
    let b = textureSampleLevel(field, smp, uv, 0.0).r;
    let contour = smoothstep(0.92, 1.0, abs(fract(b / 2000.0) * 2.0 - 1.0));
    albedo = mix(albedo, mix(albedo, field_colour(b), 0.8) + vec3<f32>(contour * 0.35), P.look.w);
    let ndl = dot(n, sun);
    let lit = sat(ndl * 1.1 + 0.05);
    // The maps stay readable on the night side.
    let maps = max(P.look.z, P.look.w);
    var col = albedo * mix(lit, 0.35 + 0.65 * lit, maps);
    let dark = sat(-ndl * 5.0 + 0.25);
    let lights = textureSampleLevel(night, smp, uv, 0.0).rgb;
    col = col + lights * lights * vec3<f32>(1.2, 0.85, 0.5) * 2.0 * dark * P.sky.y;
    return col;
}

fn atmosphere(ro: vec3<f32>, rd: vec3<f32>, t_end: f32, sun: vec3<f32>) -> vec4<f32> {
    let top = 1.025;
    let hit = rsi(ro, rd, top);
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0 || P.sky.z <= 0.0) { return vec4<f32>(0.0); }
    let dt = (t1 - t0) / 8.0;
    var light = 0.0;
    var depth = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + 0.5));
        let hh = (length(p) - 1.0) / (top - 1.0);
        // No air inside the planet (a ray through a cut passes there).
        let dens = select(exp(-sat(hh) * 6.0), 0.0, hh < 0.0);
        depth = depth + dens * dt;
        light = light + dens * sat(dot(normalize(p), sun) * 2.5 + 0.35) * exp(-depth * 4.0) * dt;
    }
    let mu = dot(rd, sun);
    let phase = 0.75 * (1.0 + mu * mu) + 0.6 * pow(sat(mu), 12.0);
    return vec4<f32>(vec3<f32>(0.3, 0.55, 1.0) * light * phase * 9.0, sat(1.0 - exp(-depth * 3.0))) * P.sky.z;
}

// The aurora: curtains 100 to 300 km up where OVATION gives a chance,
// green from oxygen low down, red above it.
fn aurora(ro: vec3<f32>, rd: vec3<f32>, t_end: f32) -> vec3<f32> {
    if (P.sky.x <= 0.0) { return vec3<f32>(0.0); }
    let top = 1.0 + 320.0 / 6371.0;
    let hit = rsi(ro, rd, top);
    let t0 = max(hit.x, 0.0);
    let t1 = min(hit.y, t_end);
    if (t1 <= t0) { return vec3<f32>(0.0); }
    let steps = 40;
    let dt = (t1 - t0) / f32(steps);
    let jitter = hash13(vec3<f32>(rd * 731.0));
    var c = vec3<f32>(0.0);
    for (var i = 0; i < steps; i = i + 1) {
        let p = ro + rd * (t0 + dt * (f32(i) + jitter));
        let r = length(p);
        let h = (r - 1.0) * 6371.0;
        if (h < 90.0) { continue; }
        let q = p / r;
        let chance = textureSampleLevel(aur, smp, uv_of(q), 0.0).r / max(P.sky.w, 1.0);
        if (chance < 0.02) { continue; }
        let lon = atan2(q.x, q.z);
        let latd = asin(q.y) * 57.2958;
        // Arcs along the oval a few degrees apart, folding as they drift,
        // with fine vertical rays.
        let warp = 0.4 * gnoise(vec3<f32>(lon * 5.0, P.core.w * 0.08, 1.7)) + 0.12 * gnoise(vec3<f32>(lon * 17.0, P.core.w * 0.2, 4.1));
        let patches = pow(sat(0.5 + 0.7 * gnoise(vec3<f32>(lon * 2.5, P.core.w * 0.04, 7.3))), 2.0);
        let sheet = pow(0.5 + 0.5 * sin(latd * 0.9 + warp * 4.0), 20.0) * patches;
        let rays = 0.4 + 0.6 * pow(0.5 + 0.5 * gnoise(vec3<f32>(lon * 300.0, latd, P.core.w * 0.5)), 2.0);
        let green = exp(-pow((h - 125.0) / 28.0, 2.0));
        let red = exp(-pow((h - 230.0) / 55.0, 2.0)) * 0.18;
        let blue = exp(-pow((h - 100.0) / 8.0, 2.0)) * 0.4;
        let e = chance * sheet * (0.35 + rays) * 6371.0 * dt;
        c = c + (vec3<f32>(0.15, 1.0, 0.35) * green + vec3<f32>(1.0, 0.15, 0.25) * red + vec3<f32>(0.5, 0.2, 1.0) * blue) * e * 0.02;
    }
    return c * P.sky.x;
}

struct FOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn depth_of(p: vec3<f32>) -> f32 {
    let clip = eng.view_proj * vec4<f32>(p, 1.0);
    return clamp(clip.z / clip.w, 0.0, 1.0);
}

// The nearest solid face along the ray: (t, which: 0 surface, 1 peel,
// 2 plane A, 3 plane B), t < 0 when it misses.
fn first_face(ro: vec3<f32>, rd: vec3<f32>) -> vec2<f32> {
    var ts = array<f32, 4>(-1.0, -1.0, -1.0, -1.0);
    let s = rsi(ro, rd, 1.0);
    if (s.x < s.y) { ts[0] = s.x; }
    let pe = rsi(ro, rd, P.cut_b.w);
    if (P.cut_b.w < 1.0 && pe.x < pe.y) { ts[1] = pe.x; }
    if (P.cut_a.w > 0.5) {
        let da = dot(rd, P.cut_a.xyz);
        if (abs(da) > 1e-6) { ts[2] = -dot(ro, P.cut_a.xyz) / da; }
        let db = dot(rd, P.cut_b.xyz);
        if (P.cut_a.w < 1.5 && abs(db) > 1e-6) { ts[3] = -dot(ro, P.cut_b.xyz) / db; }
    }
    var best = vec2<f32>(-1.0, 0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let t = ts[i];
        if (t <= 0.0) { continue; }
        if (best.x > 0.0 && t >= best.x) { continue; }
        if (solid(ro + rd * (t + 2e-5))) { best = vec2<f32>(t, f32(i)); }
    }
    // The eye inside the solid sees nothing in particular: the face it is in.
    if (solid(ro) && best.x < 0.0) { best = vec2<f32>(1e-4, 1.0); }
    return best;
}

// The anomaly's field for the iso surfaces: positive inside one.
fn iso(p: vec3<f32>) -> vec2<f32> {
    let r = length(p);
    let z = tomo_at(p).x;
    // The threshold climbs towards the band's ends, so the surfaces
    // close off round there instead of being sliced flat.
    let ws = sat(min(r - P.band.x, P.band.y - r) / 0.03);
    let wf = sat(min(r - P.band.z, P.band.w - r) / 0.03);
    let slow = select(-1.0, -z - P.tomo.y - 3.0 * (1.0 - ws), ws > 0.0);
    let fast = select(-1.0, z - P.tomo.z - 3.0 * (1.0 - wf), wf > 0.0);
    return vec2<f32>(slow, fast);
}

fn glass(ro: vec3<f32>, rd: vec3<f32>, sun: vec3<f32>, o: ptr<function, FOut>) -> vec4<f32> {
    let s = rsi(ro, rd, 1.0);
    if (!(s.x < s.y) || s.y <= 0.0) { return vec4<f32>(0.0); }
    let t0 = max(s.x, 0.0);
    let t1 = s.y;
    let rc = P.core.z;
    let hc = rsi(ro, rd, rc);
    let t_core = select(1e9, max(hc.x, 0.0), hc.x < hc.y && hc.y > 0.0);
    let t_stop = min(t1, t_core);
    var col = vec3<f32>(0.0);
    var hit = -1.0;
    var kind = 0.0;
    if (P.tomo.w > 0.0) {
        let n = 150;
        let dt = (t_stop - t0) / f32(n);
        let j = hash13(vec3<f32>(rd * 977.0 + ro));
        var prev = vec2<f32>(-1.0);
        for (var i = 0; i < n; i = i + 1) {
            let t = t0 + dt * (f32(i) + j);
            let v = iso(ro + rd * t);
            if (v.x > 0.0 || v.y > 0.0) {
                // Refine between the last sample and this one.
                kind = select(1.0, 0.0, v.x > 0.0);
                var a = t - dt;
                var b = t;
                for (var k = 0; k < 5; k = k + 1) {
                    let m = 0.5 * (a + b);
                    let w = iso(ro + rd * m);
                    let inside = select(w.y, w.x, kind < 0.5) > 0.0;
                    if (inside) { b = m; } else { a = m; }
                }
                hit = b;
                break;
            }
            prev = v;
        }
    }
    if (hit > 0.0) {
        let p = ro + rd * hit;
        let e = 0.006;
        let ch = select(1, 0, kind < 0.5);
        let f = vec3<f32>(
            iso(p + vec3<f32>(e, 0.0, 0.0))[ch] - iso(p - vec3<f32>(e, 0.0, 0.0))[ch],
            iso(p + vec3<f32>(0.0, e, 0.0))[ch] - iso(p - vec3<f32>(0.0, e, 0.0))[ch],
            iso(p + vec3<f32>(0.0, 0.0, e))[ch] - iso(p - vec3<f32>(0.0, 0.0, e))[ch]);
        var n = -normalize(f + vec3<f32>(1e-6));
        if (dot(n, rd) > 0.0) { n = -n; }
        let key = sat(dot(n, sun)) * 0.7 + sat(dot(n, -rd)) * 0.3;
        let rim = pow(1.0 - sat(dot(n, -rd)), 2.5);
        let r = length(p);
        if (kind < 0.5) {
            // Slow: hot, rising.
            let heat = 0.6 + 0.4 * gnoise(p * 30.0 + vec3<f32>(0.0, -P.core.w * 0.2, 0.0));
            col = vec3<f32>(0.7, 0.12, 0.02) * (0.08 + 1.0 * key) + vec3<f32>(1.0, 0.25, 0.04) * (rim * 0.7 + 0.15 * heat);
        } else {
            // Fast: cold, sinking slabs; brighter the shallower.
            let k = sat((r - RC) / (1.0 - RC));
            col = vec3<f32>(0.08, 0.25, 0.75) * (0.12 + 0.95 * key) + vec3<f32>(0.3, 0.75, 1.4) * rim * (0.4 + 0.6 * k);
        }
        col = col * P.tomo.w;
        (*o).depth = depth_of(p);
    } else if (t_core < t1) {
        let p = ro + rd * t_core;
        let n = normalize(p);
        if (rc > RI + 0.01) {
            col = interior(p * 0.999, n, rd) * 0.9 + vec3<f32>(1.2, 0.4, 0.08) * pow(1.0 - sat(dot(n, -rd)), 3.0);
        } else {
            col = interior(p * 0.999, n, rd) + vec3<f32>(0.9, 0.6, 0.3) * pow(1.0 - sat(dot(n, -rd)), 2.0);
        }
        (*o).depth = depth_of(p);
    }
    // The liquid outer core as a glowing volume, when only the inner core
    // is solid.
    if (rc < RC - 0.01) {
        let oc = rsi(ro, rd, RC);
        let a = max(oc.x, 0.0);
        let b = min(oc.y, select(t_core, hit, hit > 0.0));
        if (oc.x < oc.y && b > a) {
            let n = 24;
            let dt = (b - a) / f32(n);
            var glow_sum = vec3<f32>(0.0);
            for (var i = 0; i < n; i = i + 1) {
                let p = ro + rd * (a + dt * (f32(i) + 0.5));
                if (length(p) < RI) { continue; }
                glow_sum = glow_sum + vec3<f32>(1.6, 0.45, 0.08) * pow(flow(p), 4.0) * dt;
            }
            col = col * exp(-(b - a) * 1.5) + glow_sum * 0.5 * P.core.x;
        }
    }
    // The glass shell: a rim, and the continents faintly.
    if (s.x > 0.0) {
        let p = ro + rd * s.x;
        let n = normalize(p);
        let fres = pow(1.0 - sat(dot(n, -rd)), 3.0);
        let land = textureSampleLevel(day, smp, uv_of(n), 0.0).rgb;
        let is_land = sat((land.r + land.g - land.b * 1.4) * 4.0);
        let maps = surface(n, sun, rd) * max(P.look.z, P.look.w);
        let shell = vec3<f32>(0.25, 0.5, 0.9) * fres * 0.8 + vec3<f32>(0.35, 0.55, 0.7) * is_land * 0.12 * (1.0 - P.look.z) + maps * 0.5;
        col = col * (1.0 - 0.25 * fres) + shell * P.look.y;
    }
    return vec4<f32>(col, 1.0);
}

@fragment
fn fs_planet(in: VOut) -> FOut {
    let rd = ray(in.ndc);
    let ro = eng.eye.xyz;
    let sun = normalize(eng.sun.xyz);
    var o: FOut;
    o.depth = eng.lens.w;
    var col = vec3<f32>(0.0);
    var alpha = 0.0;
    var t_end = 1e30;
    if (P.look.y > 0.001) {
        let g = glass(ro, rd, sun, &o);
        col = g.rgb;
        alpha = g.a * sat(P.look.y * 4.0);
        let s = rsi(ro, rd, 1.0);
        if (s.x < s.y && s.y > 0.0) { t_end = max(s.x, 0.0); }
    } else {
        let f = first_face(ro, rd);
        if (f.x > 0.0) {
            let p = ro + rd * f.x;
            var n = normalize(p);
            if (f.y < 0.5) {
                col = surface(n, sun, rd);
                // Water glints a little.
                let hv = normalize(sun - rd);
                col = col + vec3<f32>(1.0, 0.93, 0.8) * pow(sat(dot(n, hv)), 180.0) * 0.04 * sat(dot(n, sun) * 4.0);
            } else {
                if (f.y > 2.5) { n = P.cut_b.xyz; } else if (f.y > 1.5) { n = P.cut_a.xyz; }
                if (dot(n, rd) > 0.0) { n = -n; }
                col = interior(p, n, rd);
            }
            t_end = f.x;
            o.depth = depth_of(p);
            alpha = 1.0;
        }
    }
    let air = atmosphere(ro, rd, t_end, sun);
    col = col * (1.0 - air.a * 0.25) + air.rgb;
    col = col + aurora(ro, rd, t_end);
    alpha = max(alpha, max(air.a, sat(length(col) * 4.0)));
    if (alpha <= 0.0) { discard; }
    o.colour = vec4<f32>(col * P.look.x * eng.sun.w, alpha);
    return o;
}
