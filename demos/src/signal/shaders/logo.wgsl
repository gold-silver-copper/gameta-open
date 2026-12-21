// The title: SIGNAL in dot-matrix blocks of dark glass, each block the
// cut end of a fibre glowing with the light it carries. The dots arrive
// one column after another, as a serial line sends bits. A screen overlay
// with its own fixed camera; it writes no depth.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::view::eng;
import package::engine::logo::LOGO_COLS;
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
    let h = logo_march_at(in.ndc, vec3<f32>(0.42, 0.42, 0.9), 0.1, 32.0, 3.0);
    if (!h.hit) { discard; }
    let p = h.p;
    let n = h.n;
    // Which dot: its colour flickers with the bits it carries.
    let cell = floor(vec2<f32>(p.x + LOGO_COLS * 0.5, 3.5 - p.y));
    let k = hash21(cell);
    let bit = step(0.5, hash21(cell + floor(eng.clock.x * 7.0 + k * 3.0)));
    let glass = vec3<f32>(0.04, 0.06, 0.08);
    let key = normalize(vec3<f32>(-0.4, 0.7, 0.6));
    let lit = sat(dot(n, key)) * 0.6 + 0.1;
    var c = glass * lit + vec3<f32>(0.6, 0.8, 1.0) * pow(1.0 - sat(dot(n, -h.rd)), 4.0) * 0.4;
    // The cut face: the light inside, cyan, with bits of amber.
    let face = smoothstep(0.6, 0.95, n.z);
    let tint = mix(vec3<f32>(0.2, 0.9, 1.4), vec3<f32>(1.5, 0.7, 0.25), step(0.82, k));
    c = c + tint * face * (0.9 + 1.6 * bit * O.a.y + 0.6 * O.b.y);
    return vec4<f32>(c * amt, 1.0);
}
