//! Gothic and Romanesque buildings of one grammar of closed pieces: what
//! is drawn is what is walked on. [`stone::Builder`] cuts the stone (slabs
//! with openings, prisms, bars, vaults' webs and ribs) into meshes with
//! the lights that go with them; [`church`] raises cathedrals, minsters and
//! parish churches from a seeded plan, and their towers on their own;
//! [`room`] is what a builder says of its doors and rooms.

pub mod church;
pub mod room;
pub mod stone;
