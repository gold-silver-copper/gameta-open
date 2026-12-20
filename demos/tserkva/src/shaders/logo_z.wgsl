// How far behind its place each dot of the title is (the engine's logo
// module asks): the blocks are laid like logs, course by course from the
// bottom row up, each sliding in from the depth.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let order = (6.0 - f32(row)) / 6.0 * 0.6 + h * 0.4;
    let a = sat(O.a.x * 1.8 - order * 0.8);
    let f = 1.0 - a;
    return -f * f * 70.0;
}
