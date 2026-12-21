// The 3D embroidered title: RUSHNYK in raised crimson-and-gold cross-stitched
// blocks rising out of the sunlit linen.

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
    let h = logo_march(in.ndc, vec3<f32>(0.45, 0.45, 0.52), 0.12);
    if (!h.hit) { discard; }

    let key = normalize(vec3<f32>(0.45, 0.72, 0.65));
    let n = h.n;
    let lit = sat(dot(n, key)) * 1.15 + 0.22;

    // Cross-stitch X relief pattern across every embroidered dot block!
    let f = fract(h.p.xy * 1.0 + 0.5) - 0.5;
    let d1 = abs(f.x + f.y);
    let d2 = abs(f.x - f.y);
    let on_x = 1.0 - smoothstep(0.14, 0.24, min(d1, d2));
    let twist = 0.88 + 0.18 * sin((f.x + f.y) * 28.0 + gnoise(h.p * 4.0) * 3.0);

    // Rich Carpathian crimson silk base with golden brocade X-stitch & rim highlight
    let crimson = vec3<f32>(0.72, 0.045, 0.055) * twist;
    let gold = vec3<f32>(1.55, 0.98, 0.24) * (0.85 + 0.45 * O.a.y + 0.4 * O.b.y);
    let base = mix(crimson, gold, on_x * 0.72);

    let spec = pow(sat(dot(reflect(h.rd, n), key)), 28.0) * mix(0.45, 1.6, on_x);
    let rim = pow(1.0 - sat(dot(n, -h.rd)), 2.8);

    var c = base * lit + vec3<f32>(1.3, 0.88, 0.35) * spec;
    c = c + vec3<f32>(1.4, 0.72, 0.22) * rim * (0.45 + 0.4 * O.b.y);
    return vec4<f32>(c * amt, 1.0);
}
