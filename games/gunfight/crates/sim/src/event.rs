//! What happened in a step that something outside the matter needs to know:
//! sound plays it, the bots hear it, the screen shows it. Events are a
//! report, never state: the world's own fields say how things stand, and
//! `World::events` is cleared as each step begins.

use glam::{Vec2, Vec3};
use voxphys::matter::MaterialId;

use crate::{ids::{ItemId, PersonId}, world::World};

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
    /// Secondary fuel container deflagration (ruptured diesel/petrol drum).
    FuelBlast {
        at: Vec3,
        radius_m: f32,
    },
    /// Smoke grenade canister popped and began billowing smoke.
    SmokePop {
        by: PersonId,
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
    /// Matter knocked out: local world centroid, dominant material broken,
    /// broken voxel count, and net impact impulse (N·s).
    Broke {
        at: Vec3,
        material: MaterialId,
        voxels: u32,
        impulse: Vec3,
    },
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
    /// A door leaf worked by hand or kicked/slammed open.
    Door {
        by: Option<PersonId>,
        at: Vec3,
        slam: bool,
    },
    /// A bullet passed close past a living person without hitting them.
    NearMiss {
        by: PersonId,
        near: PersonId,
        at: Vec3,
        speed_mps: f32,
    },
    /// A bullet ricocheted off hard matter at a grazing angle.
    Ricochet {
        by: PersonId,
        at: Vec3,
        out: Vec3,
        speed_mps: f32,
    },
}

/// What the hands did to a gun, grenade, or medical kit (the sound of it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handling {
    MagOut,
    MagIn,
    RoundIn,
    Bolt,
    Selector,
    DryFire,
    PinPull,
    Bandage,
    Tourniquet,
}

/// Coarse physical family of broken matter, derived from material properties
/// rather than hardcoded names so hearing, audio and visual debris agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    Glass,
    Metal,
    Plaster,
    Masonry,
    Wood,
    Soft,
}

/// Classifies `material` from its physical properties (`clear`, `brittle`,
/// density and stiffness).
pub fn break_kind(world: &World, material: MaterialId) -> BreakKind {
    let materials = world.physics.materials();
    if world
        .content
        .material(materials, material)
        .is_some_and(|m| m.look.clear)
    {
        return BreakKind::Glass;
    }
    let Some(m) = materials.get(material) else {
        return BreakKind::Soft;
    };
    if m.modulus_mpa >= 100_000.0 {
        BreakKind::Metal
    } else if m.brittle && m.density_kg_m3 < 1200.0 {
        BreakKind::Plaster
    } else if m.brittle {
        BreakKind::Masonry
    } else if m.density_kg_m3 <= 900.0 && m.modulus_mpa >= 200.0 {
        BreakKind::Wood
    } else {
        BreakKind::Soft
    }
}

impl Event {
    /// Where it happened: what the hearing rule measures from.
    pub fn at(&self) -> Vec3 {
        match *self {
            Event::Shot { at, .. }
            | Event::Struck { at, .. }
            | Event::Blast { at, .. }
            | Event::FuelBlast { at, .. }
            | Event::SmokePop { at, .. }
            | Event::Broke { at, .. }
            | Event::Footstep { at, .. }
            | Event::Wounded { at, .. }
            | Event::Died { at, .. }
            | Event::Handled { at, .. }
            | Event::Callout { at, .. }
            | Event::Door { at, .. }
            | Event::NearMiss { at, .. }
            | Event::Ricochet { at, .. }
            | Event::Kicked { at, .. } => at,
        }
    }
}
