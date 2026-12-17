//! Roads for the world generators: how a game finds a way over its land
//! and gives it a level to be driven or walked on.
//!
//! - [`search`]: the cheapest way across a lattice from one point, by the
//!   cost the game gives each step (its grade, the water it crosses, what
//!   it may not cross at all), to a goal or to everywhere it can reach.
//! - [`smooth`]: a way's corners cut and its points spaced evenly.
//! - [`grade`]: a level along a way that never climbs or falls faster than
//!   its grade: the ground cut down and filled up to the grade, an end held
//!   at the level of what it meets, and the steepest a level climbs.
//!
//! What a road is (its width, its kerbs, its bridges, where it runs from
//! and to) stays each game's: the crate takes costs and grades, never a look.

pub mod grade;
pub mod search;
mod smooth;

pub use search::{Area, At, Cost, Searched, search};
pub use smooth::smooth;
