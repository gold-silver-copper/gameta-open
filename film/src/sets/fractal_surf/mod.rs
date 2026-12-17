//! WW2 demo scenes raymarched in fractal surf's world: a scripted camera
//! through one world (every region holding to it), lit and graded for the
//! shot. `dambusters`, `atlantic_wall` and `moehne` are the scenes.

mod render;
mod scene;

pub use scene::{atlantic_wall, dambusters, moehne};
