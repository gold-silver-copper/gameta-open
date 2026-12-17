//! `cathedra`'s gothic town as four scenes of the war: Coventry Cathedral
//! burning on the night of 14 November 1940, the abbey of Monte Cassino
//! under the shells at dawn in February 1944, Cologne Cathedral standing
//! whole in a flattened town, and Dresden in the firestorm. The town is
//! raised by `cathedra::world`, drawn by `cathedra::render`, and shot by a
//! scripted camera (`scenes.rs`) with a wartime building overlay (`war.rs`).

mod scenes;
mod war;

pub use scenes::{cassino, coventry, dresden, koeln};
