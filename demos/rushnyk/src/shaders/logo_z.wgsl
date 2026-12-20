// Stitch-by-stitch rise for RUSHNYK's 3D dot-matrix title: dots pull taut from
// left to right along a subtle diagonal needle weave.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let sweep = sat(f32(col) / 42.0) * 0.65 + f32(row) / 6.0 * 0.15 + h * 0.20;
    let a = sat(O.a.x * 1.75 - sweep * 0.75);
    let f = 1.0 - a;
    return -f * f * 64.0;
}
