//! cathedra's gothic town as two scenes of the war: Coventry Cathedral
//! burning on the night of 14 November 1940, and the abbey of Monte
//! Cassino under the shells at dawn in February 1944. The town is
//! raised on worker threads (world.rs), drawn by the town's renderer
//! (render/), and shot by a scripted camera (scenes.rs).

mod church;
mod country;
pub(crate) mod geom;
pub(crate) mod kinds;
mod land;
mod render;
mod scenes;
mod sky;
mod solid;
mod town;
mod world;

pub use scenes::{cassino, coventry, dresden, koeln};
