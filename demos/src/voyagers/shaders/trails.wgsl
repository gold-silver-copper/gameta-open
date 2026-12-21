// Tracks: polylines of (position, time) points drawn as screen-space
// ribbons, lit up to the group's "now" and fading behind it. One instance
// per segment; a segment between two tracks (or across a long gap in
// time) draws nothing. Added on top, depth-tested against the globe and
// the bodies.

import package::engine::math::sat;
import package::engine::view::eng;

struct Pt {
    p: vec3<f32>,
    t: f32,
    // Colour, and the track's id.
    c: vec4<f32>,
};

struct Trail {
    // Now, fully lit length behind it, what stays of the old (0..1), width (px).
    a: vec4<f32>,
    // Gain, the longest gap a segment may span, head boost, limb fade (on a globe).
    b: vec4<f32>,
    // Tint.
    tint: vec4<f32>,
};

@group(1) @binding(0) var<uniform> T: Trail;
@group(1) @binding(1) var<storage, read> pts: array<Pt>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) col: vec4<f32>,
    @location(1) side: f32,
};

fn glow_of(t: f32) -> f32 {
    let age = T.a.x - t;
    let fresh = exp(-max(age, 0.0) / max(T.a.y, 1e-6));
    return T.a.z + (1.0 - T.a.z) * fresh + T.b.z * exp(-max(age, 0.0) / max(T.a.y * 0.08, 1e-6));
}

@vertex
fn vs_trail(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    o.col = vec4<f32>(0.0);
    o.side = 0.0;
    let n = arrayLength(&pts);
    if (ii + 1u >= n) { return o; }
    let a = pts[ii];
    let b = pts[ii + 1u];
    let now = T.a.x;
    if (a.c.w != b.c.w || a.t > now || b.t - a.t > T.b.y) { return o; }
    // Cut the segment at now.
    var pb = b.p;
    var tb = b.t;
    if (b.t > now) {
        let k = (now - a.t) / max(b.t - a.t, 1e-6);
        pb = mix(a.p, b.p, k);
        tb = now;
    }
    let ca = eng.view_proj * vec4<f32>(a.p, 1.0);
    let cb = eng.view_proj * vec4<f32>(pb, 1.0);
    if (ca.w <= 1e-6 || cb.w <= 1e-6) { return o; }
    let vp = eng.viewport.xy;
    let sa = ca.xy / ca.w * vp;
    let sb = cb.xy / cb.w * vp;
    var d = sb - sa;
    if (dot(d, d) < 1e-8) { d = vec2<f32>(1.0, 0.0); }
    let nrm = normalize(vec2<f32>(-d.y, d.x));
    let corner = vi % 6u;
    let end = select(0.0, 1.0, corner == 1u || corner == 2u || corner == 4u);
    let side = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    let c = select(ca, cb, end > 0.5);
    let w = T.a.w;
    o.pos = vec4<f32>(c.xy + nrm * side * w / vp * c.w, c.z, c.w);
    var g = glow_of(select(a.t, tb, end > 0.5));
    // On a globe, lines seen edge-on at the limb pile up: fade them there.
    if (T.b.w > 0.0) {
        let q = select(a.p, pb, end > 0.5);
        g = g * mix(1.0, smoothstep(0.05, 0.6, dot(normalize(q), normalize(eng.eye.xyz - q))), T.b.w);
    }
    o.col = vec4<f32>(a.c.rgb * T.tint.rgb * T.b.x * g, T.tint.a);
    o.side = side;
    return o;
}

@fragment
fn fs_trail(in: VOut) -> @location(0) vec4<f32> {
    let edge = 1.0 - abs(in.side);
    let a = sat(edge * 2.0) * in.col.a;
    return vec4<f32>(in.col.rgb * a, 0.0);
}
