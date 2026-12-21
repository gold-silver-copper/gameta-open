// SOLSTICE dot-matrix title in dark obsidian & molten 24k kintsugi gold veins.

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
    let key = normalize(vec3<f32>(-0.32, 0.72, 0.62));
    let r = reflect(h.rd, h.n);
    let spec = pow(sat(dot(r, key)), 34.0);
    let gold = vec3<f32>(1.0, 0.74, 0.28);
    let dark = vec3<f32>(0.05, 0.055, 0.07);
    let env = mix(vec3<f32>(0.04, 0.06, 0.11), vec3<f32>(0.65, 0.44, 0.25), sat(r.y * 0.5 + 0.5));
    let vein = 1.0 - smoothstep(0.015, 0.11, abs(gnoise(h.p * 2.4)));
    var c = mix(dark * (env + 0.5), gold * (env * 0.9 + vec3<f32>(spec * 3.5)), 0.55 + 0.45 * vein);
    c = c + vec3<f32>(2.8, 1.35, 0.28) * vein * (0.55 + O.b.y + O.a.y * 0.9);
    c = c + vec3<f32>(1.2, 0.65, 0.2) * pow(1.0 - sat(dot(h.n, -h.rd)), 3.0) * 0.65;
    return vec4<f32>(c * amt, 1.0);
}
