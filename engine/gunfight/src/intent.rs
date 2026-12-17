//! What a person means to do this step. The player's keys and mouse write
//! the same `Intent` a bot's mind writes: nothing the player does is a rule
//! of its own. The step turns intents into hand tasks and movement; an
//! intent the body can't carry out (no gun in hand, no magazine) does
//! nothing, and says why where it matters.

use glam::Vec2;

/// A person's wish for one step, kept until the next is written.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Intent {
    /// Where to walk, in the world's frame (x east, y north), its length
    /// at most 1: none is standing still.
    pub walk: Vec2,
    /// The point looked and aimed at on the map (m, the world's frame).
    pub aim: Vec2,
    /// The aimed point's height (m above the floor); none levels the shot
    /// at the muzzle's own height, which is what a cursor on a top-down
    /// map means. A bot aiming at a head or a crouched man gives one.
    pub aim_z: Option<f32>,
    pub pace: Pace,
    pub stance: Stance,
    /// The trigger held down.
    pub trigger: bool,
    /// Leaning round a corner, held: -1 full left, 1 full right, 0 upright.
    pub lean: f32,
    /// Vault what is ahead (a low wall, sandbags, a sill), begun this step.
    pub vault: bool,
    /// The quick-slot key still held: a treatment packs while it is.
    pub use_held: bool,
    /// One thing to do with the hands, begun this step.
    pub act: Option<Act>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Pace {
    Creep,
    #[default]
    Walk,
    Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Stance {
    #[default]
    Stand,
    Crouch,
    Prone,
}

/// A task for the hands; it takes the time the body and the item say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    /// Change the magazine: tactical keeps the old one, emergency drops it.
    Reload { emergency: bool },
    /// Work the action by hand (clear a stoppage, chamber a round).
    Rack,
    /// The next fire mode the gun has (semi, burst, auto).
    FireMode,
    /// A slot: 1-3 the weapon slots, 4-10 the quick slots (the key 0 is 10).
    Slot(u8),
    /// Put away what is in the hands.
    PutAway,
    /// Work what is in front: a door.
    Interact,
    /// A kick ahead, at the aimed point (`body::kick`).
    Kick,
    /// An item moved from one place to another (the inventory), done when
    /// the hand gets there (`crate::items::Move`).
    Move(crate::items::Move),
    /// Toss whatever is held, without activating it.
    Throw,
    /// Swing the held item or shove with empty hands.
    Melee,
    /// Toggle directional flashlight / weapon light.
    Torch,
}
