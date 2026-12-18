// How far behind its place each dot of the title is (the engine's logo
// module asks): the dots condense out of the air one by one, from the
// middle outward, the way cumulus builds.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::logo_u::O;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let mid = abs(f32(col) - 20.0) / 20.0;
    let order = mid * 0.6 + h * 0.4;
    let a = sat(O.a.x * 1.8 - order * 0.8);
    let f = 1.0 - a;
    return f * f * 40.0;
}
