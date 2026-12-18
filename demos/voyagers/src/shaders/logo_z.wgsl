// How far behind its place each dot of the title is: the dots come in
// from far off one column at a time, west to east, like landfalls.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let order = f32(col) / 48.0 * 0.7 + h * 0.3;
    let a = sat(O.a.x * 1.8 - order * 0.8);
    let f = 1.0 - a;
    return -f * f * 80.0;
}
