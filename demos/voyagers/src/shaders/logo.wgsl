// The title: VOYAGERS in dot-matrix blocks of gold-plated copper, each
// face cut with the fine spiral groove of the Golden Record the probes
// carry. A screen overlay with its own fixed camera; it writes no depth.

import package::engine::math::sat;
import package::engine::view::eng;
import package::engine::logo::{logo_dots, LOGO_COLS};
import package::logo_u::O;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_logo(@builtin(vertex_index) vi: u32) -> VOut {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    var o: VOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.ndc = vec2<f32>(x, y);
    return o;
}

fn sdf(q: vec3<f32>) -> f32 {
    return logo_dots(q, vec3<f32>(0.44, 0.44, 0.35), 0.1);
}

fn normal_at(p: vec3<f32>) -> vec3<f32> {
    let e = 0.004;
    return normalize(vec3<f32>(
        sdf(p + vec3<f32>(e, 0.0, 0.0)) - sdf(p - vec3<f32>(e, 0.0, 0.0)),
        sdf(p + vec3<f32>(0.0, e, 0.0)) - sdf(p - vec3<f32>(0.0, e, 0.0)),
        sdf(p + vec3<f32>(0.0, 0.0, e)) - sdf(p - vec3<f32>(0.0, 0.0, e))));
}

@fragment
fn fs_logo(in: VOut) -> @location(0) vec4<f32> {
    let amt = O.a.x;
    if (amt <= 0.001) { discard; }
    let aspect = eng.viewport.x / eng.viewport.y;
    let spin = O.a.z;
    let ro0 = vec3<f32>(0.0, -O.b.x, 32.0);
    let rd0 = normalize(vec3<f32>(in.ndc.x * aspect, in.ndc.y, -O.a.w));
    let cs = cos(spin);
    let sn = sin(spin);
    let rot = mat3x3<f32>(vec3<f32>(cs, 0.0, -sn), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(sn, 0.0, cs));
    let ro = rot * ro0;
    let rd = rot * rd0;
    let half = vec3<f32>(LOGO_COLS * 0.5 + 1.0, 4.5, 2.0);
    let inv = 1.0 / rd;
    let t0 = (-half - ro) * inv;
    let t1 = (half - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    if (tn > tf || tf < 0.0) { discard; }
    var t = max(tn, 0.0);
    var hit = false;
    for (var i = 0; i < 96; i = i + 1) {
        let d = sdf(ro + rd * t);
        if (d < 0.002) { hit = true; break; }
        t = t + d;
        if (t > tf) { break; }
    }
    if (!hit) { discard; }
    let p = ro + rd * t;
    var n = normal_at(p);
    // The record's groove: rings round the logo's centre, on the front.
    let groove = sin(length(p.xy) * 46.0);
    n = normalize(n + vec3<f32>(normalize(p.xy + vec2<f32>(1e-4)) * groove * 0.12 * sat(n.z), 0.0));
    let v = -rd;
    let sun = normalize(vec3<f32>(-0.4, 0.6, 0.7));
    let h = normalize(sun + v);
    let gold = vec3<f32>(1.0, 0.72, 0.32);
    let diff = sat(dot(n, sun));
    let spec = pow(sat(dot(n, h)), 60.0);
    let fres = pow(1.0 - sat(dot(n, v)), 4.0);
    var c = gold * (0.12 + diff * 0.55) + gold * spec * 3.0 + vec3<f32>(1.0, 0.85, 0.6) * fres * (0.6 + O.a.y);
    // Anisotropic sheen along the groove.
    c = c + gold * pow(sat(1.0 - abs(groove)), 6.0) * 0.25 * diff;
    return vec4<f32>(c * amt * 1.15, 1.0);
}
