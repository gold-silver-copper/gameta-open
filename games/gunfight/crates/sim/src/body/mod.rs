//! People: a rig of fifteen capsules (`rig`) moved by animation while they
//! stand and by the engine as a ragdoll once they fall (`crate::ragdoll`),
//! with health, wounds and hit zones as simple game rules (`health`,
//! `people.ron`): the rewrite's second core (`docs/rewrite-contract.md`).
//!
//! The interface `draw` reads, per person: `rig.parts` (each part's frame,
//! standing or fallen), `team`, `look` and `held`.

pub mod health;
pub mod injury;
pub mod kick;
pub mod look;
pub mod model;
pub mod moves;
pub mod rig;
pub mod walk;

use glam::{Affine3A, Vec2, Vec3};
use voxphys::{BodyId, JointId};

pub use health::{Death, Health, Wound};
pub use rig::{PARTS, Part, Rig};

use crate::{
    ids::{ItemId, LookId, ModelId, PersonId},
    intent::Intent,
    world::World,
};

/// The layers bodies meet on (`voxphys::Filter`): the still matter's (every
/// body's at first), and what lies loose (fallen bodies, dropped things,
/// doors: meeting the still matter and one another). People standing are
/// not bodies at all: only the still matter and doors stop them.
pub const STILL: u64 = 1;
pub const LOOSE: u64 = 4;

/// Whose side a person is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Team {
    Player,
    #[default]
    Hostile,
}

/// What a person holds, as it is drawn and fired from: the item, its
/// model, its frame in the world (the model's: origin at the grip, +x
/// along the bore, +z up) and the muzzle's tip.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub item: ItemId,
    pub model: ModelId,
    pub at: Affine3A,
    pub muzzle: Vec3,
}

/// The aim's recoil, a spring: how far it has climbed (rad), gone to a side
/// (rad) and been pushed back along the bore (m), and how fast each goes.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Recoil {
    pub climb: f32,
    pub climb_v: f32,
    pub side: f32,
    pub side_v: f32,
    pub back: f32,
    pub back_v: f32,
}

/// A fallen body's parts in the engine (each `Part` by its index) and their
/// joints; whether it has been frozen where it lies (past the cap on live
/// ragdolls), and the step it fell at.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ragdoll {
    pub bodies: [BodyId; PARTS],
    pub joints: Vec<JointId>,
    pub since: u64,
    pub frozen: bool,
}

/// A person.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Person {
    /// Where it stands (m, the world's frame: the point between the feet
    /// on the ground); fallen, the floor under its torso.
    pub at: Vec3,
    /// What it means to do: the player's input or its mind's, written
    /// before each step.
    pub intent: Intent,
    /// Which way the body faces (rad from the world's +x, toward +y).
    pub facing: f32,
    /// How fast it walks (m/s, the world's frame).
    pub velocity: Vec2,
    /// How far through its walking cycle it is (rad).
    pub stride: f32,
    /// Which way each foot points (rad: left, right; the pose's, stepping
    /// round after the facing).
    pub feet: [f32; 2],
    /// A kick's shove carrying it back (m/s, the world's frame), fading
    /// over its stagger (`kick`).
    pub shove: Vec2,
    /// How far its shoulders are leaned over to its right (m; left below 0).
    pub lean: f32,
    /// A vault over low matter under way.
    pub vault: Option<moves::Vault>,
    /// The wind left for a sprint (0 to 1).
    pub wind: f32,
    /// How far its hips have dropped for its stance (m).
    pub drop: f32,
    /// Whose side it is on, and how it looks.
    pub team: Team,
    pub look: LookId,
    /// Where each part of it is (standing: posed; fallen: the ragdoll's).
    pub rig: Rig,
    /// What it holds, posed in its hands.
    pub held: Option<Held>,
    pub health: Health,
    /// Calendar deficits and the meal or rest under way.
    pub needs: crate::needs::Needs,
    /// The aim's wander now (rad: across, up), and its recoil.
    pub sway: Vec2,
    pub recoil: Recoil,
    /// The bodies it will fall as, waiting out of the world's way
    /// (`crate::ragdoll::prepare`).
    pub pool: Option<[BodyId; PARTS]>,
    /// Its ragdoll, once fallen.
    pub ragdoll: Option<Ragdoll>,
    /// Directional flashlight/weapon-light toggle.
    #[serde(default)]
    pub torch: bool,
}

/// How a person is: on its feet, down (out of the fight, still bleeding),
/// or dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    Up,
    Down,
    Dead,
}

impl Person {
    pub fn condition(&self) -> Condition {
        if !self.health.alive() {
            Condition::Dead
        } else if self.health.down {
            Condition::Down
        } else {
            Condition::Up
        }
    }

    /// The part it is holding its aim with: where its head's middle is.
    pub fn head(&self) -> Vec3 {
        self.rig.at(Part::Head)
    }
}

/// A person standing at `at` facing `facing`, its rig posed where it stands.
pub fn spawn(world: &mut World, at: Vec3, facing: f32) -> PersonId {
    let content = world.content.clone();
    let person = Person {
        at,
        facing,
        feet: [facing; 2],
        wind: 1.0,
        health: Health::new(content.people.health.hp),
        ..Person::default()
    };
    let id = world.people.insert(person);
    crate::ragdoll::prepare(world, id);
    walk::pose_one(world, id);
    id
}
