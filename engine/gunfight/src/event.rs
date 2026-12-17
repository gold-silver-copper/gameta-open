//! What happened in a step that something outside the matter needs to know:
//! sound plays it, the bots hear it, the screen shows it. Events are a
//! report, never state: the world's own fields say how things stand, and
//! `World::events` is cleared as each step begins.

use glam::{Vec2, Vec3};
use voxphys_matter::MaterialId;

use crate::ids::{ItemId, PersonId};

/// What a vocal callout communicates to nearby listeners (both allies and the
/// player hear it as a real acoustic event attenuated through walls).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutKind {
    Spotted,
    UnderFire,
    Flanking,
    Reloading,
    ManDown,
    FragOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A gun fired: who, which gun, from where, and which way (a unit
    /// vector).
    Shot {
        by: PersonId,
        gun: ItemId,
        at: Vec3,
        toward: Vec3,
    },
    /// Something went off (a grenade): who threw it, the item, where.
    Blast {
        by: PersonId,
        item: ItemId,
        at: Vec3,
    },
    /// A round or a fragment `by` someone's shot struck matter at `at`,
    /// with the energy it gave there (J): a person's (`on`: its body, or
    /// what it wears or holds) or not.
    Struck {
        by: PersonId,
        on: Option<PersonId>,
        at: Vec3,
        material: MaterialId,
        energy_j: f32,
    },
    /// Matter knocked out: how many voxels, around `at`.
    Broke { at: Vec3, voxels: u32 },
    /// A foot came down.
    Footstep { by: PersonId, at: Vec3 },
    /// A person was hurt at `at`, by whose round or blow if anyone's.
    Wounded {
        person: PersonId,
        by: Option<PersonId>,
        at: Vec3,
    },
    /// A person died.
    Died { person: PersonId, at: Vec3 },
    /// A kick landed (`body::kick`): who kicked, where the foot met, and
    /// what: a person, or matter of a material.
    Kicked {
        by: PersonId,
        at: Vec3,
        on: Option<PersonId>,
        material: Option<MaterialId>,
    },
    /// Hands at a gun: a magazine out or home, the action worked.
    Handled {
        by: PersonId,
        at: Vec3,
        what: Handling,
    },
    /// A vocal shout from `by` at `at`, roughly toward `toward` (a unit
    /// vector): heard by nearby allies and the player through the hearing rule.
    Callout {
        by: PersonId,
        at: Vec3,
        kind: CalloutKind,
        toward: Vec2,
    },
}

/// What the hands did to a gun (the sound of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handling {
    MagOut,
    MagIn,
    Bolt,
    Selector,
}

impl Event {
    /// Where it happened: what the hearing rule measures from.
    pub fn at(&self) -> Vec3 {
        match *self {
            Event::Shot { at, .. }
            | Event::Struck { at, .. }
            | Event::Blast { at, .. }
            | Event::Broke { at, .. }
            | Event::Footstep { at, .. }
            | Event::Wounded { at, .. }
            | Event::Died { at, .. }
            | Event::Handled { at, .. }
            | Event::Callout { at, .. }
            | Event::Kicked { at, .. } => at,
        }
    }
}
