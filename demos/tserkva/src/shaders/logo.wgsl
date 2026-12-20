// The title: TSERKVA in blocks of gold leaf over carved spruce, as the
// iconostasis is made, catching a candle's light. A screen overlay with
// its own camera; it writes no depth.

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
    let h = logo_march(in.ndc, vec3<f32>(0.43, 0.43, 0.5), 0.1);
    if (!h.hit) { discard; }
    let key = normalize(vec3<f32>(-0.5, 0.7, 0.6));
    let rf = reflect(h.rd, h.n);
    // Leaf worn through to the bole and the wood at the edges.
    let wear = smoothstep(0.25, 0.6, abs(gnoise(h.p * 2.3)) + 0.4 * pow(1.0 - sat(dot(h.n, -h.rd)), 2.0));
    let gold = vec3<f32>(1.0, 0.7, 0.28);
    let bole = vec3<f32>(0.35, 0.08, 0.04);
    let alb = mix(gold, bole, wear * O.b.y);
    let env = mix(vec3<f32>(0.18, 0.08, 0.03), vec3<f32>(1.6, 1.0, 0.5), sat(rf.y * 0.5 + 0.5));
    let spec = pow(sat(dot(rf, key)), 40.0) * 4.0;
    var c = alb * (env * 0.8 + sat(dot(h.n, key)) * 0.6) + gold * spec * (1.0 - wear * 0.6);
    c = c * (1.0 + 0.5 * O.a.y);
    return vec4<f32>(c * amt, 1.0);
}
