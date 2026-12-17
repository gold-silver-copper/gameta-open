//! What the game asks the renderer to draw this frame. The renderer only
//! reads this; it never changes the simulation.

use crate::camera::Cam;
use crate::flight::Bird;
use crate::flock::Boid;
use crate::world::World;
use glam::Vec3;

/// One bird to draw, with its pose taken from the flight model so the wing
/// shape is the physics' wing shape: tuck folds it, flapping beats it, a
/// high lift coefficient spreads the primaries, talons drop the feet.
#[derive(Clone, Copy)]
pub struct Drawn<'a> {
    pub bird: &'a Bird,
    /// Interpolated position for this frame (between physics ticks).
    pub pos: Vec3,
    /// Faction colour for the HUD-ish rim, 0 for none.
    pub mark: u32,
    /// Something the bird carries in its feet (a fish, carrion).
    pub carrying: bool,
}

/// A loose thing in the air: a dropped fish, a scrap of carrion.
#[derive(Clone, Copy)]
pub struct Loose {
    pub pos: Vec3,
    pub vel: Vec3,
    pub fish: bool,
    /// Which catch this is, across every pair of feet it passes through.
    pub id: u32,
    /// The actor that let it go, and how long ago.
    pub dropper: usize,
    pub age: f32,
}

/// A gate or target ring the tutorial and sorties hang in the air.
#[derive(Clone, Copy)]
pub struct Ring {
    pub pos: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub color: u32,
}

/// A puff of feathers from a strike.
#[derive(Clone, Copy)]
pub struct Feather {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub color: u32,
}

pub struct Scene<'a> {
    pub world: &'a World,
    pub cam: Cam,
    pub birds: &'a [Drawn<'a>],
    pub flock: &'a [Boid],
    pub loose: &'a [Loose],
    pub rings: &'a [Ring],
    pub feathers: &'a [Feather],
    /// The player's airspeed and how hard it is stooping, 0..1, for speed
    /// lines, blur and wind roar.
    pub speed: f32,
    pub stoop: f32,
    /// Show the air: streamlines of the real wind field near the player.
    pub show_air: bool,
    /// The player's position (for local effects like streamlines and rain).
    pub focus: Vec3,
    /// Seconds since the scene began, for animation.
    pub t: f32,
    /// 0..1: how dark it is (dusk sorties for owls).
    pub dusk: f32,
}
