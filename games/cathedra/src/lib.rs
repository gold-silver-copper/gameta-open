//! Library exports for `cathedra`, shared between its binary and `film`.

pub mod clock;
pub mod compound;
pub mod country;
pub mod game;
#[cfg(not(test))]
pub use architecture::kinds;
#[cfg(test)]
#[path = "../../../shapes/architecture/src/kinds/mod.rs"]
pub mod kinds;
pub mod land;
pub mod music;
pub mod render;
pub mod sky;
#[cfg(not(test))]
pub use architecture::solid;
#[cfg(test)]
#[path = "../../../shapes/architecture/src/solid.rs"]
pub mod solid;
pub mod town;
#[cfg(not(test))]
pub use architecture::walk;
#[cfg(test)]
#[path = "../../../shapes/architecture/src/walk.rs"]
pub mod walk;
pub mod wilds;
pub mod world;
