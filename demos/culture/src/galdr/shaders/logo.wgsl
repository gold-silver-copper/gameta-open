// The title: GALDR in dot-matrix blocks of burnished gold, each with a
// channel of molten light at its heart, before the scene. A screen
// overlay with its own fixed camera.

import package::engine::math::sat;
import package::engine::noise::gnoise;
import package::engine::logo_u::O;
import package::engine::logo_ray::{VOut, logo_vertex, logo_march};

@vertex
fn vs_logo(@builtin(vertex_index) vi: u32) -> VOut {
    return logo_vertex(vi);
}

@fragment
fn fs_logo(in: VOut) -> @location(0) vec4<f32> {
    let amt = O.a.x;
    if (amt <= 0.001) { discard; }
    let h = logo_march(in.ndc, vec3<f32>(0.42, 0.42, 0.5), 0.08);
    if (!h.hit) { discard; }
    let key = normalize(vec3<f32>(-0.3, 0.7, 0.65));
    let r = reflect(h.rd, h.n);
    let spec = pow(sat(dot(r, key)), 30.0);
    let gold = vec3<f32>(1.0, 0.72, 0.3);
    let env = mix(vec3<f32>(0.05, 0.06, 0.12), vec3<f32>(0.6, 0.4, 0.3), sat(r.y * 0.5 + 0.5));
    var c = gold * (env * 0.8 + vec3<f32>(spec * 3.0));
    let vein = 1.0 - smoothstep(0.02, 0.12, abs(gnoise(h.p * 2.3)));
    c = c + vec3<f32>(2.4, 1.1, 0.3) * vein * (0.4 + O.b.y + O.a.y * 0.8);
    c = c + vec3<f32>(1.2, 0.6, 0.2) * pow(1.0 - sat(dot(h.n, -h.rd)), 3.0) * 0.6;
    return vec4<f32>(c * amt, 1.0);
}
