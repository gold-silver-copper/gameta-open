// How far behind its place each dot of the title is (the engine's logo
// module asks): the dots come up out of the deep one by one, the
// bottom rows last, like iron rising through the planet.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let order = f32(row) / 6.0 * 0.5 + h * 0.5;
    let a = sat(O.a.x * 1.7 - order * 0.7);
    let f = 1.0 - a;
    return -f * f * 80.0;
}
