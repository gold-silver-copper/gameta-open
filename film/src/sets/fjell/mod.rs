//! fjell's mountains as two scenes of the war in Norway, for the stage:
//! Gunnerside's skiers crossing the plateau above Vemork under the aurora
//! (February 1943), and Narvik's fjord in a snowstorm lit by naval gunfire
//! (spring 1940). And two of the East on a snow-buried plain: the retreat
//! in a blizzard (winter 1942-43) and Stalingrad's smoke at dusk (January 1943).

mod chunks;
mod drainage;
mod east;
mod person;
mod render;
mod scenes;
mod sky;
mod world;

pub use east::{ostfront, stalingrad_sky};
pub use scenes::{heavy_water, narvik};
