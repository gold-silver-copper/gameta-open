//! The game's state and its step, with no GPU, audio or window code
//! (`docs/rewrite-contract.md`): one `World` owns the engine and every
//! table, and `World::step` moves it on by a fixed list of stages. `draw`
//! and `sound` read it; the binary writes the player's `Intent` and steps.

// One lint beyond the workspace's table, as this crate has always had: no
// call is made for a default that may not be needed.
#![deny(clippy::or_fun_call)]

pub mod arena;

pub mod atlas;
pub mod body;
pub mod bots;
pub mod brawl;
pub mod calendar;
pub mod campaign;
pub mod checkpoint;
pub mod content;
pub mod doors;
pub mod event;
pub mod hearing;
pub mod home;
pub mod ids;
pub mod intent;
pub mod items;
pub mod journal;
pub mod loadout;
pub mod map;
pub mod matter;
pub mod nav;
pub mod needs;
pub mod ragdoll;
pub mod residents;
pub mod rounds;
pub mod run;
pub mod sight;
pub mod tasks;
pub mod utilities;
pub mod weapon;
pub mod world;

pub use content::{Content, ContentError, ItemDef};
pub use event::{BreakKind, CalloutKind, Event, Handling};
pub use ids::{Arena, BodyKey, DefId, Id, ItemId, PersonId};
pub use intent::{Act, Intent, Pace, Stance};
pub use voxphys::Owner;
pub use world::{Lamp, LampKind, STEP_S, STEPS_PER_S, Stage, World};
