//! Containers for the worlds of bodies in open space (`mega::deep_space`,
//! `mega::stratos`, `mega::maelstrom`, `mega::space_elevator`,
//! `mega::ringworld`): what a visit builds them of; the fields are
//! `hosted.wgsl`'s.

/// How a grid of tethers stands.
#[derive(Clone, Copy, Debug)]
pub struct Tethers {
    /// How far apart the tethers stand, metres.
    pub period: f32,
    /// A tether's radius, metres.
    pub radius: f32,
    /// How far apart its rings are, up it, metres.
    pub rings: f32,
    /// Climbers clamped to it.
    pub climbers: bool,
    /// Decks round it, a kilometre round, every this many metres (0: none).
    pub decks: f32,
    /// Broken: in lengths, each leaning its own way, gaps between.
    pub broken: bool,
    /// How far apart up the trusses between neighbours are (0: none).
    pub trusses: f32,
}
