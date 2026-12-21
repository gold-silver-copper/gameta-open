// The chrome logo's dots (the engine's `logo` module asks for `dot_z`).

import package::engine::hash::hash21;
import package::engine::math::sat;
import package::engine::view::eng;
import package::scene::V;

// Where a dot sits: it flies in from deep behind while the logo assembles.
fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let a = sat(V.fx2.z * 1.7 - h * 0.7);
    let f = 1.0 - a;
    return -f * f * 40.0 + sin(eng.clock.x * 3.0 + f32(col) * 0.4) * 0.15 * V.env.z;
}
