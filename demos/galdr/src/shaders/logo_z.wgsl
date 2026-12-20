// The title's dots rise out of the water one by one, the rows from the
// top down, like runes surfacing.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let order = f32(row) / 6.0 * 0.4 + h * 0.6;
    let a = sat(O.a.x * 1.7 - order * 0.7);
    let f = 1.0 - a;
    return -f * f * 60.0;
}
