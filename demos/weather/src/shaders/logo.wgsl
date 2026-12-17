// The title: WEATHER in dot-matrix puffs of cumulus, each dot a rounded
// box roughened by noise into cauliflower, lit by a low Sun with a silver
// lining, its belly grey; lightning flickers inside on the beat. It has
// its own fixed camera: a screen overlay that writes no depth.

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
    let base = logo_dots(q, vec3<f32>(0.44, 0.44, 0.44), 0.42);
    if (base > 0.35) { return base; }
    let n = gnoise(q * 3.1 + vec3<f32>(0.0, 0.0, eng.clock.x * 0.15)) * 0.09 + gnoise(q * 7.3) * 0.04;
    return base - 0.06 + n;
}

fn normal_at(p: vec3<f32>) -> vec3<f32> {
    let e = 0.01;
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
    for (var i = 0; i < 110; i = i + 1) {
        let d = sdf(ro + rd * t);
        if (d < 0.003) { hit = true; break; }
        t = t + d * 0.8;
        if (t > tf) { break; }
    }
    if (!hit) { discard; }
    let p = ro + rd * t;
    let n = normal_at(p);
    let sun = normalize(vec3<f32>(0.6, 0.75, 0.4));
    let wrap = sat(dot(n, sun) * 0.6 + 0.4);
    let belly = mix(vec3<f32>(0.2, 0.23, 0.32), vec3<f32>(1.0, 0.98, 0.95), sat(n.y * 0.6 + 0.45));
    var c = belly * (0.5 + 1.3 * wrap);
    // The silver lining, and lightning inside on the beat.
    c = c + vec3<f32>(1.0, 0.85, 0.6) * pow(1.0 - sat(dot(n, -rd)), 4.0) * 0.9;
    c = c + vec3<f32>(0.55, 0.65, 1.0) * O.a.y * (0.6 + 0.4 * gnoise(p * 0.7 + eng.clock.x)) * 2.0;
    return vec4<f32>(c * amt, 1.0);
}
