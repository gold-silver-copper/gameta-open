// The logo's dots fly in from the dark and sway on the kick (the
// engine's `logo_dots` asks this module for each dot's depth).

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::view::eng;
import package::common::V;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let a = sat(V.fx.y * 1.7 - h * 0.7);
    let f = 1.0 - a;
    return -f * f * 40.0 + sin(eng.clock.x * 3.0 + f32(col) * 0.4) * 0.15 * V.hits.x;
}
