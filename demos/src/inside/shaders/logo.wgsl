// The title: INSIDE in dot-matrix blocks of iron, white-hot inside and
// cooling to a dark crust that cracks to show the glow, in front of the
// planet. It has its own fixed camera: a screen overlay that writes no
// depth.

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
    let h = logo_march(in.ndc, vec3<f32>(0.44, 0.44, 0.55), 0.1);
    if (!h.hit) { discard; }
    let key = normalize(vec3<f32>(0.4, 0.8, 0.6));
    let lit = sat(dot(h.n, key)) * 1.1 + 0.12;
    // A cooled crust with cracks; the cracks and the edges glow.
    let crack = abs(gnoise(h.p * 3.1)) + 0.5 * abs(gnoise(h.p * 7.3));
    let open = 1.0 - smoothstep(0.03, 0.16, crack);
    let heat = O.b.y;
    let crust = vec3<f32>(0.16, 0.13, 0.12) * lit + vec3<f32>(0.35, 0.3, 0.28) * pow(sat(dot(reflect(h.rd, h.n), key)), 24.0);
    let hot = vec3<f32>(3.0, 1.1, 0.25);
    var c = crust + hot * open * (0.5 + heat + O.a.y * 0.8);
    c = c + vec3<f32>(1.6, 0.5, 0.1) * pow(1.0 - sat(dot(h.n, -h.rd)), 3.0) * (0.4 + heat);
    return vec4<f32>(c * amt, 1.0);
}
