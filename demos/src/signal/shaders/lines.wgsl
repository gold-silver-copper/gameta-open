// Cables as glowing threads: each segment a quad widened in screen space
// (or to its width in the world, whichever is wider), lit by when its
// cable came into service, by the load it carries and by pulses of light
// running along it. The packet's route draws only up to its head.

import package::engine::math::sat;
import package::engine::view::eng;

struct Seg {
    // The ends (view-space units) and the distance along the way (km).
    a: vec4<f32>,
    b: vec4<f32>,
    // Ready-for-service year (0 unknown), cable index, land (1) or sea, _.
    c: vec4<f32>,
};

struct Lines {
    // Colour and strength.
    colour: vec4<f32>,
    // Year now, years to fade in, width (px), world width (view units).
    p: vec4<f32>,
    // Time (s), pulse speed (km/s), pulse spacing (km), pulse gain.
    flow: vec4<f32>,
    // Head (km; < 0 none), trail (km), highlighted cable (< 0 none), others' share.
    head: vec4<f32>,
    // Per-cable load from the gains (1) or not, land colour share, base glow, _.
    more: vec4<f32>,
    // On the seafloor: height scale (0: none), lift (view units) per 100 of
    // distance from the eye, distance it fades over (0: none).
    floor: vec4<f32>,
};

@group(1) @binding(0) var<uniform> L: Lines;
@group(1) @binding(1) var<storage, read> segs: array<Seg>;
@group(1) @binding(2) var<storage, read> gains: array<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) v: f32,
    @location(1) s: f32,
    @location(2) @interpolate(flat) c: vec4<f32>,
    @location(3) fog: f32,
};

@vertex
fn vs_line(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    o.v = 0.0;
    o.s = 0.0;
    o.c = vec4<f32>(0.0);
    o.fog = 1.0;
    let n = arrayLength(&segs);
    if (ii >= n) { return o; }
    let g = segs[ii];
    let ends = array<f32, 6>(0.0, 1.0, 0.0, 0.0, 1.0, 1.0);
    let sides = array<f32, 6>(-1.0, -1.0, 1.0, 1.0, -1.0, 1.0);
    let t = ends[vi % 6u];
    let side = sides[vi % 6u];
    var pa = g.a.xyz;
    var pb = g.b.xyz;
    if (L.floor.x > 0.0) {
        pa.y = pa.y * L.floor.x;
        pb.y = pb.y * L.floor.x;
        pa.y = pa.y + L.floor.y * length(pa - eng.eye.xyz) / 100.0;
        pb.y = pb.y + L.floor.y * length(pb - eng.eye.xyz) / 100.0;
    }
    var ca = eng.view_proj * vec4<f32>(pa, 1.0);
    var cb = eng.view_proj * vec4<f32>(pb, 1.0);
    // Clip against the eye's plane.
    let eps = 1e-5;
    if (ca.w < eps && cb.w < eps) { return o; }
    if (ca.w < eps) { ca = mix(ca, cb, (eps - ca.w) / (cb.w - ca.w)); }
    if (cb.w < eps) { cb = mix(cb, ca, (eps - cb.w) / (ca.w - cb.w)); }
    let px = eng.viewport.xy;
    let sa = ca.xy / ca.w * px;
    let sb = cb.xy / cb.w * px;
    var dir = sb - sa;
    if (dot(dir, dir) < 1e-8) { dir = vec2<f32>(1.0, 0.0); }
    dir = normalize(dir);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let c = mix(ca, cb, t);
    // Screen width, or the world width seen at this distance.
    let focal = px.y / (2.0 * tan(eng.lens.z * 0.5));
    let w = max(L.p.z, L.p.w * focal / max(c.w, 1e-6));
    let off = (nrm * side + dir * (t * 2.0 - 1.0) * 0.5) * w / px;
    o.pos = vec4<f32>(c.xy + off * c.w, c.z, c.w);
    o.v = side;
    o.s = mix(g.a.w, g.b.w, t);
    o.c = g.c;
    if (L.floor.z > 0.0) {
        // Lost in the water with distance.
        o.fog = exp(-length(mix(pa, pb, t) - eng.eye.xyz) / L.floor.z);
    }
    return o;
}

@fragment
fn fs_line(in: VOut) -> @location(0) vec4<f32> {
    let year = in.c.x;
    var reveal = 1.0;
    if (year > 0.5) {
        reveal = sat((L.p.x - year) / max(L.p.y, 1e-3) + 1.0);
    } else {
        reveal = sat((L.p.x - 2025.0) / max(L.p.y, 1e-3));
    }
    if (reveal <= 0.0) { discard; }
    let idx = u32(max(in.c.y, 0.0));
    var gain = 1.0;
    if (L.more.x > 0.5 && idx < arrayLength(&gains)) {
        gain = gains[idx];
    }
    if (L.head.z >= 0.0) {
        if (abs(in.c.y - L.head.z) < 0.5) { gain = gain * 1.0; } else { gain = gain * L.head.w; }
    }
    // A bright core in a soft sheath.
    let v = in.v;
    let core = exp(-v * v * 9.0) + 0.35 * exp(-v * v * 2.0);
    // Pulses of light along the way.
    let ph = fract(in.s / max(L.flow.z, 1e-3) - L.flow.x * L.flow.y / max(L.flow.z, 1e-3));
    let pulse = pow(ph, 14.0) * L.flow.w;
    // The packet's head and its trail.
    var trail = 1.0;
    if (L.head.x >= 0.0) {
        let behind = L.head.x - in.s;
        if (behind < 0.0) { discard; }
        trail = exp(-behind / max(L.head.y, 1e-3)) * 3.0 + 0.25;
        trail = trail + 8.0 * exp(-behind / max(L.head.y * 0.04, 1e-3));
    }
    // New cables flare as they light.
    let fresh = 1.0 + 2.5 * sat(1.0 - abs(L.p.x - year) / 1.5) * step(0.5, year);
    var col = L.colour.rgb;
    if (in.c.z > 0.5) {
        col = mix(col, vec3<f32>(1.0, 0.75, 0.4), L.more.y);
    }
    let k = (L.more.z + pulse) * gain * reveal * trail * fresh * L.colour.a * in.fog;
    return vec4<f32>(col * core * k, 0.0);
}
