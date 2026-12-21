// How far behind its place each dot of the title is (the engine's logo
// module asks): the dots fly in from far behind while it assembles, then
// sway with the kick.

import package::engine::math::sat;
import package::engine::hash::hash21;
import package::engine::view::eng;
import package::base::P;

fn dot_z(col: i32, row: i32) -> f32 {
    let h = hash21(vec2<f32>(f32(col), f32(row)));
    let a = sat(P.layers.w * 1.7 - h * 0.7);
    let f = 1.0 - a;
    return -f * f * 40.0 + sin(eng.clock.x * 2.0 + f32(col) * 0.4) * 0.12 * P.hits.z;
}
