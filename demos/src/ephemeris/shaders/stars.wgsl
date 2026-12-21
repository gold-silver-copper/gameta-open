// Stars as point sprites: brightness from magnitude (seen from wherever
// the star camera is), colour from B-V, twinkling with the airmass. And
// star trails: the same stars swept about the sky's axis.

import package::engine::math::sat;
import package::engine::view::eng;
import package::common::{Star, V, STARS, to_view, aspect, pixel, project, drawable, edge_fade, to_ndc, hash11, air};


struct StarOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) col: vec3<f32>,
    @location(2) peak: f32,
    @location(3) spike: f32,
};

// Apparent magnitude of star i from the star camera, and its direction.
fn star_seen(s: Star) -> vec4<f32> {
    let rel = s.pos.xyz - V.scam.xyz;
    let d = max(length(rel), 1e-6);
    let m = s.pos.w + 5.0 * log(d / max(s.col.w, 1e-6)) / log(10.0);
    return vec4<f32>(rel / d, m);
}

fn flux(m: f32) -> f32 {
    return pow(10.0, -0.4 * (m - V.lcam.w));
}

@vertex
fn vs_star(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> StarOut {
    var o: StarOut;
    o.pos = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    let s = STARS[ii];
    let seen = star_seen(s);
    let w = seen.xyz;
    var f = flux(seen.w) * V.stars.x;
    let a = air(w);
    f = f * a.trans;
    // Scintillation: stronger low down, through more air.
    if (V.atmo.w > 0.0) {
        let h = (V.horizon * vec4<f32>(w, 0.0)).xyz;
        let am = 1.0 / max(h.z + 0.05, 0.05);
        let tw = sin(eng.clock.x * (13.0 + hash11(f32(ii)) * 17.0) + f32(ii)) * 0.5
               + sin(eng.clock.x * (29.0 + hash11(f32(ii) + 3.0) * 23.0)) * 0.5;
        f = f * max(1.0 + V.atmo.w * tw * min(0.12 * am, 0.8), 0.05);
    }
    // Twinkle on the bells, a little, for the brightest.
    f = f * (1.0 + V.hits.y * 0.4 * sat(f - 1.0));
    if (f < 0.012) { return o; }
    let d = to_view(w);
    if (!drawable(d)) { return o; }
    f = f * edge_fade(d);
    if (f < 0.012) { return o; }
    let p = to_ndc(project(d));
    // Size grows slowly with brightness; the core carries the flux.
    let px = pixel();
    let r = min(1.8 + 1.5 * log(1.0 + f), 11.0) * px * V.stars.z;
    var corner = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
                                     vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corner[vi % 6u];
    let spike = sat((f - 20.0) / 80.0) * 0.6;
    let rr = r * (1.0 + spike * 3.0);
    o.pos = vec4<f32>(p + c * rr * vec2<f32>(1.0 / aspect(), 1.0), 0.5, 1.0);
    o.local = c * (rr / max(r, 1e-6));
    o.col = s.col.rgb;
    // Bright stars widen rather than burn: the core saturates gently.
    // Faint stars are lifted a little (as the eye and a long exposure
    // do); bright ones widen rather than burn.
    o.peak = select(pow(f, 0.65), f / (1.0 + (f - 1.0) / 5.0), f > 1.0) * (1.0 + 0.25 * min(log(1.0 + f), 6.0));
    o.spike = spike;
    return o;
}

@fragment
fn fs_star(in: StarOut) -> @location(0) vec4<f32> {
    let q = in.local;
    let r2 = dot(q, q);
    var v = exp(-r2 * 5.0) * in.peak * 1.4 + exp(-r2 * 2.0) * in.peak * 0.06 * sat(1.0 - r2);
    if (in.spike > 0.0) {
        let sx = exp(-abs(q.y) * 18.0) * exp(-abs(q.x) * 1.1);
        let sy = exp(-abs(q.x) * 18.0) * exp(-abs(q.y) * 1.1);
        v = v + (sx + sy) * in.spike * in.peak * 0.05 * sat(1.0 - max(abs(q.x), abs(q.y)));
    }
    return vec4<f32>(in.col * v * V.scam.w, 0.0);
}

// ---------------------------------------------------------------- trails

const TRAIL_SEG: u32 = 40u;

fn rotate_about(v: vec3<f32>, k: vec3<f32>, ang: f32) -> vec3<f32> {
    let c = cos(ang);
    let s = sin(ang);
    return v * c + cross(k, v) * s + k * dot(k, v) * (1.0 - c);
}

@vertex
fn vs_trail(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> StarOut {
    var o: StarOut;
    o.pos = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    let s = STARS[ii];
    let seen = star_seen(s);
    var f = flux(seen.w) * V.stars.x;
    if (f < 0.25) { return o; }
    let seg = vi / 6u;
    let k = vi % 6u;
    let ang = V.stars.y;
    let t0 = f32(seg) / f32(TRAIL_SEG);
    let t1 = f32(seg + 1u) / f32(TRAIL_SEG);
    // The sky turns east to west: the trail lies behind the star.
    let axis = normalize(V.trail_axis.xyz);
    let wa = rotate_about(seen.xyz, axis, ang * t0);
    let wb = rotate_about(seen.xyz, axis, ang * t1);
    let da = to_view(wa);
    let db = to_view(wb);
    if (!drawable(da) || !drawable(db)) { return o; }
    let pa = to_ndc(project(da));
    let pb = to_ndc(project(db));
    let dir = pb - pa;
    let len = length(dir * vec2<f32>(aspect(), 1.0));
    if (len < 1e-6) { return o; }
    let n = normalize(vec2<f32>(-dir.y * aspect(), dir.x)) * vec2<f32>(1.0 / aspect(), 1.0);
    let wpx = (0.9 + 0.5 * log(1.0 + f)) * pixel();
    var corner = array<vec2<f32>, 6>(vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0),
                                     vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let c = corner[k];
    let a = air(mix(wa, wb, c.x));
    o.pos = vec4<f32>(mix(pa, pb, c.x) + n * c.y * wpx, 0.5, 1.0);
    o.local = vec2<f32>(0.0, c.y);
    o.col = s.col.rgb;
    // Fades along the trail, older light dimmer.
    o.peak = f / (1.0 + f / 3.0) * 0.4 * (1.0 - mix(t0, t1, c.x) * 0.85) * a.trans;
    o.spike = -1.0;
    return o;
}

@fragment
fn fs_trail(in: StarOut) -> @location(0) vec4<f32> {
    let v = exp(-in.local.y * in.local.y * 3.0) * in.peak;
    return vec4<f32>(in.col * v * V.scam.w, 0.0);
}
