// The title: SIGNAL in dot-matrix blocks of dark glass, each block the
// cut end of a fibre glowing with the light it carries. The dots arrive
// one column after another, as a serial line sends bits. A screen overlay
// with its own fixed camera; it writes no depth.

import package::engine::math::sat;
import package::engine::hash::hash21;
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
    return logo_dots(q, vec3<f32>(0.42, 0.42, 0.9), 0.1);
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
    let half = vec3<f32>(LOGO_COLS * 0.5 + 1.0, 4.5, 3.0);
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
    let n = normal_at(p);
    // Which dot: its colour flickers with the bits it carries.
    let cell = floor(vec2<f32>(p.x + LOGO_COLS * 0.5, 3.5 - p.y));
    let h = hash21(cell);
    let bit = step(0.5, hash21(cell + floor(eng.clock.x * 7.0 + h * 3.0)));
    let glass = vec3<f32>(0.04, 0.06, 0.08);
    let key = normalize(vec3<f32>(-0.4, 0.7, 0.6));
    let lit = sat(dot(n, key)) * 0.6 + 0.1;
    var c = glass * lit + vec3<f32>(0.6, 0.8, 1.0) * pow(1.0 - sat(dot(n, -rd)), 4.0) * 0.4;
    // The cut face: the light inside, cyan, with bits of amber.
    let face = smoothstep(0.6, 0.95, n.z);
    let tint = mix(vec3<f32>(0.2, 0.9, 1.4), vec3<f32>(1.5, 0.7, 0.25), step(0.82, h));
    c = c + tint * face * (0.9 + 1.6 * bit * O.a.y + 0.6 * O.b.y);
    return vec4<f32>(c * amt, 1.0);
}
