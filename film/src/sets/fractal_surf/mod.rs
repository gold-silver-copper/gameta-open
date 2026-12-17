//! WW2 demo scenes raymarched in fractal surf's world: a scripted camera
//! through one world (every region holding to it), lit and graded for the
//! shot. `dambusters`, `atlantic_wall` and `moehne` are the scenes.

mod body;
mod chunkpass;
mod collide;
mod field;
mod hook;
mod life;
mod look;
mod mesh;
mod place;
mod prof;
mod render;
mod scene;
mod skypass;

pub use scene::{atlantic_wall, dambusters, moehne};
