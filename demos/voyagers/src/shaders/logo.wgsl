// The title: VOYAGERS in dot-matrix blocks of gold-plated copper, each
// face cut with the fine spiral groove of the Golden Record the probes
// carry. A screen overlay with its own fixed camera; it writes no depth.

import package::engine::math::sat;
import package::engine::logo_u::O;
import package::engine::logo_ray::{VOut, logo_vertex, logo_march_at};

@vertex
fn vs_logo(@builtin(vertex_index) vi: u32) -> VOut {
    return logo_vertex(vi);
}

@fragment
fn fs_logo(in: VOut) -> @location(0) vec4<f32> {
    let amt = O.a.x;
    if (amt <= 0.001) { discard; }
    let hit = logo_march_at(in.ndc, vec3<f32>(0.44, 0.44, 0.35), 0.1, 32.0, 2.0);
    if (!hit.hit) { discard; }
    let p = hit.p;
    var n = hit.n;
    // The record's groove: rings round the logo's centre, on the front.
    let groove = sin(length(p.xy) * 46.0);
    n = normalize(n + vec3<f32>(normalize(p.xy + vec2<f32>(1e-4)) * groove * 0.12 * sat(n.z), 0.0));
    let v = -hit.rd;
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
