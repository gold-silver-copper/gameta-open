// The title: DEEP TIME in dot-matrix blocks of rock, each block cut
// through strata (bands of sediment laid down one on another), lit by the
// Sun and floating in front of the planet. It has its own fixed camera: a
// screen overlay that writes no depth.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;
import package::engine::logo_ray::{VOut, logo_vertex, logo_march};

@vertex
fn vs_logo(@builtin(vertex_index) vi: u32) -> VOut {
    return logo_vertex(vi);
}

// Strata: bands by height in the logo, wavy, in sediment colours.
fn strata(p: vec3<f32>) -> vec3<f32> {
    let y = p.y * 3.2 + sin(p.x * 0.7) * 0.35 + sin(p.x * 2.3 + p.z) * 0.08;
    let band = floor(y);
    let k = hash21(vec2<f32>(band, 7.0));
    let cols = array<vec3<f32>, 5>(
        vec3<f32>(0.62, 0.42, 0.26),
        vec3<f32>(0.78, 0.66, 0.48),
        vec3<f32>(0.42, 0.24, 0.16),
        vec3<f32>(0.85, 0.8, 0.7),
        vec3<f32>(0.3, 0.32, 0.36));
    var c = cols[u32(k * 4.99)];
    // A thin dark line between beds.
    c = c * (0.75 + 0.25 * smoothstep(0.0, 0.08, fract(y)));
    return c;
}

@fragment
fn fs_logo(in: VOut) -> @location(0) vec4<f32> {
    let amt = O.a.x;
    if (amt <= 0.001) { discard; }
    let h = logo_march(in.ndc, vec3<f32>(0.45, 0.45, 0.6), 0.08);
    if (!h.hit) { discard; }
    let sun = normalize(vec3<f32>(0.5, 0.7, 0.6));
    let lit = sat(dot(h.n, sun)) * 1.3 + 0.18 + 0.25 * sat(h.n.z);
    var c = strata(h.p) * lit;
    // A warm rim, and the kick.
    c = c + vec3<f32>(1.0, 0.6, 0.3) * pow(1.0 - sat(dot(h.n, -h.rd)), 3.0) * (0.5 + O.a.y);
    return vec4<f32>(c * amt * 1.2, 1.0);
}
