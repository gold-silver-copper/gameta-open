// How far behind its place each dot of the title is (the engine's logo
// module asks): the columns arrive left to right, one after another, as a
// serial line sends its bits, each dot flying in from far down the fibre.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let order = f32(col) / 36.0 * 0.85 + h * 0.15;
    let a = sat(O.a.x * 2.0 - order);
    let f = 1.0 - a;
    return -f * f * f * 90.0;
}
