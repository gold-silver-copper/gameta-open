// The title: INSIDE in dot-matrix blocks of iron, white-hot inside and
// cooling to a dark crust that cracks to show the glow, in front of the
// planet. It has its own fixed camera: a screen overlay that writes no
// depth.

import package::engine::math::sat;
import package::engine::noise::gnoise;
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
    return logo_dots(q, vec3<f32>(0.44, 0.44, 0.55), 0.1);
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
    let size = O.a.w;
    let spin = O.a.z;
    let ro0 = vec3<f32>(0.0, -O.b.x, 30.0);
    let rd0 = normalize(vec3<f32>(in.ndc.x * aspect, in.ndc.y, -size));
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
    let n = normal_at(p);
    let key = normalize(vec3<f32>(0.4, 0.8, 0.6));
    let lit = sat(dot(n, key)) * 1.1 + 0.12;
    // A cooled crust with cracks; the cracks and the edges glow.
    let crack = abs(gnoise(p * 3.1)) + 0.5 * abs(gnoise(p * 7.3));
    let open = 1.0 - smoothstep(0.03, 0.16, crack);
    let heat = O.b.y;
    let crust = vec3<f32>(0.16, 0.13, 0.12) * lit + vec3<f32>(0.35, 0.3, 0.28) * pow(sat(dot(reflect(rd, n), key)), 24.0);
    let hot = vec3<f32>(3.0, 1.1, 0.25);
    var c = crust + hot * open * (0.5 + heat + O.a.y * 0.8);
    c = c + vec3<f32>(1.6, 0.5, 0.1) * pow(1.0 - sat(dot(n, -rd)), 3.0) * (0.4 + heat);
    return vec4<f32>(c * amt, 1.0);
}
